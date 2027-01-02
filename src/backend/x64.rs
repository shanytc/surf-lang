//! 64-bit x86 code generator (windows-x64, linux-x64, macos-x64), shared by the MASM (ml64),
//! NASM and FASM backends.
//!
//! Value model: every variable has an 8-byte stack slot. Ints are 32-bit: arithmetic is done on
//! the low 32 bits and the result is sign-extended (`movsxd`), so values wrap exactly as on the
//! 32-bit targets and every int in a 64-bit register is the sign extension of its 32-bit value.
//! Pointers are full 64-bit. Floats are computed as doubles in xmm0 with SSE2; an `f32` is stored
//! in 4 bytes and rounded to that precision after each operation, as C does. Which values are
//! pointers or floats, and what pointers point to, comes from `frontend::types::Types`.
//!
//! Calls follow the target's ABI: Microsoft x64 on Windows (rcx, rdx, r8, r9 or xmm0-3 by
//! position, then the stack after a 32-byte shadow area), System V AMD64 on Linux and macOS
//! (rdi, rsi, rdx, rcx, r8, r9 for ints, xmm0-7 for doubles, al = number of vector registers for
//! variadic calls). Floats come back in xmm0. The stack is 16-byte aligned at every call.
//! Temporaries use rax, r11, rcx, rdx and xmm0-2. From `-O2` a function's most used int and pointer
//! variables live in callee-saved registers instead of their slots (see `Frame::registers`); it
//! keeps their caller's values in its frame while it runs.
//!
//! That's how the few functions too big for the other way are made. All the rest are made the way
//! optimizing C compilers do it (see `lir`), at every level: every value gets a register for as long
//! as it's needed, ints are 32-bit values, and there's no frame pointer. The two kinds of functions
//! call each other.

use crate::frontend::names::Name;
use crate::backend::common::{self, Functions, Shown, VarKind};
use crate::backend::dialect::Dialect;
use crate::backend::{Cpu, Opt};
use crate::frontend::by_cpu;
use crate::backend::target::Os;
use crate::backend::dialect::Syntax;

/// What a trap reports (see `CodeGen::traps_table`).
const TRAP_RANGE: u8 = 0;
const TRAP_NULL: u8 = 1;
const TRAP_ZERO: u8 = 2;

/// A failed check that's a trap: the label of its call, what failed (`TRAP_RANGE` and so on), the register the index is in,
/// the array's length, and where the check is written.
#[derive(Clone)]
struct Trap {
    label: String,
    kind: u8,
    reg: u8,
    len: i64,
    at: String,
}
use crate::frontend::lower::{CALL, CALL_CODE, COPY, FN_ADDRESS, INDEX, NONNULL, ZERO};
use crate::frontend::runtime::{self, OUT_OF_RANGE_AT};
use crate::assembler::{Other, Rows};
use crate::frontend::types::{c_double_function, Ty, Types};
use crate::frontend::within::{self, Within};
use crate::frontend::{Expr, IRNode, Literal, Part, PrintArg, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;
use crate::fast::{HashMap, HashSet};
use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

mod lir;
mod pieces;
/// The weights `-Os` tries for a call against a function's code in its place (see `lir::CALLS`).
pub use lir::{CALLS, ONCE_LIMITS};

const SYSV_ARGS: [&str; 6] = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];

/// Whether working out `e` calls a function (which could change a variable).
fn calls(e: &Expr) -> bool {
    match e {
        // (a range check is done in place, and a null check: see `CodeGen::call`)
        Expr::Call { name, args } if name == INDEX && args.len() == 3 => calls(&args[0]),
        Expr::Call { name, args } if name == NONNULL && args.len() == 2 => calls(&args[0]),
        Expr::Call { .. } | Expr::Method { .. } => true,
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::At { expr, .. } | Expr::Field { base: expr, .. } | Expr::Bounds { index: expr, .. } => calls(expr),
        Expr::Binary { left, right, .. } => calls(left) || calls(right),
        Expr::Ternary { cond, then, otherwise } => calls(cond) || calls(then) || calls(otherwise),
        Expr::Chain { operands, .. } => operands.iter().any(calls),
        Expr::Bind { .. } | Expr::Variant { .. } => unreachable!("`lower` leaves no binds"),
        Expr::StructLit { .. } | Expr::ArrayLit { .. } => true,
        Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => false,
    }
}

/// The low 32 bits of 64-bit register `register` (`rcx`: `ecx`, `r8`: `r8d`).
fn low_half(register: &str) -> String {
    match register.strip_prefix('r') {
        Some(n) if n.starts_with(|c: char| c.is_ascii_digit()) => format!("{register}d"),
        Some(rest) => format!("e{rest}"),
        None => register.to_string(),
    }
}

fn is_comparison(op: &Token) -> bool {
    matches!(op, Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual)
}

/// `op` with its sides swapped (`a < b` is `b > a`), if it can be.
fn swapped(op: &Token) -> Option<Token> {
    Some(match op {
        Token::Plus | Token::Star | Token::Ampersand | Token::Pipe | Token::Caret | Token::EqualEqual | Token::BangEqual => op.clone(),
        Token::Less => Token::Greater,
        Token::LessEqual => Token::GreaterEqual,
        Token::Greater => Token::Less,
        Token::GreaterEqual => Token::LessEqual,
        _ => return None,
    })
}
const WIN_ARGS: [&str; 4] = ["rcx", "rdx", "r8", "r9"];

#[derive(Debug, Clone)]
struct Slot {
    offset: i32, // relative to RBP
    kind: VarKind,
    /// a global variable's symbol (its place is in the data section, not the frame)
    global: Option<String>,
    /// the callee-saved register the variable lives in instead (`-O2`)
    register: Option<&'static str>,
}

impl Slot {
    fn local(offset: i32, kind: VarKind) -> Slot {
        Slot { offset, kind, global: None, register: None }
    }

    /// Where the variable is: `[rbp-8]`, `[symbol]`, or its register (`rbx`), which the size
    /// helpers (`qword`, `dword`, `byte`) turn into the part of that size (`ebx`, `bl`).
    fn at(&self) -> String {
        if let Some(register) = self.register {
            return register.to_string();
        }
        if let Some(symbol) = &self.global {
            return format!("[{symbol}]");
        }
        if self.offset < 0 { format!("[rbp-{}]", -self.offset) } else { format!("[rbp+{}]", self.offset) }
    }
}

/// A parameter that arrives in a register and is stored in its slot on entry.
struct Spill {
    register: String,
    slot: Slot,
    ty: Ty,
}

/// Stack frame of one function: an 8-byte slot per variable, 16-byte aligned.
///
/// Windows: parameter i lives in the caller's home/stack area at `[rbp+16+8*i]` (the first four
/// arrive in registers and are stored there). System V: the first six ints and eight floats
/// arrive in registers and get local slots; the rest are at `[rbp+16+8*k]`, in order.
struct Frame {
    slots: HashMap<Name, Slot>,
    size: u32,
    spills: Vec<Spill>,
    /// `f32` parameters passed on the stack (as doubles, see `CodeGen::call`), made 4-byte on entry
    stack_singles: Vec<Slot>,
    /// the callee-saved registers variables live in, and where their caller's values are kept
    saves: Vec<(&'static str, Slot)>,
    /// parameters passed on the stack that live in registers: (register, where it's passed)
    loads: Vec<(&'static str, String)>,
    /// whether the frame can end with a callee's 32-byte shadow space (Windows, `-O1`); it does if
    /// a call uses it
    shadow: bool,
    /// the function calls nothing, its variables live in registers that aren't saved, and
    /// nothing of it is in memory: no frame at all (rbp isn't used)
    frameless: bool,
}

impl Frame {
    /// `leaf`: what the function's code needs of rcx and rdx if it calls nothing (see
    /// `common::leaf_facts`); its variables then live in registers that needn't be saved.
    fn new(func_name: &str, params: &[(Name, Type)], body: &[IRNode], os: Os, types: &Types, globals: &[common::Global], opt: Opt, leaf: Option<(bool, bool)>) -> Frame {
        let mut slots: HashMap<Name, Slot> = globals
            .iter()
            .map(|g| (g.name.as_str().into(), Slot { offset: 0, kind: g.kind, global: Some(g.symbol.clone()), register: None }))
            .collect();
        let mut spills = Vec::new();
        let mut stack_singles = Vec::new();
        let mut loads = Vec::new();
        // `-O2`: the most used ints, characters and pointers live in callee-saved registers
        let leaf_chosen = leaf.filter(|_| opt >= Opt::O2).and_then(|scratch| Self::leaf_registers(func_name, params, body, os, types, scratch));
        let leaf = leaf_chosen.is_some();
        let chosen = match leaf_chosen {
            Some(chosen) => chosen,
            None if opt >= Opt::O2 => Self::registers(func_name, params, body, os, types),
            None => HashMap::default(),
        };
        // (a leaf's parameters that are never used need no place)
        let used: Vec<Name> = if leaf { common::register_candidates_used(body, 1) } else { Vec::new() };
        let mut in_memory = false;
        let mut size: u32 = 0;
        // the registers' values for the caller, kept at the top of the frame while the function
        // runs (pushed there on entry)
        let mut saves = Vec::new();
        for register in Self::free_registers(os).iter().filter(|r| !leaf && chosen.values().any(|c| c == *r)) {
            size += 8;
            saves.push((*register, Slot::local(-(size as i32), VarKind::Int)));
        }
        let (mut ints, mut floats, mut on_stack) = (0, 0, 0);
        for (i, (param, declared)) in params.iter().enumerate() {
            let name = format!("{func_name}_{param}{VAR_NAME_EXTENSION}");
            let kind = VarKind::of(declared, None);
            let ty = types.var(&name).resolved();
            let register = if os == Os::Windows {
                (i < WIN_ARGS.len()).then(|| if ty.is_float() { format!("xmm{i}") } else { WIN_ARGS[i].to_string() })
            } else if ty.is_float() && floats < 8 {
                floats += 1;
                Some(format!("xmm{}", floats - 1))
            } else if !ty.is_float() && ints < SYSV_ARGS.len() {
                ints += 1;
                Some(SYSV_ARGS[ints - 1].to_string())
            } else {
                None
            };
            let mut slot = match (&register, os) {
                (_, Os::Windows) => Slot::local(16 + 8 * i as i32, kind),
                (Some(_), _) => {
                    size += 8;
                    Slot::local(-(size as i32), kind)
                }
                (None, _) => {
                    on_stack += 1;
                    Slot::local(16 + 8 * (on_stack - 1), kind)
                }
            };
            // a parameter that arrives on the stack and lives in a register: loaded on entry
            if let Some(chosen) = chosen.get(name.as_str()) {
                if register.is_none() {
                    loads.push((*chosen, slot.at()));
                }
                slot.register = Some(*chosen);
            }
            let stays = slot.register.is_some() && register.as_deref() == slot.register;
            let unused = leaf && slot.register.is_none() && !used.contains(&Name::from(&name)) && !common::mentions(body, &name);
            match register {
                // (where it arrives is where it lives; or it's never used)
                Some(_) if stays || unused => {}
                Some(register) => {
                    in_memory |= slot.register.is_none();
                    spills.push(Spill { register, slot: slot.clone(), ty })
                }
                None if ty == Ty::F32 => stack_singles.push(slot.clone()),
                None => {}
            }
            slots.insert(name.into(), slot);
        }
        for (name, kind, area) in common::locals(body) {
            if let Some(chosen) = chosen.get(&name) {
                slots.insert(name, Slot { register: Some(*chosen), ..Slot::local(0, kind) });
                continue;
            }
            // an area (a struct's bytes) takes whole 8-byte slots, so it's 8-byte aligned
            size += area.map_or(8, |bytes| (bytes.max(1) as u32).div_ceil(8) * 8);
            in_memory = true;
            slots.insert(name, Slot::local(-(size as i32), kind));
        }
        // `-O1`, Windows: the frame may end with the 32 bytes a callee may use (its shadow space), so
        // a call made with nothing pushed needs no room made for it (see `CodeGen::function`)
        let shadow = opt >= Opt::O1 && os == Os::Windows;
        Frame { slots, size: size.div_ceil(16) * 16, spills, stack_singles, saves, loads, shadow, frameless: leaf && !in_memory }
    }

    /// The callee-saved registers variables can live in: Microsoft x64's rbx, rsi, rdi and r12-r15,
    /// System V's rbx and r12-r15 (its rsi and rdi carry arguments).
    fn free_registers(os: Os) -> &'static [&'static str] {
        if os == Os::Windows { &["rbx", "rsi", "rdi", "r12", "r13", "r14", "r15"] } else { &["rbx", "r12", "r13", "r14", "r15"] }
    }

    /// Which variables of the function live in which register (`-O2`): the most used (see
    /// `common::register_candidates`) of its parameters and locals that are ints, characters,
    /// bytes or pointers (not floats, nor a struct's or array's bytes).
    fn registers(func_name: &str, params: &[(Name, Type)], body: &[IRNode], os: Os, types: &Types) -> HashMap<Name, &'static str> {
        let mut eligible: Vec<Name> = params
            .iter()
            .filter(|(_, declared)| VarKind::of(declared, None) != VarKind::Float)
            .map(|(param, _)| format!("{func_name}_{param}{VAR_NAME_EXTENSION}"))
            .map(Name::from).collect();
        eligible.extend(common::locals(body).into_iter().filter(|(_, kind, area)| area.is_none() && *kind != VarKind::Float).map(|(name, ..)| name));
        common::register_candidates(body)
            .into_iter()
            .filter(|name| {
                let ty = types.var(name).resolved();
                eligible.contains(name) && !ty.is_float() && !matches!(ty, Ty::Array(..) | Ty::Struct(_) | Ty::View(_))
            })
            .zip(Self::free_registers(os).iter().copied())
            .collect()
    }

    /// Which variables of a function that calls nothing live in which register (`-O2`): registers
    /// a caller doesn't expect back, so none is saved. A parameter stays in the register it
    /// arrives in; the other variables take what's left of rcx, rdx, r8, r9 and r10 (and System
    /// V's rsi and rdi), but for rcx and rdx if the function's code needs them itself (`scratch`,
    /// from `common::leaf_facts`). `None` if a parameter arrives on the stack, or is a float.
    fn leaf_registers(func_name: &str, params: &[(Name, Type)], body: &[IRNode], os: Os, types: &Types, scratch: (bool, bool)) -> Option<HashMap<Name, &'static str>> {
        let arrival: &'static [&'static str] = if os == Os::Windows { &WIN_ARGS } else { &SYSV_ARGS };
        let names: Vec<Name> = params.iter().map(|(param, _)| format!("{func_name}_{param}{VAR_NAME_EXTENSION}")).map(Name::from).collect();
        if params.len() > arrival.len() || params.iter().zip(&names).any(|((_, declared), name)| VarKind::of(declared, None) == VarKind::Float || types.var(name).resolved().is_float()) {
            return None;
        }
        let needed = |register: &str| (register == "rcx" && scratch.0) || (register == "rdx" && scratch.1);
        let mut eligible: Vec<Name> = names.clone();
        eligible.extend(common::locals(body).into_iter().filter(|(_, kind, area)| area.is_none() && *kind != VarKind::Float).map(|(name, ..)| name));
        let candidates: Vec<Name> = common::register_candidates_used(body, 1)
            .into_iter()
            .filter(|name| {
                let ty = types.var(name).resolved();
                eligible.contains(name) && !ty.is_float() && !matches!(ty, Ty::Array(..) | Ty::Struct(_) | Ty::View(_))
            })
            .collect();
        let mut chosen: HashMap<Name, &'static str> = HashMap::default();
        for (name, register) in names.iter().zip(arrival) {
            if candidates.contains(name) && !needed(register) {
                chosen.insert(name.clone(), register);
            }
        }
        // (a register a parameter arrives in isn't given to another variable: it's read on entry)
        let all: &[&'static str] = if os == Os::Windows { &["rcx", "rdx", "r8", "r9", "r10"] } else { &["rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10"] };
        let mut left = all.iter().copied().filter(|r| !needed(r) && !arrival[..params.len()].contains(r));
        for name in candidates {
            if !chosen.contains_key(&name) {
                match left.next() {
                    Some(register) => chosen.insert(name, register),
                    None => break,
                };
            }
        }
        Some(chosen)
    }

    fn slot(&self, name: &str) -> Slot {
        self.slots
            .get(name)
            .unwrap_or_else(|| panic!("Variable '{}' not found in declarations", name))
            .clone()
    }
}

/// Generate a complete 64-bit assembly file in `dialect` (the source, and the libraries to link) for each of
/// `ways`, a weight of `lir::CALLS` and a limit of `lir::ONCE_LIMITS`, and give what `then` makes of each. (Of
/// ways that choose the same, only the first is made.)
/// `types` are the program's as written, worked out before it was optimized (optimizing changes
/// no type, even when it leaves out the statement that gave a variable its type).
#[allow(clippy::too_many_arguments)]
pub fn generate<'a, R: Send>(
    nodes:     &'a [IRNode],
    functions: &'a Functions,
    others:    &'a crate::frontend::optimize::Others,
    dialect:   Dialect,
    opt:       Opt,
    cpu:       Cpu,
    types:     &'a Types,
    ways:      &[(usize, usize)],
    then:      &(impl Fn((usize, usize), String, Vec<String>) -> R + Sync),
) -> Vec<R> {
    // (if something in it isn't known to the assembler here: all of it as text, for another)
    let as_text = || generate_as(nodes, functions, others, dialect, opt, cpu, types, ways, false, then).expect("text it can be");
    generate_as(nodes, functions, others, dialect, opt, cpu, types, ways, true, then).unwrap_or_else(as_text)
}

/// `generate`, the functions' code as rows where it can be (see `CodeGen::in_rows`) if `rows` says so.
#[allow(clippy::too_many_arguments)]
fn generate_as<'a, R: Send>(
    nodes:     &'a [IRNode],
    functions: &'a Functions,
    others:    &'a crate::frontend::optimize::Others,
    dialect:   Dialect,
    opt:       Opt,
    cpu:       Cpu,
    types:     &'a Types,
    ways:      &[(usize, usize)],
    rows:      bool,
    then:      &(impl Fn((usize, usize), String, Vec<String>) -> R + Sync),
) -> Option<Vec<R>> {
    // (what was made of the program before, if it's made again)
    drop(crate::toolchain::made_objects());
    let mut cg = CodeGen { asked: (ways.len() > 1).then(Default::default), ..known(nodes, functions, others, dialect, opt, cpu, types, ways[0]) };
    // (the shared runtime is the runtime's functions themselves: its program's only name them)
    if dialect.shared.is_some() {
        cg.runtime.extend(runtime::SHARED.iter().filter_map(|(name, _)| runtime::own_shared(name)).map(str::to_string).map(Name::from));
        // (those for floats' texts where its program names them: see `shared_runtime::parts`)
        cg.runtime.extend(runtime::SHARED_TEXT.iter().filter(|(name, _)| functions.contains_key(runtime::shared_symbol(name, dialect.target, cpu).as_str())).map(|(_, own)| own.to_string()).map(Name::from));
    }
    // (from `main`, only the functions the code made so far calls; one whose calls were all replaced by
    // its code isn't made)
    let on_demand = functions.contains_key("main");
    cg.called.insert(("main").into());
    cg.called.extend(crate::incremental::roots().into_iter().map(Name::from));
    // (those whose addresses variables start with: C's tables of functions)
    let places = cg.globals.iter().filter_map(|g| if let Some(crate::frontend::Data::Addresses(at)) = &g.data { Some(at) } else { None }).flatten();
    let tables: Vec<Name> = places.map(|(name, _)| *name).filter(|name| name.ends_with(crate::frontend::clib::OWN)).collect();
    cg.called.extend(tables);
    // (a program built for more than SSE2 checks the CPU as it starts: see common::CPU_CHECK)
    if cpu > Cpu::Sse2 && functions.contains_key("main") {
        cg.runtime.insert(runtime::CPU_MISSING.into());
    }
    // (a big program's functions are made on all the threads, one way after another: most are the same in
    // the next)
    let mut kept = Kept::default();
    type Ahead = Vec<Option<Arc<Made>>>;
    let mut made: Vec<(CodeGen, Ahead)> = Vec::new();
    let mut all = Some(cg);
    for (i, (inline_call, once_limit)) in ways.iter().enumerate() {
        let cg = if i + 1 == ways.len() { all.take() } else { all.clone() }.expect("there till the last");
        let mut cg = CodeGen { inline_call: *inline_call, once_limit: *once_limit, ..cg };
        let (inline, leaves) = if opt >= Opt::O1 { lir::inlined(&cg, nodes) } else { (lir::short_ones(&cg, nodes), Default::default()) };
        if made.iter().any(|(other, _)| same_choices(&other.inline, &inline) && other.leaf_inline.len() == leaves.len() && leaves.keys().all(|k| other.leaf_inline.contains_key(k))) {
            continue;
        }
        cg.inline = Arc::new(inline);
        cg.leaf_inline = Arc::new(leaves);
        let wanted = on_demand.then_some("main");
        if ways.len() == 1 && dialect.shared.is_none() {
            cg.in_rows = rows && cg.coded && on_demand && dialect.format == crate::Format::Object && crate::incremental::is_alone(nodes);
            let (asm, libraries) = cg.ahead(nodes, wanted, &mut kept, |cg, mut made: Option<&mut Maker>| whole(cg, nodes, |place| made.as_mut()?.take(place)));
            crate::fast::done("code made");
            if asm == NOT_IN_ROWS {
                return None;
            }
            return Some(vec![then((*inline_call, *once_limit), asm, libraries)]);
        }
        made.push(if dialect.shared.is_none() { cg.ahead(nodes, wanted, &mut kept, |cg, made: Option<&mut Maker>| (cg, made.map(Maker::all).unwrap_or_default())) } else { (cg, Vec::new()) });
    }
    drop(kept);
    crate::fast::done("code: functions ahead");
    if made.len() == 1 {
        let (one, mut ahead) = made.pop().expect("one");
        let way = (one.inline_call, one.once_limit);
        let (asm, libraries) = whole(one, nodes, |place| ahead.get_mut(place as usize)?.take());
        crate::fast::done("code made");
        return Some(vec![then(way, asm, libraries)]);
    }
    // (each with types of its own, which keep what they find as they go)
    let mut owned: Vec<Types> = made.iter().map(|_| types.another()).collect();
    type Way<'t> = (Lent<'t>, Ahead);
    let made: Vec<Way> = made.into_iter().zip(&mut owned).map(|((cg, ahead), types)| (Lent::new(cg, types), ahead)).collect();
    let finish = |(lent, mut ahead): Way| {
        let cg = lent.take();
        let way = (cg.inline_call, cg.once_limit);
        let (asm, libraries) = whole(cg, nodes, |place| ahead.get_mut(place as usize)?.take());
        then(way, asm, libraries)
    };
    if crate::fast::threads(nodes.len(), 200) > 1 {
        let finish = &finish;
        return Some(crate::fast::together(nodes.len(), made.len(), |at_once| {
            let begun: Vec<_> = made.into_iter().map(|way| at_once.start(move || finish(way))).collect();
            begun.into_iter().map(|way| way.get()).collect()
        }));
    }
    let made: Vec<Mutex<Option<Way>>> = made.into_iter().map(|way| Mutex::new(Some(way))).collect();
    Some(crate::fast::abreast(made.len(), |i| finish(made[i].lock().unwrap().take().expect("one each"))))
}

/// What `whole` gives for a program whose functions were made as rows, with something in one that isn't known to the
/// assembler here.
const NOT_IN_ROWS: &str = "not in rows";

