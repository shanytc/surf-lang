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
//! Temporaries use rax, r11, rcx, rdx and xmm0-2; no callee-saved register is touched (except rbx
//! in `main`, which never returns), so nothing needs saving.

use crate::backend::common::{self, Functions, Shown, VarKind};
use crate::backend::dialect::Dialect;
use crate::backend::target::Os;
use crate::frontend::runtime;
use crate::frontend::types::{c_double_function, Ty, Types};
use crate::frontend::{Expr, IRNode, Literal, PrintArg, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;
use std::collections::{BTreeSet, HashMap};

const SYSV_ARGS: [&str; 6] = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];
const WIN_ARGS: [&str; 4] = ["rcx", "rdx", "r8", "r9"];

#[derive(Debug, Clone)]
struct Slot {
    offset: i32, // relative to RBP
    kind: VarKind,
    /// a global variable's symbol (its place is in the data section, not the frame)
    global: Option<String>,
}

impl Slot {
    fn local(offset: i32, kind: VarKind) -> Slot {
        Slot { offset, kind, global: None }
    }

    fn at(&self) -> String {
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
    slots: HashMap<String, Slot>,
    size: u32,
    spills: Vec<Spill>,
    /// `f32` parameters passed on the stack (as doubles, see `CodeGen::call`), made 4-byte on entry
    stack_singles: Vec<Slot>,
}

impl Frame {
    fn new(func_name: &str, params: &[(String, Type)], body: &[IRNode], os: Os, types: &Types, globals: &[common::Global]) -> Frame {
        let mut slots: HashMap<String, Slot> = globals
            .iter()
            .map(|g| (g.name.clone(), Slot { offset: 0, kind: g.kind, global: Some(g.symbol.clone()) }))
            .collect();
        let mut spills = Vec::new();
        let mut stack_singles = Vec::new();
        let mut size: u32 = 0;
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
            let slot = match (&register, os) {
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
            match register {
                Some(register) => spills.push(Spill { register, slot: slot.clone(), ty }),
                None if ty == Ty::F32 => stack_singles.push(slot.clone()),
                None => {}
            }
            slots.insert(name, slot);
        }
        for (name, kind, area) in common::locals(body) {
            // an area (a struct's bytes) takes whole 8-byte slots, so it's 8-byte aligned
            size += area.map_or(8, |bytes| (bytes.max(1) as u32).div_ceil(8) * 8);
            slots.insert(name, Slot::local(-(size as i32), kind));
        }
        Frame { slots, size: size.div_ceil(16) * 16, spills, stack_singles }
    }

    fn slot(&self, name: &str) -> Slot {
        self.slots
            .get(name)
            .unwrap_or_else(|| panic!("Variable '{}' not found in declarations", name))
            .clone()
    }
}

/// Generate a complete 64-bit assembly file in `dialect`; returns (source, libraries to link).
pub fn generate(
    nodes:     &[IRNode],
    functions: &Functions,
    dialect:   Dialect,
) -> (String, Vec<String>) {
    let types = Types::infer(nodes);
    let mut cg = CodeGen {
        d: dialect,
        functions,
        types: &types,
        literals: Vec::new(),
        literal_ids: HashMap::new(),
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

    // the program's functions, then the runtime functions they use, which may use others
    let mut emitted: Vec<&IRNode> = Vec::new();
    for n in nodes {
        if let IRNode::Function { name, params, return_type, body } = n
            && !runtime::is_runtime(name)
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
    let console = common::main_sets_utf8(dialect.target) && functions.contains_key("main");
    if console {
        cg.restore_console();
    }

    let (mut externs, mut libraries) = common::externs_and_libraries(&emitted, functions, dialect);
    for f in &cg.c_functions {
        common::add_extern(f, dialect.target, &mut externs, &mut libraries);
    }
    let globals: Vec<String> = if console { vec![dialect.function_symbol(common::CODE_PAGE_GLOBAL)] } else { Vec::new() };
    let mut asm = dialect.file_header(&externs, &libraries);
    asm.push_str(&common::data_section(dialect, &cg.literals, &globals, &cg.globals));
    asm.push_str(dialect.code_section());
    asm.push_str(&cg.out);
    asm.push_str(&dialect.file_footer(&externs));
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

struct CodeGen<'a> {
    d: Dialect,
    functions: &'a Functions,
    types: &'a Types,
    /// `db` operands of each literal; literal `i` is labelled `lit{i}`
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
    runtime: BTreeSet<String>,
    /// C functions the generated code calls by itself (`fmod` for `%` on floats)
    c_functions: Vec<String>,
    /// the program's global variables
    globals: Vec<common::Global>,
}

impl CodeGen<'_> {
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
        } else {
            4
        }
    }

