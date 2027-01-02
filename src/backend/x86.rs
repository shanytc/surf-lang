//! 32-bit x86 code generator (windows-x86, linux-x86), shared by the MASM, NASM and FASM backends.
//!
//! It walks the IR and decides which instructions to emit; everything assembler- and
//! OS-specific (operand syntax, directives, symbol names, object format) goes through
//! `Dialect`, so every backend gets each feature and fix at the same time.
//!
//! Floats use the x87 FPU (MASM32's assembler has no SSE2), set to 53-bit precision so results
//! match the 64-bit targets' SSE2 and C's doubles: a float expression leaves its value in st(0),
//! and every other float waits on the CPU stack, so the FPU stack is empty at every call, as C
//! requires. Floats are returned in st(0), as C does. Operands come from memory, so no x87
//! register is ever named (MASM and NASM write those differently).
//!
//! At `-O2` a function's two most used int and pointer variables live in esi and edi instead of
//! their slots (see `Frame::registers`); it keeps their caller's values in its frame while it runs.

use crate::backend::common::{self, Functions, Shown, VarKind};
use crate::backend::dialect::Dialect;
use crate::backend::{Cpu, Opt};
use crate::frontend::names::Name;
use crate::frontend::lower::{CALL, COPY, FN_ADDRESS, INDEX, NONNULL, ZERO};
use crate::frontend::runtime::{self, OUT_OF_RANGE_AT};
use crate::frontend::types::{c_double_function, Ty, Types};
use crate::frontend::{Expr, IRNode, Literal, Part, PrintArg, Token, Type};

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

/// Whether working out `e` does something that can be seen: calls a function, or checks a value
/// (an index, a pointer, a divisor), which stops the program when it fails.
fn acts(e: &Expr) -> bool {
    match e {
        Expr::Call { name, .. } if name == FN_ADDRESS => false,
        Expr::Call { .. } | Expr::Method { .. } | Expr::At { .. } | Expr::StructLit { .. } | Expr::ArrayLit { .. } => true,
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::Field { base: expr, .. } | Expr::Bounds { index: expr, .. } => acts(expr),
        Expr::Binary { left, right, .. } => acts(left) || acts(right),
        Expr::Ternary { cond, then, otherwise } => acts(cond) || acts(then) || acts(otherwise),
        Expr::Chain { operands, .. } => operands.iter().any(acts),
        Expr::Bind { .. } | Expr::Variant { .. } => unreachable!("`lower` leaves no binds"),
        Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => false,
    }
}

/// The callee-saved registers variables can live in (`-O2`); ebx is the code's scratch register.
const FREE_REGISTERS: [&str; 2] = ["esi", "edi"];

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
use crate::shared::VAR_NAME_EXTENSION;
use crate::fast::HashMap;
use std::collections::BTreeSet;

/// The FPU control word Surf programs run with: round to nearest, 53-bit (double) precision,
/// exceptions masked (Windows' default; Linux starts with 64-bit precision).
const FPU_CONTROL: u32 = 0x27F;

#[derive(Debug, Clone)]
struct Slot {
    offset: i32, // relative to EBP: params are positive, locals negative
    kind: VarKind,
    /// a global variable's symbol (its place is in the data section, not the frame)
    global: Option<String>,
    /// the callee-saved register (esi, edi) the variable lives in instead (`-O2`)
    register: Option<&'static str>,
}

impl Slot {
    fn local(offset: i32, kind: VarKind) -> Slot {
        Slot { offset, kind, global: None, register: None }
    }

    /// memory operand for this slot, e.g. `[ebp-4]`; `extra` addresses inside the slot. A
    /// variable in a register is that register (`dword` keeps it as it is).
    fn at(&self, extra: i32) -> String {
        if let Some(register) = self.register {
            return register.to_string();
        }
        if let Some(symbol) = &self.global {
            return if extra == 0 { format!("[{symbol}]") } else { format!("[{symbol}+{extra}]") };
        }
        let off = self.offset + extra;
        if off < 0 { format!("[ebp-{}]", -off) } else { format!("[ebp+{}]", off) }
    }
}

/// Stack frame layout of one function.
///
/// ```text
/// [ebp+12]  param 1 (a float takes 8 bytes)
/// [ebp+8]   param 0
/// [ebp+4]   return address
/// [ebp]     saved ebp
/// [ebp-4]   saved ebx (callee-saved in every 32-bit C ABI; the code uses it as a scratch register)
/// [ebp-8]   local 0 (a `float` takes 8 bytes)
/// ...
/// ```
/// The frame is padded so the stack is 16-byte aligned in the body, as 32-bit Linux requires at
/// every call (Windows only needs 4).
struct Frame {
    slots: HashMap<Name, Slot>,
    size: u32,
    /// `f32` parameters, which arrive as doubles and are made 4-byte on entry
    singles: Vec<Slot>,
    /// the callee-saved registers variables live in, and where their caller's values are kept
    saves: Vec<(&'static str, Slot)>,
    /// parameters that live in registers: (register, where it's passed), loaded on entry
    loads: Vec<(&'static str, String)>,
    /// the variables whose address is taken (`&x`): the only ones of its own that a function
    /// called can change
    pointed: crate::fast::HashSet<Name>,
}

impl Frame {
    fn new(func_name: &str, params: &[(Name, Type)], body: &[IRNode], types: &Types, globals: &[common::Global], opt: Opt) -> Frame {
        let mut slots: HashMap<Name, Slot> = globals
            .iter()
            .map(|g| (g.name.as_str().into(), Slot { offset: 0, kind: g.kind, global: Some(g.symbol.clone()), register: None }))
            .collect();
        let mut singles = Vec::new();
        let mut loads = Vec::new();
        // `-O2`: the two most used ints, characters and pointers live in esi and edi
        let chosen = if opt >= Opt::O2 { Self::registers(func_name, params, body, types) } else { HashMap::default() };

        // cdecl: caller pushes args right-to-left, so param i lives above param i - 1
        let mut offset = 8;
        for (param, ty) in params {
            let name = format!("{func_name}_{param}{VAR_NAME_EXTENSION}");
            let mut slot = Slot::local(offset, VarKind::of(ty, None));
            if let Some(register) = chosen.get(name.as_str()) {
                loads.push((*register, slot.at(0)));
                slot.register = Some(*register);
            }
            let ty = types.var(&name).resolved();
            if ty == Ty::F32 {
                singles.push(slot.clone());
            }
            offset += if ty.is_float() { 8 } else { 4 };
            slots.insert(name.into(), slot);
        }

        // every `let` anywhere in the body gets its own slot below the saved ebx
        let mut size: u32 = 4;
        for (name, kind, area) in common::locals(body) {
            if let Some(register) = chosen.get(&name) {
                slots.insert(name, Slot { register: Some(*register), ..Slot::local(0, kind) });
                continue;
            }
            let float = kind == VarKind::Float || types.var(&name).resolved() == Ty::Float;
            // an area (a struct's bytes) takes whole 4-byte slots
            size += match area {
                Some(bytes) => (bytes.max(1) as u32).div_ceil(4) * 4,
                None if float => 8,
                None => 4,
            };
            slots.insert(name, Slot::local(-(size as i32), kind));
        }
        // the registers' values for the caller, kept while the function runs
        let mut saves = Vec::new();
        for register in FREE_REGISTERS.iter().filter(|r| chosen.values().any(|c| c == *r)) {
            size += 4;
            saves.push((*register, Slot::local(-(size as i32), VarKind::Int)));
        }

        Frame { slots, size, singles, saves, loads, pointed: common::pointed(body) }
    }

    /// Which variables of the function live in esi and edi (`-O2`): the most used (see
    /// `common::register_candidates`) of its parameters and locals that are ints, characters or
    /// pointers (not floats, bytes (esi and edi have no byte part), nor a struct's or array's bytes).
    fn registers(func_name: &str, params: &[(Name, Type)], body: &[IRNode], types: &Types) -> HashMap<Name, &'static str> {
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
                eligible.contains(name) && !ty.is_float() && !ty.is_byte() && !ty.is_word() && !matches!(ty, Ty::Array(..) | Ty::Struct(_) | Ty::View(_))
            })
            .zip(FREE_REGISTERS.iter().copied())
            .collect()
    }

    fn slot(&self, name: &str) -> Slot {
        self.slots
            .get(name)
            .unwrap_or_else(|| panic!("Variable '{}' not found in declarations", name))
            .clone()
    }
}