/// What makes the code of the program of `nodes`' functions, with all it knows of them.
#[allow(clippy::too_many_arguments)]
fn known<'a>(nodes: &'a [IRNode], functions: &'a Functions, others: &'a crate::frontend::optimize::Others, dialect: Dialect, opt: Opt, cpu: Cpu, types: &'a Types, way: (usize, usize)) -> CodeGen<'a> {
    let mut cg = CodeGen {
        opt,
        cpu: cpu.max(Cpu::Sse2),
        wider: cpu == Cpu::Any && opt >= Opt::O1 && opt != Opt::Os && dialect.shared.is_none() && !dialect.library && functions.contains_key("main"),
        others,
        lir: Default::default(),
        results_read: Default::default(),
        inline: Default::default(),
        leaf_inline: Default::default(),
        recursive: Default::default(),
        unused_params: Default::default(),
        callers: Default::default(),
        placed: Default::default(),
        unkept: Default::default(),
        private_globals: Default::default(),
        touched_globals: Default::default(),
        tables: Default::default(),
        inline_call: way.0,
        once_limit: way.1,
        looked: Default::default(),
        said: Arc::new(lir::AllSaid::new(nodes)),
        asked: None,
        static_texts: Default::default(),
        runtime_printf: false,
        shared_text: false,
        called: BTreeSet::new(),
        inlined: BTreeSet::new(),
        shadow: false,
        shadow_used: false,
        frameless: false,
        unused: false,
        d: dialect,
        coded: dialect.syntax == Syntax::Masm && opt != Opt::Os && crate::toolchain::wants_objects(),
        in_rows: false,
        as_rows: false,
        rows: Rows::default(),
        functions,
        types,
        range_fails: Vec::new(),
        last_check: None,
        assigned_at_once: Default::default(),
        zero_fails: Vec::new(),
        null_fails: Vec::new(),
        trapping: false,
        trap_now: false,
        traps: Vec::new(),
        trap_stubs: Vec::new(),
        literals: Vec::new(),
        literal_ids: HashMap::default(),
        labels: 0,
        out: String::new(),
        depth: 0,
        loops: Vec::new(),
        returns: Type::Void,
        returns_ty: Ty::Void,
        runtime: BTreeSet::new(),
        c_functions: Vec::new(),
        globals: Arc::new(common::globals(nodes, dialect)),
        places: Default::default(),
        lane_numbers: false,
    };
    // (left out again if nothing reads it: see `common::drop_unread_data`)
    if cg.wider && !cg.globals.iter().any(|g| g.name == by_cpu::FLAG) {
        Arc::make_mut(&mut cg.globals).push(common::Global { name: by_cpu::FLAG.into(), symbol: dialect.function_symbol(by_cpu::FLAG), kind: common::VarKind::Int, bytes: 8, data: None });
    }

    // (each looks through the whole program, and none needs another's: all at once, in a big one. What `cg`
    // knows goes to each with types of its own, as in `parts`)
    let optimized = opt >= Opt::O1;
    let mut owned: Vec<Types> = (0..2).map(|_| types.another()).collect();
    let mut lent = owned.iter_mut().map(|types| Lent::new(cg.clone(), types));
    let mut lent = || lent.next().expect("one each");
    let (for_results, for_globals) = (lent(), lent());
    let runtime_text = functions.contains_key("main");
    crate::fast::done("facts: before");
    // (what most of it is found from)
    let within = &Within::of(nodes);
    crate::fast::done("facts: what's in each");
    let names = &lir::globals::Names::of(&cg, nodes);
    let tables = &lir::tables_to_ask(&cg);
    let asked = lir::params_to_ask(nodes);
    crate::fast::together(nodes.len(), 5, |at_once| {
        let results_read = at_once.start(move || {
            lir::results_read(&for_results.take(), within)
        });
        // (asked for only where a text is held or let go: in a program that does neither, C's say, there's nothing to find)
        let texts = nodes.iter().any(|n| matches!(n, IRNode::Function { name, .. } if name.starts_with("__sf_str_re")));
        let static_texts = at_once.start(move || if texts { lir::static_texts(nodes) } else { Default::default() });
        // (floats' texts are made in the shared library if the program has it for its math)
        let shared_text = runtime_text && within.any(within::SHARED);
        // (what's said of `main`, whose code all wait for: begun here)
        let of_main = cg.said.clone();
        let main_said = optimized.then(|| {
            at_once.start(move || {
                if let Some(IRNode::Function { name, params, body, .. }) = nodes.iter().find(|n| matches!(n, IRNode::Function { name, .. } if name == "main")) {
                    of_main.begun(name, params, body);
                }
            })
        });
        let unicode = at_once.start(move || !crate::ready::making() && common::prints_unicode(nodes, within));
        // (two lists of names that are wanted after this)
        let callers = optimized.then(|| at_once.start(move || lir::callers(functions, dialect.target, opt, others, nodes, within)));
        let placed = at_once.start(move || Placed::of(nodes));
        // (each function looked at once, for all that's asked of its code: by all the threads, where each of these searches had a
        // few of them and waited for the longest)
        let found = cg.parts(nodes, |cg, part| {
            let (mut supported, mut kept) = (Vec::with_capacity(part.len()), Vec::new());
            let (mut look, asks) = (lir::globals::Look::new(cg, names), lir::Asked::new(tables));
            for node in part {
                match node {
                    IRNode::Function { name, params, body, .. } => {
                        let within = within.get(name).expect("what's in it");
                        if lir::supported(cg, names, name, params, body, within) {
                            supported.push(*name);
                        }
                        lir::params_kept(names, &asked, name, body, within, &mut kept);
                        // (this is for what `-O0` doesn't do)
                        if optimized {
                            look.at(node, within);
                        }
                        asks.ask(node, within);
                    }
                    IRNode::VarDecl(_) => {}
                    node => {
                        let within = &Within::outside(node);
                        look.at(node, within);
                        asks.ask(node, within);
                    }
                }
            }
            (supported, kept, look.found(), asks.others())
        });
        let (mut supported, mut kept, mut look, mut other_tables) = (HashSet::default(), Vec::new(), Vec::with_capacity(found.len()), HashSet::default());
        supported.reserve(nodes.len());
        for (s, k, l, o) in found {
            supported.extend(s);
            kept.extend(k);
            look.push(l);
            other_tables.extend(o);
        }
        let globals = optimized.then(|| {
            at_once.start(move || {
                lir::globals::globals(&for_globals.take(), nodes, names, look)
            })
        });
        cg.results_read = Arc::new(crate::incremental::settle_names("results read", results_read.get()));
        cg.lir = Arc::new(crate::incremental::settle_functions("made by lir", supported));
        cg.unused_params = Arc::new(crate::incremental::settle_flags("unused", lir::unused_params(within)));
        cg.unkept = Arc::new(crate::incremental::settle_params("unkept", lir::unkept_params(nodes, names, asked, kept)));
        let (texts, arrays, held) = static_texts.get();
        cg.static_texts = Arc::new((crate::incremental::settle_global_names("texts", texts), crate::incremental::settle_global_names("text arrays", arrays), crate::incremental::settle_global_names("texts held", held)));
        cg.shared_text = crate::incremental::settle_flag("shared text", shared_text);
        cg.d.unicode = crate::incremental::settle_flag("unicode", unicode.get());
        if let Some(globals) = globals {
            let (private, touched) = globals.get();
            cg.private_globals = Arc::new(private);
            cg.touched_globals = Arc::new(touched);
        }
        if optimized {
            cg.recursive = Arc::new(within.all().filter(|(_, i)| i.has & within::ITSELF != 0).map(|(name, _)| *name).collect());
        }
        cg.tables = Arc::new(crate::incremental::settle_globals("tables", lir::read_only_tables(&cg, &other_tables)));
        cg.placed = Arc::new(placed.get());
        if let Some(callers) = callers {
            cg.callers = Arc::new(callers.get());
        }
        if let Some(main_said) = main_said {
            main_said.get();
        }
    });
    crate::fast::done("facts: together");
    cg.runtime_printf = crate::incremental::settle_flag("printf", cg.shared_text || common::runtime_printf_pays(nodes, types));
    // (see `traps_table`)
    cg.trapping = matches!(dialect.target.os, Os::Windows | Os::Linux) && functions.contains_key("main") && crate::incremental::settle_flag("checks", within.any(within::CHECKED));

    crate::fast::done("code: facts");
    cg
}

/// The runtime's functions, those of `nodes`, made for `ready`: all but those `varying` from program to program and what has
/// their code in it.
pub fn make_ready(nodes: &[IRNode], functions: &Functions, dialect: Dialect, opt: Opt, cpu: Cpu, types: &Types, varying: HashSet<Name>, by_value: &HashSet<Name>) {
    use crate::frontend::runtime::printed_by_c;
    use crate::ready::{self, Kind, New};
    let others = Default::default();
    let way = (CALLS[1], ONCE_LIMITS[0]);
    let mut cg = known(nodes, functions, &others, dialect, opt, cpu, types, way);
    let all: Vec<(&str, &Vec<(Name, Type)>, &Type, &Vec<IRNode>)> = nodes
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, params, return_type, body } if name != "main" && name != crate::frontend::GLOBALS_FUNCTION => Some((name.as_str(), params, return_type, body)),
            _ => None,
        })
        .collect();
    // (the libraries', by their symbols)
    let library: HashMap<String, &str> = all.iter().filter(|(name, ..)| !runtime::written(name)).map(|(name, ..)| (dialect.function_symbol(name), *name)).collect();
    let bodies: HashMap<&str, &Vec<IRNode>> = nodes.iter().filter_map(|n| if let IRNode::Function { name, body, .. } = n { Some((name.as_str(), body)) } else { None }).collect();
    // (what stops the program names the place in the text, which is another in each)
    let mut stopping: HashSet<String> = HashSet::default();
    // (some program reads each one's result)
    cg.results_read = Arc::new(all.iter().map(|(name, ..)| Name::from(*name)).collect());
    let (inline, leaves) = lir::inlined(&cg, nodes);
    (cg.inline, cg.leaf_inline) = (Arc::new(inline), Arc::new(leaves));
    // (those a program's code may have in place of a call, which it calls as others do)
    let called: crate::frontend::optimize::Others = all.iter().map(|(name, ..)| (Name::from(name), vec!["main"; 2])).collect();
    let callers = lir::callers(functions, dialect.target, opt, &called, nodes, &Within::of(nodes));
    let placed = lir::inlined(&CodeGen { others: &called, callers: Arc::new(callers), ..cg.clone() }, nodes).0;
    // (what `lir::counted` says of those whose bodies no program is given)
    let given = CodeGen { inline: Arc::new(placed.clone()), ..cg.clone() };
    let wrong: Vec<String> = all.iter().filter(|(name, ..)| placed.contains_key(*name)).filter_map(|(name, _, _, body)| {
        let (said, is) = (lir::counted(name)?, lir::size(body, &|_, _| false) + lir::copied(&given, body, 1, None));
        (said != is).then(|| format!("{name}: {is}, not {said}"))
    }).collect();
    assert!(wrong.is_empty(), "what `lir::counted` says: {}", wrong.join("; "));
    let globals = cg.globals.clone();
    let lane_numbers = cg.d.function_symbol(lir::LANE_NUMBERS);
    let mut made: Vec<(New, BTreeSet<Name>)> = Vec::new();
    for (name, params, return_type, body) in &all {
        cg.function(name, params, return_type, body);
        let code = crate::backend::peephole::optimize(&std::mem::take(&mut cg.out), true);
        let (literals, tables) = (std::mem::take(&mut cg.literals), cg.tables_after(globals.len()));
        cg.literal_ids.clear();
        let looked = cg.looked.take();
        assert!(cg.traps.is_empty() || !runtime::written(name), "{name}: traps");
        if !cg.traps.is_empty() {
            stopping.insert(name.to_string());
            cg.traps.clear();
        }
        let mut called = std::mem::take(&mut cg.runtime);
        called.append(&mut std::mem::take(&mut cg.called));
        cg.inlined.clear();
        // what its code names
        let mut symbols: Vec<(String, Kind, String)> = Vec::new();
        let mut add = |symbol: &str, kind: Kind, what: &str| {
            if !symbols.iter().any(|(s, ..)| s == symbol) {
                symbols.push((symbol.to_string(), kind, what.to_string()));
            }
        };
        let own: HashSet<&str> = code.lines().filter_map(|l| l.strip_suffix(':').or_else(|| l.strip_suffix(" proc"))).collect();
        for word in code.lines().filter(|l| l.starts_with(' ')).flat_map(|l| l.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))).filter(|w| !own.contains(w)) {
            if let Some(n) = word.strip_prefix("lit").and_then(|n| n.parse::<usize>().ok()) {
                add(word, Kind::Literal, &literals[n]);
            } else if let Some(g) = tables.iter().find(|g| g.symbol == word) {
                let Some(crate::frontend::Data::Bytes(bytes)) = &g.data else { unreachable!("a table's bytes") };
                add(word, Kind::Table, &bytes.iter().map(u8::to_string).collect::<Vec<_>>().join(","));
            } else if globals.iter().any(|g| g.symbol == word) || word == lane_numbers {
                add(word, Kind::Variable, word);
            } else if let Some(f) = word.strip_prefix("sf_").filter(|f| runtime::written(f)) {
                add(word, Kind::Function, word);
                called.insert(f.into());
            } else if let Some(f) = library.get(word) {
                add(word, Kind::Library, f);
                called.insert(f.into());
            }
        }
        // (called, or jumped to: `jg malloc` too)
        for line in code.lines().filter(|l| l.starts_with("    call ") || l.starts_with("    j")) {
            let to = line.trim_start().split_once(' ').expect("a call's").1.trim_start_matches("qword ptr ").trim_matches(['[', ']']);
            let is_name = to.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && to.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
            let register = to.starts_with('r') && to.len() <= 3;
            if is_name && !register && !own.contains(to) && !to.starts_with("sf_") {
                add(to, Kind::Outside, to);
            }
        }
        // the variables it uses, and how (what it has in place of calls uses them too)
        let mut variables: std::collections::BTreeMap<Name, u8> = Default::default();
        let mut calls: HashSet<Name> = called.into_iter().map(Name::from).collect();
        let mut taken: BTreeSet<Name> = BTreeSet::new();
        for used in std::iter::once(Name::from(name)).chain(looked.iter().cloned()) {
            let body = bodies[used.as_str()];
            for g in globals.iter() {
                let mut how = lir::uses(body, &g.name);
                if how & ready::ADDRESSED != 0 && cg.private_globals.contains(g.symbol.as_str()) {
                    how = how & !ready::ADDRESSED | ready::WHOLE;
                }
                if how != 0 {
                    *variables.entry(g.name.as_str().into()).or_default() |= how;
                }
            }
            lir::calls_of(body, &mut |f| { calls.insert(f.into()); });
            lir::addresses_in(body, &mut taken);
            lir::calls_of(body, &mut |f| { taken.remove(f); });
        }
        calls.retain(|f| !taken.contains(f));
        calls.retain(|f| f != name && !looked.contains(f));
        let mut how = cg.unkept.get(*name).cloned().unwrap_or_default();
        for (how, unused) in how.iter_mut().zip(cg.unused_params.get(*name).into_iter().flatten()) {
            if *unused {
                *how = ready::UNUSED;
            }
        }
        made.push((New { name, params, placed: placed.contains_key(*name) && !lir::by_instructions(name), by_value: by_value.contains(*name), library: !runtime::written(name), how, variables: variables.into_iter().collect(), calls, taken, code: code.into(), symbols }, looked));
    }
    // (what differs from program to program: those said to, what calls one of them or has its code, and what has theirs)
    // (a text in capitals, or in small letters, or with each word's first a capital, all by one function told which: a
    // program that does one of these has that part alone, half as big, see `told`)
    let varies = |f: &str| varying.contains(f) || runtime::math(f) || printed_by_c(f) || f == "__sf_str_case";
    let mut left_out: HashSet<Name> = all.iter().filter(|(name, ..)| varies(name) || !cg.lir.contains(*name) && !common::hand_written(name)).map(|(name, ..)| name.into()).collect();
    left_out.extend(made.iter().filter(|(f, looked)| f.calls.iter().chain(looked).any(|f| varies(f))).map(|(f, _)| Name::from(f.name)));
    loop {
        let more: Vec<Name> = made.iter().filter(|(f, looked)| !left_out.contains(f.name) && looked.iter().any(|l| left_out.contains(l))).map(|(f, _)| Name::from(f.name)).collect();
        if more.is_empty() {
            break;
        }
        left_out.extend(more);
    }
    // (the libraries' may stop the program, or come to functions that aren't here)
    left_out.extend(stopping.into_iter().map(Name::from));
    let varying = ready::varying();
    left_out.extend(varying.iter().cloned());
    loop {
        let known = |f: &Name| !bodies.contains_key(f.as_str()) || runtime::written(f) || library.values().any(|l| l == f) && !left_out.contains(f);
        let more: Vec<Name> = made.iter().filter(|(f, _)| f.library && !left_out.contains(f.name) && !f.calls.iter().chain(&f.taken).all(known)).map(|(f, _)| Name::from(f.name)).collect();
        if more.is_empty() {
            break;
        }
        left_out.extend(more);
    }
    let made: Vec<New> = made.into_iter().map(|(f, _)| f).filter(|f| !left_out.contains(f.name)).collect();
    let bodies = ready::keep(&made, &varying, "option casemap:none\n\n", "\nsurf_text ends\nend\n");
    same_said(nodes, &bodies, &cg);
}

/// What `known` finds of the program with the `bodies` that stand for those of functions made ahead is what it found with
/// their own (`cg`): a program is made with these.
fn same_said(nodes: &[IRNode], bodies: &HashMap<Name, Vec<IRNode>>, cg: &CodeGen) {
    let standing: Vec<IRNode> = nodes
        .iter()
        .map(|n| match n {
            IRNode::Function { name, params, return_type, .. } if bodies.contains_key(name.as_str()) => IRNode::Function { name: name.clone(), params: params.clone(), return_type: return_type.clone(), body: bodies[name.as_str()].clone() },
            n => n.clone(),
        })
        .collect();
    let types = Types::infer(&standing);
    let now = known(&standing, cg.functions, cg.others, cg.d, cg.opt, if cg.wider { Cpu::Any } else { cg.cpu }, &types, (cg.inline_call, cg.once_limit));
    let mut wrong: Vec<String> = Vec::new();
    for name in bodies.keys() {
        let symbol = cg.d.function_symbol(name);
        let mut not = |what: &str, same: bool| {
            if !same {
                wrong.push(format!("{name}: {what}"));
            }
        };
        not("whether `lir` makes it", cg.lir.contains(name.as_str()) == now.lir.contains(name.as_str()));
        not("the parameters it doesn't use", cg.unused_params.get(name.as_str()) == now.unused_params.get(name.as_str()));
        // (one it doesn't use may be kept for all anyone knows)
        let kept = |cg: &CodeGen| -> Vec<u8> { cg.unkept.get(name.as_str()).into_iter().flatten().zip(cg.unused_params.get(name.as_str()).into_iter().flatten()).map(|(how, unused)| if *unused { 3 } else { *how }).collect() };
        not("the parameters it keeps", kept(cg) == kept(&now));
        let may = |cg: &CodeGen| cg.touched_globals.by(&symbol).into_iter().flatten().copied().collect::<BTreeSet<Name>>();
        let (before, after) = (may(cg), may(&now));
        let other: Vec<&Name> = before.symmetric_difference(&after).collect();
        not(&format!("the variables it may change: {other:?}"), other.is_empty());
    }
    let mut not = |what: &str, same: bool| {
        if !same {
            wrong.push(what.to_string());
        }
    };
    not("the private variables", cg.private_globals == now.private_globals);
    not("those changed elsewhere", cg.touched_globals.elsewhere().collect::<BTreeSet<_>>() == now.touched_globals.elsewhere().collect::<BTreeSet<_>>());
    not("the tables", cg.tables.keys().collect::<BTreeSet<_>>() == now.tables.keys().collect::<BTreeSet<_>>());
    // (one not known to be so is freed as any is)
    let of_runtime = |names: &HashSet<Name>| names.iter().filter(|n| cg.globals.iter().any(|g| g.name == **n)).cloned().collect::<BTreeSet<_>>();
    not("the texts that are never freed", of_runtime(&now.static_texts.0).is_subset(&of_runtime(&cg.static_texts.0)));
    not("the arrays of them", of_runtime(&now.static_texts.1).is_subset(&of_runtime(&cg.static_texts.1)));
    wrong.sort();
    assert!(wrong.is_empty(), "the bodies that stand for others say something else:\n{}", wrong.join("\n"));
}

/// Whether two ways put the code of the same functions in place of the same calls (see `lir::inlined`).
fn same_choices(a: &HashMap<Name, (&IRNode, bool)>, b: &HashMap<Name, (&IRNode, bool)>) -> bool {
    a.len() == b.len() && a.iter().all(|(name, (_, always))| b.get(name).is_some_and(|(_, other)| other == always))
}

/// The functions the code of `made`, one made ahead, calls are wanted.
fn ask(cg: &mut CodeGen, made: &crate::ready::Function) {
    for (kind, name, _) in made.symbols() {
        let name = String::from_utf8_lossy(name);
        match kind {
            crate::ready::Kind::Function => drop(cg.runtime.insert(name.trim_start_matches("sf_").into())),
            crate::ready::Kind::Library if runtime::is_runtime(&name) => drop(cg.runtime.insert(name.into_owned().into())),
            crate::ready::Kind::Library => drop(cg.called.insert(name.into_owned().into())),
            _ => {}
        }
    }
}

