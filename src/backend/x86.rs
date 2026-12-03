//! 32-bit x86 code generator (windows-x86, linux-x86), shared by the MASM, NASM and FASM backends.
//!
//! It walks the IR and decides which instructions to emit; everything assembler- and
//! OS-specific (operand syntax, directives, symbol names, object format) goes through
//! `Dialect`, so every backend gets each feature and fix at the same time.

use crate::backend::common::{self, Functions, Shown, VarKind};
use crate::backend::dialect::Dialect;
use crate::frontend::types::{Ty, Types};
use crate::frontend::{Expr, IRNode, Literal, PrintArg, Token, Type};
use crate::shared::{size_of_type, VAR_NAME_EXTENSION};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
struct Slot {
    offset: i32, // relative to EBP: params are positive, locals negative
    kind: VarKind,
}

impl Slot {
    /// memory operand for this slot, e.g. `[ebp-4]`; `extra` addresses inside the slot
    fn at(&self, extra: i32) -> String {
        let off = self.offset + extra;
        if off < 0 { format!("[ebp-{}]", -off) } else { format!("[ebp+{}]", off) }
    }
}

/// Stack frame layout of one function.
///
/// ```text
/// [ebp+12]  param 1
/// [ebp+8]   param 0
/// [ebp+4]   return address
/// [ebp]     saved ebp
/// [ebp-4]   saved ebx (callee-saved in every 32-bit C ABI; the code uses it as a scratch register)
/// [ebp-8]   local 0
/// ...
/// ```
/// The frame is padded so the stack is 16-byte aligned in the body, as 32-bit Linux requires at
/// every call (Windows only needs 4).
struct Frame {
    slots: HashMap<String, Slot>,
    size: u32,
}

impl Frame {
    /// `utf8`: `main` keeps the console's code page in a slot (see common::UTF8_CODE_PAGE).
    fn new(func_name: &str, params: &[(String, Type)], body: &[IRNode], utf8: bool) -> Frame {
        let mut slots = HashMap::new();

        // cdecl: caller pushes args right-to-left, so param i lives at ebp+8+4*i
        for (idx, (param, ty)) in params.iter().enumerate() {
            let name = format!("{func_name}_{param}{VAR_NAME_EXTENSION}");
            slots.insert(name, Slot { offset: 8 + 4 * idx as i32, kind: VarKind::of(ty, None) });
        }

        // every `let` anywhere in the body gets its own slot below the saved ebx
        let mut size: u32 = 4;
        for (name, kind) in common::locals(body) {
            let bytes = if kind == VarKind::Float { 8 } else { 4 };
            size += bytes;
            slots.insert(name, Slot { offset: -(size as i32), kind });
        }
        if utf8 {
            size += 4;
            slots.insert(common::CONSOLE_CODE_PAGE_SLOT.to_string(), Slot { offset: -(size as i32), kind: VarKind::Int });
        }

        Frame { slots, size }
    }

    fn slot(&self, name: &str) -> Slot {
        *self.slots
            .get(name)
            .unwrap_or_else(|| panic!("Variable '{}' not found in declarations", name))
    }
}