/// Generate a complete assembly file in `dialect`; returns (source, libraries to link).
/// `types` are the program's as written, worked out before it was optimized (optimizing changes
/// no type, even when it leaves out the statement that gave a variable its type).
pub fn generate(
    nodes:     &[IRNode],
    functions: &Functions,
    dialect:   Dialect,
    opt:       Opt,
    cpu:       Cpu,
    types:     &Types,
) -> (String, Vec<String>) {

    // code first: codegen interns every literal it uses, so the data section is complete afterwards
    let mut cg = CodeGen {
        opt,
        cpu: cpu.max(Cpu::Sse2),
        d: dialect,
        functions,
        types,
        range_fails: Vec::new(),
        null_fails: Vec::new(),
        last_check: None,
        assigned_at_once: Default::default(),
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
        globals: common::globals(nodes, dialect),
    };

    // (a program built for more than SSE2 checks the CPU as it starts, as on 64-bit targets: see
    // common::CPU_CHECK)
    let check_cpu = cpu > Cpu::Sse2 && functions.contains_key("main");
    if check_cpu {
        cg.runtime.insert(runtime::CPU_MISSING.into());
    }
    // (the shared runtime is the runtime's functions themselves: its program's only name them)
    if dialect.shared.is_some() {
        cg.runtime.extend(runtime::SHARED.iter().filter_map(|(name, _)| runtime::own_shared(name)).map(str::to_string).map(Name::from));
    }
    // the program's functions, then the runtime functions they use, which may use others
    let mut emitted: Vec<&IRNode> = Vec::new();
    for n in nodes {
        if let IRNode::Function { name, params, return_type, body } = n
            && !runtime::is_runtime(name)
            && dialect.shared.is_none()
        {
            cg.function(name, params, return_type, body);
            emitted.push(n);
        }
    }
    let mut done = BTreeSet::new();
    while let Some(wanted) = cg.runtime.iter().find(|f| !done.contains(*f)).cloned() {
        done.insert(wanted.clone());
        let node = common::function_named(nodes, &wanted);
        if let IRNode::Function { name, params, return_type, body } = node {
            cg.function(name, params, return_type, body);
        }
        emitted.push(node);
    }
    let console = common::main_sets_utf8(dialect) && functions.contains_key("main");
    if console {
        cg.restore_console();
    }
    if check_cpu {
        cg.out.push_str(&common::cpu_check(dialect, cpu.level()));
    }

    let (mut externs, mut libraries) = common::externs_and_libraries(&emitted, functions, dialect, |_| None);
    for f in &cg.c_functions {
        common::add_extern(f, dialect.target, &mut externs, &mut libraries);
    }
    let globals: Vec<String> = if console { vec![dialect.function_symbol(common::CODE_PAGE_GLOBAL)] } else { Vec::new() };
    common::drop_unread_data(&mut cg.globals, &[&cg.out], |_| Default::default());
    let mut asm = dialect.file_header(&externs, &libraries);
    asm.push_str(&common::data_section(dialect, (&cg.literals, None), &globals, &cg.globals, None));
    asm.push_str(dialect.code_section());
    asm.push_str(&cg.out);
    asm.push_str(&dialect.file_footer(&externs));
    asm.push_str(&dialect.library_footer());
    (asm, libraries)
}