/// The whole program's assembly, and the libraries it needs, with the code of the functions made already, which
/// `ahead` gives.
fn whole<'a>(mut cg: CodeGen<'a>, nodes: &'a [IRNode], mut ahead: impl FnMut(u32) -> Option<Arc<Made>>) -> (String, Vec<String>) {
    let (dialect, functions, cpu) = (cg.d, cg.functions, cg.cpu);
    let on_demand = functions.contains_key("main");
    let check_cpu = cpu > Cpu::Sse2 && on_demand;
    // the program's functions, then the runtime functions they use, which may use others
    let mut emitted: Vec<&IRNode> = Vec::new();
    let mut done: HashSet<Name> = HashSet::default();
    let mut joined = Joined::new(cg.placed.clone());
    // (by their places in the program: whether each is among those, and what was made of it ahead)
    let mut there = vec![false; nodes.len()];
    let mut parts: Vec<Option<Arc<Made>>> = vec![None; nodes.len()];
    // (the runtime's functions go in an object of their own, linked with the program's as C's
    // library is with a C program: see `toolchain::RUNTIME_PART`; not in an executable FASM writes)
    let split = dialect.format == crate::Format::Object;
    // (the functions' code, that made ahead with its labels still to be numbered on)
    let (mut pieces, mut runtime_pieces): (Vec<Code>, Vec<Code>) = (Vec::new(), Vec::new());
    let (mut own, mut own_runtime): (Vec<Name>, Vec<Name>) = (Vec::new(), Vec::new());
    let mut looks: Vec<(Name, BTreeSet<Name>)> = Vec::new();
    let mut ready: Vec<crate::ready::Function> = Vec::new();
    let kept = !crate::incremental::is_alone(nodes);
    // (whose code is in whose is for a program to be built again from)
    let asked = !crate::incremental::is_off();
    let called = std::mem::take(&mut cg.called);
    joined.called_in(&mut cg, |cg| cg.called = called);
    // (the program's own, of which each round makes those called by now)
    let mut left: Vec<(usize, &IRNode)> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n, IRNode::Function { name, body, .. } if !runtime::is_runtime(name) && dialect.shared.is_none() && !crate::ready::stands_in(body) && !crate::incremental::has_code(name)))
        .collect();
    let mut caught;
    loop {
        let before = emitted.len();
        for (i, n) in std::mem::take(&mut left) {
            let IRNode::Function { name, params, return_type, body } = n else { continue };
            if on_demand && joined.seen[i] & Why::Called as u8 == 0 {
                left.push((i, n));
                continue;
            }
            if done.insert(*name) {
                let code = match ahead(i as u32) {
                    Some(made) => {
                        if asked {
                            cg.looked.replace(made.looked.clone());
                        }
                        parts[i] = Some(made.clone());
                        Code::Ahead(cg.join(made, &mut joined))
                    }
                    None => joined.called_in(&mut cg, |cg| cg.function_code(name, params, return_type, body)),
                };
                there[i] = true;
                let looked = cg.looked.take();
                if asked && (!looked.is_empty() || !on_demand || crate::incremental::is_given()) {
                    looks.push((*name, looked));
                }
                emitted.push(n);
                // (one of Surf's libraries' functions goes with the runtime's, as C's library is
                // outside a C program: see `preprocess::library_function`)
                if split && crate::frontend::preprocess::library_function(name) {
                    runtime_pieces.push(code);
                    own_runtime.push(*name);
                } else {
                    pieces.push(code);
                    if name != "main" {
                        own.push(*name);
                    }
                }
            }
        }
        // (those of the libraries' made ahead, and those they call: only what's called by these isn't in the program at all)
        while let Some(made) = cg.called.iter().filter(|f| !done.contains(*f) && !joined.has(f)).find_map(|f| crate::ready::coded(f)) {
            done.insert(made.name.into());
            joined.called_in(&mut cg, |cg| ask(cg, &made));
            ready.push(made);
        }
        // (what reports the traps, if any check can fail. A program kept to be built again from has it: one may come)
        caught = cg.trapping && (kept || !cg.traps.is_empty());
        if caught {
            cg.runtime.insert(runtime::TRAP_REPORT.into());
        }
        while let Some(wanted) = cg.runtime.iter().find(|f| !done.contains(*f)).cloned() {
            done.insert(wanted.clone());
            if crate::incremental::has_code(&wanted) {
                continue;
            }
            // (one made ahead: and those of the runtime's it calls)
            if let Some(made) = crate::ready::get(&wanted) {
                joined.called_in(&mut cg, |cg| ask(cg, &made));
                ready.push(made);
                continue;
            }
            // (one of the libraries' too, unless the program has its body)
            if !joined.has(&wanted)
                && let Some(made) = crate::ready::coded(&wanted)
            {
                joined.called_in(&mut cg, |cg| ask(cg, &made));
                ready.push(made);
                continue;
            }
            let node: &IRNode = joined.place(&wanted).map_or_else(|| common::function_named(nodes, &wanted), |i| &nodes[i as usize]);
            let i = place_in(nodes, node);
            there[i as usize] = true;
            if let IRNode::Function { name, params, return_type, body } = node {
                let code = match ahead(i) {
                    Some(made) => {
                        if asked {
                            cg.looked.replace(made.looked.clone());
                        }
                        parts[i as usize] = Some(made.clone());
                        Code::Ahead(cg.join(made, &mut joined))
                    }
                    None => joined.called_in(&mut cg, |cg| cg.function_code(name, params, return_type, body)),
                };
                let looked = cg.looked.take();
                if asked && (!looked.is_empty() || !on_demand || crate::incremental::is_given()) {
                    looks.push((*name, looked));
                }
                if split {
                    runtime_pieces.push(code);
                    own_runtime.push(*name);
                } else {
                    pieces.push(code);
                }
            }
            emitted.push(node);
        }
        // (a runtime function may call one of the program's: a global's first value, say)
        if emitted.len() == before && !cg.called.iter().any(|f| !done.contains(f) && !joined.has(f) && crate::ready::coded(f).is_some()) {
            break;
        }
    }
    crate::incremental::looks((cg.inline_call, cg.once_limit), looks);
    // (what's read by the code made ahead: its texts are the program's too)
    let mut read_there = String::new();
    if !ready.is_empty() {
        for (kind, symbol, _) in ready.iter().flat_map(|f| f.symbols()) {
            if kind == crate::ready::Kind::Variable {
                cg.lane_numbers |= symbol == dialect.function_symbol(lir::LANE_NUMBERS).as_bytes();
                read_there.push_str(&String::from_utf8_lossy(symbol));
                read_there.push(' ');
            }
        }
        crate::ready::link(crate::ready::Linked::new(&ready, |kind, what| match kind {
            crate::ready::Kind::Table => cg.table(what.split(',').map(|b| b.parse().expect("a table's byte")).collect()),
            _ => cg.literal(what),
        }));
        crate::fast::done(&format!("code: {} functions made ahead", ready.len()));
    }
    if caught {
        let start = cg.out.len();
        cg.trap_handler();
        let code = cg.tidied_from(start);
        if split {
            runtime_pieces.push(Code::Now(code));
            own_runtime.push(common::TRAPPED.into());
        } else {
            pieces.push(Code::Now(code));
        }
    }
    let console = common::main_sets_utf8(dialect) && functions.contains_key("main");
    if console {
        let start = cg.out.len();
        cg.restore_console();
        let restore = Code::Now(cg.tidied_from(start));
        cg.utf8_console();
        let utf8 = Code::Now(cg.tidied_from(start));
        if split {
            runtime_pieces.extend([restore, utf8]);
            own_runtime.extend([common::RESTORE_CONSOLE, common::UTF8_CONSOLE].map(Name::from));
        } else {
            pieces.extend([restore, utf8]);
        }
    }
    if check_cpu {
        let check = cg.tidied(common::cpu_check(dialect, cpu.level()));
        if split {
            runtime_pieces.push(Code::Now(check));
            own_runtime.push(common::CPU_CHECK.into());
        } else {
            pieces.push(Code::Now(check));
        }
    }
    crate::fast::done("code: put together");
    // (a program linked here is put together of its functions' machine code, unless it's a big one that's kept to be built again
    // from: its parts are. The assembly is then all but those)
    let bytes: usize = pieces.iter().chain(&runtime_pieces).map(|code| match code { Code::Now(text) => text.len(), Code::Ahead(code) => code.made.size }).sum();
    let small = !crate::toolchain::may_have_parts(bytes + cg.literals.iter().map(|l| l.len() * 5).sum::<usize>(), dialect.syntax, dialect.target);
    let coded = if cg.coded && (small || !kept) && split && on_demand { pieces::Pieces::of(&pieces, &runtime_pieces) } else { None };
    if cg.in_rows && coded.is_none() {
        return (NOT_IN_ROWS.to_string(), Vec::new());
    }
    let mut runtime_code = String::new();
    if coded.is_none() {
        cg.out.push_str(&put_together(&pieces));
        runtime_code = put_together(&runtime_pieces);
    }
    crate::fast::done("code: pieces");

    // (the C functions called by code put in place of a call are called too)
    for name in &cg.inlined {
        joined.is_new(Why::Inlined, joined.place(name), *name);
    }
    for (_, name) in joined.others.iter().filter(|(why, _)| *why == Why::Inlined as u8) {
        joined.place(name).into_iter().for_each(|i| joined.seen[i as usize] |= Why::Inlined as u8);
    }
    emitted.extend(nodes.iter().enumerate().filter(|(i, _)| joined.seen[*i] & Why::Inlined as u8 != 0 && !there[*i]).map(|(_, n)| n));
    let (mut externs, mut libraries) = common::externs_and_libraries(&emitted, functions, dialect, |n| parts[place_in(nodes, n) as usize].as_ref().map(|made| &made.c_names));
    for f in &cg.c_functions {
        common::add_extern(f, dialect.target, &mut externs, &mut libraries);
    }
    if dialect.target.os == Os::Windows || dialect.linked_here() {
        use crate::small_c::{EVERY_FORM, FLOATS, Forms, SYSTEM_FORMS, UNKNOWN_FORMAT, WHOLE, forms};
        // (the runtime's `printf` gives C's the forms of the program's own text)
        let others = if cg.runtime.contains(runtime::PRINTF) { Forms::System } else { Forms::Plain };
        let library = match forms(&cg.literals).max(others) {
            _ if functions.contains_key(FLOATS) => Some(WHOLE),
            _ if functions.contains_key(UNKNOWN_FORMAT) => Some(EVERY_FORM),
            Forms::Every => Some(EVERY_FORM),
            Forms::Long if dialect.target.os != Os::Windows => Some(crate::small_c::LONG_FORMS),
            Forms::Long | Forms::System => Some(if cg.opt == Opt::Os { SYSTEM_FORMS } else { EVERY_FORM }),
            Forms::Plain => None,
        };
        libraries.extend(library.map(str::to_string));
    }
    let globals: Vec<String> = if console { vec![dialect.function_symbol(common::CODE_PAGE_GLOBAL)] } else { Vec::new() };
    if cg.lane_numbers {
        let data: Vec<u8> = (0..16u32).flat_map(u32::to_le_bytes).collect();
        let symbol = dialect.function_symbol(lir::LANE_NUMBERS);
        Arc::make_mut(&mut cg.globals).push(common::Global { name: lir::LANE_NUMBERS.into(), symbol, kind: common::VarKind::Int, bytes: 64, data: Some(crate::frontend::Data::Bytes(data)) });
    }
    // (whether the CPU has AVX2, found out as the program starts if a loop asks and the math functions don't: see
    // `CodeGen::wider`, `by_cpu`)
    let mut look = None;
    if cg.wider && !done.contains(runtime::CPU_FUSED) {
        let flag = dialect.function_symbol(by_cpu::FLAG);
        let start = dialect.function_start(&dialect.function_symbol("main"));
        let params = || nodes.iter().find_map(|n| if let IRNode::Function { name, params, .. } = n { (name == "main").then_some(params.len()) } else { None });
        if let Some(coded) = &coded {
            if kept || coded.named().any(|name| name == flag) || read_there.contains(&flag) {
                look = Some(cg.tidied(common::cpu_look(dialect, &flag, params().unwrap_or(0))));
            }
        } else if (kept || [&cg.out, &runtime_code, &read_there].iter().any(|code| code.contains(&flag)))
            && let Some(at) = cg.out.find(&start)
        {
            cg.out.insert_str(at + start.len(), &common::cpu_look(dialect, &flag, params().unwrap_or(0)));
            // (`main` with that in it)
            let end = cg.out[at..].find("\n\n").map_or(cg.out.len(), |end| at + end + 2);
            let code = cg.tidied(cg.out[at..end].to_string());
            cg.out.replace_range(at..end, &code);
        }
    }
    crate::fast::done("code: externs");
    let named = |asked: &HashSet<&str>| {
        let mut found = coded.as_ref().map_or_else(Default::default, |coded| coded.names_of(asked));
        found.extend(look.is_some().then(|| by_cpu::FLAG.to_string()));
        found
    };
    common::drop_unread_data(Arc::make_mut(&mut cg.globals), &[&cg.out, &runtime_code, &read_there], named);
    crate::fast::done("code: unread data");
    let traps = caught.then(|| cg.traps_table(kept));
    let never = |name: &str| functions.contains_key(format!("{}{name}", crate::frontend::lower::FIXED).as_str());
    let fixed = functions.contains_key("main") && !functions.contains_key(crate::frontend::lower::RAW_BYTES);
    // the data (`named`: which of the literals are named in the code, if not all are)
    let (literals, variables) = (&cg.literals, &cg.globals);
    let data = |named: Option<&[bool]>| {
        let mut section = common::data_section(dialect, (literals, named), &globals, variables, fixed.then_some(&never));
        if let Some(traps) = &traps {
            // (the traps' table, in the data: after its values, or in a data section of its own)
            if !section.contains(dialect.data_section()) {
                section.push_str(dialect.data_section());
            }
            section.push_str(traps);
        }
        section
    };
    let footer = dialect.file_footer(&externs) + &dialect.library_footer();
    if let Some(coded) = coded {
        let places = variables.iter().filter_map(|g| if let Some(crate::frontend::Data::Addresses(at)) = &g.data { Some(at) } else { None }).flatten();
        let rest = pieces::Rest {
            header: dialect.file_header(&externs, &libraries),
            runtime_header: dialect.runtime_header(&externs),
            data: &|named| data(Some(named)),
            literals: literals.len(),
            addresses: places.filter(|(name, _)| !name.is_empty()).map(|(name, _)| dialect.function_symbol(name)).collect(),
            traps: traps.as_deref().unwrap_or_default(),
            first: look.as_deref(),
            footer,
        };
        crate::fast::done("code: the rest");
        match coded.objects(&rest, cg.opt >= Opt::O1, !small && !crate::toolchain::is_uncut()) {
            Some(objects) => crate::toolchain::objects_are(objects),
            // (something that isn't known here: another way is found where the program isn't made)
            None => crate::toolchain::no_objects(),
        }
        crate::fast::done("code: objects");
        crate::fast::left((cg, pieces, runtime_pieces, ready, emitted));
        return (String::new(), libraries);
    }
    // (each object names what the other defines: the runtime's functions, the program's functions
    // and data)
    let mut names: Vec<String> = variables.iter().map(|g| g.symbol.clone()).chain(globals.iter().cloned()).chain((0..literals.len()).map(|i| format!("lit{i}"))).collect();
    if caught {
        names.push(dialect.function_symbol(common::TRAPS));
    }
    let split = split && !runtime_pieces.is_empty();
    let symbols = |names: &[Name]| names.iter().map(|name| dialect.function_symbol(name)).collect::<Vec<String>>();
    let (own, runtime_symbols) = (symbols(&own), symbols(&own_runtime));
    let ready_symbols: Vec<String> = ready.iter().map(|f| dialect.function_symbol(f.name)).collect();
    let mut asm = dialect.file_header(&externs, &libraries);
    // (a big program's code is cut in parts, each of which names the others' functions and the data)
    let parts = crate::toolchain::may_have_parts(cg.out.len() + literals.iter().map(|l| l.len() * 5).sum::<usize>(), dialect.syntax, dialect.target);
    if split || !ready_symbols.is_empty() || parts || !small {
        asm.push_str(&dialect.imports(&runtime_symbols, &[]));
        asm.push_str(&dialect.imports(&ready_symbols, &[]));
        asm.push_str(&dialect.exports(&own));
        asm.push_str(&dialect.exports(&names));
    }
    asm.push_str(&data(None));
    asm.push_str(dialect.code_section_of(&cg.out, cg.opt == Opt::Os));
    asm.push_str(&cg.out);
    asm.push_str(&footer);
    if split {
        asm.push_str(&format!("\n{}\n", crate::toolchain::RUNTIME_PART));
        asm.push_str(&dialect.runtime_header(&externs));
        let program: Vec<String> = own.iter().cloned().chain((!dialect.library).then(|| dialect.function_symbol("main"))).collect();
        asm.push_str(&dialect.imports(&program, &names));
        asm.push_str(&dialect.imports(&ready_symbols, &[]));
        asm.push_str(&dialect.exports(&runtime_symbols));
        asm.push_str(dialect.code_section_of(&runtime_code, cg.opt == Opt::Os));
        asm.push_str(&runtime_code);
        asm.push_str(&dialect.file_footer(&externs));
    }
    crate::fast::left((cg, pieces, runtime_pieces, ready, emitted));
    (asm, libraries)
}

/// How a call argument is passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArgClass {
    /// in a general-purpose register (ints, pointers)
    Int,
    /// a double, in a vector register
    Float,
}

/// The order a call's arguments were pushed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pushed {
    /// last to first: argument 0 is on top
    Backward,
    /// first to last (as they're worked out): the last is on top
    Forward,
    /// the rest first to last, then the first (`printf`'s format, which needs no working out)
    FirstLast,
}

impl Pushed {
    /// How many places from the top argument `i` of `n` is.
    fn place(self, i: usize, n: usize) -> usize {
        match self {
            Pushed::Backward => i,
            Pushed::Forward => n - 1 - i,
            Pushed::FirstLast if i == 0 => 0,
            Pushed::FirstLast => n - i,
        }
    }
}

/// What a trap's label starts with (see `CodeGen::trap_label`).
const TRAP: &str = "__sf_trap_";
/// Where the address of the code to call is, in a call by address.
const BY_ADDRESS: &str = "r11";

/// More functions than this are a big program's: see `CodeGen::ahead`.
const MANY: usize = 3000;

/// A program with this many functions has its largest made first, so that all the threads are done at about the same time.
/// (SQLite's `sqlite3VdbeExec` is a tenth of its code.)
const LARGEST_FIRST: usize = 400;

/// About how long a line of assembly is.
const A_LINE: usize = 22;

/// How much of a program a thread takes at once, where how much each function is is known.
const AT_ONCE: usize = 1500;

/// About how much there is in a function's `body`: its statements and values.
fn weight(body: &[IRNode]) -> usize {
    let (mut nodes, mut values) = (0, 0);
    crate::frontend::optimize::visit(body, &mut |_| nodes += 1, &mut |_| values += 1);
    nodes + values
}

/// The functions to be made, and those made (see `CodeGen::ahead`).
struct Work<'n> {
    /// those to be made next, the last first, each with its `weight`; and of all of those
    left: Vec<(usize, &'n IRNode)>,
    rest: usize,
    /// those that may be asked for yet, for a thread with nothing else to do
    maybe: Vec<&'n IRNode>,
    /// which of the program's are, or were, in `left` (by their places in it), and those that are made
    asked: Vec<bool>,
    busy: usize,
    made: Vec<Option<Arc<Made>>>,
}

/// (a thread that panics ends the wait of the others)
struct Busy<'w, 'n>(&'w Mutex<Work<'n>>, &'w Condvar);

impl Drop for Busy<'_, '_> {
    fn drop(&mut self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).busy -= 1;
        self.1.notify_all();
    }
}

/// One of the threads that make the functions of `Work`.
struct Maker<'w, 'n> {
    cg: CodeGen<'w>,
    /// how many globals the program has, without the tables of the function being made
    globals: usize,
    work: &'w Mutex<Work<'n>>,
    more: &'w Condvar,
    functions: &'w HashMap<&'n str, &'n IRNode>,
    nodes: &'n [IRNode],
    /// what was made of them another way
    known: &'w Kept<'n>,
    threads: usize,
    weighed: bool,
    /// what this one made, for the next way
    new: Vec<(&'n str, Asked, Arc<Made>)>,
}

impl<'w, 'n> Maker<'w, 'n> {
    fn new(cg: CodeGen<'w>, work: &'w Mutex<Work<'n>>, more: &'w Condvar, (functions, nodes): (&'w HashMap<&'n str, &'n IRNode>, &'n [IRNode]), known: &'w Kept<'n>, threads: usize, weighed: bool) -> Self {
        Maker { globals: cg.globals.len(), cg, work, more, functions, nodes, known, threads, weighed, new: Vec::new() }
    }

    /// The `weight` of those no thread has begun.
    fn rest(&self) -> usize {
        self.work.lock().unwrap().rest
    }

    /// Make the next few: false if there are none left, and none may come.
    fn some(&mut self) -> bool {
        let mut now = self.work.lock().unwrap();
        while now.left.is_empty() && now.busy > 0 {
            if let Some(n) = now.maybe.pop() {
                if !std::mem::replace(&mut now.asked[place_in(self.nodes, n) as usize], true) {
                    now.left.push((0, n));
                }
            } else {
                now = self.more.wait(now).unwrap();
            }
        }
        if now.left.is_empty() {
            return false;
        }
        self.make(now);
        true
    }

    /// The code of the function at `place`, if it's one that's made here: it's waited for, and others are made for as long.
    fn take(&mut self, place: u32) -> Option<Arc<Made>> {
        let place = place as usize;
        let mut now = self.work.lock().unwrap();
        loop {
            if let Some(made) = now.made[place].take() {
                return Some(made);
            }
            if !now.asked[place] || now.left.is_empty() && now.busy == 0 {
                return None;
            }
            if now.left.is_empty() {
                now = self.more.wait(now).unwrap();
            } else {
                self.make(now);
                now = self.work.lock().unwrap();
            }
        }
    }

    /// All the code there is, once it's all made, each function's at its place.
    fn all(&mut self) -> Vec<Option<Arc<Made>>> {
        while self.some() {}
        std::mem::take(&mut self.work.lock().unwrap().made)
    }

    /// Make a few of those left.
    fn make(&mut self, mut now: MutexGuard<'w, Work<'n>>) {
        // (a few at once where there are many)
        let mut few = (now.left.len() / (self.threads * 4)).clamp(1, 8).min(now.left.len());
        if self.weighed {
            let mut taken = 0;
            let light = now.left.iter().rev().take(few).take_while(|(weight, _)| {
                taken += weight;
                taken <= AT_ONCE
            });
            few = light.count().max(1);
        }
        let at = now.left.len() - few;
        let next = now.left.split_off(at);
        now.rest -= next.iter().map(|(weight, _)| weight).sum::<usize>();
        now.busy += 1;
        drop(now);
        let busy = Busy(self.work, self.more);
        let (cg, functions, nodes) = (&mut self.cg, self.functions, self.nodes);
        let mut made: Vec<(u32, Arc<Made>)> = Vec::with_capacity(next.len());
        for (_, n) in next {
            let IRNode::Function { name, params, return_type, body } = n else { unreachable!("a function") };
            if let Some((_, part)) = self.known.get(name.as_str()).and_then(|ways| ways.iter().find(|(asked, _)| cg.answers(asked))) {
                made.push((place_in(nodes, n), part.clone()));
                continue;
            }
            cg.as_rows = cg.in_rows;
            cg.function(name, params, return_type, body);
            cg.as_rows = false;
            let (out, size, coded) = if cg.in_rows { cg.from_rows() } else {
                let code = std::mem::take(&mut cg.out);
                let out = cg.tidied(code);
                let coded = if cg.coded { pieces::Coded::of(&out) } else { None };
                { let size = out.len(); (out, size, coded) }
            };
            let asks = [(Why::Runtime, std::mem::take(&mut cg.runtime)), (Why::Called, std::mem::take(&mut cg.called)), (Why::Inlined, std::mem::take(&mut cg.inlined))];
            let asks = asks.into_iter().flat_map(|(why, names)| names.into_iter().map(move |name| (why, name)));
            let part = Arc::new(Made {
                coded,
                size,
                out,
                labels: std::mem::take(&mut cg.labels),
                literals: std::mem::take(&mut cg.literals),
                tables: cg.tables_after(self.globals),
                traps: std::mem::take(&mut cg.traps),
                named: asks.map(|(why, name)| (why, functions.get(name.as_str()).map(|n| place_in(nodes, n)), name)).collect(),
                looked: cg.looked.take(),
                c_functions: std::mem::take(&mut cg.c_functions),
                c_names: common::c_names(body, cg.functions, cg.d.target),
                lane_numbers: std::mem::take(&mut cg.lane_numbers),
            });
            cg.literal_ids.clear();
            if let Some(asked) = &cg.asked {
                self.new.push((name, asked.take(), part.clone()));
            }
            made.push((place_in(nodes, n), part));
        }
        let mut now = self.work.lock().unwrap();
        for (why, place, name) in made.iter().flat_map(|(_, part)| &part.named) {
            if *why != Why::Inlined
                && let Some(place) = place
                && !std::mem::replace(&mut now.asked[*place as usize], true)
                && !crate::incremental::has_code(name)
            {
                now.left.push((0, &nodes[*place as usize]));
            }
        }
        for (place, part) in made {
            now.made[place as usize] = Some(part);
        }
        drop(now);
        drop(busy);
    }
}

/// What a function's code depends on that isn't the same each way a program is made: the functions whose code
/// may go in place of calls in it, and whether it does.
#[derive(Clone, Default)]
struct Asked {
    functions: HashMap<Name, Option<bool>>,
    places: HashMap<(Name, Name), bool>,
}

/// The functions' code made so far, for the next way the program is made.
type Kept<'n> = HashMap<&'n str, Vec<(Asked, Arc<Made>)>>;

/// The code of one function.
enum Code {
    Now(String),
    Ahead(Renamed),
}

/// A function's code made ahead, and what its labels (numbered on from `first`), literals and tables are called
/// in the program.
struct Renamed {
    made: Arc<Made>,
    first: usize,
    literals: Vec<String>,
    tables: HashMap<String, String>,
}

impl Renamed {
    /// What `word` of the code is called in the program.
    fn called<'r>(&'r self, word: &'r str) -> std::borrow::Cow<'r, str> {
        let literal = word.strip_prefix("lit").and_then(|n| n.parse::<usize>().ok()).and_then(|n| self.literals.get(n));
        if let Some(name) = literal.or_else(|| self.tables.get(word)) {
            return name.into();
        }
        if word.starts_with(TRAP) { self.named(word).map_or(word.into(), Into::into) } else { word.into() }
    }

    /// What `word` of the code is called in the program, if that's something else.
    fn named(&self, word: &str) -> Option<String> {
        let number = |prefix: &str| word.strip_prefix(prefix).filter(|n| !n.is_empty()).and_then(|n| n.parse::<usize>().ok());
        if let Some(n) = number("label_") {
            return Some(format!("label_{}", self.first + n));
        }
        if let Some(n) = number(TRAP) {
            return Some(format!("{TRAP}{}", self.first + n));
        }
        number("lit").and_then(|n| self.literals.get(n).cloned()).or_else(|| self.tables.get(word).cloned())
    }

    /// Write `text`, code of the function's, to `out` with the program's names.
    fn write(&self, text: &str, out: &mut String) {
        let part = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
        let (bytes, mut from, mut i) = (text.as_bytes(), 0, 0);
        while i < bytes.len() {
            if !part(bytes[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < bytes.len() && part(bytes[i]) {
                i += 1;
            }
            if matches!(bytes[start], b'l' | b'_' | b's') && bytes[i - 1].is_ascii_digit() && let Some(new) = self.named(&text[start..i]) {
                out.push_str(&text[from..start]);
                out.push_str(&new);
                from = i;
            }
        }
        out.push_str(&text[from..]);
    }
}

/// The code of functions one after another.
fn put_together(pieces: &[Code]) -> String {
    let texts = crate::fast::parts(pieces, |part| {
        let mut out = String::with_capacity(part.iter().map(|code| match code { Code::Now(text) => text.len(), Code::Ahead(code) => code.made.out.len() + code.made.out.len() / 16 }).sum());
        for code in part {
            match code {
                Code::Now(text) => out.push_str(text),
                Code::Ahead(code) => code.write(&code.made.out, &mut out),
            }
        }
        out
    });
    texts.concat()
}

/// One function's code, made apart from the others' (see `CodeGen::ahead`), and what it needs.
struct Made {
    /// its assembly; or the names in it alone, if it was made as rows
    out: String,
    /// how long that is, or about that
    size: usize,
    /// the machine code of it, if the program is put together of that
    coded: Option<pieces::Coded>,
    labels: usize,
    literals: Vec<String>,
    tables: Vec<common::Global>,
    traps: Vec<Trap>,
    /// the functions it asks for: why, and which (its place in the program, if it's one that's made here: see `Maker`)
    named: Vec<(Why, Option<u32>, Name)>,
    looked: BTreeSet<Name>,
    c_functions: Vec<String>,
    /// what its body names of C's
    c_names: common::CNames,
    lane_numbers: bool,
}

/// What a function's code asks for another for: the set of `CodeGen` it's in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Why {
    Runtime = 1,
    Called = 2,
    Inlined = 4,
}

/// The functions named in the code that's in the program so far (see `CodeGen::join`).
struct Joined {
    /// why each of the program's own is, by its place in it: a bit for each `Why`
    seen: Vec<u8>,
    placed: Arc<Placed>,
    /// the others
    others: HashSet<(u8, Name)>,
}

/// Where a program's functions are.
#[derive(Default)]
struct Placed {
    /// which of them the program has the bodies of: they aren't put in the set of those called that's kept in order, in which
    /// others are looked for
    own: Vec<bool>,
    /// where each is, the first of a name
    places: HashMap<Name, u32>,
}

impl Placed {
    fn of(nodes: &[IRNode]) -> Placed {
        let (mut own, mut places) = (vec![false; nodes.len()], HashMap::default());
        places.reserve(nodes.len());
        for (i, n) in nodes.iter().enumerate() {
            if let IRNode::Function { name, body, .. } = n {
                own[*places.entry(*name).or_insert(i as u32) as usize] |= !crate::ready::stands_in(body);
            }
        }
        Placed { own, places }
    }
}

impl Joined {
    fn new(placed: Arc<Placed>) -> Joined {
        Joined { seen: vec![0; placed.own.len()], placed, others: HashSet::default() }
    }

    /// Where `name` is in the program, if it is.
    fn place(&self, name: &Name) -> Option<u32> {
        self.placed.places.get(name).copied()
    }

    /// Whether the program has the body of `name`.
    fn has(&self, name: &Name) -> bool {
        self.place(name).is_some_and(|i| self.placed.own[i as usize])
    }