    /// The type of variable `name`.
    fn var_ty(&self, name: &str, frame: &Frame) -> Ty {
        match frame.slot(name).kind {
            VarKind::Float => Ty::Float,
            VarKind::Str => Ty::Str,
            VarKind::Int => self.types.var(name).resolved(),
        }
    }

    /// rax = the int, character, byte or pointer of type `ty` at the address in rax: pointers
    /// whole, ints and characters sign-extended from 4 bytes, bytes from 1.
    fn load(&mut self, ty: &Ty) {
        let mem = if ty.is_ptr() { self.qword("[rax]") } else if ty.is_byte() { self.byte("[rax]") } else { self.dword("[rax]") };
        match ty {
            t if t.is_ptr() => self.emit(&format!("mov rax, {mem}")),
            Ty::U8 => self.emit(&format!("movzx eax, {mem}")),
            Ty::I8 => self.emit(&format!("movsx rax, {mem}")),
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
        let slot = frame.slot(name);
        let ty = self.var_ty(name, frame);
        if ty.is_ptr() {
            let mem = self.qword(&slot.at());
            self.emit(&format!("mov rax, {mem}"));
        } else if ty.is_byte() {
            let mem = self.byte(&slot.at());
            self.emit(&format!("{} {}, {mem}", if ty == Ty::U8 { "movzx" } else { "movsx" }, if ty == Ty::U8 { "eax" } else { "rax" }));
        } else {
            let mem = self.dword(&slot.at());
            self.emit(&format!("movsxd rax, {mem}"));
        }
    }

    /// Make rax a value of type `ty`: a byte keeps only its low 8 bits.
    fn narrow(&mut self, ty: &Type) {
        match ty {
            Type::U8 => self.emit("movzx eax, al"),
            Type::I8 => self.emit("movsx rax, al"),
            _ => {}
        }
    }

    fn function(&mut self, name: &str, params: &[(String, Type)], return_type: &Type, body: &[IRNode]) {
        let symbol = self.d.function_symbol(name);
        self.out.push_str(&self.d.function_start(&symbol));
        self.emit("push rbp");
        self.emit("mov rbp, rsp");

        let frame = Frame::new(name, params, body, self.d.target.os, self.types, &self.globals);
        self.returns = return_type.clone();
        self.returns_ty = self.types.returns(name).resolved();
        if frame.size > 0 {
            self.emit(&format!("sub rsp, {}", frame.size));
        }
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
        self.depth = 0;
        if name == "main" && common::main_sets_utf8(self.d.target) {
            // the console reads what's printed as UTF-8 until the program ends (see
            // common::UTF8_CODE_PAGE); 32 bytes of shadow space, keeping rsp 16-byte aligned
            let saved = self.dword(&format!("[{}]", self.d.function_symbol(common::CODE_PAGE_GLOBAL)));
            self.emit("sub rsp, 32");
            self.emit(&format!("call {}", self.d.extern_symbol(common::GET_CODE_PAGE)));
            self.emit(&format!("mov {saved}, eax"));
            self.emit(&format!("mov ecx, {}", common::UTF8_CODE_PAGE));
            self.emit(&format!("call {}", self.d.extern_symbol(common::SET_CODE_PAGE)));
            self.emit(&format!("lea rcx, [{}]", self.d.function_symbol(common::RESTORE_CONSOLE)));
            self.emit(&format!("call {}", self.d.extern_symbol("atexit")));
            self.emit("add rsp, 32");
        }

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
        if matches!(return_type, Type::Void) {
            self.emit("xor eax, eax");
        }
        if name == "main" && common::main_calls_exit(self.d.target) {
            // exit(eax), Microsoft x64 ABI: see main_calls_exit. rsp is 16-byte aligned here
            // (depth 0); the 32 bytes are exit's shadow space.
            self.emit("sub rsp, 32");
            self.emit("mov ecx, eax");
            self.emit(&format!("call {}", self.d.extern_symbol("exit")));
            self.out.push_str(&self.d.function_end(&symbol));
            return;
        }
        self.emit("mov rsp, rbp");
        self.emit("pop rbp");
        self.emit("ret");
        self.out.push_str(&self.d.function_end(&symbol));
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
        self.expr(left, frame);
        self.push("rax");
        self.expr(right, frame);
        self.pop("r11");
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

    /// Compute the address `*expr` refers to into rax; returns the type stored there. A base
    /// whose type isn't known points to ints.
    fn address_of_deref(&mut self, expr: &Expr, frame: &Frame) -> Ty {
        match expr {
            Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => {
                let (lt, rt) = (self.types.of(left), self.types.of(right));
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
        self.runtime.insert(name.to_string());
        let symbol = self.d.function_symbol(name);
        self.emit_call(&symbol, classes, false);
    }

    fn stmt(&mut self, stmt: &IRNode, frame: &Frame, tail: &str) {
        match stmt {
            IRNode::If { cond, then_branch, else_branch } => {
                let else_label = self.new_label();
                let end_label = self.new_label();
                self.truth(cond, frame);
                self.emit("cmp rax, 0");
                self.emit(&format!("je {else_label}"));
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
                    self.truth(cond, frame);
                    self.emit("cmp rax, 0");
                    self.emit(&format!("je {exit}"));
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
                for local in locals.iter().filter(|l| !matches!(l.ty, Type::Array(..))) {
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
                        (Some(Literal::Int(i)), _) => self.emit(&format!("mov {slot}, {}", Self::int(*i))),
                        (Some(Literal::Char(c)), _) => self.emit(&format!("mov {slot}, {c}")),
                        (Some(Literal::String(s)), _) => {
                            let lbl = self.string_literal(s);
                            self.emit(&format!("lea rax, [{lbl}]"));
                            self.emit(&format!("mov {slot}, rax"));
                        }
                        // no value: 0 (0.0 too)
                        _ => self.emit(&format!("mov {slot}, 0")),
                    }
                }
            }

            IRNode::Assign { name, value } => {
                let ty = self.var_ty(name, frame);
                let at = frame.slot(name).at();
                if ty.is_float() {
                    self.float(value, frame);
                    self.store_float(&ty, &at);
                } else {
                    self.expr(value, frame);
                    let slot = self.qword(&at);
                    self.emit(&format!("mov {slot}, rax"));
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
                } else {
                    let mem = self.dword("[rax]");
                    self.emit(&format!("mov {mem}, edx"));
                }
            }

            IRNode::Call { name, args } => self.call(name, args, frame),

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
        // a leading string literal is the format; values are evaluated right to left, as on
        // 32-bit, and pushed so that value i ends up at [rsp + 8*i]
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
        let mut next_buffer = total;

        let mut classes = Vec::new();
        for ((value, how), ty) in values.iter().zip(&shown).zip(&types).rev() {
            next_buffer -= room(how);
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
        }
        classes.reverse();

        let fmt_lbl = self.string_literal(&format);
        self.emit(&format!("lea rax, [{fmt_lbl}]"));
        self.push("rax");
        classes.insert(0, ArgClass::Int);

        let printf = self.d.extern_symbol("printf");
        self.emit_call(&printf, &classes, true);
        if total > 0 {
            self.emit(&format!("add rsp, {}", 8 * total));
            self.depth -= total;
        }
    }

    /// Call `name` with `args` (evaluated right to left). An int result is left in rax, a float in
    /// xmm0. Each argument goes as the callee takes it: as a Sulfur function's parameter is typed,
    /// as a C math function's prototype says (an int becomes a double), else by its own type.
    fn call(&mut self, name: &str, args: &[Expr], frame: &Frame) {
        // a function the runtime stands in for (see runtime::replacement), or a built-in that
        // depends on its arguments' type (abs, min, max)
        let user = self.functions.contains_key(name) && !runtime::is_runtime(name);
        let name = match runtime::stand_in(name, self.d.target) {
            Some(stand_in) if !user => stand_in,
            _ if runtime::typed_builtin(name) && !user => {
                let call = Expr::Call { name: name.to_string(), args: args.to_vec() };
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
        for (arg, class) in args.iter().zip(&classes).rev() {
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
        let sulfur = self.functions.contains_key(name);
        if runtime::is_runtime(name) {
            self.runtime.insert(name.to_string());
        }
        let target = if sulfur {
            self.d.function_symbol(name)
        } else {
            self.d.extern_symbol(common::c_function(name, self.d.target))
        };
        // C functions may be variadic (printf): floats go in both registers on Windows
        self.emit_call(&target, &classes, !sulfur);

        // C functions returning int leave the upper half of rax undefined
        let result = self.types.returns(name).resolved();
        if !sulfur && !result.is_ptr() && !result.is_float() {
            self.sign_extend();
        }
    }

    /// Emit a call whose arguments were pushed so that argument i is at [rsp + 8*i]; pops them.
    fn emit_call(&mut self, symbol: &str, classes: &[ArgClass], variadic: bool) {
        let n = classes.len();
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
            let from = self.qword(&format!("[rsp+{}]", base + 8 * i));
            let to = self.qword(&format!("[rsp+{}]", 8 * (shadow + j)));
            self.emit(&format!("mov rax, {from}"));
            self.emit(&format!("mov {to}, rax"));
        }
        for (i, reg, float) in &registers {
            let from = self.qword(&format!("[rsp+{}]", base + 8 * i));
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
                let loaded = self.address_of_deref(expr, frame);
                self.load_float(&loaded, "[rax]");
            }
            _ => panic!("Unsupported float expression for x64 generation: {:?}", expr),
        }
    }

    /// xmm0 = `left op right` for `+ - * / %` with a float side (or `/`, which divides exactly).
    /// `at` is where a division is written, for the error when it divides by zero.
    fn float_binary(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&String>, frame: &Frame) {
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
                self.emit_call(&fmod, &[ArgClass::Float, ArgClass::Float], false);
            }
            _ => unreachable!("not a float operator: {op:?}"),
        }
        if self.types.of(&Expr::Binary { left: Box::new(left.clone()), op: op.clone(), right: Box::new(right.clone()) }) == Ty::F32 {
            self.round_single();
        }
    }

    /// Evaluate `expr` into rax. A float is truncated to an int (`int(x)`, `x as int`).
    fn expr(&mut self, expr: &Expr, frame: &Frame) {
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
                self.truth(cond, frame);
                self.emit("cmp rax, 0");
                self.emit(&format!("je {other}"));
                self.expr(then, frame);
                self.emit(&format!("jmp {end}"));
                self.place_label(&other);
                self.expr(otherwise, frame);
                self.place_label(&end);
            }
            Expr::Chain { operands, ops } => self.chain(operands, ops, frame),
            Expr::Binary { left, op, right } => self.binary(left, op, right, None, frame),
            Expr::Unary { op: Token::Star, expr } => {
                let loaded = self.address_of_deref(expr, frame);
                self.load(&loaded);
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
    fn binary(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&String>, frame: &Frame) {
        let (lt, rt) = (self.types.of(left).resolved(), self.types.of(right).resolved());
        if lt.is_float() || rt.is_float() {
            self.float_operands(left, right, frame);
            self.compare_floats(op);
            return;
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
                self.emit("cmp r11, rax");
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