struct CodeGen<'a> {
    /// how much to optimize
    opt: Opt,
    /// the instruction sets the program may use (`--cpu`)
    cpu: Cpu,
    d: Dialect,
    functions: &'a Functions,
    types: &'a Types,
    /// `db` operands of each literal; literal `i` is labelled `lit{i}`
    /// range checks of the function being generated that fail: (label, array length, where the
    /// index is written), each given its error code after the function's end
    range_fails: Vec<(String, i64, String, Option<&'static str>)>,
    /// null checks that failed: the label to go to, and where the pointer is used
    null_fails: Vec<(String, String)>,
    /// the range check emitted last, to leave out one repeated right after it: (the index's
    /// register, the length, where the output ended then)
    last_check: Option<(&'static str, i64, usize)>,
    /// the variables of the function being generated that aren't set to 0 where they're declared
    /// (see `common::assigned_at_once`)
    assigned_at_once: crate::fast::HashSet<Name>,
    literals: Vec<String>,
    literal_ids: HashMap<String, usize>,
    labels: usize,
    out: String,
    /// bytes pushed since the frame was set up (the body starts 16-byte aligned)
    depth: u32,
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
    globals: Vec<common::Global>,
}

impl CodeGen<'_> {
    /// Emit one instruction line.
    fn emit(&mut self, instr: &str) {
        self.out.push_str("    ");
        self.out.push_str(instr);
        self.out.push('\n');
    }

    fn place_label(&mut self, label: &str) {
        self.out.push_str(label);
        self.out.push_str(":\n");
    }

    fn new_label(&mut self) -> String {
        let label = format!("label_{}", self.labels);
        self.labels += 1;
        label
    }

    /// Label of a data literal with these `db` operands (deduplicated).
    fn literal(&mut self, operands: &str) -> String {
        let next = self.literals.len();
        let id = *self.literal_ids.entry(operands.to_string()).or_insert(next);
        if id == next {
            self.literals.push(operands.to_string());
        }
        format!("lit{id}")
    }

    fn string_literal(&mut self, s: &str) -> String {
        self.literal(&common::encode_string(s))
    }

    /// Symbol to `call`: a Surf function or a C runtime function.
    /// After a function's code: where its failed range checks go (see `call`), each with the index
    /// in eax. They call `__sf_out_of_range(index, length, where)`, which stops the program.
    fn range_errors(&mut self) {
        // null pointers used: `__sf_null_used(where)`, which stops the program too
        let nulls = std::mem::take(&mut self.null_fails);
        if !nulls.is_empty() {
            let report = self.new_label();
            for (label, at) in nulls {
                self.place_label(&label);
                let site = self.string_literal(&at);
                self.emit(&format!("mov eax, {}", self.d.address_of(&site)));
                self.emit(&format!("jmp {report}"));
            }
            self.place_label(&report);
            self.emit("and esp, -16");
            self.emit("sub esp, 12");
            self.emit("push eax");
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
            // (the index is reported from eax)
            if let Some(index) = index {
                self.emit(&format!("mov eax, {index}"));
            }
            // (the array's length and where the index is written: one piece of data)
            let length: Vec<String> = (n as i32).to_le_bytes().iter().map(u8::to_string).collect();
            let site = self.literal(&format!("{}, {}", length.join(", "), common::encode_string(&at)));
            self.emit(&format!("mov edx, {}", self.d.address_of(&site)));
            self.emit(&format!("jmp {report}"));
        }
        self.place_label(&report);
        // (anything may be on the stack here: aligned again for the call, which doesn't return)
        self.emit("and esp, -16");
        self.emit("sub esp, 8");
        self.emit("push edx");
        self.emit("push eax");
        self.runtime.insert(OUT_OF_RANGE_AT.into());
        self.emit(&format!("call {}", self.d.function_symbol(OUT_OF_RANGE_AT)));
    }

    fn call_target(&self, name: &str) -> String {
        if common::is_surfs(self.functions, name) {
            self.d.function_symbol(name)
        } else {
            self.d.extern_symbol(common::c_function(name, self.d.target))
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

    fn function(&mut self, name: &str, params: &[(Name, Type)], return_type: &Type, body: &[IRNode]) {
        let d = self.d;
        let symbol = d.function_symbol(name);
        self.out.push_str(&d.function_start(&symbol));
        // (one of the runtime's functions written by hand, see `common::hand_written`)
        if common::hand_written(name) {
            for line in common::hand_code(name, d) {
                self.emit(&line);
            }
            self.out.push_str(&d.function_end(&symbol));
            return;
        }
        self.emit("push ebp");
        self.emit("mov ebp, esp");
        self.emit("push ebx");

        // params are read in place; reserve room for locals, padded so that
        // return address + ebp + ebx + locals is a multiple of 16
        let frame = Frame::new(name, params, body, self.types, &self.globals, self.opt);
        self.returns = return_type.clone();
        self.returns_ty = self.types.returns(name).resolved();
        let locals = frame.size - 4;
        let reserve = locals + (4 + 16 - locals % 16) % 16;
        // (on Windows a frame bigger than a page is touched a page at a time first)
        for probe in common::stack_probes(self.d.target, reserve, "esp", |m| self.d.dword(m)) {
            self.emit(&probe);
        }
        self.emit(&format!("sub esp, {reserve}"));
        self.depth = 0;
        self.last_check = None;
        self.assigned_at_once = if self.opt >= Opt::O1 { common::assigned_at_once(body) } else { Default::default() };
        for (register, slot) in &frame.saves {
            self.emit(&format!("mov {}, {register}", d.dword(&slot.at(0))));
        }
        for (register, at) in &frame.loads {
            self.emit(&format!("mov {register}, {}", d.dword(at)));
        }
        for slot in &frame.singles {
            self.emit(&format!("fld {}", d.qword(&slot.at(0))));
            self.emit(&format!("fstp {}", d.dword(&slot.at(0))));
        }

        if name == "main" && self.cpu > Cpu::Sse2 {
            self.emit(&format!("call {}", d.function_symbol(common::CPU_CHECK)));
        }
        if name == "main" {
            // doubles, rounded to nearest, whatever the system's default
            self.emit("sub esp, 4");
            self.emit(&format!("mov {}, {FPU_CONTROL}", d.dword("[esp]")));
            self.emit(&format!("fldcw {}", d.word("[esp]")));
            self.emit("add esp, 4");
        }
        if name == "main" && common::main_sets_utf8(d) {
            // the console reads what's printed as UTF-8 until the program ends (see
            // common::UTF8_CODE_PAGE)
            let saved = d.dword(&format!("[{}]", d.function_symbol(common::CODE_PAGE_GLOBAL)));
            self.emit(&format!("call {}", d.extern_symbol(common::GET_CODE_PAGE)));
            self.emit(&format!("mov {saved}, eax"));
            self.winapi_call(common::SET_CODE_PAGE, &common::UTF8_CODE_PAGE.to_string());
            let pad = self.align_call(4);
            self.emit(&format!("push {}", d.address_of(&d.function_symbol(common::RESTORE_CONSOLE))));
            self.emit(&format!("call {}", d.extern_symbol("atexit")));
            self.emit(&format!("add esp, {}", 4 + pad));
            self.depth -= pad;
        }

        // every `return` jumps to the epilogue
        let tail = self.new_label();
        for stmt in body {
            self.stmt(stmt, &frame, &tail);
        }

        // drop a final `jmp tail`: the epilogue follows immediately
        let needle = format!("    jmp {tail}\n");
        if self.out.ends_with(&needle) {
            self.out.truncate(self.out.len() - needle.len());
        }

        self.place_label(&tail);
        // a void function returns 0
        if matches!(return_type, Type::Void) {
            self.emit("xor eax, eax");
        }
        if name == "main" && common::main_calls_exit(d.target) {
            // exit(eax): see main_calls_exit
            self.align_call(4);
            self.emit("push eax");
            self.emit(&format!("call {}", d.extern_symbol("exit")));
            self.range_errors();
            self.out.push_str(&d.function_end(&symbol));
            return;
        }
        for (register, slot) in &frame.saves {
            self.emit(&format!("mov {register}, {}", d.dword(&slot.at(0))));
        }
        let saved_ebx = d.dword("[ebp-4]");
        self.emit(&format!("mov ebx, {saved_ebx}"));
        self.emit("mov esp, ebp");
        self.emit("pop ebp");
        self.emit("ret");
        self.range_errors();
        self.out.push_str(&d.function_end(&symbol));
    }

    /// The function `main` registers with `atexit` on Windows: writes out what was printed while
    /// the console reads UTF-8, then gives the console back its code page.
    fn restore_console(&mut self) {
        let d = self.d;
        let symbol = d.function_symbol(common::RESTORE_CONSOLE);
        let saved = d.dword(&format!("[{}]", d.function_symbol(common::CODE_PAGE_GLOBAL)));
        self.out.push_str(&d.function_start(&symbol));
        self.emit("push ebp");
        self.emit("mov ebp, esp");
        self.emit("push 0");
        self.emit(&format!("call {}", d.extern_symbol("fflush")));
        self.emit("add esp, 4");
        self.emit(&format!("push {saved}"));
        self.emit(&format!("call {}", d.extern_symbol(common::SET_CODE_PAGE))); // removes its argument
        self.emit("mov esp, ebp");
        self.emit("pop ebp");
        self.emit("ret");
        self.out.push_str(&d.function_end(&symbol));
    }

    /// Call the Windows function `symbol` with one 4-byte argument; it removes the argument itself
    /// (stdcall).
    fn winapi_call(&mut self, symbol: &str, arg: &str) {
        let pad = self.align_call(4);
        self.emit(&format!("push {arg}"));
        self.emit(&format!("call {}", self.d.extern_symbol(symbol)));
        if pad > 0 {
            self.emit(&format!("add esp, {pad}"));
        }
        self.depth -= pad;
    }

    /// `eax = ebx ± eax * size`: a pointer plus an index scaled by the size of its elements
    fn ptr_add(&mut self, op: &Token, size: i64) {
        self.emit(&format!("imul eax, {size}"));
        match op {
            Token::Plus => self.emit("add eax, ebx"),
            Token::Minus => {
                self.emit("sub ebx, eax");
                self.emit("mov eax, ebx");
            }
            _ => unreachable!(),
        }
    }

    /// eax = the address `left ± right` (for `*(left ± right)` and `left[right]`): the pointer
    /// plus the index scaled by its element size. A base whose type isn't known points to ints.
    /// Returns the type stored there.
    fn index_address(&mut self, left: &Expr, op: &Token, right: &Expr, frame: &Frame) -> Ty {
        let (lt, rt) = (self.types.of(left), self.types.of(right));
        if self.opt >= Opt::O1
            && !rt.is_ptr()
            && let Some(c) = Self::constant(right)
            && let Ok(bytes) = i32::try_from(c * element_size(&lt))
        {
            // a number of elements: that many bytes on
            self.expr(left, frame);
            if bytes != 0 {
                self.emit(&format!("{} eax, {bytes}", if *op == Token::Plus { "add" } else { "sub" }));
            }
            return lt.pointee();
        }
        self.operands(left, right, frame); // ebx = left, eax = right
        if *op == Token::Plus && rt.is_ptr() && !lt.is_ptr() {
            // index + pointer
            self.emit(&format!("imul ebx, {}", element_size(&rt)));
            self.emit("add eax, ebx");
            rt.pointee()
        } else {
            self.ptr_add(op, element_size(&lt));
            lt.pointee()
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
                    (slot.global.is_none() && slot.register.is_none()).then(|| ("ebp".to_string(), i64::from(slot.offset)))
                }
                _ => None,
            },
            Expr::Cast { expr, ty: Type::Pointer(_) | Type::String } if self.types.of(expr).is_ptr() => self.static_base(expr, frame),
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => {
                let (lt, rt) = (self.types.of(left), self.types.of(right));
                if !lt.is_ptr() || rt.is_ptr() {
                    return None;
                }
                let bytes = Self::constant(right)?.checked_mul(element_size(&lt))?;
                let (base, at) = self.static_base(left, frame)?;
                Some((base, if *op == Token::Plus { at + bytes } else { at - bytes }))
            }
            _ => None,
        }
    }

    /// What `*expr` refers to, if its memory operand needs no code but range checks: a base that
    /// needs none (`static_base`), maybe indexed by an int variable that lives in a register
    /// (`s->xs[i]` with `s` and `i` in registers is `[esi+edi*4]`). Returns the type stored there,
    /// the operand, and the checks to make first: (the index's register, the array's length, where
    /// the index is written).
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
        let size = element_size(&lt);
        if !lt.is_ptr() || rt.is_ptr() || !matches!(size, 1 | 2 | 4 | 8) {
            return None;
        }
        let (base, bytes) = self.static_base(left, frame).filter(|(_, bytes)| fits(*bytes))?;
        let register = |name: &Name| frame.slot(name).register.filter(|_| self.var_ty(name, frame) == Ty::Int);
        match &**right {
            // an index that isn't checked (`p[i]` through a pointer)
            Expr::Variable(index) => Some((lt.pointee(), Self::memory(&base, Some((register(index)?, size)), bytes), Vec::new())),
            Expr::Call { name, args } if name == INDEX => {
                let [Expr::Variable(index), len, Expr::Literal(Literal::String(at))] = &args[..] else { return None };
                let register = register(index)?;
                let n = Self::constant(len)?;
                Some((lt.pointee(), Self::memory(&base, Some((register, size)), bytes), vec![(register, n, at.to_string())]))
            }
            _ => None,
        }
    }

    /// The range checks of a `static_place`: each index register compared with its array's length
    /// (unsigned, so a negative index fails too). One made just before, with nothing since that
    /// could change the register, isn't made again.
    fn range_checks(&mut self, checks: &[(&'static str, i64, String)]) {
        for (register, n, at) in checks {
            if let Some((last, length, end)) = &self.last_check
                && last == register
                && length == n
                && self.out.get(*end..).is_some_and(|since| {
                    since.lines().all(|line| {
                        let Some(instruction) = line.strip_prefix("    ") else { return false }; // a label
                        let (mnemonic, operands) = instruction.split_once(' ').unwrap_or((instruction, ""));
                        let target = operands.split(',').next().unwrap_or_default().trim();
                        !matches!(mnemonic, "call" | "pop" | "xchg") && (matches!(mnemonic, "cmp" | "test" | "push") || target != *register)
                    })
                })
            {
                continue;
            }
            let fail = self.new_label();
            self.emit(&format!("cmp {register}, {n}"));
            self.emit(&format!("jae {fail}"));
            self.range_fails.push((fail, *n, at.clone(), Some(*register)));
            self.last_check = Some((*register, *n, self.out.len()));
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
    /// makes the operand's registers hold what they must (eax and ebx; a base that needs no code
    /// is used as it is). From `-O1` the operand does the adding: `[esi+eax*4+1152]`.
    fn place(&mut self, expr: &Expr, frame: &Frame) -> (Ty, String) {
        let fits = |bytes: i64| i32::try_from(bytes).is_ok();
        if self.opt >= Opt::O1 {
            if let Some((stored, at, checks)) = self.static_place(expr, frame) {
                self.range_checks(&checks);
                return (stored, at);
            }
            if let Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } = expr {
                let (lt, rt) = (self.types.of(left), self.types.of(right));
                let size = element_size(&lt);
                if lt.is_ptr() && !rt.is_ptr() {
                    match Self::constant(right) {
                        // a number of elements from an address worked out
                        Some(c) => {
                            if let Some(bytes) = c.checked_mul(size).filter(|b| fits(*b)) {
                                self.expr(left, frame);
                                return (lt.pointee(), Self::memory("eax", None, if *op == Token::Plus { bytes } else { -bytes }));
                            }
                        }
                        // an index: scaled by the operand if its elements are 1, 2, 4 or 8 bytes
                        None if *op == Token::Plus && matches!(size, 1 | 2 | 4 | 8) => {
                            if let Some((base, bytes)) = self.static_base(left, frame).filter(|(_, bytes)| fits(*bytes)) {
                                self.expr(right, frame);
                                return (lt.pointee(), Self::memory(&base, Some(("eax", size)), bytes));
                            }
                            self.operands(left, right, frame); // ebx = the address, eax = the index
                            return (lt.pointee(), Self::memory("ebx", Some(("eax", size)), 0));
                        }
                        None => {}
                    }
                }
            }
        }
        let stored = self.address_of_deref(expr, frame);
        (stored, "[eax]".to_string())
    }

    /// Whether working out `e` can change edx: a call, a division (its remainder goes there), or
    /// anything with floats or of a shape not known here.
    fn uses_edx(&self, e: &Expr) -> bool {
        if self.types.of(e).resolved().is_float() {
            return true;
        }
        match e {
            Expr::Binary { op: Token::IntDiv | Token::Percent | Token::Slash, .. } => true,
            Expr::Binary { left, right, .. } => self.uses_edx(left) || self.uses_edx(right),
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::At { expr, .. } => self.uses_edx(expr),
            Expr::Call { name, args } if name == INDEX && args.len() == 3 => self.uses_edx(&args[0]),
            Expr::Call { name, args } if name == NONNULL && args.len() == 2 => self.uses_edx(&args[0]),
            Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => false,
            _ => true,
        }
    }

    /// eax = the address `*expr` refers to; returns the type stored there.
    fn address_of_deref(&mut self, expr: &Expr, frame: &Frame) -> Ty {
        match expr {
            // *(ptr ± idx): scaled address, no dereference
            Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => self.index_address(left, op, right, frame),
            // *ptr: the pointer itself
            _ => {
                self.expr(expr, frame);
                self.types.of(expr).pointee()
            }
        }
    }

    /// eax = variable `name`, an int, character, byte or pointer: bytes are read at their size,
    /// so a store through a pointer to the variable (which writes only one byte) is seen whole.
    fn load_var(&mut self, name: &str, frame: &Frame) {
        let d = self.d;
        let slot = frame.slot(name);
        match self.var_ty(name, frame) {
            Ty::U8 => self.emit(&format!("movzx eax, {}", d.byte(&slot.at(0)))),
            Ty::I8 => self.emit(&format!("movsx eax, {}", d.byte(&slot.at(0)))),
            Ty::U16 => self.emit(&format!("movzx eax, {}", d.word(&slot.at(0)))),
            Ty::I16 => self.emit(&format!("movsx eax, {}", d.word(&slot.at(0)))),
            // ints/pointers hold their value; string vars hold the literal's address
            _ => self.emit(&format!("mov eax, {}", d.dword(&slot.at(0)))),
        }
    }

    /// Make eax a value of type `ty`: a byte keeps only its low 8 bits.
    fn narrow(&mut self, ty: &Type) {
        match ty {
            Type::U8 => self.emit("movzx eax, al"),
            Type::I8 => self.emit("movsx eax, al"),
            Type::U16 => self.emit("movzx eax, ax"),
            Type::I16 => self.emit("movsx eax, ax"),
            _ => {}
        }
    }

    /// `left` into ebx and `right` into eax
    fn operands(&mut self, left: &Expr, right: &Expr, frame: &Frame) {
        if self.opt >= Opt::O1 && self.simple(right, frame) {
            // (working out `right` touches only eax)
            self.expr_into(left, frame, "ebx");
            self.expr(right, frame);
            return;
        }
        if self.opt >= Opt::O1 && self.simple(left, frame) && !calls(right) {
            // `left` doesn't change while `right` is worked out (it calls nothing that could
            // change it): `right` first, then `left` straight into ebx
            self.expr(right, frame);
            self.emit("xchg eax, ebx");
            self.expr(left, frame);
            self.emit("xchg eax, ebx");
            return;
        }
        self.expr(left, frame);
        self.emit("push eax");
        self.depth += 4;
        self.expr(right, frame);
        self.emit("pop ebx");
        self.depth -= 4;
    }

    /// The operand to push for argument `e` if it can be pushed as it is (`-O1`): a number, or a
    /// variable of 4 bytes (an int, a character, a pointer).
    fn pushable(&self, e: &Expr, frame: &Frame) -> Option<String> {
        if self.opt < Opt::O1 {
            return None;
        }
        if let Some(c) = Self::constant(e) {
            return Some(c.to_string());
        }
        match e {
            Expr::Variable(name) if !matches!(self.var_ty(name, frame), Ty::U8 | Ty::I8 | Ty::U16 | Ty::I16) && !self.var_ty(name, frame).is_float() => {
                Some(self.d.dword(&frame.slot(name).at(0)))
            }
            _ => None,
        }
    }

    /// Whether `e` is worked out into eax without touching another register or memory: a number,
    /// a string, `sizeof`, or a variable that isn't a float.
    fn simple(&self, e: &Expr, frame: &Frame) -> bool {
        match e {
            Expr::Literal(Literal::Int(_) | Literal::Char(_) | Literal::String(_)) | Expr::Sizeof(_) => true,
            Expr::Variable(name) => !self.var_ty(name, frame).is_float(),
            _ => false,
        }
    }

    /// Whether `e` has the same value whenever it's worked out, whatever's done meanwhile: a
    /// number, an address, a variable of the function's own whose address isn't taken (no call
    /// can change those), or arithmetic on them.
    fn fixed(&self, e: &Expr, frame: &Frame) -> bool {
        match e {
            Expr::Literal(_) | Expr::Sizeof(_) => true,
            Expr::Call { name, .. } => name == FN_ADDRESS,
            Expr::Variable(name) => frame.slot(name).global.is_none() && !frame.pointed.contains(name),
            Expr::Unary { op: Token::Ampersand, expr } => matches!(**expr, Expr::Variable(_)),
            // (what's read through a pointer can be changed by a call)
            Expr::Unary { op: Token::Star, .. } => false,
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => self.fixed(expr, frame),
            // (a division that may fail is in an `At`)
            Expr::Binary { left, right, .. } => self.fixed(left, frame) && self.fixed(right, frame),
            _ => false,
        }
    }

    /// Whether working out `values` left to right can give something different from right to
    /// left (which is how they're pushed): one of them does something that can be seen, and
    /// another could see it or be seen.
    fn order_shows(&self, values: &[Expr], frame: &Frame) -> bool {
        values.iter().any(acts) && values.iter().filter(|v| !self.fixed(v, frame)).count() >= 2
    }

    /// The first and the last of `values` whose order can be seen, if it can (see `order_shows`):
    /// those and the ones between them are worked out left to right, the rest (`fixed`) whenever.
    fn order_stretch(&self, values: &[Expr], frame: &Frame) -> Option<(usize, usize)> {
        if !self.order_shows(values, frame) {
            return None;
        }
        let first = values.iter().position(|v| !self.fixed(v, frame))?;
        let last = values.iter().rposition(|v| !self.fixed(v, frame))?;
        Some((first, last))
    }

    /// Argument `arg` worked out and pushed, or (`at`) put that many bytes above esp.
    fn put_arg(&mut self, arg: &Expr, float: bool, at: Option<u32>, frame: &Frame) {
        let d = self.d;
        let place = at.map(|offset| Self::memory("esp", None, i64::from(offset)));
        if float {
            self.float(arg, frame);
            match place {
                Some(place) => self.emit(&format!("fstp {}", d.qword(&place))),
                None => self.push_float(),
            }
            return;
        }
        match (place, self.pushable(arg, frame)) {
            (None, Some(operand)) => {
                self.emit(&format!("push {operand}"));
                self.depth += 4;
            }
            (Some(place), Some(operand)) if Self::constant(arg).is_some() => self.emit(&format!("mov {}, {operand}", d.dword(&place))),
            (None, None) => {
                self.expr(arg, frame);
                self.emit("push eax");
                self.depth += 4;
            }
            (Some(place), _) => {
                self.expr(arg, frame);
                self.emit(&format!("mov {}, eax", d.dword(&place)));
            }
        }
    }

    /// The value of `e` if it's an int written in the code (`5`, `-5`, `'a'`).
    fn constant(e: &Expr) -> Option<i64> {
        match e {
            Expr::Literal(Literal::Int(i)) => Some(i64::from(*i as i32)),
            Expr::Literal(Literal::Char(c)) => Some(i64::from(*c)),
            Expr::Unary { op: Token::Minus, expr } => match &**expr {
                Expr::Literal(Literal::Int(i)) => Some(i64::from((*i as i32).wrapping_neg())),
                _ => None,
            },
            _ => None,
        }
    }

    /// eax = `left op c` for an int (or pointer) `left` and a constant `c`, if it can be done
    /// with `c` in the instruction (`-O1`); returns whether it was.
    fn binary_constant(&mut self, left: &Expr, op: &Token, c: i64, frame: &Frame) -> bool {
        let lt = self.types.of(left).resolved();
        if lt.is_float() {
            return false;
        }
        let instr = match op {
            // a pointer moved by a number of elements: by that many bytes
            Token::Plus | Token::Minus if lt.is_ptr() => {
                let Ok(bytes) = i32::try_from(c * element_size(&lt)) else { return false };
                self.expr(left, frame);
                self.emit(&format!("{} eax, {bytes}", if *op == Token::Plus { "add" } else { "sub" }));
                return true;
            }
            _ if lt.is_ptr() && !is_comparison(op) => return false,
            Token::Plus => format!("add eax, {c}"),
            Token::Minus => format!("sub eax, {c}"),
            Token::Star => format!("imul eax, eax, {c}"),
            Token::Shl => format!("shl eax, {}", c & 31),
            Token::Shr => format!("sar eax, {}", c & 31),
            Token::Ampersand => format!("and eax, {c}"),
            Token::Pipe => format!("or eax, {c}"),
            Token::Caret => format!("xor eax, {c}"),
            op if is_comparison(op) => {
                self.expr(left, frame);
                self.emit(&format!("cmp eax, {c}"));
                self.emit("mov eax, 0");
                self.emit(common::set_if(op));
                return true;
            }
            _ => return false,
        };
        self.expr(left, frame);
        self.emit(&instr);
        true
    }

    /// Jump to `label` unless `cond` holds (`when`: if it holds). From `-O1` comparisons, `&&`,
    /// `||` and `!` jump directly, without working out a 0 or 1 first.
    fn jump_unless(&mut self, cond: &Expr, label: &str, when: bool, frame: &Frame) {
        if self.opt >= Opt::O1 {
            match cond {
                Expr::Binary { left, op, right } if is_comparison(op) && !self.floats(left, right) => {
                    if let Some((l, swapped_op, r)) = self.direct_comparison(left, op, right, frame) {
                        self.emit(&format!("cmp {l}, {r}"));
                        let jump = if when { common::jump_if(&swapped_op) } else { common::jump_unless(&swapped_op) };
                        self.emit(&format!("{jump} {label}"));
                        return;
                    }
                    match Self::constant(right) {
                        Some(c) => {
                            self.expr(left, frame);
                            self.emit(&format!("cmp eax, {c}"));
                        }
                        None => {
                            self.operands(left, right, frame);
                            self.emit("cmp ebx, eax");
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
                _ => {}
            }
        }
        self.truth(cond, frame);
        self.emit("cmp eax, 0");
        self.emit(&format!("{} {label}", if when { "jne" } else { "je" }));
    }

    /// `left op right` as one `cmp` of operands that are there already (a variable with a number,
    /// or with a variable in a register): (first operand, the comparison, second operand); the
    /// sides are swapped if the number is on the left (`5 < x` is `x > 5`).
    fn direct_comparison(&self, left: &Expr, op: &Token, right: &Expr, frame: &Frame) -> Option<(String, Token, String)> {
        let (l, r) = (self.pushable(left, frame)?, self.pushable(right, frame)?);
        // (a pointer is compared as an int too: both are 4 bytes)
        let memory = |operand: &str| operand.contains('[');
        match (Self::constant(left), Self::constant(right)) {
            (Some(_), Some(_)) => None,
            (Some(_), None) => Some((r, swapped(op)?, l)),
            (None, Some(_)) => Some((l, op.clone(), r)),
            (None, None) if !(memory(&l) && memory(&r)) => Some((l, op.clone(), r)),
            _ => None,
        }
    }

    /// `x = x ± n` for a 4-byte int, character or pointer-free `x` (`-O1`): the instruction (`add`,
    /// `sub`) and `n`, to change `x` where it is.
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

    /// Variable place `at` = number `c` (`mov`; a register is cleared with the shorter `xor`, as no
    /// flags are needed between statements).
    fn set(&mut self, at: &str, c: i64) {
        let place = self.d.dword(at);
        if c == 0 && !at.contains('[') && self.opt >= Opt::O1 {
            self.emit(&format!("xor {place}, {place}"));
        } else {
            self.emit(&format!("mov {place}, {c}"));
        }
    }

    /// `e` as the operand of an instruction if it's an int or character variable (`-O1`): its slot
    /// or register.
    fn int_operand(&self, e: &Expr, frame: &Frame) -> Option<String> {
        match e {
            Expr::Variable(name) if self.opt >= Opt::O1 && matches!(self.var_ty(name, frame), Ty::Int | Ty::Char) => {
                Some(self.d.dword(&frame.slot(name).at(0)))
            }
            // an int at a place that needs no code (`s->length` with `s` in a register)
            Expr::Unary { op: Token::Star, expr } if self.opt >= Opt::O1 && matches!(self.types.of(expr).pointee().resolved(), Ty::Int | Ty::Char) => {
                let (_, at, _) = self.static_place(expr, frame)?;
                Some(self.d.dword(&at))
            }
            _ => None,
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

    /// eax = `left op operand` for an int or character `left` and `operand`, an int or character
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
        true
    }

    /// `register` = `e` (`-O1`): a number or a 4-byte variable moved straight there; anything else
    /// worked out in eax and moved.
    fn expr_into(&mut self, e: &Expr, frame: &Frame, register: &str) {
        if let Some(operand) = self.pushable(e, frame) {
            self.emit(&format!("mov {register}, {operand}"));
            return;
        }
        self.expr(e, frame);
        if register != "eax" {
            self.emit(&format!("mov {register}, eax"));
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

    /// Before pushing `bytes` of arguments: pad the stack so it is 16-byte aligned at the call.
    /// Returns the padding, to be removed with the arguments.
    fn align_call(&mut self, bytes: u32) -> u32 {
        let pad = (16 - (self.depth + bytes) % 16) % 16;
        if pad > 0 {
            self.emit(&format!("sub esp, {pad}"));
            self.depth += pad;
        }
        pad
    }

    // ------------------------------------------------------------------ floats

    /// Move st(0) to the CPU stack (8 bytes).
    fn push_float(&mut self) {
        self.emit("sub esp, 8");
        self.emit(&format!("fstp {}", self.d.qword("[esp]")));
        self.depth += 8;
    }

    /// Drop `bytes` from the CPU stack.
    fn drop_stack(&mut self, bytes: u32) {
        self.emit(&format!("add esp, {bytes}"));
        self.depth -= bytes;
    }

    /// Round st(0) to an `f32`'s precision.
    fn round_single(&mut self) {
        let d = self.d;
        self.emit("sub esp, 4");
        self.emit(&format!("fstp {}", d.dword("[esp]")));
        self.emit(&format!("fld {}", d.dword("[esp]")));
        self.emit("add esp, 4");
    }

    /// st(0) = the float of type `ty` at memory operand `at`.
    fn load_float(&mut self, ty: &Ty, at: &str) {
        let mem = if *ty == Ty::F32 { self.d.dword(at) } else { self.d.qword(at) };
        self.emit(&format!("fld {mem}"));
    }

    /// Move st(0) into a float of type `ty` at memory operand `at`.
    fn store_float(&mut self, ty: &Ty, at: &str) {
        let mem = if *ty == Ty::F32 { self.d.dword(at) } else { self.d.qword(at) };
        self.emit(&format!("fstp {mem}"));
    }

    /// Evaluate the float `expr` into st(0) (an int is converted).
    fn float(&mut self, expr: &Expr, frame: &Frame) {
        let kept = self.types.keep_row(expr);
        self.float_value(expr, frame);
        if kept {
            self.types.forget_row();
        }
    }

    fn float_value(&mut self, expr: &Expr, frame: &Frame) {
        let d = self.d;
        let ty = self.types.of(expr).resolved();
        if !ty.is_float() {
            self.expr(expr, frame);
            self.emit("push eax");
            self.emit(&format!("fild {}", d.dword("[esp]")));
            self.emit("add esp, 4");
            return;
        }
        match expr {
            Expr::Literal(Literal::Float(f)) => {
                let bits = f.to_bits();
                self.emit(&format!("push {}", (bits >> 32) as u32));
                self.emit(&format!("push {}", bits as u32));
                self.emit(&format!("fld {}", d.qword("[esp]")));
                self.emit("add esp, 8");
            }
            Expr::Variable(name) => {
                let ty = self.var_ty(name, frame);
                self.load_float(&ty, &frame.slot(name).at(0));
            }
            Expr::Unary { op: Token::Minus, expr } => {
                self.float(expr, frame);
                self.emit("fchs");
            }
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => self.float_binary(left, op, right, Some(at), frame),
                other => self.float(other, frame),
            },
            Expr::Binary { left, op, right } => self.float_binary(left, op, right, None, frame),
            Expr::Ternary { cond, then, otherwise } => {
                let (other, end) = (self.new_label(), self.new_label());
                self.jump_unless(cond, &other, false, frame);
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
            _ => panic!("Unsupported float expression for x86 generation: {:?}", expr),
        }
    }

    /// Both sides as doubles on the CPU stack: `[esp+8]` = left, `[esp]` = right.
    fn float_operands(&mut self, left: &Expr, right: &Expr, frame: &Frame) {
        self.float(left, frame);
        self.push_float();
        self.float(right, frame);
        self.push_float();
    }

    /// st(0) = `left op right` for `+ - * / %` with a float side (or `/`, which divides exactly).
    /// `at` is where a division is written, for the error when it divides by zero.
    fn float_binary(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&Name>, frame: &Frame) {
        let d = self.d;
        self.float_operands(left, right, frame);
        let (l, r) = (d.qword("[esp+8]"), d.qword("[esp]"));
        if let (Some(at), Token::Slash | Token::Percent) = (at, op) {
            // 0.0 (or -0.0) on the right; NaN is no zero
            let fine = self.new_label();
            self.emit("fldz");
            self.emit(&format!("fcomp {r}"));
            self.emit("fnstsw ax");
            self.emit("sahf");
            self.emit(&format!("jne {fine}"));
            self.emit(&format!("jp {fine}"));
            self.division_by_zero(at);
            self.place_label(&fine);
        }
        match op {
            Token::Plus | Token::Minus | Token::Star | Token::Slash => {
                let instr = match op {
                    Token::Plus => "fadd",
                    Token::Minus => "fsub",
                    Token::Star => "fmul",
                    _ => "fdiv",
                };
                self.emit(&format!("fld {l}"));
                self.emit(&format!("{instr} {r}"));
            }
            Token::Percent => {
                // C's fmod(left, right): the remainder has the sign of the left side
                let pad = self.align_call(16);
                self.emit("sub esp, 16");
                self.depth += 16;
                let (from_l, from_r) = (d.qword(&format!("[esp+{}]", 24 + pad)), d.qword(&format!("[esp+{}]", 16 + pad)));
                self.emit(&format!("fld {from_r}"));
                self.emit(&format!("fstp {}", d.qword("[esp+8]")));
                self.emit(&format!("fld {from_l}"));
                self.emit(&format!("fstp {}", d.qword("[esp]")));
                if !self.c_functions.iter().any(|f| f == "fmod") {
                    self.c_functions.push("fmod".to_string());
                }
                self.emit(&format!("call {}", d.extern_symbol("fmod")));
                self.drop_stack(16 + pad);
            }
            _ => unreachable!("not a float operator: {op:?}"),
        }
        self.drop_stack(16);
        if self.types.of(&Expr::Binary { left: Part::new(left.clone()), op: op.clone(), right: Part::new(right.clone()) }) == Ty::F32 {
            self.round_single();
        }
    }

    /// eax = 1 if the comparison `op` holds between the doubles at `[esp+8]` (left) and `[esp]`
    /// (right), else 0. Comparisons with NaN are false, except `!=`.
    fn compare_floats(&mut self, op: &Token) {
        let d = self.d;
        let (l, r) = (d.qword("[esp+8]"), d.qword("[esp]"));
        // fcomp + sahf set CF/ZF like an unsigned compare of st(0) with the operand, and all of
        // CF, ZF, PF for NaN
        let (first, second, set) = match op {
            Token::Less => (&r, &l, "seta"),
            Token::LessEqual => (&r, &l, "setae"),
            Token::Greater => (&l, &r, "seta"),
            Token::GreaterEqual => (&l, &r, "setae"),
            Token::EqualEqual => (&l, &r, "sete"),
            _ => (&l, &r, "setne"),
        };
        self.emit(&format!("fld {first}"));
        self.emit(&format!("fcomp {second}"));
        self.emit("fnstsw ax");
        self.emit("sahf");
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

    /// eax = 1 if `cond` holds, else 0 (or the int itself, which counts as true unless 0). A float
    /// holds unless it's 0.0 (NaN holds, as in C and Python).
    fn truth(&mut self, cond: &Expr, frame: &Frame) {
        if self.types.of(cond).resolved().is_float() {
            self.float(cond, frame);
            self.push_float();
            self.emit("fldz");
            self.emit(&format!("fcomp {}", self.d.qword("[esp]")));
            self.emit("fnstsw ax");
            self.emit("sahf");
            self.emit("mov eax, 0");
            self.emit("mov ecx, 0");
            self.emit("setne al");
            self.emit("setp cl");
            self.emit("or eax, ecx");
            self.drop_stack(8);
        } else {
            self.expr(cond, frame);
        }
    }

    /// Stop the program with `error: division by zero at <at>` (see `runtime::DIVISION_BY_ZERO`).
    fn division_by_zero(&mut self, at: &str) {
        let message = self.string_literal(&format!("error: division by zero at {at}\\n"));
        let pad = self.align_call(4);
        self.emit(&format!("push {}", self.d.address_of(&message)));
        self.runtime.insert(runtime::DIVISION_BY_ZERO.into());
        self.emit(&format!("call {}", self.d.function_symbol(runtime::DIVISION_BY_ZERO)));
        self.emit(&format!("add esp, {}", 4 + pad));
        self.depth -= pad;
    }

    // ------------------------------------------------------------------ ints, control flow

    /// `left && right` / `left || right`: `right` is only evaluated when `left` doesn't decide.
    fn logical(&mut self, left: &Expr, op: &Token, right: &Expr, frame: &Frame) {
        let (decided, end) = (self.new_label(), self.new_label());
        let and = *op == Token::AndAnd;
        // && stops at the first false operand, || at the first true one
        let jump = if and { "je" } else { "jne" };
        self.truth(left, frame);
        self.emit("cmp eax, 0");
        self.emit(&format!("{jump} {decided}"));
        self.truth(right, frame);
        self.emit("cmp eax, 0");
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
        let d = self.d;
        let (fail, end) = (self.new_label(), self.new_label());
        if operands.iter().any(|e| self.types.of(e).resolved().is_float()) {
            // the current left side waits on the stack
            self.float(&operands[0], frame);
            self.push_float();
            for (i, op) in ops.iter().enumerate() {
                self.float(&operands[i + 1], frame);
                self.push_float();
                self.compare_floats(op);
                // the right side becomes the next comparison's left
                self.emit(&format!("fld {}", d.qword("[esp]")));
                self.emit(&format!("fstp {}", d.qword("[esp+8]")));
                self.drop_stack(8);
                if i + 1 < ops.len() {
                    self.emit("cmp eax, 0");
                    self.emit(&format!("je {fail}"));
                } else {
                    self.emit(&format!("jmp {end}"));
                }
            }
            self.place_label(&fail);
            self.emit("xor eax, eax");
            self.place_label(&end);
            self.drop_stack(8);
            return;
        }
        self.expr(&operands[0], frame);
        for (i, op) in ops.iter().enumerate() {
            self.emit("push eax");
            self.depth += 4;
            self.expr(&operands[i + 1], frame);
            self.emit("pop ebx");
            self.depth -= 4;
            self.emit("cmp ebx, eax");
            if i + 1 < ops.len() {
                // eax keeps this operand: it's the left side of the next comparison
                self.emit(&format!("{} {fail}", common::jump_unless(op)));
            } else {
                self.emit("mov eax, 0");
                self.emit(common::set_if(op));
                self.emit(&format!("jmp {end}"));
            }
        }
        self.place_label(&fail);
        self.emit("xor eax, eax");
        self.place_label(&end);
    }

    /// Work out the arguments left to right, put them on the stack (argument 0 at [esp]) and call
    /// `name`; an int result is in eax, a float in
    /// st(0). Each argument goes as the callee takes it: as a Surf function's parameter is typed,
    /// as a C math function's prototype says (an int becomes a double), else by its own type.
    /// Doubles take 8 bytes (an `f32` parameter too; the callee makes it 4-byte).
    fn call(&mut self, name: &str, args: &[Expr], frame: &Frame) {
        // a function's address
        if name == FN_ADDRESS
            && let [Expr::Literal(Literal::String(function))] = args
        {
            if runtime::is_runtime(function) {
                self.runtime.insert(function.clone());
            }
            self.emit(&format!("mov eax, {}", self.d.address_of(&self.d.function_symbol(function))));
            return;
        }
        // a call through a function value: the code whose address is where the first argument
        // points, called with every argument (see `lower::CALL`)
        let through = name == CALL && matches!(args.first(), Some(Expr::Sizeof(_)));
        let (name, args) = if through { ("", &args[1..]) } else { (name, args) };
        // a few bytes zeroed or copied (`-O1`): done here, up to 4 bytes at a time, in place of the
        // call (which may use eax, ecx and edx as any call may); eax ends as the call's value, the
        // place written
        if self.opt >= Opt::O1
            && (name == ZERO || name == COPY)
            && let Some(Expr::Literal(Literal::Int(n))) = args.last()
            && (1..=16).contains(n)
        {
            let d = self.d;
            let mut pieces = Vec::new();
            let mut at = 0;
            for size in [4, 2, 1] {
                while n - at >= size {
                    pieces.push((at, size));
                    at += size;
                }
            }
            let sized = |mem: &str, size: i64| match size {
                4 => d.dword(mem),
                2 => d.word(mem),
                _ => d.byte(mem),
            };
            let part = |size: i64| match size {
                4 => "ecx",
                2 => "cx",
                _ => "cl",
            };
            // (only where it's shorter than the call: up to three moves)
            if pieces.len() > 3 {
                // the call
            } else if name == ZERO && args.len() == 2 {
                self.expr(&args[0], frame);
                for (offset, size) in pieces {
                    self.emit(&format!("mov {}, 0", sized(&Self::memory("eax", None, offset), size)));
                }
                return;
            } else if name == COPY && args.len() == 3 && !(calls(&args[0]) && calls(&args[1])) {
                self.operands(&args[0], &args[1], frame); // ebx = to, eax = from
                for (offset, size) in pieces {
                    self.emit(&format!("mov {}, {}", part(size), sized(&Self::memory("eax", None, offset), size)));
                    self.emit(&format!("mov {}, {}", sized(&Self::memory("ebx", None, offset), size), part(size)));
                }
                self.emit("mov eax, ebx");
                return;
            }
        }
        // a pointer checked not to be null (`-O1`): tested here, and the error left for after the
        // function (see `range_errors`)
        if self.opt >= Opt::O1
            && name == NONNULL
            && let [pointer, Expr::Literal(Literal::String(at))] = args
        {
            self.expr(pointer, frame);
            let fail = self.new_label();
            self.emit("test eax, eax");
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
            self.emit(&format!("cmp eax, {n}"));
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
        let floats: Vec<bool> = args
            .iter()
            .enumerate()
            .map(|(i, arg)| match (&params, signature) {
                (Some(params), _) => params.get(i).is_some_and(Ty::is_float),
                (None, Some(signature)) => signature.as_bytes().get(i) == Some(&b'd'),
                _ => self.types.of(arg).resolved().is_float(),
            })
            .collect();
        let bytes: u32 = floats.iter().map(|&f| if f { 8 } else { 4 }).sum();
        let pad = self.align_call(bytes);
        // the arguments are worked out left to right. Pushed, the last goes first: so where that
        // can be seen, room is made for those whose order shows, and each is put in its place
        let stretch = self.order_stretch(args, frame);
        for i in (0..args.len()).rev() {
            match stretch {
                Some((first, last)) if (first..=last).contains(&i) => {
                    if i == last {
                        let room: u32 = floats[first..=last].iter().map(|&f| if f { 8 } else { 4 }).sum();
                        self.emit(&format!("sub esp, {room}"));
                        self.depth += room;
                        let mut offset = 0;
                        for j in first..=last {
                            self.put_arg(&args[j], floats[j], Some(offset), frame);
                            offset += if floats[j] { 8 } else { 4 };
                        }
                    }
                }
                _ => self.put_arg(&args[i], floats[i], None, frame),
            }
        }
        if runtime::is_runtime(name) {
            self.runtime.insert(name.into());
        }
        let target = if through {
            // (the function value is the first argument: its code's address is where it points)
            self.emit(&format!("mov eax, {}", self.d.dword("[esp]")));
            self.d.dword("[eax]")
        } else {
            self.call_target(name)
        };
        self.emit(&format!("call {target}"));
        // Windows functions remove their own arguments (stdcall)
        let removed = if common::library_for(name) == "kernel32.lib" && !self.functions.contains_key(name) { bytes } else { 0 };
        if bytes + pad - removed > 0 {
            self.emit(&format!("add esp, {}", bytes + pad - removed));
        }
        self.depth -= bytes + pad;
    }

    fn stmt(&mut self, stmt: &IRNode, frame: &Frame, tail: &str) {
        let d = self.d;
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
                if let Some(else_branch) = else_branch {
                    for inner in else_branch {
                        self.stmt(inner, frame, tail);
                    }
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
                    let slot = frame.slot(&local.name);
                    let ty = self.var_ty(&local.name, frame);
                    // a number for a float variable becomes a float
                    let number = match &local.init {
                        Some(Literal::Int(i)) => Some(*i as f64),
                        Some(Literal::Char(c)) => Some(f64::from(*c)),
                        Some(Literal::Float(f)) => Some(*f),
                        _ => None,
                    };
                    match (&local.init, number) {
                        (_, Some(f)) if ty == Ty::F32 => {
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(0)), (f as f32).to_bits()));
                        }
                        (_, Some(f)) if ty.is_float() || slot.kind == VarKind::Float => {
                            let bits = f.to_bits();
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(0)), bits as u32));
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(4)), (bits >> 32) as u32));
                        }
                        (Some(Literal::Int(i)), _) => self.set(&slot.at(0), *i),
                        (Some(Literal::Char(c)), _) => self.emit(&format!("mov {}, {c}", d.dword(&slot.at(0)))),
                        (Some(Literal::String(s)), _) => {
                            let lbl = self.string_literal(s);
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(0)), d.address_of(&lbl)));
                        }
                        // no value: 0 (0.0 too)
                        _ => {
                            self.set(&slot.at(0), 0);
                            if ty == Ty::Float || slot.kind == VarKind::Float {
                                self.emit(&format!("mov {}, 0", d.dword(&slot.at(4))));
                            }
                        }
                    }
                }
            }

            IRNode::Assign { name, value } => {
                let ty = self.var_ty(name, frame);
                let at = frame.slot(name).at(0);
                if ty.is_float() {
                    self.float(value, frame);
                    self.store_float(&ty, &at);
                } else if let Some(c) = Self::constant(value).filter(|_| self.opt >= Opt::O1) {
                    self.set(&at, c);
                } else if let Some((instr, c)) = self.in_place(name, value, &ty) {
                    self.emit(&format!("{instr} {}, {c}", d.dword(&at)));
                } else if let Some((instr, other)) = self.in_place_expr(name, value, &ty) {
                    self.expr(other, frame);
                    self.emit(&format!("{instr} {}, eax", d.dword(&at)));
                } else if let Some(operand) = self.pushable(value, frame).filter(|o| !(o.contains('[') && at.contains('['))) {
                    // a variable in a register, or into one
                    self.emit(&format!("mov {}, {operand}", d.dword(&at)));
                } else {
                    self.expr(value, frame);
                    self.emit(&format!("mov {}, eax", d.dword(&at)));
                }
            }

            // (`lower` makes these calls)
            IRNode::Eval(e) => self.expr(e, frame),

            IRNode::Print { args, newline } => self.print(args, *newline, frame),

            IRNode::Store { dst, value } => {
                // what's stored: `*p = v`, or `p[i] = v` arriving as the address p + i
                let stored = match dst {
                    Expr::Unary { op: Token::Star, expr } => self.types.of(expr).pointee().resolved(),
                    _ => self.types.of(dst).pointee().resolved(),
                };
                let address = match dst {
                    Expr::Unary { op: Token::Star, expr: inner } => &**inner,
                    // ptr[idx] = ... arrives as ptr + idx
                    _ => dst,
                };
                if self.opt >= Opt::O1 && !stored.is_float() {
                    // a number: stored as it is
                    if let Some(c) = Self::constant(value) {
                        let (stored, at) = self.place(address, frame);
                        if stored.is_byte() {
                            self.emit(&format!("mov {}, {}", d.byte(&at), c & 255));
                        } else if stored.is_word() {
                            self.emit(&format!("mov {}, {}", d.word(&at), c & 65535));
                        } else {
                            self.emit(&format!("mov {}, {c}", d.dword(&at)));
                        }
                        return;
                    }
                    // a variable, with an address that calls nothing (so nothing can change the
                    // variable meanwhile): the address first, then the value into edx; or any
                    // value, with an address that leaves edx alone: the value waits there
                    // any value, to a place that needs no code: stored from eax
                    if self.static_place(address, frame).is_some() {
                        self.expr(value, frame);
                        let (stored, at) = self.place(address, frame);
                        if stored.is_byte() {
                            self.emit(&format!("mov {}, al", d.byte(&at)));
                        } else if stored.is_word() {
                            self.emit(&format!("mov {}, ax", d.word(&at)));
                        } else {
                            self.emit(&format!("mov {}, eax", d.dword(&at)));
                        }
                        return;
                    }
                    let direct = matches!(value, Expr::Variable(_)) && self.pushable(value, frame).is_some() && !calls(address);
                    if direct || !self.uses_edx(address) {
                        let (stored, at) = if direct {
                            let place = self.place(address, frame);
                            self.expr_into(value, frame, "edx");
                            place
                        } else {
                            self.expr(value, frame);
                            self.emit("mov edx, eax");
                            self.place(address, frame)
                        };
                        if stored.is_byte() {
                            self.emit(&format!("mov {}, dl", d.byte(&at)));
                        } else if stored.is_word() {
                            self.emit(&format!("mov {}, dx", d.word(&at)));
                        } else {
                            self.emit(&format!("mov {}, edx", d.dword(&at)));
                        }
                        return;
                    }
                }
                if stored.is_float() {
                    // the value waits on the stack while the address is worked out
                    self.float(value, frame);
                    self.push_float();
                } else {
                    // the value waits on the stack while the address is worked out (that can
                    // call a function: `a[f()] = v`, an array's index check)
                    self.expr(value, frame);
                    self.emit("push eax");
                    self.depth += 4;
                }

                // address -> eax
                let stored = match dst {
                    Expr::Unary { op: Token::Star, expr: inner } => self.address_of_deref(inner, frame),
                    _ => self.address_of_deref(dst, frame),
                };
                if !stored.is_float() {
                    self.emit("pop edx");
                    self.depth -= 4;
                }
                if stored.is_float() {
                    self.emit(&format!("fld {}", d.qword("[esp]")));
                    self.store_float(&stored, "[eax]");
                    self.drop_stack(8);
                } else if stored.is_byte() {
                    self.emit(&format!("mov {}, dl", d.byte("[eax]")));
                } else if stored.is_word() {
                    self.emit(&format!("mov {}, dx", d.word("[eax]")));
                } else {
                    self.emit(&format!("mov {}, edx", d.dword("[eax]")));
                }
            }

            IRNode::Call { name, args } => {
                self.call(name, args, frame);
                if self.types.returns(name).resolved().is_float() {
                    // the unused result leaves the FPU
                    self.push_float();
                    self.drop_stack(8);
                }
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
                self.emit(&format!("jmp {tail}"));
            }

            IRNode::Function { .. } => {}
        }
    }

    fn print(&mut self, args: &[PrintArg], newline: bool, frame: &Frame) {
        let d = self.d;

        // a leading string literal is the format; the values are worked out left to right, as a
        // call's arguments are (see `call`), and the format is pushed last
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
        let room = |how: &Shown| how.text_room();
        let total: u32 = shown.iter().map(room).sum();
        if total > 0 {
            self.emit(&format!("sub esp, {total}"));
            self.depth += total;
        }
        let buffers = self.depth; // the depth at which the first buffer is at [esp]

        // align for the call: the format and every value, 4 bytes each
        let bytes: u32 = 4 + 4 * shown.len() as u32;
        let pad = self.align_call(bytes);
        // (each value's text: the first one's first)
        let starts: Vec<u32> = shown
            .iter()
            .scan(0, |at, how| {
                let start = *at;
                *at += room(how);
                Some(start)
            })
            .collect();
        // each value, and where it goes: pushed, or put that many bytes above esp
        let stretch = self.order_stretch(&values, frame);
        let mut steps: Vec<(usize, Option<u32>)> = Vec::new();
        for i in (0..values.len()).rev() {
            match stretch {
                Some((first, last)) if (first..=last).contains(&i) => {
                    if i == last {
                        steps.extend((first..=last).map(|j| (j, Some(4 * (j - first) as u32))));
                    }
                }
                _ => steps.push((i, None)),
            }
        }

        for (i, at) in steps {
            if let (Some(0), Some((first, last))) = (at, stretch) {
                let room = 4 * (last - first + 1) as u32;
                self.emit(&format!("sub esp, {room}"));
                self.depth += room;
            }
            let (value, how, ty) = (&values[i], &shown[i], &types[i]);
            let next_buffer = starts[i];
            let buffer = |cg: &Self| format!("[esp+{}]", cg.depth - buffers + next_buffer);
            match how {
                Shown::FloatText { conversion, precision, flags, width } => {
                    // __sf_float_text(value, single, conversion, precision, flags, width, buffer):
                    // 8 + 6 * 4 bytes, pushed last to first
                    let inner_pad = self.align_call(32);
                    let at = buffer(self);
                    self.emit(&format!("lea eax, {at}"));
                    self.emit("push eax");
                    for arg in [*width, *flags, *precision, i32::from(*conversion), i32::from(*ty == Ty::F32)] {
                        self.emit(&format!("push {arg}"));
                    }
                    self.depth += 24;
                    self.float(value, frame);
                    self.push_float();
                    self.runtime.insert(runtime::FLOAT_TEXT.into());
                    self.emit(&format!("call {}", d.function_symbol(runtime::FLOAT_TEXT)));
                    self.drop_stack(32 + inner_pad);
                }
                Shown::Char => {
                    self.expr(value, frame);
                    let at = buffer(self);
                    self.emit(&format!("lea ecx, {at}"));
                    let labels = [(); 5].map(|_| self.new_label());
                    for line in common::utf8_encode("eax", "al", "ecx", "edx", "dl", |m| d.byte(m), labels) {
                        match line.strip_suffix(':') {
                            Some(label) => self.place_label(label),
                            None => self.emit(&line),
                        }
                    }
                    self.emit("mov eax, ecx");
                }
                Shown::Text | Shown::Number => self.expr(value, frame),
            }
            match at {
                Some(offset) => self.emit(&format!("mov {}, eax", d.dword(&Self::memory("esp", None, i64::from(offset))))),
                None => {
                    self.emit("push eax");
                    self.depth += 4;
                }
            }
        }

        let fmt_lbl = self.string_literal(&format);
        self.emit(&format!("push {}", d.address_of(&fmt_lbl)));
        self.depth += 4;
        let printf = d.extern_symbol("printf");
        self.emit(&format!("call {printf}"));
        self.drop_stack(bytes + pad);
        if total > 0 {
            self.drop_stack(total);
        }
    }

    /// Evaluate `expr` into eax. A float is truncated to an int (`int(x)`, `x as int`).
    fn expr(&mut self, expr: &Expr, frame: &Frame) {
        // (what each part of a long row of operators gives is worked out once: see `Types::keep_row`)
        let kept = self.types.keep_row(expr);
        self.value(expr, frame);
        if kept {
            self.types.forget_row();
        }
    }

    fn value(&mut self, expr: &Expr, frame: &Frame) {
        let d = self.d;
        if self.types.of(expr).resolved().is_float() {
            // truncate: round toward zero for this one store
            self.float(expr, frame);
            self.emit("sub esp, 8");
            self.emit(&format!("fnstcw {}", d.word("[esp]")));
            self.emit(&format!("mov ax, {}", d.word("[esp]")));
            self.emit("or ax, 3072");
            self.emit(&format!("mov {}, ax", d.word("[esp+2]")));
            self.emit(&format!("fldcw {}", d.word("[esp+2]")));
            self.emit(&format!("fistp {}", d.dword("[esp+4]")));
            self.emit(&format!("fldcw {}", d.word("[esp]")));
            self.emit(&format!("mov eax, {}", d.dword("[esp+4]")));
            self.emit("add esp, 8");
            return;
        }
        match expr {
            Expr::Literal(Literal::Int(i)) => self.emit(&format!("mov eax, {i}")),
            Expr::Literal(Literal::Char(c)) => self.emit(&format!("mov eax, {c}")),
            Expr::Literal(Literal::String(s)) => {
                let lbl = self.string_literal(s);
                self.emit(&format!("mov eax, {}", d.address_of(&lbl)));
            }
            Expr::Variable(name) => self.load_var(name, frame),
            Expr::Cast { expr, ty } => {
                self.expr(expr, frame);
                self.narrow(ty);
            }
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => self.binary(left, op, right, Some(at), frame),
                other => self.expr(other, frame),
            },
            Expr::Unary { op: Token::Minus, expr } => {
                self.expr(expr, frame);
                self.emit("neg eax");
            }
            Expr::Unary { op: Token::Bang, expr } => {
                self.truth(expr, frame);
                self.emit("cmp eax, 0");
                self.emit("mov eax, 0");
                self.emit("sete al");
            }
            Expr::Unary { op: Token::Tilde, expr } => {
                self.expr(expr, frame);
                self.emit("not eax");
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
            Expr::Unary { op: Token::Star, expr } => match self.place(expr, frame) {
                (Ty::U8, at) => self.emit(&format!("movzx eax, {}", d.byte(&at))),
                (Ty::I8, at) => self.emit(&format!("movsx eax, {}", d.byte(&at))),
                (Ty::U16, at) => self.emit(&format!("movzx eax, {}", d.word(&at))),
                (Ty::I16, at) => self.emit(&format!("movsx eax, {}", d.word(&at))),
                (_, at) => self.emit(&format!("mov eax, {}", d.dword(&at))),
            },
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                // &variable
                Expr::Variable(var_name) => self.emit(&format!("lea eax, {}", frame.slot(var_name).at(0))),
                // &*ptr and &*(ptr ± idx): the address itself
                Expr::Unary { op: Token::Star, expr: inner } => {
                    self.address_of_deref(inner, frame);
                }
                _ => panic!("Unsupported unary & expression: {:?}", expr),
            },
            // cdecl: the arguments on the stack, the caller cleans up; the result is in eax
            Expr::Call { name, args } => self.call(name, args, frame),
            Expr::Sizeof(t) => self.emit(&format!("mov eax, {}", common::type_size(t, 4))),
            _ => panic!("Unsupported expression type for x86 generation: {:?}", expr),
        }
    }

    /// eax = `left op right` on ints and pointers; comparisons with a float side compare floats.
    /// `at` is where a division is written, for the error when it divides by zero.
    fn binary(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&Name>, frame: &Frame) {
        let (lt, rt) = (self.types.of(left).resolved(), self.types.of(right).resolved());
        if lt.is_float() || rt.is_float() {
            self.float_operands(left, right, frame);
            self.compare_floats(op);
            self.drop_stack(16);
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
            if let Some(operand) = self.int_operand(right, frame)
                && self.binary_operand(left, op, &operand, right, frame)
            {
                return;
            }
            // `y op e` (+, *, &, |, ^) with `y` a variable: `e` first (it calls nothing that could
            // change y), then y's place in the instruction
            if matches!(op, Token::Plus | Token::Star | Token::Ampersand | Token::Pipe | Token::Caret)
                && !calls(right)
                && let Some(operand) = self.int_operand(left, frame)
                && self.binary_operand(right, op, &operand, left, frame)
            {
                return;
            }
        }
        self.operands(left, right, frame); // ebx = left, eax = right

        // pointer ± int: scale the int by the size of what the pointer points to
        if matches!(op, Token::Plus | Token::Minus) && lt.is_ptr() && !rt.is_ptr() {
            self.emit(&format!("imul eax, {}", element_size(&lt)));
        } else if *op == Token::Plus && rt.is_ptr() && !lt.is_ptr() {
            self.emit(&format!("imul ebx, {}", element_size(&rt)));
        }

        match op {
            Token::Plus => self.emit("add eax, ebx"),
            Token::Minus => {
                self.emit("sub ebx, eax");
                self.emit("mov eax, ebx");
                if lt.is_ptr() && rt.is_ptr() && element_size(&lt) > 1 {
                    // pointer - pointer: the number of elements between them (an exact multiple
                    // of the size: shift, then multiply by the inverse of the odd part)
                    let (shift, inverse) = common::exact_division(element_size(&lt));
                    if shift > 0 {
                        self.emit(&format!("sar eax, {shift}"));
                    }
                    if inverse != 1 {
                        self.emit(&format!("imul eax, eax, {}", inverse as u32 as i32));
                    }
                }
            }
            Token::Star => self.emit("imul eax, ebx"),
            Token::IntDiv | Token::Percent => {
                let (normal, done) = (self.new_label(), self.new_label());
                self.emit("mov ecx, eax"); // divisor
                if let Some(at) = at {
                    let fine = self.new_label();
                    self.emit("test ecx, ecx");
                    self.emit(&format!("jnz {fine}"));
                    self.division_by_zero(at);
                    self.place_label(&fine);
                }
                // dividing by -1 negates (wrapping, as in Java and Go: idiv would trap on the
                // smallest int)
                self.emit("cmp ecx, -1");
                self.emit(&format!("jne {normal}"));
                if *op == Token::Percent {
                    self.emit("xor eax, eax");
                } else {
                    self.emit("mov eax, ebx");
                    self.emit("neg eax");
                }
                self.emit(&format!("jmp {done}"));
                self.place_label(&normal);
                self.emit("mov eax, ebx"); // dividend
                self.emit("cdq"); // sign-extend into edx
                self.emit("idiv ecx"); // eax = quotient (toward zero), edx = remainder
                if *op == Token::Percent {
                    self.emit("mov eax, edx");
                }
                self.place_label(&done);
            }
            Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual => {
                self.emit("cmp ebx, eax");
                self.emit("mov eax, 0");
                self.emit(common::set_if(op));
            }
            Token::Ampersand => self.emit("and eax, ebx"),
            Token::Pipe => self.emit("or eax, ebx"),
            Token::Caret => self.emit("xor eax, ebx"),
            Token::Shl | Token::Shr => {
                self.emit("mov ecx, eax"); // the count
                self.emit("mov eax, ebx");
                self.emit(if *op == Token::Shl { "shl eax, cl" } else { "sar eax, cl" });
            }
            _ => unreachable!("Unsupported operator generation: {:?}", op),
        }
    }
}

/// Bytes per element of what a pointer of type `t` points to: 8 for `float`s, 4 for ints,
/// characters, `f32`s and (32-bit) pointers, 1 for bytes (and a string's).
fn element_size(t: &Ty) -> i64 {
    match t.pointee() {
        p @ Ty::Array(..) => common::ty_size(&p, 4),
        Ty::Float => 8,
        p if p.is_byte() => 1,
        p if p.is_word() => 2,
        _ => 4,
    }
}