    /// Say that `name` is asked for: whether that's new.
    fn is_new(&mut self, why: Why, place: Option<u32>, name: Name) -> bool {
        match place {
            Some(i) => {
                let seen = &mut self.seen[i as usize];
                let was = std::mem::replace(seen, *seen | why as u8);
                was & why as u8 == 0
            }
            None => self.others.insert((why as u8, name)),
        }
    }

    /// `work`, which may say in `cg` that functions are called.
    fn called_in<R>(&mut self, cg: &mut CodeGen, work: impl FnOnce(&mut CodeGen) -> R) -> R {
        let before = std::mem::take(&mut cg.called);
        let result = work(cg);
        for name in std::mem::replace(&mut cg.called, before) {
            self.is_new(Why::Called, self.place(&name), name);
            cg.called.insert(name);
        }
        result
    }
}

/// Where `node` is in the program of `nodes`.
fn place_in(nodes: &[IRNode], node: &IRNode) -> u32 {
    ((std::ptr::from_ref(node) as usize - nodes.as_ptr() as usize) / size_of::<IRNode>()) as u32
}

#[derive(Clone)]
struct CodeGen<'a> {
    /// how much to optimize
    opt: Opt,
    /// the instruction sets the program may use (`--cpu`)
    cpu: Cpu,
    /// whether the program, for any 64-bit CPU, has its loops done with AVX2 too where it runs on one that has it, as
    /// Microsoft's compiler does with SSE4.2: it looks once, as it starts, and each such loop asks (`Lower::if_avx2`)
    wider: bool,
    /// the functions made the second way (`-O3`, see `lir`): ints go to them and come back from
    /// them as 32-bit values, with anything in the upper half of their registers
    lir: Arc<HashSet<Name>>,
    /// the functions whose result some call reads (`-O3`, see `lir::results_read`)
    results_read: Arc<HashSet<Name>>,
    /// the functions whose code may be put in place of their calls (`-O3`, see `lir::inlined`),
    /// and whether in place of every call (or only of those in a loop)
    inline: Arc<HashMap<Name, (&'a IRNode, bool)>>,
    /// at `-Os`, small functions put in place of their calls in a function that calls nothing else
    /// (by that function and the function), see `lir::inlined`
    leaf_inline: Arc<HashMap<(Name, Name), (&'a IRNode, bool)>>,
    /// The functions that call themselves (see `lir::recursive`).
    recursive: Arc<HashSet<Name>>,
    /// the parameters of each of the program's functions that its code never uses (`-O3`): a
    /// harmless argument for one isn't worked out (see `lir::harmless`)
    unused_params: Arc<HashMap<Name, Vec<bool>>>,
    /// who calls each function, as often as they do (`-O1` on, see `lir::callers`)
    callers: Arc<lir::Callers>,
    /// where each of the program's functions is
    placed: Arc<Placed>,
    /// how each of the program's functions keeps each of its parameters (`-O3`, see
    /// `lir::unkept_params`)
    unkept: Arc<HashMap<Name, Vec<u8>>>,
    /// the symbols of the program's int globals whose address is never taken (`-O3`, see
    /// `lir::globals`)
    private_globals: Arc<HashSet<Name>>,
    /// those of them each function may read or change, and anything else called
    touched_globals: Arc<lir::globals::Touched>,
    /// the program's tables no code changes: each global's symbol, the bytes it starts with and
    /// its size (`-O3`, see `lir::read_only_tables`)
    tables: Arc<HashMap<Name, (Vec<u8>, i64)>>,
    /// what a call takes, in `lir::size`'s units, when `-Os` weighs putting a function in place of
    /// its calls (see `lir::CALLS`)
    inline_call: usize,
    /// at `-Os`, the biggest function called from one place put in place of its call (see
    /// `lir::ONCE_LIMITS`)
    once_limit: usize,
    /// the runtime's functions left out of the program that call one that's in it, by that one (see
    /// `optimize::drop_unreached`)
    others: &'a crate::frontend::optimize::Others,
    /// the functions whose bodies the code of the one being made comes from too (see `incremental::looks`)
    looked: std::cell::RefCell<BTreeSet<Name>>,
    /// what's said of each function (see `lir::Said`)
    said: Arc<lir::AllSaid>,
    /// what `put_in_place` and `put_in_place_in` were asked for the function being made, where it matters (see `Kept`)
    asked: Option<std::cell::RefCell<Asked>>,
    /// the variables and the global arrays that only ever hold strings written in the code (see
    /// `lir::static_texts`)
    static_texts: Arc<(HashSet<Name>, HashSet<Name>, HashSet<Name>)>,
    /// whether prints of floats may use the runtime's printf, made for size: where the program's
    /// prints save more bytes by it than it takes (see `common::runtime_printf_pays`)
    runtime_printf: bool,
    /// floats' texts are made by the shared library's functions (see `runtime::SHARED_TEXT`)
    shared_text: bool,
    /// the program's functions the code made so far calls, and those put in place of a call
    called: BTreeSet<Name>,
    inlined: BTreeSet<Name>,
    /// whether this function's frame can end with a callee's shadow space (`Frame::shadow`)
    shadow: bool,
    /// whether a call has used it (then the frame has it: 32 bytes more)
    shadow_used: bool,
    /// whether the function being generated has no frame (`Frame::frameless`)
    frameless: bool,
    /// whether the result of the call being made isn't used (a call as a statement)
    unused: bool,
    d: Dialect,
    /// whether the program is put together of its functions' machine code (see `pieces`)
    coded: bool,
    /// whether a function's code is made as rows then, not as text; and whether what's written now is, and that
    in_rows: bool,
    as_rows: bool,
    rows: Rows,
    functions: &'a Functions,
    types: &'a Types,
    /// `db` operands of each literal; literal `i` is labelled `lit{i}`
    /// range checks of the function being generated that fail: (label, array length, where the
    /// index is written), each given its error code after the function's end
    range_fails: Vec<(String, i64, String, Option<String>)>,
    /// the range check emitted last, to leave out one repeated right after it: (the index's
    /// 32-bit register, the length, where the output ended then)
    last_check: Option<(String, i64, usize)>,
    /// the variables of the function being generated that aren't set to 0 where they're declared
    /// (see `common::assigned_at_once`)
    assigned_at_once: crate::fast::HashSet<Name>,
    /// divisions of the function being generated whose divisor is zero: (label, where the division
    /// is written), each given its error code after the function's end
    zero_fails: Vec<(String, String)>,
    /// null checks that failed, as `zero_fails`: the label to go to, and where the pointer is used
    null_fails: Vec<(String, String)>,
    /// whether a failed check of the program's own code is a trap (a call, see `traps_table`):
    /// for the program's functions made the second way (`lir`) on 64-bit Windows and Linux, if it
    /// checks anything; and whether the function being made does that
    trapping: bool,
    trap_now: bool,
    /// the traps so far
    traps: Vec<Trap>,
    /// the traps of the function being made that go after its code
    trap_stubs: Vec<String>,
    literals: Vec<String>,
    literal_ids: HashMap<String, usize>,
    labels: usize,
    out: String,
    /// 8-byte values pushed since the frame was set up (the frame itself is 16-byte aligned)
    depth: usize,
    /// the loops around the current statement, innermost last: (`continue` label, `break` label)
    loops: Vec<(String, String)>,
    /// the current function's return type, as written and as worked out
    returns: Type,
    returns_ty: Ty,
    /// runtime functions called so far (see `frontend::runtime`)
    runtime: BTreeSet<Name>,
    /// C functions the generated code calls by itself (`fmod` for `%` on floats)
    c_functions: Vec<String>,
    /// the program's global variables
    /// (one list for all threads, until one adds a table to its own)
    globals: Arc<Vec<common::Global>>,
    /// where each of them is and its type, found once (see `lir::Vars`)
    places: Arc<std::sync::OnceLock<lir::Globals>>,
    /// whether a loop done several elements at a time counts in its lanes (see `lir::LANE_NUMBERS`)
    lane_numbers: bool,
}

/// What makes a part of the program's code for another thread.
mod lent {
    use super::{CodeGen, Types};

    pub(super) struct Lent<'t>(CodeGen<'t>);

    // SAFETY: all that keeps it on one thread is its types, which keep what they find as they go: `new` has them as
    // `&mut`, so nothing else can use them for as long as this may. That it's all is for the compiler to say, see
    // `all_else_is_sent`.
    unsafe impl Send for Lent<'_> {}

    impl<'t> Lent<'t> {
        /// `made`, with `types` for its own.
        pub(super) fn new(made: CodeGen<'t>, types: &'t mut Types) -> Lent<'t> {
            Lent(CodeGen { types, ..made })
        }

        /// It, on the thread that has it now.
        pub(super) fn take(self) -> CodeGen<'t> {
            self.0
        }
    }

    /// Never called: it's no program if something but the types has to stay on one thread. (Each field is named, so a
    /// new one has to be put here.)
    #[allow(dead_code)]
    fn all_else_is_sent(made: CodeGen, own: Types) {
        fn sent<T: Send>(_: T) {}
        #[rustfmt::skip]
        let CodeGen {
            types: _,
            opt, cpu, wider, lir, results_read, inline, leaf_inline, recursive, unused_params, unkept, private_globals,
            touched_globals, tables, inline_call, once_limit, others, looked, said, asked, static_texts, runtime_printf,
            shared_text, callers, placed, called, inlined, shadow, shadow_used, frameless, unused, d, coded, in_rows, as_rows, rows, functions, range_fails,
            last_check, assigned_at_once, zero_fails, null_fails, trapping, trap_now, traps, trap_stubs, literals,
            literal_ids, labels, out, depth, loops, returns, returns_ty, runtime, c_functions, globals, places, lane_numbers,
        } = made;
        sent(own);
        sent(coded);
        sent((in_rows, as_rows, rows));
        sent(places);
        sent(opt);
        sent(cpu);
        sent(wider);
        sent(lir);
        sent(results_read);
        sent(inline);
        sent(leaf_inline);
        sent(recursive);
        sent(unused_params);
        sent(unkept);
        sent(private_globals);
        sent(touched_globals);
        sent(tables);
        sent(inline_call);
        sent(once_limit);
        sent(others);
        sent(looked);
        sent(said);
        sent(asked);
        sent(static_texts);
        sent(runtime_printf);
        sent(shared_text);
        sent((callers, placed));
        sent(called);
        sent(inlined);
        sent(shadow);
        sent(shadow_used);
        sent(frameless);
        sent(unused);
        sent(d);
        sent(functions);
        sent(range_fails);
        sent(last_check);
        sent(assigned_at_once);
        sent(zero_fails);
        sent(null_fails);
        sent(trapping);
        sent(trap_now);
        sent(traps);
        sent(trap_stubs);
        sent(literals);
        sent(literal_ids);
        sent(labels);
        sent(out);
        sent(depth);
        sent(loops);
        sent(returns);
        sent(returns_ty);
        sent(runtime);
        sent(c_functions);
        sent(globals);
        sent(lane_numbers);
    }
}
use lent::Lent;

impl<'a> CodeGen<'a> {
    /// Function `name`, if its code goes in place of calls (always, or in loops only: see `lir::inlined`).
    fn put_in_place(&self, name: &str) -> Option<(&'a IRNode, bool)> {
        let found = self.inline.get(name).copied();
        if let Some(asked) = &self.asked {
            asked.borrow_mut().functions.insert(name.into(), found.map(|(_, always)| always));
        }
        found
    }

    /// Function `name`, if its code goes in place of its calls in `function` (always, or in loops only: see `lir::inlined`).
    fn put_in_place_in(&self, function: &str, name: &str) -> Option<(&'a IRNode, bool)> {
        let place = (Name::from(function), Name::from(name));
        let found = self.leaf_inline.get(&place).copied();
        if let Some(asked) = &self.asked {
            asked.borrow_mut().places.insert(place, found.is_some());
        }
        found
    }
}

