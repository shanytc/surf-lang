//! 64-bit x86 code generator (windows-x64, linux-x64, macos-x64), shared by the MASM (ml64),
//! NASM and FASM backends.
//!
//! Value model: every variable has an 8-byte stack slot. Ints are 32-bit: arithmetic is done on
//! the low 32 bits and the result is sign-extended (`movsxd`), so values wrap exactly as on the
//! 32-bit targets and every int in a 64-bit register is the sign extension of its 32-bit value.
//! Pointers are full 64-bit. Which values are pointers, and what they point to, comes from
//! `frontend::types::Types`: ints on the heap take 4 bytes, pointers 8.
//!
//! Calls follow the target's ABI: Microsoft x64 on Windows (rcx, rdx, r8, r9, then the stack
//! after a 32-byte shadow area), System V AMD64 on Linux and macOS (rdi, rsi, rdx, rcx, r8, r9,
//! doubles in xmm0-7, al = number of vector registers for variadic calls). The stack is 16-byte
//! aligned at every call. Temporaries use rax, r11, rcx and rdx; no callee-saved register is
//! touched, so nothing needs saving.

use crate::backend::common::{self, Functions, VarKind};
use crate::backend::dialect::Dialect;
use crate::backend::target::Os;
use crate::frontend::types::{Ty, Types};
use crate::frontend::{Expr, IRNode, Literal, PrintArg, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;
use std::collections::HashMap;

const SYSV_ARGS: [&str; 6] = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];
const WIN_ARGS: [&str; 4] = ["rcx", "rdx", "r8", "r9"];

#[derive(Debug, Clone, Copy)]
struct Slot {
    offset: i32, // relative to RBP
    kind: VarKind,
}

impl Slot {
    fn at(&self) -> String {
        if self.offset < 0 { format!("[rbp-{}]", -self.offset) } else { format!("[rbp+{}]", self.offset) }
    }
}

/// Stack frame of one function: an 8-byte slot per variable, 16-byte aligned.
///
/// Windows: parameter i lives in the caller's home/stack area at `[rbp+16+8*i]` (the first four
/// arrive in registers and are stored there). System V: the first six arrive in registers and
/// get local slots; the rest are at `[rbp+16+8*(i-6)]`.
struct Frame {
    slots: HashMap<String, Slot>,
    size: u32,
    /// (register, slot) of parameters to store on entry
    spills: Vec<(&'static str, Slot)>,
}

impl Frame {
    fn new(func_name: &str, params: &[(String, Type)], body: &[IRNode], os: Os) -> Frame {
        let mut slots = HashMap::new();
        let mut spills = Vec::new();
        let mut size: u32 = 0;
        for (i, (param, ty)) in params.iter().enumerate() {
            let name = format!("{func_name}_{param}{VAR_NAME_EXTENSION}");
            let kind = VarKind::of(ty, None);
            let slot = if os == Os::Windows {
                let slot = Slot { offset: 16 + 8 * i as i32, kind };
                if i < WIN_ARGS.len() {
                    spills.push((WIN_ARGS[i], slot));
                }
                slot
            } else if i < SYSV_ARGS.len() {
                size += 8;
                let slot = Slot { offset: -(size as i32), kind };
                spills.push((SYSV_ARGS[i], slot));
                slot
            } else {
                Slot { offset: 16 + 8 * (i - SYSV_ARGS.len()) as i32, kind }
            };
            slots.insert(name, slot);
        }
        for (name, kind) in common::locals(body) {
            size += 8;
            slots.insert(name, Slot { offset: -(size as i32), kind });
        }
        Frame { slots, size: size.div_ceil(16) * 16, spills }
    }

    fn slot(&self, name: &str) -> Slot {
        *self.slots
            .get(name)
            .unwrap_or_else(|| panic!("Variable '{}' not found in declarations", name))
    }
}

/// Generate a complete 64-bit assembly file in `dialect`; returns (source, libraries to link).
pub fn generate(
    nodes:     &[IRNode],
    functions: &Functions,
    dialect:   Dialect,
) -> (String, Vec<String>) {
    let (externs, libraries) = common::externs_and_libraries(nodes, functions, dialect.target);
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
    };
    for n in nodes {
        if let IRNode::Function { name, params, return_type, body } = n {
            cg.function(name, params, return_type, body);
        }
    }