/// Generate a complete assembly file in `dialect`; returns (source, libraries to link).
pub fn generate(
    nodes:     &[IRNode],
    functions: &Functions,
    dialect:   Dialect,
) -> (String, Vec<String>) {
    let (externs, libraries) = common::externs_and_libraries(nodes, functions, dialect);
    let types = Types::infer(nodes);

    // code first: codegen interns every literal it uses, so the data section is complete afterwards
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

struct CodeGen<'a> {
    d: Dialect,
    functions: &'a Functions,
    types: &'a Types,
    /// `db` operands of each literal; literal `i` is labelled `lit{i}`
    literals: Vec<String>,
    literal_ids: HashMap<String, usize>,
    labels: usize,
    out: String,
    /// bytes pushed since the frame was set up (the body starts 16-byte aligned)
    depth: u32,
    /// the loops around the current statement, innermost last: (`continue` label, `break` label)
    loops: Vec<(String, String)>,
    /// the current function's return type
    returns: Type,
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

    /// Symbol to `call`: a Sulfur function or a C runtime function.
    fn call_target(&self, name: &str) -> String {
        if self.functions.contains_key(name) {
            self.d.function_symbol(name)
        } else {
            self.d.extern_symbol(name)
        }
    }

    fn function(&mut self, name: &str, params: &[(String, Type)], return_type: &Type, body: &[IRNode]) {
        let symbol = self.d.function_symbol(name);
        self.out.push_str(&self.d.function_start(&symbol));
        self.emit("push ebp");
        self.emit("mov ebp, esp");
        self.emit("push ebx");

        // params are read in place at [ebp+8+4*i]; reserve room for locals, padded so that
        // return address + ebp + ebx + locals is a multiple of 16
        let utf8 = name == "main" && common::main_sets_utf8(self.d.target);
        let frame = Frame::new(name, params, body, utf8);
        self.returns = return_type.clone();
        let locals = frame.size - 4;
        let reserve = locals + (4 + 16 - locals % 16) % 16;
        self.emit(&format!("sub esp, {reserve}"));
        self.depth = 0;
        if utf8 {
            // the console reads what's printed as UTF-8 (see common::UTF8_CODE_PAGE); Windows
            // functions remove their own arguments from the stack
            let saved = self.d.dword(&frame.slot(common::CONSOLE_CODE_PAGE_SLOT).at(0));
            self.emit(&format!("call {}", self.d.extern_symbol(common::GET_CODE_PAGE)));
            self.emit(&format!("mov {saved}, eax"));
            self.winapi_call(common::SET_CODE_PAGE, &format!("{}", common::UTF8_CODE_PAGE));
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
        if name == "main" && common::main_calls_exit(self.d.target) {
            if utf8 {
                // write out what was printed while the console reads UTF-8, then give it back its
                // code page; ebx keeps the exit code (main never returns, so nothing needs ebx)
                self.emit("mov ebx, eax");
                let pad = self.align_call(4);
                self.emit("push 0");
                self.emit(&format!("call {}", self.d.extern_symbol("fflush")));
                self.emit(&format!("add esp, {}", 4 + pad));
                self.depth -= pad;
                let saved = self.d.dword(&frame.slot(common::CONSOLE_CODE_PAGE_SLOT).at(0));
                self.winapi_call(common::SET_CODE_PAGE, &saved);
                self.emit("mov eax, ebx");
            }
            // exit(eax): see main_calls_exit
            self.align_call(4);
            self.emit("push eax");
            self.emit(&format!("call {}", self.d.extern_symbol("exit")));
            self.out.push_str(&self.d.function_end(&symbol));
            return;
        }
        let saved_ebx = self.d.dword("[ebp-4]");
        self.emit(&format!("mov ebx, {saved_ebx}"));
        self.emit("mov esp, ebp");
        self.emit("pop ebp");
        self.emit("ret");
        self.out.push_str(&self.d.function_end(&symbol));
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

    /// eax = variable `name`: bytes are read at their size, so a store through a pointer to
    /// the variable (which writes only one byte) is seen whole.
    fn load_var(&mut self, name: &str, frame: &Frame) {
        let d = self.d;
        let slot = frame.slot(name);
        match (slot.kind, self.types.var(name).resolved()) {
            (VarKind::Float, _) => {
                self.emit(&format!("fld {}", d.qword(&slot.at(0))));
                self.emit(&format!("fistp {}", d.dword("[eax]"))); // known bug: stores through eax
            }
            (_, Ty::U8) => self.emit(&format!("movzx eax, {}", d.byte(&slot.at(0)))),
            (_, Ty::I8) => self.emit(&format!("movsx eax, {}", d.byte(&slot.at(0)))),
            // ints/pointers hold their value; string vars hold the literal's address
            _ => self.emit(&format!("mov eax, {}", d.dword(&slot.at(0)))),
        }
    }

    /// Make eax a value of type `ty`: a byte keeps only its low 8 bits.
    fn narrow(&mut self, ty: &Type) {
        match ty {
            Type::U8 => self.emit("movzx eax, al"),
            Type::I8 => self.emit("movsx eax, al"),
            _ => {}
        }
    }

    /// `left` into ebx and `right` into eax
    fn operands(&mut self, left: &Expr, right: &Expr, frame: &Frame) {
        self.expr(left, frame);
        self.emit("push eax");
        self.depth += 4;
        self.expr(right, frame);
        self.emit("pop ebx");
        self.depth -= 4;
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

    /// `left && right` / `left || right`: `right` is only evaluated when `left` doesn't decide.
    fn logical(&mut self, left: &Expr, op: &Token, right: &Expr, frame: &Frame) {
        let (decided, end) = (self.new_label(), self.new_label());
        let and = *op == Token::AndAnd;
        // && stops at the first false operand, || at the first true one
        let jump = if and { "je" } else { "jne" };
        self.expr(left, frame);
        self.emit("cmp eax, 0");
        self.emit(&format!("{jump} {decided}"));
        self.expr(right, frame);
        self.emit("cmp eax, 0");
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

    /// Push the arguments right to left and call `target`; the result is in eax.
    fn call(&mut self, name: &str, args: &[Expr], frame: &Frame) {
        let bytes = 4 * args.len() as u32;
        let pad = self.align_call(bytes);
        for arg in args.iter().rev() {
            self.expr(arg, frame);
            self.emit("push eax");
            self.depth += 4;
        }
        let target = self.call_target(name);
        self.emit(&format!("call {target}"));
        if bytes + pad > 0 {
            self.emit(&format!("add esp, {}", bytes + pad));
        }
        self.depth -= bytes + pad;
    }

    fn stmt(&mut self, stmt: &IRNode, frame: &Frame, tail: &str) {
        let d = self.d;
        match stmt {
            IRNode::If { cond, then_branch, else_branch } => {
                let else_label = self.new_label();
                let end_label = self.new_label();

                self.expr(cond, frame);
                self.emit("cmp eax, 0");
                self.emit(&format!("je {else_label}"));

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
                    self.expr(cond, frame);
                    self.emit("cmp eax, 0");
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
                    let slot = frame.slot(&local.name);
                    match &local.init {
                        None => {
                            self.emit(&format!("mov {}, 0", d.dword(&slot.at(0))));
                            if slot.kind == VarKind::Float {
                                self.emit(&format!("mov {}, 0", d.dword(&slot.at(4)))); // 0.0
                            }
                        }
                        Some(Literal::Int(i)) => self.emit(&format!("mov {}, {i}", d.dword(&slot.at(0)))),
                        Some(Literal::Char(c)) => self.emit(&format!("mov {}, {c}", d.dword(&slot.at(0)))),
                        Some(Literal::Float(f)) => {
                            let bits = f.to_bits();
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(0)), bits as u32));
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(4)), (bits >> 32) as u32));
                        }
                        Some(Literal::String(s)) => {
                            let lbl = self.string_literal(s);
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(0)), d.address_of(&lbl)));
                        }
                    }
                }
            }

            IRNode::Assign { name, value } => {
                self.expr(value, frame);
                self.emit(&format!("mov {}, eax", d.dword(&frame.slot(name).at(0))));
            }

            IRNode::Print { args } => self.print(args, frame),

            IRNode::Store { dst, value } => {
                // value -> edx (note: computing the address below may clobber edx; see
                // tests/cases/xfail_store_index_call)
                self.expr(value, frame);
                self.emit("mov edx, eax");

                // address -> eax
                let stored = match dst {
                    Expr::Unary { op: Token::Star, expr: inner } => self.address_of_deref(inner, frame),
                    _ => self.address_of_deref(dst, frame),
                };
                if stored.is_byte() {
                    self.emit(&format!("mov {}, dl", d.byte("[eax]")));
                } else {
                    self.emit(&format!("mov {}, edx", d.dword("[eax]")));
                }
            }

            IRNode::Call { name, args } => self.call(name, args, frame),

            IRNode::Return(value) => {
                match value {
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

    fn print(&mut self, args: &[PrintArg], frame: &Frame) {
        let d = self.d;
        let mut pushes: u32 = 0;

        // a leading string literal is the format; the rest are pushed in reverse order
        let template = match args.first() {
            Some(PrintArg::Literal(Literal::String(t))) => Some(t),
            _ => None,
        };
        let values = if template.is_some() { &args[1..] } else { args };
        let percent = common::percent_specs(template);
        let shown: Vec<Shown> = values
            .iter()
            .enumerate()
            .map(|(i, arg)| {
                let ty = match arg {
                    PrintArg::Literal(Literal::Int(_)) => Ty::Int,
                    PrintArg::Literal(Literal::Float(_)) => Ty::Float,
                    PrintArg::Literal(Literal::String(_)) => Ty::Str,
                    PrintArg::Literal(Literal::Char(_)) => Ty::Char,
                    PrintArg::Variable(name) => match frame.slot(name).kind {
                        VarKind::Float => Ty::Float,
                        VarKind::Str => Ty::Str,
                        VarKind::Int => self.types.var(name).resolved(),
                    },
                    PrintArg::Expr(e) => self.types.of(e).resolved(),
                };
                match (Shown::of(&ty, percent.get(i).copied().flatten()), arg) {
                    // a float only prints as one from a variable or a literal, for now
                    (Shown::Float, PrintArg::Expr(_)) => Shown::Number,
                    (shown, _) => shown,
                }
            })
            .collect();

        // characters are printed as text: 8 bytes of stack for each one's UTF-8, below the values
        let chars = shown.iter().filter(|s| **s == Shown::Char).count() as u32;
        if chars > 0 {
            self.emit(&format!("sub esp, {}", 8 * chars));
            self.depth += 8 * chars;
        }
        let buffers = self.depth; // the depth at which buffer 0 is at [esp]
        let mut buffer = chars;

        // align for the call: the format (4 bytes) plus every value (doubles take 8)
        let bytes: u32 = 4 + shown.iter().map(|s| if *s == Shown::Float { 8 } else { 4 }).sum::<u32>();
        let pad = self.align_call(bytes);

        let mut specs: Vec<&'static str> = Vec::new();
        for (arg, how) in values.iter().zip(&shown).rev() {
            match (arg, how) {
                (PrintArg::Literal(Literal::Float(f)), _) => {
                    let lbl = self.literal(&format!("{f}"));
                    self.emit(&format!("fld {}", d.qword(&format!("[{lbl}]"))));
                    self.emit(&format!("push {}", d.dword(&format!("[{lbl}+4]"))));
                    self.emit(&format!("push {}", d.dword(&format!("[{lbl}]"))));
                    pushes += 2;
                    self.depth += 8;
                }
                (PrintArg::Variable(name), Shown::Float) => {
                    let slot = frame.slot(name);
                    self.emit(&format!("push {}", d.dword(&slot.at(4))));
                    self.emit(&format!("push {}", d.dword(&slot.at(0))));
                    pushes += 2;
                    self.depth += 8;
                }
                _ => {
                    match arg {
                        PrintArg::Literal(Literal::Int(i)) => self.emit(&format!("mov eax, {i}")),
                        PrintArg::Literal(Literal::Char(c)) => self.emit(&format!("mov eax, {c}")),
                        PrintArg::Literal(Literal::String(s)) => {
                            let lbl = self.string_literal(s);
                            self.emit(&format!("mov eax, {}", d.address_of(&lbl)));
                        }
                        PrintArg::Variable(name) => self.load_var(name, frame),
                        PrintArg::Expr(e) => self.expr(e, frame),
                        PrintArg::Literal(Literal::Float(_)) => unreachable!(),
                    }
                    if *how == Shown::Char {
                        buffer -= 1;
                        let offset = self.depth - buffers + 8 * buffer;
                        self.emit(&format!("lea ecx, [esp+{offset}]"));
                        let labels = [(); 5].map(|_| self.new_label());
                        for line in common::utf8_encode("eax", "al", "ecx", "edx", "dl", |m| d.byte(m), labels) {
                            match line.strip_suffix(':') {
                                Some(label) => self.place_label(label),
                                None => self.emit(&line),
                            }
                        }
                        self.emit("mov eax, ecx");
                    }
                    self.emit("push eax");
                    pushes += 1;
                    self.depth += 4;
                }
            }
            specs.push(how.spec());
        }
        specs.reverse();

        let format = common::printf_format(template, &specs);

        let fmt_lbl = self.string_literal(&format);
        self.emit(&format!("push {}", d.address_of(&fmt_lbl)));
        pushes += 1;
        self.depth += 4;
        let printf = d.extern_symbol("printf");
        self.emit(&format!("call {printf}"));
        self.emit(&format!("add esp, {}", pushes * 4 + pad));
        self.depth -= pushes * 4 + pad;
        if chars > 0 {
            self.emit(&format!("add esp, {}", 8 * chars));
            self.depth -= 8 * chars;
        }
    }

    /// Evaluate `expr` into eax.
    fn expr(&mut self, expr: &Expr, frame: &Frame) {
        let d = self.d;
        match expr {
            Expr::Literal(Literal::Int(i)) => self.emit(&format!("mov eax, {i}")),
            Expr::Literal(Literal::String(s)) => {
                let lbl = self.string_literal(s);
                self.emit(&format!("mov eax, {}", d.address_of(&lbl)));
            }
            Expr::Literal(Literal::Char(c)) => self.emit(&format!("mov eax, {c}")),
            Expr::Variable(name) => self.load_var(name, frame),
            Expr::Cast { expr, ty } => {
                self.expr(expr, frame);
                self.narrow(ty);
            }
            Expr::Unary { op: Token::Minus, expr } => {
                self.expr(expr, frame);
                self.emit("neg eax");
            }
            Expr::Unary { op: Token::Bang, expr } => {
                self.expr(expr, frame);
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
                self.expr(cond, frame);
                self.emit("cmp eax, 0");
                self.emit(&format!("je {other}"));
                self.expr(then, frame);
                self.emit(&format!("jmp {end}"));
                self.place_label(&other);
                self.expr(otherwise, frame);
                self.place_label(&end);
            }
            Expr::Chain { operands, ops } => self.chain(operands, ops, frame),
            Expr::Binary { left, op, right } => {
                let (lt, rt) = (self.types.of(left), self.types.of(right));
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
                            // pointer - pointer: the number of elements between them
                            self.emit(&format!("sar eax, {}", element_size(&lt).trailing_zeros()));
                        }
                    }
                    Token::Star => self.emit("imul eax, ebx"),
                    Token::Slash | Token::Percent => {
                        self.emit("mov ecx, eax"); // divisor
                        self.emit("mov eax, ebx"); // dividend
                        self.emit("cdq"); // sign-extend into edx
                        self.emit("idiv ecx"); // eax = quotient, edx = remainder
                        if *op == Token::Percent {
                            self.emit("mov eax, edx");
                        }
                    }
                    Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual => {
                        self.emit("cmp ebx, eax");
                        self.emit("mov eax, 0");
                        self.emit(match op {
                            Token::Less => "setl al",
                            Token::LessEqual => "setle al",
                            Token::Greater => "setg al",
                            Token::GreaterEqual => "setge al",
                            Token::EqualEqual => "sete al",
                            _ => "setne al",
                        });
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
            Expr::Unary { op: Token::Star, expr } => match self.address_of_deref(expr, frame) {
                Ty::U8 => self.emit(&format!("movzx eax, {}", d.byte("[eax]"))),
                Ty::I8 => self.emit(&format!("movsx eax, {}", d.byte("[eax]"))),
                _ => self.emit(&format!("mov eax, {}", d.dword("[eax]"))),
            },
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                // &variable
                Expr::Variable(var_name) => self.emit(&format!("lea eax, {}", frame.slot(var_name).at(0))),
                // &*ptr and &*(ptr ± idx): the address itself
                Expr::Unary { op: Token::Star, expr: inner } => match &**inner {
                    Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => {
                        self.index_address(left, op, right, frame);
                    }
                    _ => self.expr(inner, frame),
                },
                _ => panic!("Unsupported unary & expression: {:?}", expr),
            },
            // cdecl: push args right-to-left, caller cleans up; the result is in eax
            Expr::Call { name, args } => self.call(name, args, frame),
            Expr::Sizeof(t) => self.emit(&format!("mov eax, {}", size_of_type(t))),
            _ => panic!("Unsupported expression type for x86 generation: {:?}", expr),
        }
    }
}

/// Bytes per element of what a pointer of type `t` points to: 4 for ints, characters and
/// (32-bit) pointers, 1 for bytes (and a string's).
fn element_size(t: &Ty) -> i64 {
    match t.pointee() {
        Ty::Float => 8,
        p if p.is_byte() => 1,
        _ => 4,
    }
}
