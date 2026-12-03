//! 32-bit x86 code generator shared by the MASM, NASM and FASM backends.
//!
//! It walks the IR and decides which instructions to emit; everything assembler-specific
//! (operand syntax, directives, symbol names) goes through `Dialect`, so every backend gets
//! each feature and fix at the same time.

use crate::backend::dialect::Dialect;
use crate::frontend::{Expr, IRNode, Literal, PrintArg, Token, Type};
use crate::shared::{size_of_type, VAR_NAME_EXTENSION};
use std::collections::{HashMap, HashSet};

type Functions = HashMap<String, (Vec<(String, Type)>, Type)>;

static RUNTIME_LOOKUP: &[(&str, &str)] = &[
    // C runtime
    ("printf", "msvcrt.lib"),
    ("scanf",  "msvcrt.lib"),
    ("malloc", "msvcrt.lib"),
    ("free",   "msvcrt.lib"),
    ("memcpy", "msvcrt.lib"),
    // Win32 kernel (examples)
    ("CreateFileA", "kernel32.lib"),
    ("CloseHandle", "kernel32.lib"),
];

/// The import library that provides a C runtime / Win32 function (default `msvcrt.lib`).
pub fn library_for(sym: &str) -> &'static str {
    RUNTIME_LOOKUP
        .iter()
        .find(|(s, _)| *s == sym)
        .map(|(_, lib)| *lib)
        .unwrap_or("msvcrt.lib") // sensible default
}

#[derive(Debug, Clone, Copy)]
enum VarKind {
    Int,   // 4 bytes (ints and pointers)
    Float, // 8 bytes (real8)
    Str,   // 4 bytes, holds the address of a string literal
}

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
/// [ebp-4]   local 0
/// ...       (`size` bytes reserved with `sub esp, size`)
/// ```
struct Frame {
    slots: HashMap<String, Slot>,
    size: u32,
}

impl Frame {
    fn new(func_name: &str, params: &[(String, Type)], body: &[IRNode]) -> Frame {
        let mut slots = HashMap::new();

        // cdecl: caller pushes args right-to-left, so param i lives at ebp+8+4*i
        for (idx, (param, _)) in params.iter().enumerate() {
            let name = format!("{func_name}_{param}{VAR_NAME_EXTENSION}");
            slots.insert(name, Slot { offset: 8 + 4 * idx as i32, kind: VarKind::Int });
        }

        // every `let` anywhere in the body gets its own slot below ebp
        let mut locals = Vec::new();
        for stmt in body {
            collect_vars(stmt, &mut locals);
        }

        let mut size: u32 = 0;
        for (name, lit) in locals {
            let (kind, bytes) = match lit {
                Literal::Int(_)    => (VarKind::Int, 4),
                Literal::Float(_)  => (VarKind::Float, 8),
                Literal::String(_) => (VarKind::Str, 4),
            };
            size += bytes;
            slots.insert(name, Slot { offset: -(size as i32), kind });
        }

        Frame { slots, size }
    }

    fn slot(&self, name: &str) -> Slot {
        *self.slots
            .get(name)
            .unwrap_or_else(|| panic!("Variable '{}' not found in declarations", name))
    }
}

/// Encode a Sulfur string literal as `db` operands, e.g. `"hi",13,10`.
/// Printable text goes in double quotes; quotes and control characters become byte values,
/// which MASM, NASM and FASM all accept without dialect-specific escaping.
fn encode_string(src: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut chars = src.chars().peekable();

    while let Some(ch) = chars.next() {
        let ch = if ch == '\\' {
            match chars.peek().copied() {
                Some('n') => {
                    chars.next();
                    push_bytes(&mut parts, &mut text, &[13, 10]); // \n is CR LF
                    continue;
                }
                Some('r') => { chars.next(); '\r' }
                Some('t') => { chars.next(); '\t' }
                Some('\\') => { chars.next(); '\\' }
                Some('"') => { chars.next(); '"' }
                _ => '\\', // unknown escape: keep the backslash
            }
        } else {
            ch
        };

        if ch == '"' || (ch as u32) < 32 {
            push_bytes(&mut parts, &mut text, &[ch as u32]);
        } else {
            text.push(ch);
        }
    }
    flush_text(&mut parts, &mut text);
    parts.join(",")
}