    let mut asm = dialect.file_header(&externs, &libraries);
    asm.push_str(&common::data_section(dialect, &cg.literals));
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

    /// Re-establish the int invariant: rax = sign extension of eax.
    fn sign_extend(&mut self) {
        self.emit("movsxd rax, eax");
    }

    /// An int literal as the 32-bit value it stands for.
    fn int(i: i64) -> i64 {
        i as i32 as i64
    }

    /// Bytes per element a pointer of type `t` steps over: 8 for pointers to pointers (and
    /// floats), else 4.
    fn element_size(t: &Ty) -> i64 {
        let pointee = t.pointee();
        if pointee.is_ptr() || pointee == Ty::Float { 8 } else { 4 }
    }

    fn function(&mut self, name: &str, params: &[(String, Type)], return_type: &Type, body: &[IRNode]) {
        let symbol = self.d.function_symbol(name);
        self.out.push_str(&self.d.function_start(&symbol));
        self.emit("push rbp");
        self.emit("mov rbp, rsp");

        let frame = Frame::new(name, params, body, self.d.target.os);
        if frame.size > 0 {
            self.emit(&format!("sub rsp, {}", frame.size));
        }
        for (reg, slot) in &frame.spills {
            let slot = self.qword(&slot.at());
            self.emit(&format!("mov {slot}, {reg}"));
        }
        self.depth = 0;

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
            self.emit("mov ecx, eax");
            self.emit("sub rsp, 32");
            self.emit(&format!("call {}", self.d.extern_symbol("exit")));
            self.out.push_str(&self.d.function_end(&symbol));
            return;
        }
        self.emit("mov rsp, rbp");
        self.emit("pop rbp");
        self.emit("ret");
        self.out.push_str(&self.d.function_end(&symbol));
    }

    /// `left && right` / `left || right`: `right` is only evaluated when `left` doesn't decide.
    fn logical(&mut self, left: &Expr, op: &Token, right: &Expr, frame: &Frame) {
        let (decided, end) = (self.new_label(), self.new_label());
        let and = *op == Token::AndAnd;
        // && stops at the first false operand, || at the first true one
        let jump = if and { "je" } else { "jne" };
        self.expr(left, frame);
        self.emit("cmp rax, 0");
        self.emit(&format!("{jump} {decided}"));
        self.expr(right, frame);
        self.emit("cmp rax, 0");
        self.emit(&format!("{jump} {decided}"));
        self.emit(&format!("mov eax, {}", u8::from(and)));
        self.emit(&format!("jmp {end}"));
        self.place_label(&decided);
        self.emit(&format!("mov eax, {}", u8::from(!and)));
        self.place_label(&end);
    }

    /// `a < b < c`: each comparison in turn; the first that fails makes the result 0.
    fn chain(&mut self, operands: &[Expr], ops: &[Token], frame: &Frame) {
        let (fail, end) = (self.new_label(), self.new_label());
        self.expr(&operands[0], frame);
        for (i, op) in ops.iter().enumerate() {
            self.push("rax");
            self.expr(&operands[i + 1], frame);
            self.pop("r11");
            self.emit("cmp r11, rax");
            if i + 1 < ops.len() {
                // rax keeps this operand: it's the left side of the next comparison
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

    /// `left` into r11 and `right` into rax.
    fn operands(&mut self, left: &Expr, right: &Expr, frame: &Frame) {
        self.expr(left, frame);
        self.push("rax");
        self.expr(right, frame);
        self.pop("r11");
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

    fn stmt(&mut self, stmt: &IRNode, frame: &Frame, tail: &str) {
        match stmt {
            IRNode::If { cond, then_branch, else_branch } => {
                let else_label = self.new_label();
                let end_label = self.new_label();
                self.expr(cond, frame);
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
                    self.expr(cond, frame);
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
                for local in locals {
                    let slot = self.qword(&frame.slot(&local.name).at());
                    match &local.init {
                        None => self.emit(&format!("mov {slot}, 0")),
                        Some(Literal::Int(i)) => self.emit(&format!("mov {slot}, {}", Self::int(*i))),
                        Some(Literal::Float(f)) => {
                            self.emit(&format!("mov rax, {}", f.to_bits() as i64));
                            self.emit(&format!("mov {slot}, rax"));
                        }
                        Some(Literal::String(s)) => {
                            let lbl = self.string_literal(s);
                            self.emit(&format!("lea rax, [{lbl}]"));
                            self.emit(&format!("mov {slot}, rax"));
                        }
                    }
                }
            }

            IRNode::Assign { name, value } => {
                self.expr(value, frame);
                let slot = self.qword(&frame.slot(name).at());
                self.emit(&format!("mov {slot}, rax"));
            }

            IRNode::Print { args } => self.print(args, frame),

            IRNode::Store { dst, value } => {
                // value -> rdx (computing the address may clobber rdx, as on 32-bit; see
                // tests/cases/xfail_store_index_call)
                self.expr(value, frame);
                self.emit("mov rdx, rax");
                let stored = match dst {
                    Expr::Unary { op: Token::Star, expr: address } => self.address_of_deref(address, frame),
                    // ptr[idx] = ... arrives as ptr + idx
                    _ => self.address_of_deref(dst, frame),
                };
                if stored.is_ptr() {
                    let mem = self.qword("[rax]");
                    self.emit(&format!("mov {mem}, rdx"));
                } else {
                    let mem = self.dword("[rax]");
                    self.emit(&format!("mov {mem}, edx"));
                }
            }

            IRNode::Call { name, args } => self.call(name, args, frame),

            IRNode::Return(value) => {
                match value {
                    Some(expr) => self.expr(expr, frame),
                    None => self.emit("xor eax, eax"),
                }
                self.emit(&format!("jmp {tail}"));
            }

            IRNode::Function { .. } => {}
        }
    }

    fn print(&mut self, args: &[PrintArg], frame: &Frame) {
        // a leading string literal is the format; values are evaluated right to left, as on
        // 32-bit, and pushed so that value i ends up at [rsp + 8*i]
        let template = match args.first() {
            Some(PrintArg::Literal(Literal::String(t))) => Some(t),
            _ => None,
        };
        let values = if template.is_some() { &args[1..] } else { args };

        let mut specs: Vec<&'static str> = Vec::new();
        let mut classes = Vec::new();
        for arg in values.iter().rev() {
            let (spec, class) = match arg {
                PrintArg::Literal(Literal::Int(i)) => {
                    self.emit(&format!("mov rax, {}", Self::int(*i)));
                    ("%d", ArgClass::Int)
                }
                PrintArg::Literal(Literal::Float(_)) => panic!("printing a float literal is not supported yet"),
                PrintArg::Literal(Literal::String(s)) => {
                    let lbl = self.string_literal(s);
                    self.emit(&format!("lea rax, [{lbl}]"));
                    ("%s", ArgClass::Int)
                }
                PrintArg::Variable(name) => {
                    let slot = frame.slot(name);
                    let mem = self.qword(&slot.at());
                    self.emit(&format!("mov rax, {mem}"));
                    // as declared, or as a string if that's what it holds
                    let kind = if slot.kind == VarKind::Int && self.types.var(name) == Ty::Str { VarKind::Str } else { slot.kind };
                    match kind {
                        VarKind::Int => ("%d", ArgClass::Int),
                        VarKind::Float => ("%f", ArgClass::Float),
                        VarKind::Str => ("%s", ArgClass::Int),
                    }
                }
                PrintArg::Expr(e) => {
                    self.expr(e, frame);
                    (if self.types.of(e) == Ty::Str { "%s" } else { "%d" }, ArgClass::Int)
                }
            };
            self.push("rax");
            specs.push(spec);
            classes.push(class);
        }
        specs.reverse();
        classes.reverse();

        let format = common::printf_format(template, &specs);
        let fmt_lbl = self.string_literal(&format);
        self.emit(&format!("lea rax, [{fmt_lbl}]"));
        self.push("rax");
        classes.insert(0, ArgClass::Int);

        let printf = self.d.extern_symbol("printf");
        self.emit_call(&printf, &classes, true);
    }

    /// Call `name` with `args` (evaluated right to left); the result is left in rax.
    fn call(&mut self, name: &str, args: &[Expr], frame: &Frame) {
        for arg in args.iter().rev() {
            self.expr(arg, frame);
            self.push("rax");
        }
        let target = if self.functions.contains_key(name) {
            self.d.function_symbol(name)
        } else {
            self.d.extern_symbol(name)
        };
        self.emit_call(&target, &vec![ArgClass::Int; args.len()], false);

        // C functions returning int leave the upper half of rax undefined
        let external = !self.functions.contains_key(name);
        if external && !self.types.of(&Expr::Call { name: name.to_string(), args: Vec::new() }).is_ptr() {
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
                    registers.push((i, WIN_ARGS[i].to_string(), false));
                    if *class == ArgClass::Float {
                        registers.push((i, format!("xmm{i}"), true)); // varargs: both copies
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

    /// Evaluate `expr` into rax.
    fn expr(&mut self, expr: &Expr, frame: &Frame) {
        match expr {
            Expr::Literal(Literal::Int(i)) => self.emit(&format!("mov rax, {}", Self::int(*i))),
            Expr::Literal(Literal::String(s)) => {
                let lbl = self.string_literal(s);
                self.emit(&format!("lea rax, [{lbl}]"));
            }
            Expr::Variable(name) => {
                let slot = frame.slot(name);
                let mem = self.qword(&slot.at());
                if slot.kind == VarKind::Float {
                    self.emit(&format!("cvttsd2si eax, {mem}")); // truncate the double to an int
                    self.sign_extend();
                } else {
                    self.emit(&format!("mov rax, {mem}"));
                }
            }
            Expr::Unary { op: Token::Minus, expr } => {
                self.expr(expr, frame);
                self.emit("neg eax");
                self.sign_extend();
            }
            Expr::Unary { op: Token::Bang, expr } => {
                self.expr(expr, frame);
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
                self.expr(cond, frame);
                self.emit("cmp rax, 0");
                self.emit(&format!("je {other}"));
                self.expr(then, frame);
                self.emit(&format!("jmp {end}"));
                self.place_label(&other);
                self.expr(otherwise, frame);
                self.place_label(&end);
            }
            Expr::Chain { operands, ops } => self.chain(operands, ops, frame),
            Expr::Binary { left, op, right } => self.binary(left, op, right, frame),
            Expr::Unary { op: Token::Star, expr } => {
                let loaded = self.address_of_deref(expr, frame);
                if loaded.is_ptr() {
                    let mem = self.qword("[rax]");
                    self.emit(&format!("mov rax, {mem}"));
                } else {
                    let mem = self.dword("[rax]");
                    self.emit(&format!("movsxd rax, {mem}"));
                }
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
                let size = match t {
                    Type::Int => 4,
                    Type::Float => 8,
                    // `sizeof(void)`, `sizeof(_)` and `sizeof(auto)` are rejected by the parser
                    Type::Void | Type::Infer | Type::Auto => 0,
                    Type::String | Type::Pointer(_) => self.d.target.pointer_size(),
                };
                self.emit(&format!("mov rax, {size}"));
            }
            _ => panic!("Unsupported expression type for x64 generation: {:?}", expr),
        }
    }

    fn binary(&mut self, left: &Expr, op: &Token, right: &Expr, frame: &Frame) {
        let (lt, rt) = (self.types.of(left), self.types.of(right));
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
                self.emit(&format!("sar rax, {}", Self::element_size(&lt).trailing_zeros()));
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
            Token::Slash | Token::Percent => {
                self.emit("mov ecx, eax"); // divisor
                self.emit("mov eax, r11d"); // dividend
                self.emit("cdq");
                self.emit("idiv ecx"); // eax = quotient, edx = remainder
                if *op == Token::Percent {
                    self.emit("mov eax, edx");
                }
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