impl CodeGen<'_> {
    /// Whether runtime function `name` is made for the shortest code at every level (see
    /// `runtime::cold`): in the shared runtime, one copy for every program, only what's behind the
    /// second stages.
    pub(super) fn cold(&self, name: &str) -> bool {
        // (a float too big for a 64-bit number: on a processor with such registers its instruction does all others,
        // see `lir::Lower::wide_from_float`)
        let too_big = name == "__sf_wide_from_float" && self.d.target.is_64_bit() && self.opt != Opt::Os;
        if self.d.shared.is_some() { runtime::engine(name) } else { too_big || runtime::cold(name) }
    }

    fn emit(&mut self, instr: &str) {
        if self.as_rows {
            return self.rows.instruction(instr);
        }
        self.out.push_str("    ");
        // (the same bits moved, joined or cleared, a byte shorter)
        let (op, rest) = instr.split_once(' ').unwrap_or((instr, ""));
        let short = match op {
            "movapd" => "movaps",
            "xorpd" => "xorps",
            "andpd" => "andps",
            "andnpd" => "andnps",
            "orpd" => "orps",
            "unpcklpd" if !rest.contains('[') => "movlhps",
            _ => "",
        };
        if !short.is_empty() {
            self.out.push_str(short);
            self.out.push(' ');
            self.out.push_str(rest);
            self.out.push('\n');
            return;
        }
        self.out.push_str(instr);
        self.out.push('\n');
    }

    /// Instruction `op` (see `assembler::first`) of a label, a function or a register.
    fn to(&mut self, op: u16, to: &str) {
        if self.as_rows {
            return self.rows.to(op, to);
        }
        self.emit(&format!("{} {to}", crate::assembler::word(op)));
    }

    /// The code of a function called `symbol` starts here, or ends.
    fn starts(&mut self, symbol: &str) {
        if self.as_rows {
            return self.rows.put(Other::Start, symbol);
        }
        self.out.push_str(&self.d.function_start(symbol));
    }

    fn ends(&mut self, symbol: &str) {
        if self.as_rows {
            return self.rows.put(Other::End, symbol);
        }
        self.out.push_str(&self.d.function_end(symbol));
    }

    /// How much code there is, for `back_to`, which leaves out what's written after that.
    fn written(&self) -> usize {
        if self.as_rows { self.rows.rows.len() } else { self.out.len() }
    }

    fn back_to(&mut self, written: usize) {
        if self.as_rows { self.rows.rows.truncate(written) } else { self.out.truncate(written) }
    }

    fn place_label(&mut self, label: &str) {
        if self.as_rows {
            return self.rows.put(Other::Label, label);
        }
        self.out.push_str(label);
        self.out.push_str(":\n");
    }

    /// A trap, and its label: one the table of traps (in the data) can name, so MASM's has two colons
    /// (a label in a `proc` is the `proc`'s own otherwise).
    fn place_trap(&mut self, label: &str) {
        if self.as_rows {
            self.rows.put(Other::Seen, label);
        } else {
            self.out.push_str(label);
            self.out.push_str(if self.d.syntax == Syntax::Masm { "::\n" } else { ":\n" });
        }
        self.emit(&format!("call {}", self.d.function_symbol(common::TRAPPED)));
    }

    fn trap_label(&mut self) -> String {
        let label = format!("{TRAP}{}", self.labels);
        self.labels += 1;
        label
    }

    /// The table of the traps (`common::TRAPS`, in the data), as `__sf_trap_report` reads it: for each, the address of its
    /// call; that of the name of the file it's in, kept once; and the rest of what's reported in 8 bytes: what failed, the
    /// index's register, the column, the line, the array's length. (Then 0 in a program `kept` to be built again from, which
    /// may have none.)
    fn traps_table(&mut self, kept: bool) -> String {
        let symbol = self.d.function_symbol(common::TRAPS);
        let mut s = match self.d.syntax {
            Syntax::Nasm => "align 8, db 0\n".to_string(),
            _ => "align 8\n".to_string(),
        };
        s.push_str(&symbol);
        s.push_str(if self.d.syntax == Syntax::Nasm { ": " } else { " " });
        for trap in std::mem::take(&mut self.traps) {
            // (a place whose numbers don't fit is all in the name)
            let mut parts = trap.at.rsplitn(3, ':');
            let (column, line) = (parts.next().and_then(|n| n.parse::<i64>().ok()), parts.next().and_then(|n| n.parse::<i64>().ok()));
            let (file, line, column) = match (parts.next(), line, column) {
                (Some(file), Some(line @ 1..=0xFFFF), Some(column @ 0..=511)) => (file, line, column),
                _ => (&trap.at[..], 0, 0),
            };
            let file = self.string_literal(file);
            let rest = i64::from(trap.kind) | i64::from(trap.reg) << 2 | column << 7 | line << 16 | trap.len << 32;
            s.push_str(&format!("dq {}, {file}, {rest}\n    ", trap.label));
        }
        if kept {
            s.push_str("dq 0\n");
        } else {
            s.truncate(s.trim_end().len());
            s.push('\n');
        }
        s
    }

    /// What a failed check calls. It never returns: the address it was called from says which check it was (see
    /// `traps_table`), and the registers as they were have the index. With both it goes on in the runtime's function that
    /// reports it, on a stack aligned as at any call.
    fn trap_handler(&mut self) {
        let windows = self.d.target.os == Os::Windows;
        let symbol = self.d.function_symbol(common::TRAPPED);
        self.out.push_str(&self.d.function_start(&symbol));
        // (register n is n * 8 bytes up then, and the address after the call above them all: 5 bytes after its start)
        for register in ["r15", "r14", "r13", "r12", "r11", "r10", "r9", "r8", "rdi", "rsi", "rbp", "rsp", "rbx", "rdx", "rcx", "rax"] {
            self.emit(&format!("push {register}"));
        }
        let from = self.qword("[rsp+128]");
        self.emit(&format!("mov rax, {from}"));
        self.emit("sub rax, 5");
        let entry = if windows { "rcx" } else { "rdi" };
        self.emit(&format!("lea {entry}, [{}]", self.d.function_symbol(common::TRAPS)));
        self.emit("jmp __sf_trap_look");
        self.place_label("__sf_trap_next");
        self.emit(&format!("add {entry}, 24"));
        self.place_label("__sf_trap_look");
        let its = self.qword(&format!("[{entry}]"));
        self.emit(&format!("cmp {its}, rax"));
        self.emit("jne __sf_trap_next");
        let how = self.dword(&format!("[{entry}+16]"));
        self.emit(&format!("mov eax, {how}"));
        self.emit("and eax, 124");
        let index = self.dword("[rsp+rax*2]");
        self.emit(&format!("mov {}, {index}", if windows { "edx" } else { "esi" }));
        self.emit("and rsp, -16");
        if windows {
            self.emit("sub rsp, 32");
        }
        self.emit(&format!("call {}", self.d.function_symbol(runtime::TRAP_REPORT)));
        self.out.push_str(&self.d.function_end(&symbol));
    }

    fn new_label(&mut self) -> String {
        let label = format!("label_{}", self.labels);
        self.labels += 1;
        label
    }

    fn literal(&mut self, operands: &str) -> String {
        let next = self.literals.len();
        let id = *self.literal_ids.entry(operands.to_string()).or_insert(next);
        if id == next {
            self.literals.push(operands.to_string());
        }
        format!("lit{id}")
    }

    /// Doubles in the program's data, by their bits, where one instruction reads them all: at a
    /// multiple of their size (see `common::data_section`).
    fn numbers(&mut self, bits: &[u64]) -> String {
        let bytes: Vec<String> = bits.iter().flat_map(|b| b.to_le_bytes()).map(|b| b.to_string()).collect();
        self.literal(&format!("{}{}", common::NUMBERS, bytes.join(",")))
    }

    fn string_literal(&mut self, s: &str) -> String {
        self.literal(&common::encode_string(s))
    }

    fn push(&mut self, reg: &str) {
        self.emit(&format!("push {reg}"));
        self.depth += 1;
    }

    fn pop(&mut self, reg: &str) {
        self.emit(&format!("pop {reg}"));
        self.depth -= 1;
    }

    fn qword(&self, mem: &str) -> String {
        self.d.qword(mem)
    }

    fn dword(&self, mem: &str) -> String {
        self.d.dword(mem)
    }

    fn byte(&self, mem: &str) -> String {
        self.d.byte(mem)
    }

    /// Re-establish the int invariant: rax = sign extension of eax.
    fn sign_extend(&mut self) {
        self.emit("movsxd rax, eax");
    }

    /// An int literal as the 32-bit value it stands for.
    fn int(i: i64) -> i64 {
        i as i32 as i64
    }

    /// Bytes per element a pointer of type `t` steps over: 8 for pointers and `float`s, 4 for
    /// ints, characters and `f32`s, 1 for bytes (and a string's).
    fn element_size(t: &Ty) -> i64 {
        let pointee = t.pointee();
        if let Ty::Array(..) = pointee {
            common::ty_size(&pointee, 8)
        } else if pointee.is_ptr() || pointee == Ty::Float {
            8
        } else if pointee.is_byte() {
            1
        } else if pointee.is_word() {
            2
        } else {
            4
        }
    }

    /// The type of variable `name`.
    fn var_ty(&self, name: &str, frame: &Frame) -> Ty {
        match frame.slot(name).kind {
            VarKind::Float => Ty::Float,
            VarKind::Str => Ty::ptr_to(Ty::U8),
            VarKind::Int => self.types.var(name).resolved(),
        }
    }

    /// rax = the int, character, byte or pointer of type `ty` at memory operand `at`: pointers
    /// whole, ints and characters sign-extended from 4 bytes, bytes from 1.
    fn load_at(&mut self, ty: &Ty, at: &str) {
        let mem = if ty.is_ptr() {
            self.qword(at)
        } else if ty.is_byte() {
            self.byte(at)
        } else if ty.is_word() {
            self.d.word(at)
        } else {
            self.dword(at)
        };
        match ty {
            t if t.is_ptr() => self.emit(&format!("mov rax, {mem}")),
            Ty::U8 | Ty::U16 => self.emit(&format!("movzx eax, {mem}")),
            Ty::I8 | Ty::I16 => self.emit(&format!("movsx rax, {mem}")),
            _ => self.emit(&format!("movsxd rax, {mem}")),
        }
    }

    /// xmm0 = the float of type `ty` at memory operand `at`, as a double.
    fn load_float(&mut self, ty: &Ty, at: &str) {
        if *ty == Ty::F32 {
            let mem = self.dword(at);
            self.emit(&format!("cvtss2sd xmm0, {mem}"));
        } else {
            let mem = self.qword(at);
            self.emit(&format!("movsd xmm0, {mem}"));
        }
    }

    /// Store the double in xmm0 as a float of type `ty` at memory operand `at`.
    fn store_float(&mut self, ty: &Ty, at: &str) {
        if *ty == Ty::F32 {
            let mem = self.dword(at);
            self.emit("cvtsd2ss xmm0, xmm0");
            self.emit(&format!("movss {mem}, xmm0"));
        } else {
            let mem = self.qword(at);
            self.emit(&format!("movsd {mem}, xmm0"));
        }
    }

    /// Round the double in xmm0 to an `f32`'s precision.
    fn round_single(&mut self) {
        self.emit("cvtsd2ss xmm0, xmm0");
        self.emit("cvtss2sd xmm0, xmm0");
    }

    /// rax = variable `name`, an int, character, byte or pointer. Ints, characters and bytes are
    /// read at their size, so a store through a pointer to the variable (which writes only that
    /// many bytes) is seen whole.
    fn load_var(&mut self, name: &str, frame: &Frame) {
        self.load_var_into(name, frame, "rax");
    }

    /// `register` (a 64-bit one) = variable `name`, as `load_var` loads it into rax.
    fn load_var_into(&mut self, name: &str, frame: &Frame, register: &str) {
        let slot = frame.slot(name);
        let ty = self.var_ty(name, frame);
        if ty.is_ptr() {
            let mem = self.qword(&slot.at());
            self.emit(&format!("mov {register}, {mem}"));
        } else if ty.is_byte() || ty.is_word() {
            let mem = if ty.is_byte() { self.byte(&slot.at()) } else { self.d.word(&slot.at()) };
            if matches!(ty, Ty::U8 | Ty::U16) {
                self.emit(&format!("movzx {}, {mem}", low_half(register)));
            } else {
                self.emit(&format!("movsx {register}, {mem}"));
            }
        } else {
            let mem = self.dword(&slot.at());
            self.emit(&format!("movsxd {register}, {mem}"));
        }
    }

    /// `register` (a 64-bit one) = `e`: a number, string or variable loaded straight into it
    /// (`-O1`); anything else worked out in rax and moved there.
    fn expr_into(&mut self, e: &Expr, frame: &Frame, register: &str) {
        if self.opt >= Opt::O1 {
            match e {
                Expr::Literal(Literal::Int(_) | Literal::Char(_)) => {
                    let c = Self::constant(e).unwrap_or_default();
                    self.emit(&format!("mov {register}, {c}"));
                    return;
                }
                Expr::Literal(Literal::String(s)) => {
                    let lbl = self.string_literal(s);
                    self.emit(&format!("lea {register}, [{lbl}]"));
                    return;
                }
                Expr::Variable(name) if !self.var_ty(name, frame).is_float() => {
                    self.load_var_into(name, frame, register);
                    return;
                }
                Expr::Unary { op: Token::Ampersand, expr } if matches!(**expr, Expr::Variable(_)) => {
                    if let Expr::Variable(name) = &**expr {
                        let at = frame.slot(name).at();
                        self.emit(&format!("lea {register}, {at}"));
                    }
                    return;
                }
                Expr::Cast { expr, ty: Type::Pointer(_) | Type::String } if self.types.of(expr).is_ptr() && self.simple(expr, frame) => {
                    self.expr_into(expr, frame, register);
                    return;
                }
                Expr::Unary { op: Token::Star, expr } => {
                    if let Some((stored, at, checks)) = self.static_place(expr, frame)
                        && checks.is_empty()
                        && !stored.resolved().is_float()
                    {
                        let mem = if stored.is_ptr() {
                            self.qword(&at)
                        } else if stored.is_byte() {
                            self.byte(&at)
                        } else if stored.is_word() {
                            self.d.word(&at)
                        } else {
                            self.dword(&at)
                        };
                        match stored {
                            t if t.is_ptr() => self.emit(&format!("mov {register}, {mem}")),
                            Ty::U8 | Ty::U16 => self.emit(&format!("movzx {}, {mem}", low_half(register))),
                            Ty::I8 | Ty::I16 => self.emit(&format!("movsx {register}, {mem}")),
                            _ => self.emit(&format!("movsxd {register}, {mem}")),
                        }
                        return;
                    }
                }
                _ => {
                    if let Some((base, bytes)) = self.static_base(e, frame).filter(|(_, bytes)| i32::try_from(*bytes).is_ok()) {
                        if bytes == 0 {
                            self.emit(&format!("mov {register}, {base}"));
                        } else {
                            self.emit(&format!("lea {register}, {}", Self::memory(&base, None, bytes)));
                        }
                        return;
                    }
                }
            }
        }
        self.expr(e, frame);
        if register != "rax" {
            self.emit(&format!("mov {register}, rax"));
        }
    }

    /// Make rax a value of type `ty`: a byte keeps only its low 8 bits.
    fn narrow(&mut self, ty: &Type) {
        match ty {
            Type::U8 => self.emit("movzx eax, al"),
            Type::I8 => self.emit("movsx rax, al"),
            Type::U16 => self.emit("movzx eax, ax"),
            Type::I16 => self.emit("movsx rax, ax"),
            _ => {}
        }
    }

    /// The code of the functions the program needs, made on several threads: each function's apart, numbered
    /// from nothing, to be put with the rest where it belongs (see `join`). `wanted` first (or all but the
    /// runtime's), then what their code calls: whichever is known to be needed is made by the thread that's free.
    /// What's `kept` of the other ways' is used where it's the same in this one, and what's made kept. What the code's for is `then`'s,
    /// which has this generator and what gives it the functions' code: it begins while the last of them are made.
    fn ahead<'n, R>(self, nodes: &'n [IRNode], wanted: Option<&str>, kept: &mut Kept<'n>, then: impl FnOnce(Self, Option<&mut Maker<'_, 'n>>) -> R) -> R {
        // (but for those there's the code of already: see `ready`)
        let functions = nodes.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some((name.as_str(), n)) } else { None });
        let functions: HashMap<&str, &IRNode> = functions.filter(|(name, n)| !crate::ready::is_used() || crate::ready::get(name).is_none() && !crate::ready::is_ready(n)).collect();
        let own = nodes.iter().filter(|n| matches!(n, IRNode::Function { name, .. } if !runtime::is_runtime(name)));
        let threads = crate::fast::threads(own.clone().count(), 10);
        // (those it may call are begun before what's made of `main` says it does, which takes about as long as all of
        // them: but the ones that go in place of their calls. A big program has enough to begin with)
        let largest_first = wanted.is_some() && functions.len() >= LARGEST_FIRST && threads > 1;
        let likely = if !largest_first && functions.len() < MANY && crate::fast::threads(functions.len(), 8) > 1 {
            let from = wanted.into_iter().chain(self.called.iter().chain(&self.runtime).map(|name| &**name));
            let mut likely = common::named_from(&functions, from, self.d.target);
            // (and last of all the small ones that go in place of most of their calls: some of them are called too, which is
            // known once the longest function is made)
            let (small, others): (Vec<&str>, Vec<&str>) = likely.into_iter().partition(|name| self.inline.contains_key(*name));
            likely = small;
            likely.retain(|name| !self.inline[*name].1);
            likely.extend(others);
            likely
        } else {
            Vec::new()
        };
        let threads = if threads < 2 { crate::fast::threads(likely.len().saturating_sub(4), 8).min(8) } else { threads };
        // (as rows each is made this way, if by this thread only)
        if threads < 2 && !self.in_rows {
            return then(self, None);
        }
        let mut first: Vec<&IRNode> = Vec::new();
        if wanted.is_none() {
            first.extend(own);
        }
        first.extend(self.called.iter().filter(|f| wanted.is_some_and(|first| first != f.as_str())).filter_map(|f| functions.get(f.as_str())));
        first.extend(self.runtime.iter().filter_map(|f| functions.get(f.as_str())));
        first.extend(wanted.and_then(|first| functions.get(first)));
        let mut asked = vec![false; nodes.len()];
        first.retain(|n| !std::mem::replace(&mut asked[place_in(nodes, n) as usize], true));
        let mut left: Vec<(usize, &IRNode)> = Vec::new();
        // (the longest takes, and all of them take)
        let (mut most, mut all) = (0, 0);
        if largest_first {
            // (all that isn't put in place of its every call: what the program never comes to isn't in it any more)
            let inline = &self.inline;
            let found = crate::fast::parts(nodes, |part| {
                let those = part.iter().filter_map(|n| match n {
                    IRNode::Function { name, body, .. } if functions.contains_key(name.as_str()) => {
                        let made = asked[place_in(nodes, n) as usize] || !inline.get(name.as_str()).is_some_and(|(_, always)| *always);
                        Some((weight(body), n, made))
                    }
                    _ => None,
                });
                those.collect::<Vec<_>>()
            });
            left.reserve(found.iter().map(Vec::len).sum());
            for (weight, n, made) in found.into_iter().flatten() {
                (most, all) = (weight.max(most), all + weight);
                if made {
                    asked[place_in(nodes, n) as usize] = true;
                    left.push((weight, n));
                }
            }
            // (the smallest, a tenth of it all, as they're in the program: `then` asks for them in that order)
            let mut places: Vec<u32> = (0..left.len() as u32).collect();
            places.sort_by_key(|i| left[*i as usize].0);
            let mut light = 0;
            let small = places.iter().take_while(|i| {
                light += left[**i as usize].0;
                light * 10 < all
            });
            let small = small.count();
            places[..small].sort_unstable_by_key(|i| std::cmp::Reverse(*i));
            left = places.into_iter().map(|i| left[i as usize]).collect();
        } else {
            left.extend(first.into_iter().map(|n| (0, n)));
        }
        left.retain(|(_, n)| !matches!(n, IRNode::Function { name, .. } if crate::incremental::has_code(name)));
        let maybe = likely.into_iter().filter(|name| !crate::incremental::has_code(name)).map(|name| functions[name]).filter(|n| !asked[place_in(nodes, n) as usize]).collect();
        let work = Work { rest: left.iter().map(|(weight, _)| weight).sum(), left, maybe, asked, busy: 0, made: vec![None; nodes.len()] };
        let work = Mutex::new(work);
        let more = Condvar::new();
        let mut types: Vec<Types> = (0..threads).map(|_| self.types.another()).collect();
        let (mut types, lent) = (types.iter_mut(), |types| Lent::new(CodeGen { runtime: BTreeSet::new(), called: BTreeSet::new(), ..self.clone() }, types));
        let here = lent(types.next().expect("one each")).take();
        let theirs: Vec<Lent> = types.map(lent).collect();
        let known = &*kept;
        // (one that takes as long as all the rest on the other threads has a core of its own: it's what the program waits for.
        // A big one takes longer for what's in it than a small one does, about half as long again)
        let core = if threads > 2 && most * threads * 3 > all * 2 { crate::fast::Core::here(threads) } else { None };
        let (core, threads) = core.map_or((None, threads), |(core, threads)| (Some(core), threads));
        // (what's said of those put in place of calls is found by the threads that don't begin with `main`)
        let placed: Vec<&IRNode> = if self.opt >= Opt::O1 { self.inline.values().map(|(node, _)| *node).collect() } else { Vec::new() };
        let next_placed = crate::fast::next();
        let (result, new) = crate::fast::together(usize::MAX, usize::MAX, |at_once| {
            let begun: Vec<_> = theirs.into_iter().take(threads - 1).map(|lent| {
                let (work, more, functions, core, placed, next_placed) = (&work, &more, &functions, &core, &placed, &next_placed);
                at_once.start(move || {
                    let cg = lent.take();
                    if let Some(core) = core {
                        core.left_alone(true);
                    }
                    while let Some(IRNode::Function { name, params, body, .. }) = placed.get(next_placed.fetch_add(1, Ordering::Relaxed)) {
                        cg.said.get(name, params, body, &cg.unkept);
                    }
                    let mut maker = Maker::new(cg, work, more, (functions, nodes), known, threads, largest_first);
                    while maker.some() {}
                    if let Some(core) = core {
                        core.left_alone(false);
                    }
                    maker.new
                })
            }).collect();
            let mut maker = Maker::new(here, &work, &more, (&functions, nodes), known, threads, largest_first);
            // (as long as the others have enough to do for what `then` does first)
            while (!largest_first || maker.rest() * 12 > all) && maker.some() {}
            let result = then(self, Some(&mut maker));
            let mut new = maker.new;
            begun.into_iter().for_each(|one| new.extend(one.get()));
            (result, new)
        });
        for (name, asked, part) in new {
            kept.entry(name).or_default().push((asked, part));
        }
        result
    }

    /// Whether what was `asked` has the same answers here.
    fn answers(&self, asked: &Asked) -> bool {
        asked.functions.iter().all(|(name, always)| self.inline.get(name.as_str()).map(|(_, always)| *always) == *always) && asked.places.iter().all(|(place, found)| self.leaf_inline.contains_key(place) == *found)
    }

    /// What `work` gives for `nodes`, looked at in parts on several threads (see `fast::parts`), each with
    /// a generator of its own that knows what this one does.
    fn parts<'n, R: Send>(&self, nodes: &'n [IRNode], work: impl Fn(&CodeGen, &'n [IRNode]) -> R + Sync) -> Vec<R> {
        let threads = crate::fast::threads(nodes.len(), crate::fast::few(500));
        if threads < 2 {
            return vec![work(self, nodes)];
        }
        let mut types: Vec<Types> = (0..threads).map(|_| self.types.another()).collect();
        let own: Vec<Mutex<Option<Lent>>> = types.iter_mut().map(|types| Mutex::new(Some(Lent::new(self.clone(), types)))).collect();
        crate::fast::parts_with(nodes, threads, |i| own[i].lock().unwrap().take().expect("one each").take(), |cg, part| work(cg, part))
    }

    /// The code of a function made now.
    fn function_code(&mut self, name: &str, params: &[(Name, Type)], return_type: &Type, body: &[IRNode]) -> Code {
        let start = self.out.len();
        self.function(name, params, return_type, body);
        Code::Now(self.tidied_from(start))
    }

    /// `code`, of whole functions, with its peephole clean-ups done: by the thread that made it, not once all are.
    fn tidied(&self, code: String) -> String {
        if self.opt >= Opt::O1 { crate::backend::peephole::optimize(&code, true) } else { code }
    }

    /// The names in the code of a function made as rows, about how long it is as text, and its machine code, with the clean-ups done.
    fn from_rows(&mut self) -> (String, usize, Option<pieces::Coded>) {
        // (one written as text)
        if !self.out.is_empty() {
            self.rows.clear();
            self.rows.function(&self.out);
            self.out.clear();
        }
        if self.opt >= Opt::O1 {
            crate::backend::tidy::tidy(&mut self.rows);
        }
        let made = pieces::Coded::made(&self.rows);
        let size = self.rows.rows.len() * A_LINE;
        self.rows.clear();
        made.map_or_else(Default::default, |(coded, names)| (names, size, Some(coded)))
    }

    /// What was written from `start` on, taken out and tidied.
    fn tidied_from(&mut self, start: usize) -> String {
        let code = self.out.split_off(start);
        self.tidied(code)
    }

    /// Have `made`'s code next: its labels, literals and tables are numbered on from those so far.
    fn join(&mut self, made: Arc<Made>, joined: &mut Joined) -> Renamed {
        let literals: Vec<String> = made.literals.iter().map(|text| self.literal(text)).collect();
        let tables: HashMap<String, String> = made
            .tables
            .iter()
            .map(|t| {
                let Some(crate::frontend::Data::Bytes(bytes)) = &t.data else { unreachable!("a table's bytes") };
                (t.symbol.clone(), self.table(bytes.clone()))
            })
            .collect();
        let code = Renamed { made: made.clone(), first: self.labels, literals, tables };
        self.labels += made.labels;
        for trap in &made.traps {
            let mut label = String::new();
            code.write(&trap.label, &mut label);
            self.traps.push(Trap { label, at: trap.at.clone(), ..*trap });
        }
        // (most were named by another before: seen sooner than in a set that's kept in order)
        for (why, place, name) in made.named.iter().copied() {
            // (one there's code of already, made ahead for any program, may be in this one too)
            let place = place.or_else(|| joined.place(&name));
            if joined.is_new(why, place, name) {
                match why {
                    Why::Runtime => _ = self.runtime.insert(name),
                    Why::Called if place.is_none_or(|i| !joined.placed.own[i as usize]) => _ = self.called.insert(name),
                    _ => {}
                }
            }
        }
        for f in &made.c_functions {
            if !self.c_functions.contains(f) {
                self.c_functions.push(f.clone());
            }
        }
        self.lane_numbers |= made.lane_numbers;
        code
    }

    /// The globals after the first `count`, taken off: the tables made since there were that many.
    fn tables_after(&mut self, count: usize) -> Vec<common::Global> {
        if self.globals.len() == count { Vec::new() } else { Arc::make_mut(&mut self.globals).split_off(count) }
    }

    /// The symbol of the program's table of these bytes (the same bytes are made once).
    fn table(&mut self, bytes: Vec<u8>) -> String {
        let same = |g: &&common::Global| g.name.starts_with("__sf_table") && matches!(&g.data, Some(crate::frontend::Data::Bytes(b)) if *b == bytes);
        if let Some(g) = self.globals.iter().find(same) {
            return g.symbol.clone();
        }
        let name = format!("__sf_table{}", self.globals.len());
        let symbol = self.d.function_symbol(&name);
        Arc::make_mut(&mut self.globals).push(common::Global { name: name.into(), symbol: symbol.clone(), kind: common::VarKind::Int, bytes: bytes.len() as i64, data: Some(crate::frontend::Data::Bytes(bytes)) });
        symbol
    }

    fn function(&mut self, name: &str, params: &[(Name, Type)], return_type: &Type, body: &[IRNode]) {
        // (one of the runtime's functions written by hand, see `common::hand_written`)
        if common::hand_written(name) {
            if let Some((_, function)) = crate::frontend::c::entry(name) {
                self.called.insert(function.into());
            }
            let symbol = self.d.function_symbol(name);
            self.starts(&symbol);
            for line in common::hand_code(name, self.d) {
                self.emit(&line);
            }
            self.ends(&symbol);
            return;
        }
        if self.lir.contains(name) {
            // (the runtime's own functions report their failures the usual way, and so do Surf's
            // libraries', which go with them: see `preprocess::library_function`)
            self.trap_now = self.trapping && !runtime::is_runtime(name) && !crate::frontend::preprocess::library_function(name);
            // (one for CPUs with AVX2 and FMA, in a program for any: see `by_cpu`)
            let cpu = self.cpu;
            if runtime::fused(name) {
                self.cpu = Cpu::Avx2;
            }
            lir::function(self, name, params, return_type, body);
            self.cpu = cpu;
            self.trap_now = false;
            return;
        }
        // (what's written from here on looks at the text before it)
        self.as_rows = false;
        // a function that calls nothing keeps its variables in registers that needn't be saved,
        // and needs no frame if they all fit (`-O2`); should its code turn out to call something
        // after all, it's generated again the usual way
        let start = self.out.len();
        let leaf = if self.opt >= Opt::O2 && name != "main" { common::leaf_facts(body, self.types) } else { None };
        if leaf.is_some() {
            let fails = self.range_fails.len();
            let nulls = self.null_fails.len();
            self.function_as(name, params, return_type, body, leaf);
            let code = &self.out[start..];
            let end = code.find("    ret
").unwrap_or(code.len());
            if !code[..end].contains("    call ") {
                return;
            }
            self.out.truncate(start);
            self.range_fails.truncate(fails);
            self.null_fails.truncate(nulls);
        }
        self.function_as(name, params, return_type, body, None);
    }

    fn function_as(&mut self, name: &str, params: &[(Name, Type)], return_type: &Type, body: &[IRNode], leaf: Option<(bool, bool)>) {
        let symbol = self.d.function_symbol(name);
        self.out.push_str(&self.d.function_start(&symbol));
        let frame = Frame::new(name, params, body, self.d.target.os, self.types, &self.globals, self.opt, leaf);
        self.frameless = frame.frameless;
        if !frame.frameless {
            self.emit("push rbp");
            self.emit("mov rbp, rsp");
        }
        self.returns = return_type.clone();
        self.returns_ty = self.types.returns(name).resolved();
        self.shadow = frame.shadow;
        self.shadow_used = false;
        self.last_check = None;
        self.assigned_at_once = if self.opt >= Opt::O1 { common::assigned_at_once(body) } else { Default::default() };
        // the caller's values of the registers variables live in, pushed into their slots
        for (register, _) in &frame.saves {
            self.emit(&format!("push {register}"));
        }
        // the rest of the frame is made below, once the body shows whether a call uses its shadow
        // space there (a function whose calls are all made with values pushed doesn't need it: its
        // frames, on the stack once per level of a recursion, stay small)
        let frame_room_at = self.out.len();
        for spill in &frame.spills {
            let at = spill.slot.at();
            match spill.ty {
                // floats come as doubles (an f32 too, see `call`)
                Ty::F32 => {
                    let mem = self.dword(&at);
                    self.emit(&format!("cvtsd2ss {0}, {0}", spill.register));
                    self.emit(&format!("movss {mem}, {}", spill.register));
                }
                Ty::Float => {
                    let mem = self.qword(&at);
                    self.emit(&format!("movsd {mem}, {}", spill.register));
                }
                _ => {
                    let mem = self.qword(&at);
                    self.emit(&format!("mov {mem}, {}", spill.register));
                }
            }
        }
        for slot in &frame.stack_singles {
            let (double, single) = (self.qword(&slot.at()), self.dword(&slot.at()));
            self.emit(&format!("cvtsd2ss xmm0, {double}"));
            self.emit(&format!("movss {single}, xmm0"));
        }
        for (register, at) in &frame.loads {
            let mem = self.qword(at);
            self.emit(&format!("mov {register}, {mem}"));
        }
        self.depth = 0;
        if name == "main" && self.cpu > Cpu::Sse2 {
            self.emit(&format!("call {}", self.d.function_symbol(common::CPU_CHECK)));
        }
        if name == "main" && common::main_sets_utf8(self.d) {
            // the console reads what's printed as UTF-8 until the program ends (see
            // common::UTF8_CONSOLE); 32 bytes of shadow space, keeping rsp 16-byte aligned
            self.emit("sub rsp, 32");
            self.emit(&format!("call {}", self.d.function_symbol(common::UTF8_CONSOLE)));
            self.emit("add rsp, 32");
        }

        let tail = self.new_label();
        for stmt in body {
            self.stmt(stmt, &frame, &tail);
        }

        let rest = frame.size + if self.shadow_used { 32 } else { 0 } - 8 * frame.saves.len() as u32;
        // (a function without a frame keeps nothing in memory: System V's slots for parameters
        // that arrive in registers go unused, and no room is made for them)
        if rest > 0 && !frame.frameless {
            // (on Windows a frame bigger than a page is touched a page at a time first)
            let probes: String = common::stack_probes(self.d.target, rest, "rsp", |m| self.d.dword(m)).iter().map(|line| format!("    {line}\n")).collect();
            self.out.insert_str(frame_room_at, &format!("{probes}    sub rsp, {rest}\n"));
        }

        // drop a final `jmp tail`: the epilogue follows immediately
        let needle = format!("    jmp {tail}\n");
        if self.out.ends_with(&needle) {
            self.out.truncate(self.out.len() - needle.len());
        }

        self.place_label(&tail);
        if matches!(return_type, Type::Void) {
            self.emit("xor eax, eax");
        }
        if name == "main" && common::main_calls_exit(self.d.target) {
            // exit(eax), Microsoft x64 ABI: see main_calls_exit. rsp is 16-byte aligned here
            // (depth 0); the 32 bytes are exit's shadow space.
            self.emit("sub rsp, 32");
            self.emit("mov ecx, eax");
            self.emit(&format!("call {}", self.d.extern_symbol("exit")));
            self.range_errors();
            self.out.push_str(&self.d.function_end(&symbol));
            return;
        }
        if frame.frameless {
            // (nothing is left on the stack between statements)
            self.emit("ret");
            self.range_errors();
            self.out.push_str(&self.d.function_end(&symbol));
            return;
        }
        if frame.saves.is_empty() {
            self.emit("mov rsp, rbp");
        } else {
            // back to the saved registers, popped in reverse
            self.emit(&format!("lea rsp, [rbp-{}]", 8 * frame.saves.len()));
            for (register, _) in frame.saves.iter().rev() {
                self.emit(&format!("pop {register}"));
            }
        }
        self.emit("pop rbp");
        self.emit("ret");
        self.range_errors();
        self.out.push_str(&self.d.function_end(&symbol));
    }

    /// After a function's code: where its failed range checks go (see `call`), each with the index
    /// in rax. They call `__sf_out_of_range(index, length, where)`, which stops the program.
    fn range_errors(&mut self) {
        // (the function's traps that go after its code: a call each)
        for label in std::mem::take(&mut self.trap_stubs) {
            self.place_trap(&label);
        }
        let windows = self.d.target.os == Os::Windows;
        let registers: &[&str] = if windows { &WIN_ARGS } else { &SYSV_ARGS };
        // divisions by zero: `__sf_division_by_zero(message)`, which stops the program too
        let zeros = std::mem::take(&mut self.zero_fails);
        if !zeros.is_empty() {
            let report = self.new_label();
            for (label, at) in zeros {
                self.place_label(&label);
                let message = self.string_literal(&format!("error: division by zero at {at}\\n"));
                self.emit(&format!("lea {}, [{message}]", registers[0]));
                self.emit(&format!("jmp {report}"));
            }
            self.place_label(&report);
            self.emit("and rsp, -16");
            if windows {
                self.emit("sub rsp, 32");
            }
            self.runtime.insert(runtime::DIVISION_BY_ZERO.into());
            self.emit(&format!("call {}", self.d.function_symbol(runtime::DIVISION_BY_ZERO)));
        }
        // null pointers used: `__sf_null_used(where)`, which stops the program too
        let nulls = std::mem::take(&mut self.null_fails);
        if !nulls.is_empty() {
            let report = self.new_label();
            for (label, at) in nulls {
                self.place_label(&label);
                let site = self.string_literal(&at);
                self.emit(&format!("lea {}, [{site}]", registers[0]));
                self.emit(&format!("jmp {report}"));
            }
            self.place_label(&report);
            self.emit("and rsp, -16");
            if windows {
                self.emit("sub rsp, 32");
            }
            self.runtime.insert(runtime::NULL_USED.into());
            self.emit(&format!("call {}", self.d.function_symbol(runtime::NULL_USED)));
        }
        let fails = std::mem::take(&mut self.range_fails);
        if fails.is_empty() {
            return;
        }
        let report = self.new_label();
        for (label, n, at, index) in fails {
            self.place_label(&label);
            // (the index is reported from rax)
            if let Some(index) = index {
                self.emit(&format!("mov eax, {index}"));
            }
            // (the array's length and where the index is written: one piece of data)
            let length: Vec<String> = (n as i32).to_le_bytes().iter().map(u8::to_string).collect();
            let site = self.literal(&format!("{}, {}", length.join(", "), common::encode_string(&at)));
            self.emit(&format!("lea {}, [{site}]", registers[1]));
            self.emit(&format!("jmp {report}"));
        }
        self.place_label(&report);
        self.emit(&format!("movsxd {}, eax", registers[0]));
        // (anything may be on the stack here: aligned again for the call, which doesn't return)
        self.emit("and rsp, -16");
        if windows {
            self.emit("sub rsp, 32");
        }
        self.runtime.insert(OUT_OF_RANGE_AT.into());
        self.emit(&format!("call {}", self.d.function_symbol(OUT_OF_RANGE_AT)));
    }

    /// The function `main` registers with `atexit` on Windows: writes out what was printed while
    /// the console reads UTF-8, then gives the console back its code page.
    fn restore_console(&mut self) {
        let symbol = self.d.function_symbol(common::RESTORE_CONSOLE);
        let saved = self.dword(&format!("[{}]", self.d.function_symbol(common::CODE_PAGE_GLOBAL)));
        self.out.push_str(&self.d.function_start(&symbol));
        self.emit("push rbp");
        self.emit("mov rbp, rsp");
        self.emit("sub rsp, 32");
        self.emit("xor ecx, ecx");
        self.emit(&format!("call {}", self.d.extern_symbol("fflush")));
        self.emit(&format!("mov ecx, {saved}"));
        self.emit(&format!("call {}", self.d.extern_symbol(common::SET_CODE_PAGE)));
        self.emit("mov rsp, rbp");
        self.emit("pop rbp");
        self.emit("ret");
        self.out.push_str(&self.d.function_end(&symbol));
    }

    /// The function `main` calls first on Windows (see `common::UTF8_CONSOLE`): keeps the
    /// console's code page, switches it to UTF-8 and registers `restore_console`.
    fn utf8_console(&mut self) {
        let symbol = self.d.function_symbol(common::UTF8_CONSOLE);
        let saved = self.dword(&format!("[{}]", self.d.function_symbol(common::CODE_PAGE_GLOBAL)));
        self.out.push_str(&self.d.function_start(&symbol));
        // (a frame, as every function this generator makes has: 32 bytes of shadow space, and
        // rsp 16-byte aligned at each call)
        self.emit("push rbp");
        self.emit("mov rbp, rsp");
        self.emit("sub rsp, 32");
        self.emit(&format!("call {}", self.d.extern_symbol(common::GET_CODE_PAGE)));
        self.emit(&format!("mov {saved}, eax"));
        self.emit(&format!("mov ecx, {}", common::UTF8_CODE_PAGE));
        self.emit(&format!("call {}", self.d.extern_symbol(common::SET_CODE_PAGE)));
        self.emit(&format!("lea rcx, [{}]", self.d.function_symbol(common::RESTORE_CONSOLE)));
        self.emit(&format!("call {}", self.d.extern_symbol("atexit")));
        self.emit("mov rsp, rbp");
        self.emit("pop rbp");
        self.emit("ret");
        self.out.push_str(&self.d.function_end(&symbol));
    }

    /// rax = 1 if `cond` holds, else 0 (or the int itself, which counts as true unless 0). A float
    /// holds unless it's 0.0 (NaN holds, as in C and Python).
    fn truth(&mut self, cond: &Expr, frame: &Frame) {
        if self.types.of(cond).resolved().is_float() {
            self.float(cond, frame);
            self.emit("xorpd xmm1, xmm1");
            self.emit("ucomisd xmm0, xmm1");
            self.emit("mov eax, 0");
            self.emit("mov ecx, 0");
            self.emit("setne al");
            self.emit("setp cl");
            self.emit("or eax, ecx");
        } else {
            self.expr(cond, frame);
        }
    }

    /// `left && right` / `left || right`: `right` is only evaluated when `left` doesn't decide.
    fn logical(&mut self, left: &Expr, op: &Token, right: &Expr, frame: &Frame) {
        let (decided, end) = (self.new_label(), self.new_label());
        let and = *op == Token::AndAnd;
        // && stops at the first false operand, || at the first true one
        let jump = if and { "je" } else { "jne" };
        self.truth(left, frame);
        self.emit("cmp rax, 0");
        self.emit(&format!("{jump} {decided}"));
        self.truth(right, frame);
        self.emit("cmp rax, 0");
        self.emit(&format!("{jump} {decided}"));
        self.emit(&format!("mov eax, {}", u8::from(and)));
        self.emit(&format!("jmp {end}"));
        self.place_label(&decided);
        self.emit(&format!("mov eax, {}", u8::from(!and)));
        self.place_label(&end);
    }

    /// `a < b < c`: each comparison in turn; the first that fails makes the result 0. Compared as
    /// floats if any operand is one.
    fn chain(&mut self, operands: &[Expr], ops: &[Token], frame: &Frame) {
        let floats = operands.iter().any(|e| self.types.of(e).resolved().is_float());
        let (fail, end) = (self.new_label(), self.new_label());
        if floats {
            self.float(&operands[0], frame);
        } else {
            self.expr(&operands[0], frame);
        }
        for (i, op) in ops.iter().enumerate() {
            let last = i + 1 == ops.len();
            if floats {
                // xmm0 = left, xmm1 = right; the right side is the next comparison's left
                self.push_float();
                self.float(&operands[i + 1], frame);
                self.emit("movapd xmm1, xmm0");
                self.pop_float();
                self.compare_floats(op);
                if !last {
                    self.emit("movapd xmm0, xmm1");
                    self.emit("cmp eax, 0");
                    self.emit(&format!("je {fail}"));
                } else {
                    self.emit(&format!("jmp {end}"));
                }
            } else {
                self.push("rax");
                self.expr(&operands[i + 1], frame);
                self.pop("r11");
                self.emit("cmp r11, rax");
                if !last {
                    // rax keeps this operand: it's the left side of the next comparison
                    self.emit(&format!("{} {fail}", common::jump_unless(op)));
                } else {
                    self.emit("mov eax, 0");
                    self.emit(common::set_if(op));
                    self.emit(&format!("jmp {end}"));
                }
            }
        }
        self.place_label(&fail);
        self.emit("xor eax, eax");
        self.place_label(&end);
    }

    /// eax = 1 if `xmm0 op xmm1` holds, else 0. Comparisons with NaN are false, except `!=`.
    fn compare_floats(&mut self, op: &Token) {
        // ucomisd sets CF/ZF like an unsigned compare, and all of CF, ZF, PF for NaN
        let (first, second, set) = match op {
            Token::Less => ("xmm1", "xmm0", "seta"),
            Token::LessEqual => ("xmm1", "xmm0", "setae"),
            Token::Greater => ("xmm0", "xmm1", "seta"),
            Token::GreaterEqual => ("xmm0", "xmm1", "setae"),
            Token::EqualEqual => ("xmm0", "xmm1", "sete"),
            _ => ("xmm0", "xmm1", "setne"),
        };
        self.emit(&format!("ucomisd {first}, {second}"));
        self.emit("mov eax, 0");
        self.emit("mov ecx, 0");
        self.emit(&format!("{set} al"));
        match op {
            Token::EqualEqual => {
                self.emit("setnp cl");
                self.emit("and eax, ecx");
            }
            Token::BangEqual => {
                self.emit("setp cl");
                self.emit("or eax, ecx");
            }
            _ => {}
        }
    }

    /// Push the double in xmm0.
    fn push_float(&mut self) {
        self.emit("movq rax, xmm0");
        self.push("rax");
    }

    /// Pop a double into xmm0.
    fn pop_float(&mut self) {
        self.pop("rax");
        self.emit("movq xmm0, rax");
    }

    /// `left` into r11 and `right` into rax.
    fn operands(&mut self, left: &Expr, right: &Expr, frame: &Frame) {
        if self.opt >= Opt::O1 && self.simple(right, frame) {
            // (working out `right` touches only rax)
            self.expr_into(left, frame, "r11");
            self.expr(right, frame);
            return;
        }
        if self.opt >= Opt::O1 && self.simple(left, frame) && !calls(right) {
            // `left` doesn't change while `right` is worked out (it calls nothing that could
            // change it): `right` first, then `left` straight into r11
            self.expr(right, frame);
            self.emit("xchg rax, r11");
            self.expr(left, frame);
            self.emit("xchg rax, r11");
            return;
        }
        self.expr(left, frame);
        self.push("rax");
        self.expr(right, frame);
        self.pop("r11");
    }

    /// Whether `e` is worked out into rax without touching another register or memory: a number,
    /// a string, `sizeof`, or a variable that isn't a float.
    fn simple(&self, e: &Expr, frame: &Frame) -> bool {
        match e {
            Expr::Literal(Literal::Int(_) | Literal::Char(_) | Literal::String(_)) | Expr::Sizeof(_) => true,
            Expr::Variable(name) => !self.var_ty(name, frame).is_float(),
            // `&x`: an address
            Expr::Unary { op: Token::Ampersand, expr } if matches!(**expr, Expr::Variable(_)) => true,
            // a pointer seen as another
            Expr::Cast { expr, ty: Type::Pointer(_) | Type::String } if self.types.of(expr).is_ptr() => self.simple(expr, frame),
            // an int or pointer read from a place that needs no code or check (`s->length`)
            Expr::Unary { op: Token::Star, expr } => self.static_place(expr, frame).is_some_and(|(stored, _, checks)| checks.is_empty() && !stored.resolved().is_float()),
            // an address a register's away (`s->xs`)
            _ => self.static_base(e, frame).is_some_and(|(_, bytes)| i32::try_from(bytes).is_ok()),
        }
    }

    /// Whether `e`, which is `simple`, has the same value after any call: a number, a string or an
    /// address, or a variable in a register (a function gives those back as they were). What's
    /// read from memory can be changed by a function called meanwhile.
    fn unchanged_by_calls(&self, e: &Expr, frame: &Frame) -> bool {
        match e {
            Expr::Literal(_) | Expr::Sizeof(_) => true,
            Expr::Variable(name) => frame.slot(name).register.is_some(),
            Expr::Unary { op: Token::Ampersand, .. } => true,
            Expr::Cast { expr, .. } => self.unchanged_by_calls(expr, frame),
            Expr::Unary { op: Token::Star, .. } => false,
            _ => self.static_base(e, frame).is_some(),
        }
    }

    /// The value of `e` if it's an int written in the code (`5`, `-5`, `'a'`).
    fn constant(e: &Expr) -> Option<i64> {
        match e {
            Expr::Literal(Literal::Int(i)) => Some(Self::int(*i)),
            Expr::Literal(Literal::Char(c)) => Some(i64::from(*c)),
            Expr::Unary { op: Token::Minus, expr } => match &**expr {
                Expr::Literal(Literal::Int(i)) => Some(Self::int(Self::int(*i).wrapping_neg())),
                _ => None,
            },
            _ => None,
        }
    }

    /// rax = `left op c` for an int (or pointer) `left` and a constant `c`, if it can be done
    /// with `c` in the instruction (`-O1`); returns whether it was.
    fn binary_constant(&mut self, left: &Expr, op: &Token, c: i64, frame: &Frame) -> bool {
        let lt = self.types.of(left).resolved();
        if lt.is_float() {
            return false;
        }
        let instr = match op {
            // a pointer moved by a number of elements: by that many bytes
            Token::Plus | Token::Minus if lt.is_ptr() => {
                let Ok(bytes) = i32::try_from(c * Self::element_size(&lt)) else { return false };
                self.expr(left, frame);
                self.emit(&format!("{} rax, {bytes}", if *op == Token::Plus { "add" } else { "sub" }));
                return true;
            }
            _ if lt.is_ptr() && !is_comparison(op) => return false,
            Token::Plus => format!("add eax, {c}"),
            Token::Minus => format!("sub eax, {c}"),
            Token::Star => format!("imul eax, eax, {c}"),
            Token::Shl => format!("shl eax, {}", c & 31),
            Token::Shr => format!("sar eax, {}", c & 31),
            Token::Ampersand => format!("and rax, {c}"),
            Token::Pipe => format!("or rax, {c}"),
            Token::Caret => format!("xor rax, {c}"),
            op if is_comparison(op) => {
                self.expr(left, frame);
                if lt.is_ptr() {
                    self.emit(&format!("cmp rax, {c}"));
                } else {
                    // an int: its 32 bits are compared
                    self.drop_sign_extend();
                    self.emit(&format!("cmp eax, {c}"));
                }
                self.emit("mov eax, 0");
                self.emit(common::set_if(op));
                return true;
            }
            _ => return false,
        };
        self.expr(left, frame);
        self.emit(&instr);
        if !matches!(op, Token::Ampersand | Token::Pipe | Token::Caret) {
            self.sign_extend();
        }
        true
    }

    /// Jump to `label` unless `cond` holds (`when`: if it holds). From `-O1` comparisons, `&&`,
    /// `||` and `!` jump directly, without working out a 0 or 1 first.
    fn jump_unless(&mut self, cond: &Expr, label: &str, when: bool, frame: &Frame) {
        if self.opt >= Opt::O1 {
            match cond {
                Expr::Binary { left, op, right } if is_comparison(op) && !self.floats(left, right) => {
                    if let Some((l, swapped_op, r)) = self.direct_comparison(left, op, right, frame) {
                        self.operand_checks(left, frame);
                        self.operand_checks(right, frame);
                        self.emit(&format!("cmp {l}, {r}"));
                        let jump = if when { common::jump_if(&swapped_op) } else { common::jump_unless(&swapped_op) };
                        self.emit(&format!("{jump} {label}"));
                        return;
                    }
                    // ints are compared as 32 bits (no sign extension needed first), pointers whole
                    let ints = !self.types.of(left).resolved().is_ptr() && !self.types.of(right).resolved().is_ptr();
                    match Self::constant(right) {
                        Some(c) => match &**left {
                            // an int in memory: compared where it is
                            Expr::Unary { op: Token::Star, expr: inner } if matches!(self.types.of(inner).pointee().resolved(), Ty::Int | Ty::Char) => {
                                let (_, at) = self.place(inner, frame);
                                let mem = self.dword(&at);
                                self.emit(&format!("cmp {mem}, {c}"));
                            }
                            _ if ints => {
                                self.expr(left, frame);
                                self.drop_sign_extend();
                                self.emit(&format!("cmp eax, {c}"));
                            }
                            _ => {
                                self.expr(left, frame);
                                self.emit(&format!("cmp rax, {c}"));
                            }
                        },
                        None => {
                            self.operands(left, right, frame);
                            if ints {
                                self.drop_sign_extend();
                                self.emit("cmp r11d, eax");
                            } else {
                                self.emit("cmp r11, rax");
                            }
                        }
                    }
                    let jump = if when { common::jump_if(op) } else { common::jump_unless(op) };
                    self.emit(&format!("{jump} {label}"));
                    return;
                }
                Expr::Binary { op: op @ (Token::AndAnd | Token::OrOr), .. } => {
                    // the whole chain `a && b && c` (or `a || b || c`), left to right
                    fn chain<'e>(e: &'e Expr, op: &Token, parts: &mut Vec<&'e Expr>) {
                        match e {
                            Expr::Binary { left, op: inner, right } if inner == op => {
                                chain(left, op, parts);
                                chain(right, op, parts);
                            }
                            _ => parts.push(e),
                        }
                    }
                    let mut parts = Vec::new();
                    chain(cond, op, &mut parts);
                    // `a && b` fails if either does; `a || b` holds if either does: all but the
                    // last jump away as soon as they decide it
                    let decided = self.new_label();
                    let direct = (*op == Token::AndAnd) != when;
                    let mut i = 0;
                    while i < parts.len() {
                        // `x >= 0 && x < n` (or `x < 0 || x >= n`): one comparison, as unsigned numbers
                        let range = parts.get(i + 1).and_then(|next| self.range_test(parts[i], op, next, frame));
                        let last = i + if range.is_some() { 2 } else { 1 } == parts.len();
                        let (to, on) = if direct || last { (label, when) } else { (decided.as_str(), !when) };
                        match range {
                            Some((place, n)) => {
                                self.emit(&format!("cmp {place}, {n}"));
                                // (the pair holds below `n` in an `&&` chain, from `n` up in an `||` one)
                                let below = (*op == Token::AndAnd) == on;
                                self.emit(&format!("{} {to}", if below { "jb" } else { "jae" }));
                                i += 2;
                            }
                            None => {
                                self.jump_unless(parts[i], to, on, frame);
                                i += 1;
                            }
                        }
                    }
                    if !direct {
                        self.place_label(&decided);
                    }
                    return;
                }
                Expr::Unary { op: Token::Bang, expr } => {
                    self.jump_unless(expr, label, !when, frame);
                    return;
                }
                // a variable: tested where it is
                Expr::Variable(name) if !self.var_ty(name, frame).is_float() => {
                    let ty = self.var_ty(name, frame);
                    let at = frame.slot(name).at();
                    let place = if ty.is_ptr() {
                        self.qword(&at)
                    } else if ty.is_byte() {
                        self.byte(&at)
                    } else if ty.is_word() {
                        self.d.word(&at)
                    } else {
                        self.dword(&at)
                    };
                    self.emit(&format!("cmp {place}, 0"));
                    self.emit(&format!("{} {label}", if when { "jne" } else { "je" }));
                    return;
                }
                _ => {}
            }
        }
        self.truth(cond, frame);
        self.emit("cmp rax, 0");
        self.emit(&format!("{} {label}", if when { "jne" } else { "je" }));
    }

    /// `e` as the operand of a 32-bit instruction, if it is one already (`-O1`): a number, or an
    /// int or character variable (its slot, or the low half of its register).
    fn int_operand(&self, e: &Expr, frame: &Frame) -> Option<String> {
        if self.opt < Opt::O1 {
            return None;
        }
        if let Some(c) = Self::constant(e) {
            return Some(c.to_string());
        }
        match e {
            Expr::Variable(name) if matches!(self.var_ty(name, frame), Ty::Int | Ty::Char) => Some(self.dword(&frame.slot(name).at())),
            // an int at a place that needs no code (`s->length` with `s` in a register)
            Expr::Unary { op: Token::Star, expr } if matches!(self.types.of(expr).pointee().resolved(), Ty::Int | Ty::Char) => {
                let (_, at, _) = self.static_place(expr, frame)?;
                Some(self.dword(&at))
            }
            _ => None,
        }
    }

    /// Leave out the `movsxd rax, eax` just emitted, if one was: for a value whose low 32 bits
    /// alone are used next (stored in an int's 4 bytes). Returns whether one was left out.
    fn drop_sign_extend(&mut self) -> bool {
        const LINE: &str = "    movsxd rax, eax\n";
        let dropped = self.out.ends_with(LINE);
        if dropped {
            self.out.truncate(self.out.len() - LINE.len());
        }
        dropped
    }

    /// Whether the code emitted last is `movsxd rax, eax` after an instruction that wrote eax (and
    /// so cleared the upper half of rax): without the `movsxd`, rax is eax as an unsigned number.
    fn sign_extends_fresh_eax(&self) -> bool {
        let mut lines = self.out.lines().rev();
        if lines.next() != Some("    movsxd rax, eax") {
            return false;
        }
        let Some(previous) = lines.next().and_then(|l| l.strip_prefix("    ")) else { return false };
        let (mnemonic, operands) = previous.split_once(' ').unwrap_or((previous, ""));
        matches!(mnemonic, "add" | "sub" | "imul" | "and" | "or" | "xor" | "neg" | "shl" | "sar" | "mov") && (operands == "eax" || operands.starts_with("eax,"))
    }

    /// `left op right` as one `cmp` of operands that are there already (a variable with a number,
    /// or with a variable in a register): (first operand, the comparison, second operand); the
    /// sides are swapped if the number is on the left (`5 < x` is `x > 5`).
    fn direct_comparison(&self, left: &Expr, op: &Token, right: &Expr, frame: &Frame) -> Option<(String, Token, String)> {
        let (l, r) = (self.int_operand(left, frame)?, self.int_operand(right, frame)?);
        let memory = |operand: &str| operand.contains('[');
        match (Self::constant(left), Self::constant(right)) {
            (Some(_), Some(_)) => None,
            (Some(_), None) => Some((r, swapped(op)?, l)),
            (None, Some(_)) => Some((l, op.clone(), r)),
            (None, None) if !(memory(&l) && memory(&r)) => Some((l, op.clone(), r)),
            _ => None,
        }
    }

    /// Variable place `at` = number `c` (`mov`; a register is cleared with the shorter `xor`, as no
    /// flags are needed between statements).
    fn set(&mut self, at: &str, c: i64) {
        if c == 0 && !at.contains('[') && self.opt >= Opt::O1 {
            let low = self.dword(at);
            self.emit(&format!("xor {low}, {low}"));
        } else {
            let slot = self.qword(at);
            self.emit(&format!("mov {slot}, {c}"));
        }
    }

    /// `x = x op e` (or `e op x` for `+`, `&`, `|`, `^`) for an int or character `x` and an int `e`
    /// that calls nothing (so it can't change `x`) (`-O1`): the instruction (`add`, `sub`, `and`,
    /// `or`, `xor`) and `e`, to work out `e` and change `x` where it is.
    fn in_place_expr<'e>(&self, name: &str, value: &'e Expr, ty: &Ty) -> Option<(&'static str, &'e Expr)> {
        if self.opt < Opt::O1 || !matches!(ty, Ty::Int | Ty::Char) {
            return None;
        }
        let Expr::Binary { left, op, right } = value else { return None };
        let instr = match op {
            Token::Plus => "add",
            Token::Minus => "sub",
            Token::Ampersand => "and",
            Token::Pipe => "or",
            Token::Caret => "xor",
            _ => return None,
        };
        let is_x = |e: &Expr| matches!(e, Expr::Variable(v) if v == name);
        let int = |e: &Expr| {
            let t = self.types.of(e).resolved();
            t.is_integer() || t == Ty::Char
        };
        if is_x(left) && !calls(right) && int(right) {
            Some((instr, right))
        } else if is_x(right) && *op != Token::Minus && !calls(left) && int(left) {
            Some((instr, left))
        } else {
            None
        }
    }

    /// rax = `left op operand` for an int or character `left` and `operand`, an int or character
    /// variable's place (`int_operand`), if one instruction does it (`-O1`); returns whether it did.
    fn binary_operand(&mut self, left: &Expr, op: &Token, operand: &str, from: &Expr, frame: &Frame) -> bool {
        if !matches!(self.types.of(left).resolved(), Ty::Int | Ty::Char) {
            return false;
        }
        let instr = match op {
            Token::Plus => "add",
            Token::Minus => "sub",
            Token::Star => "imul",
            Token::Ampersand => "and",
            Token::Pipe => "or",
            Token::Caret => "xor",
            _ => return false,
        };
        self.expr(left, frame);
        self.operand_checks(from, frame);
        self.emit(&format!("{instr} eax, {operand}"));
        self.sign_extend();
        true
    }

    /// `x = x ± n` for an int or character `x` (`-O1`): the instruction (`add`, `sub`) and `n`,
    /// to change `x` where it is.
    fn in_place(&self, name: &str, value: &Expr, ty: &Ty) -> Option<(&'static str, i64)> {
        if self.opt < Opt::O1 || !matches!(ty, Ty::Int | Ty::Char) {
            return None;
        }
        let Expr::Binary { left, op, right } = value else { return None };
        let instr = match op {
            Token::Plus => "add",
            Token::Minus => "sub",
            _ => return None,
        };
        match (&**left, Self::constant(right), Self::constant(left)) {
            (Expr::Variable(v), Some(c), _) if v == name => Some((instr, c)),
            (_, None, Some(c)) if *op == Token::Plus && matches!(&**right, Expr::Variable(v) if v == name) => Some((instr, c)),
            _ => None,
        }
    }

    /// `a op b` as one test of a range: `x >= 0 && x < n` (in an `&&` chain) or `x < 0 || x >= n` (in
    /// an `||` one), for an int variable `x` that's an operand as it is and a number `n` above 0.
    /// As unsigned numbers, `x` is below `n` exactly when it's in the range. Returns `x`'s operand
    /// and `n`.
    fn range_test(&self, a: &Expr, op: &Token, b: &Expr, frame: &Frame) -> Option<(String, i64)> {
        let (Expr::Binary { left: x, op: low, right: zero }, Expr::Binary { left: y, op: high, right: limit }) = (a, b) else { return None };
        let (Expr::Variable(first), Expr::Variable(second)) = (&**x, &**y) else { return None };
        if first != second || Self::constant(zero) != Some(0) || self.var_ty(first, frame) != Ty::Int {
            return None;
        }
        let limit = Self::constant(limit)?;
        let n = match (op, low, high) {
            (Token::AndAnd, Token::GreaterEqual, Token::Less) | (Token::OrOr, Token::Less, Token::GreaterEqual) => limit,
            (Token::AndAnd, Token::GreaterEqual, Token::LessEqual) | (Token::OrOr, Token::Less, Token::Greater) => limit.checked_add(1)?,
            _ => return None,
        };
        if n <= 0 || n > i64::from(i32::MAX) {
            return None;
        }
        Some((self.int_operand(x, frame)?, n))
    }

    /// Whether `left` or `right` is a float (they're compared as floats).
    fn floats(&self, left: &Expr, right: &Expr) -> bool {
        self.types.of(left).resolved().is_float() || self.types.of(right).resolved().is_float()
    }

    /// `left` into xmm0 and `right` into xmm1, as doubles.
    fn float_operands(&mut self, left: &Expr, right: &Expr, frame: &Frame) {
        self.float(left, frame);
        self.push_float();
        self.float(right, frame);
        self.emit("movapd xmm1, xmm0");
        self.pop_float();
    }

    /// rax = r11 ± rax * `size`: a pointer plus a scaled int index.
    fn ptr_add(&mut self, op: &Token, size: i64) {
        self.emit(&format!("imul rax, rax, {size}"));
        match op {
            Token::Plus => self.emit("add rax, r11"),
            _ => {
                self.emit("sub r11, rax");
                self.emit("mov rax, r11");
            }
        }
    }

    /// A base address that needs no code: a pointer variable that lives in a register, or a local
    /// array or struct (`&x`, a place in the frame), moved by constant numbers of elements and
    /// seen through pointer casts: the register and the bytes from it.
    fn static_base(&self, e: &Expr, frame: &Frame) -> Option<(String, i64)> {
        match e {
            Expr::Variable(name) => {
                let register = frame.slot(name).register?;
                self.var_ty(name, frame).is_ptr().then(|| (register.to_string(), 0))
            }
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                Expr::Variable(name) => {
                    let slot = frame.slot(name);
                    (slot.global.is_none() && slot.register.is_none()).then(|| ("rbp".to_string(), i64::from(slot.offset)))
                }
                _ => None,
            },
            Expr::Cast { expr, ty: Type::Pointer(_) | Type::String } if self.types.of(expr).is_ptr() => self.static_base(expr, frame),
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => {
                let (lt, rt) = (self.types.of(left), self.types.of(right));
                if !lt.is_ptr() || rt.is_ptr() {
                    return None;
                }
                let bytes = Self::constant(right)?.checked_mul(Self::element_size(&lt))?;
                let (base, at) = self.static_base(left, frame)?;
                Some((base, if *op == Token::Plus { at + bytes } else { at - bytes }))
            }
            _ => None,
        }
    }

    /// What `*expr` refers to, if its memory operand needs no code but range checks: a base that
    /// needs none (`static_base`), maybe indexed by an int variable that lives in a register
    /// (`s->xs[i]` with `s` and `i` in registers is `[rsi+rbx*4]`). Returns the type stored there,
    /// the operand, and the checks to make first: (the index's register, the array's length, where
    /// the index is written). An index in range is the same number in the register's 32 and 64 bits
    /// (an int's register holds it sign- or zero-extended), so the register indexes as it is.
    fn static_place(&self, expr: &Expr, frame: &Frame) -> Option<(Ty, String, Vec<(&'static str, i64, String)>)> {
        let fits = |bytes: i64| i32::try_from(bytes).is_ok();
        if self.opt < Opt::O1 {
            return None;
        }
        if let Some((base, bytes)) = self.static_base(expr, frame).filter(|(_, bytes)| fits(*bytes)) {
            return Some((self.types.of(expr).pointee(), Self::memory(&base, None, bytes), Vec::new()));
        }
        let Expr::Binary { left, op: Token::Plus, right } = expr else { return None };
        let (lt, rt) = (self.types.of(left), self.types.of(right));
        let size = Self::element_size(&lt);
        if !lt.is_ptr() || rt.is_ptr() || !matches!(size, 1 | 2 | 4 | 8) {
            return None;
        }
        let (base, bytes) = self.static_base(left, frame).filter(|(_, bytes)| fits(*bytes))?;
        let Expr::Call { name, args } = &**right else { return None };
        let [Expr::Variable(index), len, Expr::Literal(Literal::String(at))] = &args[..] else { return None };
        if name != INDEX || self.var_ty(index, frame) != Ty::Int {
            return None;
        }
        let register = frame.slot(index).register?;
        let n = Self::constant(len)?;
        Some((lt.pointee(), Self::memory(&base, Some((register, size)), bytes), vec![(register, n, at.to_string())]))
    }

    /// The range checks of a `static_place`: each index register compared with its array's length
    /// (unsigned, so a negative index fails too). One made just before, with nothing since that
    /// could change the register, isn't made again.
    fn range_checks(&mut self, checks: &[(&'static str, i64, String)]) {
        for (register, n, at) in checks {
            let low = self.dword(register);
            if let Some((last, length, end)) = &self.last_check
                && *last == low
                && length == n
                && self.out.get(*end..).is_some_and(|since| since.lines().all(|line| {
                    let Some(instruction) = line.strip_prefix("    ") else { return false }; // a label
                    let (mnemonic, operands) = instruction.split_once(' ').unwrap_or((instruction, ""));
                    let target = operands.split(',').next().unwrap_or_default().trim();
                    !matches!(mnemonic, "call" | "pop" | "xchg") && (matches!(mnemonic, "cmp" | "test" | "push") || (target != low && target != *register))
                }))
            {
                continue;
            }
            let fail = self.new_label();
            self.emit(&format!("cmp {low}, {n}"));
            self.emit(&format!("jae {fail}"));
            self.range_fails.push((fail, *n, at.clone(), Some(low.clone())));
            self.last_check = Some((low, *n, self.out.len()));
        }
    }

    /// The range checks of `e`, if it's an int read from a `static_place` (see `int_operand`).
    fn operand_checks(&mut self, e: &Expr, frame: &Frame) {
        if let Expr::Unary { op: Token::Star, expr } = e
            && let Some((_, _, checks)) = self.static_place(expr, frame)
        {
            self.range_checks(&checks);
        }
    }

    /// The memory operand `[base+index*scale+bytes]`.
    fn memory(base: &str, index: Option<(&str, i64)>, bytes: i64) -> String {
        let mut text = format!("[{base}");
        match index {
            Some((register, 1)) => text.push_str(&format!("+{register}")),
            Some((register, scale)) => text.push_str(&format!("+{register}*{scale}")),
            None => {}
        }
        if bytes != 0 {
            text.push_str(&format!("{bytes:+}"));
        }
        text + "]"
    }

    /// What `*expr` refers to: the type stored there and its memory operand, after the code that
    /// makes the operand's registers hold what they must (rax and r11; a base that needs no code
    /// is used as it is). From `-O1` the operand does the adding: `[rsi+rax*4+1152]`.
    fn place(&mut self, expr: &Expr, frame: &Frame) -> (Ty, String) {
        let fits = |bytes: i64| i32::try_from(bytes).is_ok();
        if self.opt >= Opt::O1 {
            if let Some((stored, at, checks)) = self.static_place(expr, frame) {
                self.range_checks(&checks);
                return (stored, at);
            }
            if let Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } = expr {
                let (lt, rt) = (self.types.of(left), self.types.of(right));
                let size = Self::element_size(&lt);
                if lt.is_ptr() && !rt.is_ptr() {
                    match Self::constant(right) {
                        // a number of elements from an address worked out
                        Some(c) => {
                            if let Some(bytes) = c.checked_mul(size).filter(|b| fits(*b)) {
                                self.expr(left, frame);
                                return (lt.pointee(), Self::memory("rax", None, if *op == Token::Plus { bytes } else { -bytes }));
                            }
                        }
                        // an index: scaled by the operand if its elements are 1, 2, 4 or 8 bytes
                        None if *op == Token::Plus && matches!(size, 1 | 2 | 4 | 8) => {
                            if let Some((base, bytes)) = self.static_base(left, frame).filter(|(_, bytes)| fits(*bytes)) {
                                self.expr(right, frame);
                                return (lt.pointee(), Self::memory(&base, Some(("rax", size)), bytes));
                            }
                            self.operands(left, right, frame); // r11 = the address, rax = the index
                            return (lt.pointee(), Self::memory("r11", Some(("rax", size)), 0));
                        }
                        None => {}
                    }
                }
            }
        }
        let stored = self.address_of_deref(expr, frame);
        (stored, "[rax]".to_string())
    }

    /// Whether working out `e` can change rdx: a call, or a division (its remainder goes there).
    fn uses_rdx(e: &Expr) -> bool {
        match e {
            Expr::Binary { op: Token::IntDiv | Token::Percent | Token::Slash, .. } => true,
            Expr::Binary { left, right, .. } => Self::uses_rdx(left) || Self::uses_rdx(right),
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::At { expr, .. } => Self::uses_rdx(expr),
            Expr::Call { name, args } if name == INDEX && args.len() == 3 => Self::uses_rdx(&args[0]),
            Expr::Call { name, args } if name == NONNULL && args.len() == 2 => Self::uses_rdx(&args[0]),
            Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => false,
            _ => true,
        }
    }

    /// Compute the address `*expr` refers to into rax; returns the type stored there. A base
    /// whose type isn't known points to ints.
    fn address_of_deref(&mut self, expr: &Expr, frame: &Frame) -> Ty {
        match expr {
            Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => {
                let (lt, rt) = (self.types.of(left), self.types.of(right));
                if self.opt >= Opt::O1
                    && !rt.is_ptr()
                    && let Some(c) = Self::constant(right)
                    && let Ok(bytes) = i32::try_from(c * Self::element_size(&lt))
                {
                    // a number of elements: that many bytes on
                    self.expr(left, frame);
                    if bytes != 0 {
                        self.emit(&format!("{} rax, {bytes}", if *op == Token::Plus { "add" } else { "sub" }));
                    }
                    return lt.pointee();
                }
                self.operands(left, right, frame);
                if *op == Token::Plus && rt.is_ptr() && !lt.is_ptr() {
                    // index + pointer
                    self.emit(&format!("imul r11, r11, {}", Self::element_size(&rt)));
                    self.emit("add rax, r11");
                    return rt.pointee();
                }
                self.ptr_add(op, Self::element_size(&lt));
                lt.pointee()
            }
            _ => {
                self.expr(expr, frame);
                self.types.of(expr).pointee()
            }
        }
    }

    /// Stop the program with `error: division by zero at <at>` (see `runtime::DIVISION_BY_ZERO`).
    fn division_by_zero(&mut self, at: &str) {
        let message = self.string_literal(&format!("error: division by zero at {at}\\n"));
        self.emit(&format!("lea rax, [{message}]"));
        self.push("rax");
        self.call_runtime(runtime::DIVISION_BY_ZERO, &[ArgClass::Int]);
    }

    /// Call runtime function `name` with arguments already pushed (see `emit_call`).
    fn call_runtime(&mut self, name: &str, classes: &[ArgClass]) {
        self.runtime.insert(name.into());
        let symbol = self.d.function_symbol(name);
        self.emit_call(&symbol, classes, false, Pushed::Backward);
    }

    fn stmt(&mut self, stmt: &IRNode, frame: &Frame, tail: &str) {
        match stmt {
            IRNode::If { cond, then_branch, else_branch } => {
                let else_label = self.new_label();
                let end_label = self.new_label();
                self.jump_unless(cond, &else_label, false, frame);
                for inner in then_branch {
                    self.stmt(inner, frame, tail);
                }
                self.emit(&format!("jmp {end_label}"));
                self.place_label(&else_label);
                for inner in else_branch.iter().flatten() {
                    self.stmt(inner, frame, tail);
                }
                self.place_label(&end_label);
            }

            IRNode::Loop { cond, body, step } => {
                let top = self.new_label();
                let next = self.new_label();
                let exit = self.new_label();
                self.place_label(&top);
                if let Some(cond) = cond {
                    self.jump_unless(cond, &exit, false, frame);
                }
                // `continue` goes to `next`, `break` to `exit`; `tail` is the function's return
                // label (a `return` in the body leaves the function). The step can `break` too
                // (`do ... while` tests its condition there).
                self.loops.push((next.clone(), exit.clone()));
                for inner in body {
                    self.stmt(inner, frame, tail);
                }
                self.place_label(&next);
                for inner in step {
                    self.stmt(inner, frame, tail);
                }
                self.loops.pop();
                self.emit(&format!("jmp {top}"));
                self.place_label(&exit);
            }

            IRNode::Break(depth) => {
                let exit = self.loops[self.loops.len() - 1 - depth].1.clone();
                self.emit(&format!("jmp {exit}"));
            }

            IRNode::Continue(depth) => {
                let next = self.loops[self.loops.len() - 1 - depth].0.clone();
                self.emit(&format!("jmp {next}"));
            }

            // (re)initialise locals every time the `let` executes
            IRNode::VarDecl(locals) => {
                // (an area, a struct's bytes, is set by the code `lower` makes)
                // (one that's assigned right away isn't set to 0 first: `-O1`)
                let declared: Vec<&crate::frontend::Local> =
                    locals.iter().filter(|l| !matches!(l.ty, Type::Array(..)) && !self.assigned_at_once.contains(&l.name)).collect();
                for local in declared {
                    let at = frame.slot(&local.name).at();
                    let slot = self.qword(&at);
                    let ty = self.var_ty(&local.name, frame);
                    // a number for a float variable becomes a float
                    let number = match &local.init {
                        Some(Literal::Int(i)) => Some(*i as f64),
                        Some(Literal::Char(c)) => Some(f64::from(*c)),
                        Some(Literal::Float(f)) => Some(*f),
                        _ => None,
                    };
                    let float = ty.is_float() || matches!(local.init, Some(Literal::Float(_)));
                    match (&local.init, number) {
                        (_, Some(f)) if ty == Ty::F32 => {
                            let single = self.dword(&at);
                            self.emit(&format!("mov {single}, {}", (f as f32).to_bits()));
                        }
                        (_, Some(f)) if float => {
                            self.emit(&format!("mov rax, {}", f.to_bits() as i64));
                            self.emit(&format!("mov {slot}, rax"));
                        }
                        (Some(Literal::Int(i)), _) => self.set(&at, Self::int(*i)),
                        (Some(Literal::Char(c)), _) => self.emit(&format!("mov {slot}, {c}")),
                        (Some(Literal::String(s)), _) => {
                            let lbl = self.string_literal(s);
                            self.emit(&format!("lea rax, [{lbl}]"));
                            self.emit(&format!("mov {slot}, rax"));
                        }
                        // no value: 0 (0.0 too)
                        _ => self.set(&at, 0),
                    }
                }
            }

            IRNode::Assign { name, value } => {
                let ty = self.var_ty(name, frame);
                let at = frame.slot(name).at();
                if ty.is_float() {
                    self.float(value, frame);
                    self.store_float(&ty, &at);
                } else if let Some(c) = Self::constant(value).filter(|_| self.opt >= Opt::O1 && !ty.is_ptr()) {
                    self.set(&at, c);
                } else if let Some((instr, c)) = self.in_place(name, value, &ty) {
                    let place = self.dword(&at);
                    self.emit(&format!("{instr} {place}, {c}"));
                } else if let Some((instr, other)) = self.in_place_expr(name, value, &ty) {
                    self.expr(other, frame);
                    let place = self.dword(&at);
                    self.emit(&format!("{instr} {place}, eax"));
                } else if let Some(register) = frame.slot(name).register.filter(|_| self.opt >= Opt::O1 && self.simple(value, frame)) {
                    self.expr_into(value, frame, register);
                } else if self.opt >= Opt::O1 && matches!(ty, Ty::Int | Ty::Char) {
                    // an int's 4 bytes are all that's ever read of it
                    self.expr(value, frame);
                    self.drop_sign_extend();
                    let place = self.dword(&at);
                    self.emit(&format!("mov {place}, eax"));
                } else {
                    self.expr(value, frame);
                    let slot = self.qword(&at);
                    self.emit(&format!("mov {slot}, rax"));
                }
            }

            // (`lower` makes these calls)
            IRNode::Eval(Expr::Call { name, args }) => {
                self.unused = true;
                self.call(name, args, frame);
            }
            IRNode::Eval(e) => self.expr(e, frame),

            IRNode::Print { args, newline } => self.print(args, *newline, frame),

            IRNode::Store { dst, value } => {
                // what's stored: `*p = v`, or `p[i] = v` arriving as the address p + i
                let stored = match dst {
                    Expr::Unary { op: Token::Star, expr } => self.types.of(expr).pointee().resolved(),
                    _ => self.types.of(dst).pointee().resolved(),
                };
                let address = match dst {
                    Expr::Unary { op: Token::Star, expr: address } => &**address,
                    // ptr[idx] = ... arrives as ptr + idx
                    _ => dst,
                };
                let sized = |cg: &Self, stored: &Ty, at: &str| {
                    if stored.is_ptr() || *stored == Ty::Float {
                        cg.qword(at)
                    } else if stored.is_byte() {
                        cg.byte(at)
                    } else if stored.is_word() {
                        cg.d.word(at)
                    } else {
                        cg.dword(at)
                    }
                };
                if self.opt >= Opt::O1 && !stored.is_float() {
                    // a number: stored as it is
                    if let Some(c) = Self::constant(value) {
                        let (stored, at) = self.place(address, frame);
                        let c = if stored.is_byte() {
                            c & 255
                        } else if stored.is_word() {
                            c & 65535
                        } else {
                            c
                        };
                        let mem = sized(self, &stored, &at);
                        self.emit(&format!("mov {mem}, {c}"));
                        return;
                    }
                    // a variable or a string, with an address that calls nothing (so nothing can
                    // change the variable meanwhile): the address first, then the value into rdx
                    let direct = matches!(value, Expr::Variable(_) | Expr::Literal(Literal::String(_))) && self.simple(value, frame);
                    if direct && !calls(address) {
                        let (stored, at) = self.place(address, frame);
                        self.expr_into(value, frame, "rdx");
                        let mem = sized(self, &stored, &at);
                        let from = if stored.is_ptr() {
                            "rdx"
                        } else if stored.is_byte() {
                            "dl"
                        } else if stored.is_word() {
                            "dx"
                        } else {
                            "edx"
                        };
                        self.emit(&format!("mov {mem}, {from}"));
                        return;
                    }
                    // any value, to a place that needs no code: stored from rax
                    if self.static_place(address, frame).is_some() {
                        self.expr(value, frame);
                        if !stored.is_ptr() {
                            self.drop_sign_extend();
                        }
                        let (stored, at) = self.place(address, frame);
                        let mem = sized(self, &stored, &at);
                        let from = if stored.is_ptr() {
                            "rax"
                        } else if stored.is_byte() {
                            "al"
                        } else if stored.is_word() {
                            "ax"
                        } else {
                            "eax"
                        };
                        self.emit(&format!("mov {mem}, {from}"));
                        return;
                    }
                    // any value, with an address that leaves rdx alone: the value waits there
                    if !Self::uses_rdx(address) {
                        self.expr(value, frame);
                        if !stored.is_ptr() {
                            self.drop_sign_extend();
                        }
                        self.emit("mov rdx, rax");
                        let (stored, at) = self.place(address, frame);
                        let mem = sized(self, &stored, &at);
                        let from = if stored.is_ptr() {
                            "rdx"
                        } else if stored.is_byte() {
                            "dl"
                        } else if stored.is_word() {
                            "dx"
                        } else {
                            "edx"
                        };
                        self.emit(&format!("mov {mem}, {from}"));
                        return;
                    }
                }
                // value -> rdx (or the double's bits), which waits on the stack while the address
                // is worked out (that can call a function: `a[f()] = v`, an array's index check)
                if stored.is_float() {
                    self.float(value, frame);
                    if stored == Ty::F32 {
                        self.emit("cvtsd2ss xmm0, xmm0");
                        self.emit("movd edx, xmm0");
                    } else {
                        self.emit("movq rdx, xmm0");
                    }
                } else {
                    self.expr(value, frame);
                    self.emit("mov rdx, rax");
                }
                self.push("rdx");
                let stored = match dst {
                    Expr::Unary { op: Token::Star, expr: address } => self.address_of_deref(address, frame),
                    // ptr[idx] = ... arrives as ptr + idx
                    _ => self.address_of_deref(dst, frame),
                };
                self.pop("rdx");
                if stored.is_ptr() || stored == Ty::Float {
                    let mem = self.qword("[rax]");
                    self.emit(&format!("mov {mem}, rdx"));
                } else if stored.is_byte() {
                    let mem = self.byte("[rax]");
                    self.emit(&format!("mov {mem}, dl"));
                } else if stored.is_word() {
                    let mem = self.d.word("[rax]");
                    self.emit(&format!("mov {mem}, dx"));
                } else {
                    let mem = self.dword("[rax]");
                    self.emit(&format!("mov {mem}, edx"));
                }
            }

            IRNode::Call { name, args } => {
                self.unused = true;
                self.call(name, args, frame);
            }

            IRNode::Return(value) => {
                match value {
                    Some(expr) if self.returns_ty.is_float() => {
                        self.float(expr, frame);
                        if self.returns_ty == Ty::F32 {
                            self.round_single();
                        }
                    }
                    Some(expr) => {
                        self.expr(expr, frame);
                        let returns = self.returns.clone();
                        self.narrow(&returns);
                    }
                    None => self.emit("xor eax, eax"),
                }
                if self.frameless && self.depth != 0 {
                    // (without a frame, the function's end doesn't put rsp back)
                    self.emit(&format!("add rsp, {}", 8 * self.depth));
                }
                self.emit(&format!("jmp {tail}"));
            }

            IRNode::Function { .. } => {}
        }
    }

    fn print(&mut self, args: &[PrintArg], newline: bool, frame: &Frame) {
        // a leading string literal is the format; the values are worked out left to right, as a
        // call's arguments are, and pushed, then the format
        let template = match args.first() {
            Some(PrintArg::Literal(Literal::String(t))) => Some(t.as_str()),
            _ => None,
        };
        let values: Vec<Expr> = args[usize::from(template.is_some())..]
            .iter()
            .map(|a| match a {
                PrintArg::Literal(l) => Expr::Literal(l.clone()),
                PrintArg::Variable(v) => Expr::Variable(v.clone()),
                PrintArg::Expr(e) => e.clone(),
            })
            .collect();
        let types: Vec<Ty> = values
            .iter()
            .map(|v| match v {
                Expr::Variable(name) => self.var_ty(name, frame),
                v => self.types.of(v).resolved(),
            })
            .collect();
        let (shown, format) = common::print_plan(template, &types, newline);

        // characters and floats are printed as text: stack for each one's text, below the values
        let room = |how: &Shown| how.text_room() as usize / 8;
        let total: usize = shown.iter().map(room).sum();
        if total > 0 {
            self.emit(&format!("sub rsp, {}", 8 * total));
            self.depth += total;
        }
        let buffers = self.depth; // the depth at which the first buffer is at [rsp]
        let mut next_buffer = 0;

        let mut classes = vec![ArgClass::Int];
        for ((value, how), ty) in values.iter().zip(&shown).zip(&types) {
            let buffer = |cg: &Self| format!("[rsp+{}]", 8 * (cg.depth - buffers + next_buffer));
            let class = match how {
                Shown::FloatText { conversion, precision, flags, width } => {
                    // __sf_float_text(value, single, conversion, precision, flags, width, buffer):
                    // arguments pushed last to first
                    let at = buffer(self);
                    self.emit(&format!("lea rax, {at}"));
                    self.push("rax");
                    for arg in [*width, *flags, *precision, i32::from(*conversion), i32::from(*ty == Ty::F32)] {
                        self.emit(&format!("mov rax, {arg}"));
                        self.push("rax");
                    }
                    self.float(value, frame);
                    self.push_float();
                    let mut classes = vec![ArgClass::Int; 7];
                    classes[0] = ArgClass::Float;
                    self.call_runtime(runtime::FLOAT_TEXT, &classes);
                    ArgClass::Int
                }
                Shown::Char => {
                    self.expr(value, frame);
                    let at = buffer(self);
                    self.emit(&format!("lea r11, {at}"));
                    let labels = [(); 5].map(|_| self.new_label());
                    let d = self.d;
                    for line in common::utf8_encode("eax", "al", "r11", "ecx", "cl", |m| d.byte(m), labels) {
                        match line.strip_suffix(':') {
                            Some(label) => self.place_label(label),
                            None => self.emit(&line),
                        }
                    }
                    self.emit("mov rax, r11");
                    ArgClass::Int
                }
                Shown::Text | Shown::Number => {
                    self.expr(value, frame);
                    ArgClass::Int
                }
            };
            self.push("rax");
            classes.push(class);
            next_buffer += room(how);
        }
        let fmt_lbl = self.string_literal(&format);
        self.emit(&format!("lea rax, [{fmt_lbl}]"));
        self.push("rax");

        let printf = self.d.extern_symbol("printf");
        self.emit_call(&printf, &classes, true, Pushed::FirstLast);
        if total > 0 {
            self.emit(&format!("add rsp, {}", 8 * total));
            self.depth -= total;
        }
    }

    /// Call `name` with `args` (evaluated left to right). An int result is left in rax, a float in
    /// xmm0. Each argument goes as the callee takes it: as a Surf function's parameter is typed,
    /// as a C math function's prototype says (an int becomes a double), else by its own type.
    fn call(&mut self, name: &str, args: &[Expr], frame: &Frame) {
        // (taken before the arguments, whose calls are used)
        let unused = std::mem::take(&mut self.unused);
        // a function's address
        if name == FN_ADDRESS
            && let [Expr::Literal(Literal::String(function))] = args
        {
            if runtime::is_runtime(function) {
                self.runtime.insert(function.clone());
            } else {
                self.called.insert(function.as_str().into());
            }
            // (named only for its code to be made: see `c::Program::join`)
            if !unused {
                self.emit(&format!("lea rax, [{}]", self.d.function_symbol(function)));
            }
            return;
        }
        // a 64-bit number a function gave or was given (see `by_value`), put where it's kept: the call's
        // value is where that is
        if name == "__sf_wide_from_pointer"
            && let [to, value] = args
        {
            self.expr(value, frame);
            self.push("rax");
            self.expr(to, frame);
            self.pop("rcx");
            let at = self.qword("[rax]");
            self.emit(&format!("mov {at}, rcx"));
            return;
        }
        // a call through a function value: the code whose address is where the first argument
        // points, called with every argument (see `lower::CALL`)
        let through = match args.first() {
            Some(Expr::Sizeof(result)) if name == CALL => Some(Ty::from_declared(result)),
            _ => None,
        };
        // (the code at an address, called with the others: see `lower::CALL_CODE`; it's worked out after them)
        let last: Vec<Expr>;
        let by_address = name == CALL_CODE;
        let through = match args.first() {
            Some(Expr::Sizeof(result)) if by_address => Some(Ty::from_declared(result)),
            _ => through,
        };
        let (name, args) = if by_address {
            last = args[2..].iter().chain(&args[1..2]).cloned().collect();
            ("", &last[..])
        } else if through.is_some() {
            ("", &args[1..])
        } else {
            (name, args)
        };
        // a few bytes zeroed or copied (`-O1`): done here, up to 8 bytes at a time, in place of the
        // call (which may use rax, rcx and r11 as any call may)
        if self.opt >= Opt::O1
            && (name == ZERO || name == COPY)
            && let Some(Expr::Literal(Literal::Int(n))) = args.last()
            && (1..=32).contains(n)
        {
            // (offset, bytes) of each piece
            let mut pieces = Vec::new();
            let mut at = 0;
            for size in [8, 4, 2, 1] {
                while n - at >= size {
                    pieces.push((at, size));
                    at += size;
                }
            }
            let sized = |cg: &Self, mem: &str, size: i64| match size {
                8 => cg.qword(mem),
                4 => cg.dword(mem),
                2 => cg.d.word(mem),
                _ => cg.byte(mem),
            };
            let part = |register: &str, size: i64| common::sized_register(register, size as u32).unwrap_or_default();
            // (only where it's shorter than the call: one or two moves)
            if pieces.len() > 2 {
                // the call
            } else if name == ZERO && args.len() == 2 {
                // where: a place that needs no code, or the address worked out (the call's value)
                let (base, from) = match self.static_base(&args[0], frame).filter(|(_, bytes)| unused && i32::try_from(*bytes + 32).is_ok()) {
                    Some(place) => place,
                    None => {
                        self.expr(&args[0], frame);
                        ("rax".to_string(), 0)
                    }
                };
                if *n > 8 {
                    self.emit("xor r11d, r11d");
                }
                for (offset, size) in pieces {
                    let mem = sized(self, &Self::memory(&base, None, from + offset), size);
                    let zero = if *n > 8 { part("r11", size) } else { "0".to_string() };
                    self.emit(&format!("mov {mem}, {zero}"));
                }
                return;
            } else if name == COPY && args.len() == 3 && !(calls(&args[0]) && calls(&args[1])) {
                self.operands(&args[0], &args[1], frame); // r11 = to, rax = from
                for (offset, size) in pieces {
                    let (from, to) = (sized(self, &Self::memory("rax", None, offset), size), sized(self, &Self::memory("r11", None, offset), size));
                    self.emit(&format!("mov {}, {from}", part("rcx", size)));
                    self.emit(&format!("mov {to}, {}", part("rcx", size)));
                }
                if !unused {
                    self.emit("mov rax, r11"); // the call's value: where it copied to
                }
                return;
            }
        }
        // a pointer checked not to be null (`-O1`): tested here, and the error left for after the
        // function (see `range_errors`)
        if self.opt >= Opt::O1
            && name == NONNULL
            && let [pointer, Expr::Literal(Literal::String(at))] = args
        {
            let fail = self.new_label();
            // (a variable kept in a register, and only checked: tested where it is)
            let kept = match pointer {
                Expr::Variable(v) if unused => frame.slot(v).register,
                _ => None,
            };
            match kept {
                Some(register) => self.emit(&format!("test {register}, {register}")),
                None => {
                    self.expr(pointer, frame);
                    self.emit("test rax, rax");
                }
            }
            self.emit(&format!("jz {fail}"));
            self.null_fails.push((fail, at.to_string()));
            return;
        }
        // an index checked to be in range (`-O1`): compared here, and the error left for after
        // the function (see `range_errors`); unsigned, so a negative index fails too
        if self.opt >= Opt::O1
            && name == INDEX
            && let [index, len, Expr::Literal(Literal::String(at))] = args
            && let Some(n) = Self::constant(len)
        {
            self.expr(index, frame);
            let fail = self.new_label();
            // (an index in range is the same number in eax and rax, sign-extended or not)
            if self.sign_extends_fresh_eax() {
                self.drop_sign_extend();
                self.emit(&format!("cmp eax, {n}"));
            } else {
                self.emit(&format!("cmp rax, {n}"));
            }
            self.emit(&format!("jae {fail}"));
            self.range_fails.push((fail, n, at.to_string(), None));
            return;
        }
        // a function the runtime stands in for (see runtime::replacement), or a built-in that
        // depends on its arguments' type (abs, min, max)
        let user = self.functions.contains_key(name) && !runtime::is_runtime(name);
        let name = match runtime::stand_in(name, self.d.target) {
            Some(stand_in) if !user => stand_in,
            _ if runtime::typed_builtin(name) && !user => {
                let call = Expr::Call { name: name.into(), args: args.to_vec() };
                runtime::typed_builtin_for(name, self.types.of(&call).resolved().is_float())
            }
            _ => name,
        };
        let params = self.types.param_types(name);
        let signature = c_double_function(name);
        let classes: Vec<ArgClass> = args
            .iter()
            .enumerate()
            .map(|(i, arg)| {
                let float = match (&params, signature) {
                    (Some(params), _) => params.get(i).is_some_and(Ty::is_float),
                    (None, Some(signature)) => signature.as_bytes().get(i) == Some(&b'd'),
                    _ => self.types.of(arg).resolved().is_float(),
                };
                if float { ArgClass::Float } else { ArgClass::Int }
            })
            .collect();
        let windows = self.d.target.os == Os::Windows;
        let registers: &[&str] = if windows { &WIN_ARGS } else { &SYSV_ARGS };
        // `-O1`, ints that all go in registers: the arguments that need working out are, left to
        // right as always, and wait on the stack; then they're popped into their registers, and the
        // simple ones (numbers, addresses, variables) are loaded straight into theirs. A simple
        // one that a call among the others could change (it's read from memory) is worked out in
        // its turn like them.
        let in_registers = self.opt >= Opt::O1 && !by_address && args.len() <= registers.len() && classes.iter().all(|c| *c == ArgClass::Int);
        let any_calls = args.iter().any(|a| !self.simple(a, frame) && calls(a));
        let late: Vec<bool> =
            args.iter().map(|a| in_registers && self.simple(a, frame) && (!any_calls || self.unchanged_by_calls(a, frame))).collect();
        let direct = late.contains(&true);
        if direct {
            for (arg, _) in args.iter().zip(&late).filter(|(_, late)| !**late) {
                self.expr(arg, frame);
                self.push("rax");
            }
            // (the last one pushed is on top)
            let pushed: Vec<&str> = registers.iter().zip(&late).filter(|(_, late)| !**late).map(|(register, _)| *register).collect();
            for register in pushed.into_iter().rev() {
                self.pop(register);
            }
            for ((arg, register), _) in args.iter().zip(registers).zip(&late).filter(|(_, late)| **late) {
                self.expr_into(arg, frame, register);
            }
        } else {
            for (arg, class) in args.iter().zip(&classes) {
                match class {
                    ArgClass::Float => {
                        self.float(arg, frame);
                        self.push_float();
                    }
                    ArgClass::Int => {
                        self.expr(arg, frame);
                        self.push("rax");
                    }
                }
            }
        }
        let surf = common::is_surfs(self.functions, name);
        if runtime::is_runtime(name) {
            self.runtime.insert(name.into());
        } else if surf {
            self.called.insert(name.into());
        }
        let target = if by_address {
            BY_ADDRESS.to_string()
        } else if through.is_some() {
            self.d.qword(&format!("[{}]", registers[0]))
        } else if surf {
            self.d.function_symbol(name)
        } else {
            self.d.called(common::c_function(name, self.d.target))
        };
        // C functions may be variadic (printf): floats go in both registers on Windows
        if direct {
            self.emit_register_call(&target, !surf);
        } else {
            self.emit_call(&target, &classes, !surf, Pushed::Forward);
        }

        // C functions returning int leave the upper half of rax undefined (`-O1`: unless the result
        // isn't used)
        // (and so do the functions made the second way: see `lir`)
        let result = through.unwrap_or_else(|| self.types.returns(name)).resolved();
        if (!surf || self.lir.contains(name)) && !result.is_ptr() && !result.is_float() && !(unused && self.opt >= Opt::O1) {
            self.sign_extend();
        }
    }

    /// Emit a call whose arguments (ints) are in their registers already.
    fn emit_register_call(&mut self, symbol: &str, variadic: bool) {
        let windows = self.d.target.os == Os::Windows;
        // Windows: the 32-byte shadow space (the frame's own, if nothing is pushed); rsp 16-byte
        // aligned
        let frame_shadow = windows && self.shadow && self.depth == 0;
        self.shadow_used |= frame_shadow;
        let mut area = if windows && !frame_shadow { 4 } else { 0 };
        if (self.depth + area) % 2 == 1 {
            area += 1;
        }
        if area > 0 {
            self.emit(&format!("sub rsp, {}", 8 * area));
            self.depth += area;
        }
        if variadic && !windows {
            self.emit("mov eax, 0"); // no float arguments
        }
        self.emit(&format!("call {symbol}"));
        if area > 0 {
            self.emit(&format!("add rsp, {}", 8 * area));
            self.depth -= area;
        }
    }

    /// Emit a call whose arguments were pushed (in the order `pushed` says), and pop them.
    fn emit_call(&mut self, symbol: &str, classes: &[ArgClass], variadic: bool, pushed: Pushed) {
        let n = classes.len();
        // (the last one is where the code is)
        let classes = if symbol == BY_ADDRESS { &classes[..n - 1] } else { classes };
        let place = |i: usize| pushed.place(i, n);
        let windows = self.d.target.os == Os::Windows;

        // where each argument goes: (argument, register, is_float) or the outgoing stack
        let mut registers: Vec<(usize, String, bool)> = Vec::new();
        let mut stack_args: Vec<usize> = Vec::new();
        let mut vector_regs = 0;
        if windows {
            for (i, class) in classes.iter().enumerate() {
                if i < WIN_ARGS.len() {
                    if *class == ArgClass::Float {
                        registers.push((i, format!("xmm{i}"), true));
                        if variadic {
                            registers.push((i, WIN_ARGS[i].to_string(), false)); // varargs: both copies
                        }
                    } else {
                        registers.push((i, WIN_ARGS[i].to_string(), false));
                    }
                } else {
                    stack_args.push(i);
                }
            }
        } else {
            let mut gp = 0;
            for (i, class) in classes.iter().enumerate() {
                match class {
                    ArgClass::Int if gp < SYSV_ARGS.len() => {
                        registers.push((i, SYSV_ARGS[gp].to_string(), false));
                        gp += 1;
                    }
                    ArgClass::Float if vector_regs < 8 => {
                        registers.push((i, format!("xmm{vector_regs}"), true));
                        vector_regs += 1;
                    }
                    _ => stack_args.push(i),
                }
            }
        }

        if symbol == BY_ADDRESS {
            registers.push((n - 1, BY_ADDRESS.to_string(), false));
        }

        // `-O1`, nothing pushed but the arguments, all going in registers: each popped into its
        // register (from the one on top), which leaves rsp where the frame ends: aligned, with the
        // frame's shadow space for the callee on Windows
        if self.opt >= Opt::O1 && self.depth == n && stack_args.is_empty() && (self.shadow || !windows) {
            self.shadow_used |= windows;
            // (from the one on top)
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by_key(|&i| place(i));
            for i in order {
                let targets: Vec<&(usize, String, bool)> = registers.iter().filter(|r| r.0 == i).collect();
                match targets[..] {
                    [(_, reg, false)] => self.pop(reg),
                    _ => {
                        self.pop("rax");
                        for (_, reg, float) in targets {
                            self.emit(&format!("{} {reg}, rax", if *float { "movq" } else { "mov" }));
                        }
                    }
                }
            }
            if variadic && !windows {
                self.emit(&format!("mov eax, {vector_regs}"));
            }
            self.emit(&format!("call {symbol}"));
            return;
        }

        // outgoing area (Windows: 32-byte shadow space first), keeping rsp 16-byte aligned
        let shadow = if windows { 4 } else { 0 };
        let mut area = shadow + stack_args.len();
        if (self.depth + area) % 2 == 1 {
            area += 1;
        }
        if area > 0 {
            self.emit(&format!("sub rsp, {}", 8 * area));
            self.depth += area;
        }
        let base = 8 * area;
        for (j, i) in stack_args.iter().enumerate() {
            let from = self.qword(&format!("[rsp+{}]", base + 8 * place(*i)));
            let to = self.qword(&format!("[rsp+{}]", 8 * (shadow + j)));
            self.emit(&format!("mov rax, {from}"));
            self.emit(&format!("mov {to}, rax"));
        }
        for (i, reg, float) in &registers {
            let from = self.qword(&format!("[rsp+{}]", base + 8 * place(*i)));
            if *float {
                self.emit(&format!("movq {reg}, {from}"));
            } else {
                self.emit(&format!("mov {reg}, {from}"));
            }
        }
        if variadic && !windows {
            self.emit(&format!("mov eax, {vector_regs}"));
        }
        self.emit(&format!("call {symbol}"));
        self.emit(&format!("add rsp, {}", base + 8 * n));
        self.depth -= area + n;
    }

    /// Evaluate the float `expr` into xmm0, as a double (an int is converted).
    fn float(&mut self, expr: &Expr, frame: &Frame) {
        let kept = self.types.keep_row(expr);
        self.float_value(expr, frame);
        if kept {
            self.types.forget_row();
        }
    }

    fn float_value(&mut self, expr: &Expr, frame: &Frame) {
        let ty = self.types.of(expr).resolved();
        if !ty.is_float() {
            self.expr(expr, frame);
            self.emit("cvtsi2sd xmm0, eax");
            return;
        }
        match expr {
            Expr::Literal(Literal::Float(f)) => {
                self.emit(&format!("mov rax, {}", f.to_bits() as i64));
                self.emit("movq xmm0, rax");
            }
            Expr::Variable(name) => {
                let ty = self.var_ty(name, frame);
                self.load_float(&ty, &frame.slot(name).at());
            }
            Expr::Unary { op: Token::Minus, expr } => {
                // flip the sign bit: -0.0 is the negative of 0.0
                self.float(expr, frame);
                self.emit("movq rax, xmm0");
                self.emit("btc rax, 63");
                self.emit("movq xmm0, rax");
            }
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => self.float_binary(left, op, right, Some(at), frame),
                other => self.float(other, frame),
            },
            Expr::Binary { left, op, right } => self.float_binary(left, op, right, None, frame),
            Expr::Ternary { cond, then, otherwise } => {
                let (other, end) = (self.new_label(), self.new_label());
                self.truth(cond, frame);
                self.emit("cmp rax, 0");
                self.emit(&format!("je {other}"));
                self.float(then, frame);
                self.emit(&format!("jmp {end}"));
                self.place_label(&other);
                self.float(otherwise, frame);
                self.place_label(&end);
            }
            Expr::Call { name, args } => self.call(name, args, frame),
            Expr::Cast { expr, ty } => {
                self.float(expr, frame);
                if *ty == Type::F32 {
                    self.round_single();
                }
            }
            Expr::Unary { op: Token::Star, expr } => {
                let (loaded, at) = self.place(expr, frame);
                self.load_float(&loaded, &at);
            }
            _ => panic!("Unsupported float expression for x64 generation: {:?}", expr),
        }
    }

    /// xmm0 = `left op right` for `+ - * / %` with a float side (or `/`, which divides exactly).
    /// `at` is where a division is written, for the error when it divides by zero.
    fn float_binary(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&Name>, frame: &Frame) {
        self.float_operands(left, right, frame);
        if let (Some(at), Token::Slash | Token::Percent) = (at, op) {
            let fine = self.new_label();
            self.emit("xorpd xmm2, xmm2");
            self.emit("ucomisd xmm1, xmm2");
            self.emit(&format!("jne {fine}"));
            self.emit(&format!("jp {fine}"));
            self.division_by_zero(at);
            self.place_label(&fine);
        }
        match op {
            Token::Plus => self.emit("addsd xmm0, xmm1"),
            Token::Minus => self.emit("subsd xmm0, xmm1"),
            Token::Star => self.emit("mulsd xmm0, xmm1"),
            Token::Slash => self.emit("divsd xmm0, xmm1"),
            Token::Percent => {
                // C's fmod: the remainder has the sign of the left side
                self.emit("movq rax, xmm1");
                self.push("rax");
                self.push_float();
                if !self.c_functions.iter().any(|f| f == "fmod") {
                    self.c_functions.push("fmod".to_string());
                }
                let fmod = self.d.extern_symbol("fmod");
                self.emit_call(&fmod, &[ArgClass::Float, ArgClass::Float], false, Pushed::Backward);
            }
            _ => unreachable!("not a float operator: {op:?}"),
        }
        if self.types.of(&Expr::Binary { left: Part::new(left.clone()), op: op.clone(), right: Part::new(right.clone()) }) == Ty::F32 {
            self.round_single();
        }
    }

    /// Evaluate `expr` into rax. A float is truncated to an int (`int(x)`, `x as int`).
    fn expr(&mut self, expr: &Expr, frame: &Frame) {
        // (what each part of a long row of operators gives is worked out once: see `Types::keep_row`)
        let kept = self.types.keep_row(expr);
        self.value(expr, frame);
        if kept {
            self.types.forget_row();
        }
    }

    fn value(&mut self, expr: &Expr, frame: &Frame) {
        if self.types.of(expr).resolved().is_float() {
            self.float(expr, frame);
            self.emit("cvttsd2si eax, xmm0");
            self.sign_extend();
            return;
        }
        match expr {
            Expr::Literal(Literal::Int(i)) => self.emit(&format!("mov rax, {}", Self::int(*i))),
            Expr::Literal(Literal::String(s)) => {
                let lbl = self.string_literal(s);
                self.emit(&format!("lea rax, [{lbl}]"));
            }
            Expr::Literal(Literal::Char(c)) => self.emit(&format!("mov rax, {c}")),
            Expr::Variable(name) => self.load_var(name, frame),
            Expr::Cast { expr, ty } => {
                let from = self.types.of(expr);
                self.expr(expr, frame);
                if from.is_ptr() && !matches!(ty, Type::Pointer(_) | Type::String) {
                    self.sign_extend(); // a pointer as an int: its low 32 bits
                }
                self.narrow(ty);
            }
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => self.binary(left, op, right, Some(at), frame),
                other => self.expr(other, frame),
            },
            Expr::Unary { op: Token::Minus, expr } => {
                self.expr(expr, frame);
                self.emit("neg eax");
                self.sign_extend();
            }
            Expr::Unary { op: Token::Bang, expr } => {
                self.truth(expr, frame);
                self.emit("cmp rax, 0");
                self.emit("mov eax, 0");
                self.emit("sete al");
            }
            Expr::Unary { op: Token::Tilde, expr } => {
                self.expr(expr, frame);
                self.emit("not eax");
                self.sign_extend();
            }
            Expr::Binary { left, op: op @ (Token::AndAnd | Token::OrOr), right } => self.logical(left, op, right, frame),
            Expr::Ternary { cond, then, otherwise } => {
                let (other, end) = (self.new_label(), self.new_label());
                self.jump_unless(cond, &other, false, frame);
                self.expr(then, frame);
                self.emit(&format!("jmp {end}"));
                self.place_label(&other);
                self.expr(otherwise, frame);
                self.place_label(&end);
            }
            Expr::Chain { operands, ops } => self.chain(operands, ops, frame),
            Expr::Binary { left, op, right } => self.binary(left, op, right, None, frame),
            Expr::Unary { op: Token::Star, expr } => {
                let (loaded, at) = self.place(expr, frame);
                self.load_at(&loaded, &at);
            }
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                Expr::Variable(var) => {
                    let at = frame.slot(var).at();
                    self.emit(&format!("lea rax, {at}"));
                }
                // &*p and &*(p ± i): the address itself
                Expr::Unary { op: Token::Star, expr: inner } => {
                    self.address_of_deref(inner, frame);
                }
                _ => panic!("Unsupported unary & expression: {:?}", expr),
            },
            Expr::Call { name, args } => self.call(name, args, frame),
            Expr::Sizeof(t) => {
                let size = common::type_size(t, self.d.target.pointer_size() as i64);
                self.emit(&format!("mov rax, {size}"));
            }
            _ => panic!("Unsupported expression type for x64 generation: {:?}", expr),
        }
    }

    /// rax = `left op right` on ints and pointers; comparisons with a float side compare floats.
    /// `at` is where a division is written, for the error when it divides by zero.
    fn binary(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&Name>, frame: &Frame) {
        let (lt, rt) = (self.types.of(left).resolved(), self.types.of(right).resolved());
        if lt.is_float() || rt.is_float() {
            self.float_operands(left, right, frame);
            self.compare_floats(op);
            return;
        }
        // dividing by a number that isn't 0 or -1 needs neither check (`-O1`)
        if self.opt >= Opt::O1
            && matches!(op, Token::IntDiv | Token::Percent)
            && let Some(c) = Self::constant(right).filter(|c| *c != 0 && *c != -1)
        {
            self.expr(left, frame);
            self.emit(&format!("mov ecx, {c}"));
            self.emit("cdq");
            self.emit("idiv ecx"); // eax = quotient (toward zero), edx = remainder
            if *op == Token::Percent {
                self.emit("mov eax, edx");
            }
            self.sign_extend();
            return;
        }
        if self.opt >= Opt::O1 && !matches!(op, Token::IntDiv | Token::Percent) {
            if let Some(c) = Self::constant(right)
                && self.binary_constant(left, op, c, frame)
            {
                return;
            }
            // `2 * x` is `x * 2`, `5 < x` is `x > 5`
            if let Some(c) = Self::constant(left)
                && !rt.is_ptr()
                && let Some(swapped) = swapped(op)
                && self.binary_constant(right, &swapped, c, frame)
            {
                return;
            }
            // `e op y` with `y` a variable: y's place in the instruction
            if Self::constant(right).is_none()
                && let Some(operand) = self.int_operand(right, frame)
                && self.binary_operand(left, op, &operand, right, frame)
            {
                return;
            }
            // `y op e` (+, *, &, |, ^) with `y` a variable: `e` first (it calls nothing that could
            // change y), then y's place in the instruction
            if Self::constant(left).is_none()
                && matches!(op, Token::Plus | Token::Star | Token::Ampersand | Token::Pipe | Token::Caret)
                && !calls(right)
                && let Some(operand) = self.int_operand(left, frame)
                && self.binary_operand(right, op, &operand, left, frame)
            {
                return;
            }
        }
        self.operands(left, right, frame); // r11 = left, rax = right

        match op {
            // pointer ± int: scale the int by the pointed-to size
            Token::Plus | Token::Minus if lt.is_ptr() && !rt.is_ptr() => self.ptr_add(op, Self::element_size(&lt)),
            // int + pointer
            Token::Plus if rt.is_ptr() && !lt.is_ptr() => {
                self.emit(&format!("imul r11, r11, {}", Self::element_size(&rt)));
                self.emit("add rax, r11");
            }
            // pointer - pointer: the number of elements between them
            Token::Minus if lt.is_ptr() && rt.is_ptr() => {
                self.emit("sub r11, rax");
                self.emit("mov rax, r11");
                // (an exact multiple of the size: shift, then multiply by the inverse of the odd part)
                let (shift, inverse) = common::exact_division(Self::element_size(&lt));
                if shift > 0 {
                    self.emit(&format!("sar rax, {shift}"));
                }
                if inverse != 1 {
                    self.emit(&format!("mov r11, {}", inverse as i64));
                    self.emit("imul rax, r11");
                }
                self.sign_extend();
            }
            // (the type checker rejects pointer + pointer and int - pointer)
            Token::Plus if lt.is_ptr() => self.emit("add rax, r11"),
            Token::Minus if rt.is_ptr() => {
                self.emit("sub r11, rax");
                self.emit("mov rax, r11");
            }
            // ints: 32-bit arithmetic, sign-extended
            Token::Plus => {
                self.emit("add eax, r11d");
                self.sign_extend();
            }
            Token::Minus => {
                self.emit("sub r11d, eax");
                self.emit("mov eax, r11d");
                self.sign_extend();
            }
            Token::Star => {
                self.emit("imul eax, r11d");
                self.sign_extend();
            }
            Token::IntDiv | Token::Percent => {
                let (normal, done) = (self.new_label(), self.new_label());
                self.emit("mov ecx, eax"); // divisor
                if let Some(at) = at {
                    self.emit("test ecx, ecx");
                    if self.opt >= Opt::O1 {
                        // (the error is left for after the function: see `range_errors`)
                        let fail = self.new_label();
                        self.emit(&format!("jz {fail}"));
                        self.zero_fails.push((fail, at.to_string()));
                    } else {
                        let fine = self.new_label();
                        self.emit(&format!("jnz {fine}"));
                        self.division_by_zero(at);
                        self.place_label(&fine);
                    }
                }
                // dividing by -1 negates (wrapping, as in Java and Go: idiv would trap on the
                // smallest int)
                self.emit("cmp ecx, -1");
                self.emit(&format!("jne {normal}"));
                if *op == Token::Percent {
                    self.emit("xor eax, eax");
                } else {
                    self.emit("mov eax, r11d");
                    self.emit("neg eax");
                }
                self.emit(&format!("jmp {done}"));
                self.place_label(&normal);
                self.emit("mov eax, r11d"); // dividend
                self.emit("cdq");
                self.emit("idiv ecx"); // eax = quotient (toward zero), edx = remainder
                if *op == Token::Percent {
                    self.emit("mov eax, edx");
                }
                self.place_label(&done);
                self.sign_extend();
            }
            Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual => {
                if self.opt >= Opt::O1 && !lt.is_ptr() && !rt.is_ptr() {
                    self.drop_sign_extend();
                    self.emit("cmp r11d, eax");
                } else {
                    self.emit("cmp r11, rax");
                }
                self.emit("mov eax, 0");
                self.emit(common::set_if(op));
            }
            Token::Ampersand => self.emit("and rax, r11"),
            Token::Pipe => self.emit("or rax, r11"),
            Token::Caret => self.emit("xor rax, r11"),
            Token::Shl | Token::Shr => {
                self.emit("mov ecx, eax"); // the count
                self.emit("mov eax, r11d");
                self.emit(if *op == Token::Shl { "shl eax, cl" } else { "sar eax, cl" });
                self.sign_extend();
            }
            _ => unreachable!("Unsupported operator generation: {:?}", op),
        }
    }
}