fn flush_text(parts: &mut Vec<String>, text: &mut String) {
    if !text.is_empty() {
        parts.push(format!("\"{text}\""));
        text.clear();
    }
}

fn push_bytes(parts: &mut Vec<String>, text: &mut String, bytes: &[u32]) {
    flush_text(parts, text);
    parts.extend(bytes.iter().map(|b| b.to_string()));
}

/// Generate a complete assembly file in `dialect`; returns (source, libraries to link).
pub fn generate(
    nodes:     &[IRNode],
    functions: &Functions,
    ptr_vars:  &HashSet<String>,
    dialect:   Dialect,
) -> (String, Vec<String>) {
    let mut libraries = Vec::new();
    let mut externs = HashSet::new();
    for n in nodes {
        if let IRNode::Function { body, .. } = n {
            for stmt in body {
                collect_libs(stmt, functions, &mut libraries, &mut externs);
            }
        }
    }
    let mut externs: Vec<String> = externs.into_iter().collect();
    externs.sort();

    // code first: codegen interns every literal it uses, so the data section is complete afterwards
    let mut cg = CodeGen {
        d: dialect,
        functions,
        ptr_vars,
        literals: Vec::new(),
        literal_ids: HashMap::new(),
        labels: 0,
        out: String::new(),
    };
    for n in nodes {
        if let IRNode::Function { name, params, return_type, body } = n {
            cg.function(name, params, return_type, body);
        }
    }

    let mut asm = dialect.file_header(&externs, &libraries);
    // no data section without data: FASM would write an empty PE section, which Windows rejects
    if !cg.literals.is_empty() {
        asm.push_str(dialect.data_section());
    }
    for (i, operands) in cg.literals.iter().enumerate() {
        if operands.is_empty() {
            asm.push_str(&format!("lit{i} db 0\n"));
        } else {
            asm.push_str(&format!("lit{i} db {operands},0\n"));
        }
    }
    asm.push_str(dialect.code_section());
    asm.push_str(&cg.out);
    asm.push_str(&dialect.file_footer(&externs));
    (asm, libraries)
}

struct CodeGen<'a> {
    d: Dialect,
    functions: &'a Functions,
    ptr_vars: &'a HashSet<String>,
    /// `db` operands of each literal; literal `i` is labelled `lit{i}`
    literals: Vec<String>,
    literal_ids: HashMap<String, usize>,
    labels: usize,
    out: String,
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
        self.literal(&encode_string(s))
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

        // params are read in place at [ebp+8+4*i]; reserve room for locals
        let frame = Frame::new(name, params, body);
        if frame.size > 0 {
            self.emit(&format!("sub esp, {}", frame.size));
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
        self.emit("mov esp, ebp");
        self.emit("pop ebp");
        self.emit("ret");
        self.out.push_str(&self.d.function_end(&symbol));
    }

    /// `eax = ebx ± eax * 4`: pointer plus a scaled int index
    fn ptr_add(&mut self, op: &Token) {
        self.emit("imul eax, 4"); // index *= 4 (sizeof i32)
        match op {
            Token::Plus => self.emit("add eax, ebx"),
            Token::Minus => {
                self.emit("sub ebx, eax");
                self.emit("mov eax, ebx");
            }
            _ => unreachable!(),
        }
    }

    /// `left` into ebx and `right` into eax
    fn operands(&mut self, left: &Expr, right: &Expr, frame: &Frame) {
        self.expr(left, frame);
        self.emit("push eax");
        self.expr(right, frame);
        self.emit("pop ebx");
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

            IRNode::While { cond, body } => {
                let start_label = self.new_label();
                let exit_label = self.new_label();

                self.place_label(&start_label);
                self.expr(cond, frame);
                self.emit("cmp eax, 0");
                self.emit(&format!("je {exit_label}"));

                // `tail` is the function's return label: a `return` in the body must leave the function
                for inner in body {
                    self.stmt(inner, frame, tail);
                }

                self.emit(&format!("jmp {start_label}"));
                self.place_label(&exit_label);
            }

            // (re)initialise locals every time the `let` executes
            IRNode::VarDecl(decls) => {
                for (name, init) in decls {
                    let slot = frame.slot(name);
                    match init {
                        None => self.emit(&format!("mov {}, 0", d.dword(&slot.at(0)))),
                        Some(Literal::Int(i)) => self.emit(&format!("mov {}, {i}", d.dword(&slot.at(0)))),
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
                match dst {
                    Expr::Unary { op: Token::Star, expr: inner } => match &**inner {
                        // *(ptr ± idx): scaled address, no dereference
                        Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => {
                            self.operands(left, right, frame);
                            self.ptr_add(op);
                        }
                        // *ptr: the pointer itself
                        _ => self.expr(inner, frame),
                    },
                    // ptr ± idx (from `ptr[idx] = ...`)
                    Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => {
                        self.operands(left, right, frame);
                        self.ptr_add(op);
                    }
                    _ => self.expr(dst, frame),
                }

                self.emit(&format!("mov {}, edx", d.dword("[eax]")));
            }

            IRNode::Call { name, args } => {
                for arg in args.iter().rev() {
                    self.expr(arg, frame);
                    self.emit("push eax");
                }
                let target = self.call_target(name);
                self.emit(&format!("call {target}"));
                self.emit(&format!("add esp, {}", args.len() * 4));
            }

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
        let d = self.d;
        let mut pushes = 0;

        // a leading string literal is the format; the rest are pushed in reverse order
        let template = match args.first() {
            Some(PrintArg::Literal(Literal::String(t))) => Some(t),
            _ => None,
        };
        let values = if template.is_some() { &args[1..] } else { args };

        let mut specs: Vec<&'static str> = Vec::new();
        for arg in values.iter().rev() {
            match arg {
                PrintArg::Literal(Literal::Int(i)) => {
                    self.emit(&format!("push {i}"));
                    specs.push("%d");
                    pushes += 1;
                }
                PrintArg::Literal(Literal::Float(f)) => {
                    let lbl = self.literal(&format!("{f}"));
                    self.emit(&format!("fld {}", d.qword(&format!("[{lbl}]"))));
                    self.emit(&format!("push {}", d.dword(&format!("[{lbl}+4]"))));
                    self.emit(&format!("push {}", d.dword(&format!("[{lbl}]"))));
                    specs.push("%f");
                    pushes += 2;
                }
                PrintArg::Literal(Literal::String(s)) => {
                    let lbl = self.string_literal(s);
                    self.emit(&format!("push {}", d.address_of(&lbl)));
                    specs.push("%s");
                    pushes += 1;
                }
                PrintArg::Variable(name) => {
                    let slot = frame.slot(name);
                    match slot.kind {
                        VarKind::Int => {
                            self.emit(&format!("push {}", d.dword(&slot.at(0))));
                            specs.push("%d");
                            pushes += 1;
                        }
                        VarKind::Float => {
                            self.emit(&format!("push {}", d.dword(&slot.at(4))));
                            self.emit(&format!("push {}", d.dword(&slot.at(0))));
                            specs.push("%f");
                            pushes += 2;
                        }
                        VarKind::Str => {
                            self.emit(&format!("push {}", d.dword(&slot.at(0))));
                            specs.push("%s");
                            pushes += 1;
                        }
                    }
                }
                PrintArg::Expr(e) => {
                    self.expr(e, frame);
                    self.emit("push eax");
                    specs.push("%d");
                    pushes += 1;
                }
            }
        }
        specs.reverse();

        let format = match template {
            Some(tmpl) => {
                let brace_cnt = tmpl.matches("{}").count();
                if brace_cnt > 0 {
                    if brace_cnt != specs.len() {
                        panic!("{} placeholders but {} argument(s) given", brace_cnt, specs.len());
                    }
                    with_trailing_nl(fill_placeholders(tmpl, &specs))
                } else if tmpl.contains('%') {
                    let count = tmpl.matches("%d").count() + tmpl.matches("%f").count() + tmpl.matches("%s").count();
                    if count != specs.len() {
                        panic!("{} '%-style' specifier(s) but {} argument(s) given", count, specs.len());
                    }
                    with_trailing_nl(tmpl.clone())
                } else {
                    // plain text, plus a spec per extra argument
                    with_trailing_nl(format!("{tmpl}{}", specs.concat()))
                }
            }
            // no template: one spec per argument (a lone literal prints as %d)
            None if specs.is_empty() => with_trailing_nl("%d".to_string()),
            None => with_trailing_nl(specs.concat()),
        };

        let fmt_lbl = self.string_literal(&format);
        self.emit(&format!("push {}", d.address_of(&fmt_lbl)));
        pushes += 1;
        let printf = d.extern_symbol("printf");
        self.emit(&format!("call {printf}"));
        self.emit(&format!("add esp, {}", pushes * 4));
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
            Expr::Variable(name) => {
                let slot = frame.slot(name);
                match slot.kind {
                    // ints/pointers hold their value; string vars hold the literal's address
                    VarKind::Int | VarKind::Str => self.emit(&format!("mov eax, {}", d.dword(&slot.at(0)))),
                    VarKind::Float => {
                        self.emit(&format!("fld {}", d.qword(&slot.at(0))));
                        self.emit(&format!("fistp {}", d.dword("[eax]"))); // known bug: stores through eax
                    }
                }
            }
            Expr::Unary { op: Token::Minus, expr } => {
                self.expr(expr, frame);
                self.emit("neg eax");
            }
            Expr::Binary { left, op, right } => {
                self.operands(left, right, frame); // ebx = left, eax = right

                // pointer ± int: scale the int
                if matches!(op, Token::Plus | Token::Minus) && is_pointer_like(left, self.ptr_vars) && is_integer_like(right) {
                    self.emit("imul eax, 4"); // sizeof(int)
                }

                match op {
                    Token::Plus => self.emit("add eax, ebx"),
                    Token::Minus => {
                        self.emit("sub ebx, eax");
                        self.emit("mov eax, ebx");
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
                    Token::AndAnd | Token::OrOr => {
                        // both sides are evaluated (no short-circuit)
                        self.emit("cmp ebx, 0");
                        self.emit("setne bl"); // bl = (left != 0)
                        self.emit("cmp eax, 0");
                        self.emit("setne al"); // al = (right != 0)
                        self.emit(if *op == Token::AndAnd { "and al, bl" } else { "or al, bl" });
                        self.emit("movzx eax, al");
                    }
                    Token::Ampersand => self.emit("and eax, ebx"),
                    Token::Pipe => self.emit("or eax, ebx"),
                    _ => unreachable!("Unsupported operator generation: {:?}", op),
                }
            }
            Expr::Unary { op: Token::Star, expr } => {
                match &**expr {
                    // *(ptr ± idx)
                    Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => {
                        self.operands(left, right, frame);
                        self.ptr_add(op);
                    }
                    _ => self.expr(expr, frame),
                }
                self.emit(&format!("mov eax, {}", d.dword("[eax]")));
            }
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                // &variable
                Expr::Variable(var_name) => self.emit(&format!("lea eax, {}", frame.slot(var_name).at(0))),
                // &*ptr and &*(ptr ± idx): the address itself
                Expr::Unary { op: Token::Star, expr: inner } => match &**inner {
                    Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => {
                        self.operands(left, right, frame);
                        self.ptr_add(op);
                    }
                    _ => self.expr(inner, frame),
                },
                _ => panic!("Unsupported unary & expression: {:?}", expr),
            },
            Expr::Call { name, args } => {
                // cdecl: push args right-to-left, caller cleans up; the result is in eax
                for arg in args.iter().rev() {
                    self.expr(arg, frame);
                    self.emit("push eax");
                }
                let target = self.call_target(name);
                self.emit(&format!("call {target}"));
                if !args.is_empty() {
                    self.emit(&format!("add esp, {}", args.len() * 4));
                }
            }
            Expr::Sizeof(t) => self.emit(&format!("mov eax, {}", size_of_type(t))),
            _ => panic!("Unsupported expression type for x86 generation: {:?}", expr),
        }
    }
}

fn collect_libs(
    stmt: &IRNode,
    defined: &Functions,
    libs: &mut Vec<String>,       // preserves order for the final assembly file
    extrns: &mut HashSet<String>, // tracks *symbols* already declared
) {
    fn walk_expr(e: &Expr, defined: &Functions, libs: &mut Vec<String>, extrns: &mut HashSet<String>) {
        match e {
            Expr::Call { name, args } => {
                if !defined.contains_key(name) {
                    extrns.insert(name.clone());
                    let lib = library_for(name);
                    if !libs.iter().any(|l| l == lib) {
                        libs.push(lib.to_string());
                    }
                }
                for a in args {
                    walk_expr(a, defined, libs, extrns);
                }
            }
            Expr::Unary { expr, .. } => walk_expr(expr, defined, libs, extrns),
            Expr::Binary { left, right, .. } => {
                walk_expr(left, defined, libs, extrns);
                walk_expr(right, defined, libs, extrns);
            }
            _ => {}
        }
    }

    match stmt {
        IRNode::Assign { value, .. } | IRNode::Return(Some(value)) => walk_expr(value, defined, libs, extrns),

        IRNode::Print { args } => {
            extrns.insert("printf".into());
            let lib = library_for("printf");
            if !libs.iter().any(|l| l == lib) {
                libs.push(lib.to_string());
            }
            for p in args {
                if let PrintArg::Expr(e) = p {
                    walk_expr(e, defined, libs, extrns);
                }
            }
        }

        IRNode::Store { dst, value } => {
            walk_expr(dst, defined, libs, extrns);
            walk_expr(value, defined, libs, extrns);
        }

        IRNode::Call { name, args } => {
            let call = Expr::Call { name: name.clone(), args: args.clone() };
            walk_expr(&call, defined, libs, extrns);
        }

        IRNode::If { cond, then_branch, else_branch } => {
            walk_expr(cond, defined, libs, extrns);
            for n in then_branch {
                collect_libs(n, defined, libs, extrns);
            }
            for n in else_branch.iter().flatten() {
                collect_libs(n, defined, libs, extrns);
            }
        }
        IRNode::While { cond, body } => {
            walk_expr(cond, defined, libs, extrns);
            for n in body {
                collect_libs(n, defined, libs, extrns);
            }
        }

        IRNode::VarDecl(_) | IRNode::Return(None) | IRNode::Function { .. } => {}
    }
}

fn collect_vars<'a>(stmt: &'a IRNode, out: &mut Vec<(String, &'a Literal)>) {
    match stmt {
        IRNode::VarDecl(decls) => {
            for (name, value) in decls {
                // no initialiser means 0
                let lit = value.as_ref().unwrap_or(&Literal::Int(0));
                out.push((name.clone(), lit));
            }
        }
        IRNode::If { then_branch, else_branch, .. } => {
            for s in then_branch {
                collect_vars(s, out);
            }
            for s in else_branch.iter().flatten() {
                collect_vars(s, out);
            }
        }
        IRNode::While { body, .. } => {
            for s in body {
                collect_vars(s, out);
            }
        }
        _ => {}
    }
}

fn fill_placeholders(tmpl: &str, specs: &[&str]) -> String {
    let mut out = String::new();
    let mut it = specs.iter();
    let mut chars = tmpl.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '{' && chars.peek() == Some(&'}') {
            chars.next(); // skip the '}'
            match it.next() {
                Some(s) => out.push_str(s),
                None => out.push_str("{}"), // too many `{}`: keep literally
            }
        } else {
            out.push(ch);
        }
    }

    // left-over specs are appended, like the "no {}" case
    for s in it {
        out.push_str(s);
    }
    out
}

fn with_trailing_nl(mut s: String) -> String {
    if !s.ends_with("\\n") {
        s.push_str("\\n");
    }
    s
}

fn is_pointer_like(expr: &Expr, ptr_vars: &HashSet<String>) -> bool {
    match expr {
        // a variable previously marked as a pointer
        Expr::Variable(name) => ptr_vars.contains(name),
        // taking an address always yields a pointer
        Expr::Unary { op: Token::Ampersand, .. } => true,
        // pointer ± integer is still a pointer
        Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => {
            is_pointer_like(left, ptr_vars) && is_integer_like(right)
        }
        // everything else (including *ptr) is not a pointer
        _ => false,
    }
}

fn is_integer_like(expr: &Expr) -> bool {
    matches!(expr, Expr::Literal(Literal::Int(_)) | Expr::Variable(_))
}
