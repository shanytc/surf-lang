//! Pieces shared by the 32-bit (`x86.rs`) and 64-bit (`x64.rs`) code generators.

use crate::backend::dialect::Dialect;
use crate::backend::target::{Os, Target};
use crate::frontend::{Expr, IRNode, Literal, PrintArg, Token, Type};
use std::collections::{HashMap, HashSet};

/// Function name -> (parameters, return type).
pub type Functions = HashMap<String, (Vec<(String, Type)>, Type)>;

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

/// The Windows import library that provides a C runtime / Win32 function (default `msvcrt.lib`).
pub fn library_for(sym: &str) -> &'static str {
    RUNTIME_LOOKUP
        .iter()
        .find(|(s, _)| *s == sym)
        .map(|(_, lib)| *lib)
        .unwrap_or("msvcrt.lib") // sensible default
}

/// What a variable holds, which decides how `print` formats it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarKind {
    /// ints and pointers
    Int,
    /// a double
    Float,
    /// the address of a string literal
    Str,
}

/// `setl al` etc.: al = 1 if the last `cmp` found `op` true (signed).
pub fn set_if(op: &Token) -> &'static str {
    match op {
        Token::Less => "setl al",
        Token::LessEqual => "setle al",
        Token::Greater => "setg al",
        Token::GreaterEqual => "setge al",
        Token::EqualEqual => "sete al",
        _ => "setne al",
    }
}

/// `jge` etc.: the jump taken when the last `cmp` found `op` false (signed).
pub fn jump_unless(op: &Token) -> &'static str {
    match op {
        Token::Less => "jge",
        Token::LessEqual => "jg",
        Token::Greater => "jle",
        Token::GreaterEqual => "jl",
        Token::EqualEqual => "jne",
        _ => "je",
    }
}

impl VarKind {
    /// How a variable of type `ty` (as written) with initial value `init` is printed.
    pub fn of(ty: &Type, init: Option<&Literal>) -> VarKind {
        match (ty, init) {
            (Type::Float, _) | (_, Some(Literal::Float(_))) => VarKind::Float,
            (Type::String, _) | (_, Some(Literal::String(_))) => VarKind::Str,
            _ => VarKind::Int,
        }
    }
}

/// Every local declared anywhere in a function body, in declaration order.
pub fn locals(body: &[IRNode]) -> Vec<(String, VarKind)> {
    fn walk(stmt: &IRNode, out: &mut Vec<(String, VarKind)>) {
        match stmt {
            IRNode::VarDecl(locals) => {
                for local in locals {
                    out.push((local.name.clone(), VarKind::of(&local.ty, local.init.as_ref())));
                }
            }
            IRNode::If { then_branch, else_branch, .. } => {
                for s in then_branch.iter().chain(else_branch.iter().flatten()) {
                    walk(s, out);
                }
            }
            IRNode::Loop { body, step, .. } => {
                for s in body.iter().chain(step) {
                    walk(s, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for stmt in body {
        walk(stmt, &mut out);
    }
    out
}

/// The C functions a program calls (sorted) and the Windows libraries providing them
/// (in first-use order).
/// Whether `main` ends the program by calling the C runtime's `exit` instead of returning.
///
/// On Windows `main` is the process's entry point itself, with no C runtime startup code around
/// it. Returning from it only ends the main thread: the process lives on while any other thread
/// does (the Windows loader keeps worker threads around for a while), its exit code comes from
/// whichever thread ends last, and msvcrt's buffered output is only written when the process
/// finally ends. Calling `exit(code)`, as C's startup code does, flushes the output and ends the
/// process with `main`'s result. On Linux and macOS, C's startup code calls `main` and does this.
pub fn main_calls_exit(target: Target) -> bool {
    target.os == Os::Windows
}

pub fn externs_and_libraries(nodes: &[IRNode], functions: &Functions, target: Target) -> (Vec<String>, Vec<String>) {
    let mut libraries = Vec::new();
    let mut externs = HashSet::new();
    if main_calls_exit(target) && functions.contains_key("main") {
        externs.insert("exit".to_string());
        libraries.push(library_for("exit").to_string());
    }
    for n in nodes {
        if let IRNode::Function { body, .. } = n {
            for stmt in body {
                collect_libs(stmt, functions, &mut libraries, &mut externs);
            }
        }
    }
    let mut externs: Vec<String> = externs.into_iter().collect();
    externs.sort();
    (externs, libraries)
}

fn collect_libs(stmt: &IRNode, defined: &Functions, libs: &mut Vec<String>, extrns: &mut HashSet<String>) {
    fn add(name: &str, libs: &mut Vec<String>, extrns: &mut HashSet<String>) {
        extrns.insert(name.to_string());
        let lib = library_for(name);
        if !libs.iter().any(|l| l == lib) {
            libs.push(lib.to_string());
        }
    }
    fn walk_expr(e: &Expr, defined: &Functions, libs: &mut Vec<String>, extrns: &mut HashSet<String>) {
        match e {
            Expr::Call { name, args } => {
                if !defined.contains_key(name) {
                    add(name, libs, extrns);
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
            Expr::Ternary { cond, then, otherwise } => {
                for e in [cond, then, otherwise] {
                    walk_expr(e, defined, libs, extrns);
                }
            }
            Expr::Chain { operands, .. } => {
                for e in operands {
                    walk_expr(e, defined, libs, extrns);
                }
            }
            _ => {}
        }
    }

    match stmt {
        IRNode::Assign { value, .. } | IRNode::Return(Some(value)) => walk_expr(value, defined, libs, extrns),
        IRNode::Print { args } => {
            add("printf", libs, extrns);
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
            for n in then_branch.iter().chain(else_branch.iter().flatten()) {
                collect_libs(n, defined, libs, extrns);
            }
        }
        IRNode::Loop { cond, body, step } => {
            if let Some(cond) = cond {
                walk_expr(cond, defined, libs, extrns);
            }
            for n in body.iter().chain(step) {
                collect_libs(n, defined, libs, extrns);
            }
        }
        IRNode::VarDecl(_) | IRNode::Return(None) | IRNode::Function { .. } | IRNode::Break(_) | IRNode::Continue(_) => {}
    }
}

/// Encode a Sulfur string literal as `db` operands, e.g. `"hi",10`.
/// Printable text goes in double quotes; quotes and control characters become byte values,
/// which MASM, NASM and FASM all accept without dialect-specific escaping. `\n` is a single
/// line feed: C's stdio on Windows turns it into CR LF itself.
pub fn encode_string(src: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut chars = src.chars().peekable();

    while let Some(ch) = chars.next() {
        let ch = if ch == '\\' {
            match chars.peek().copied() {
                Some('n') => { chars.next(); '\n' }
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
            if !text.is_empty() {
                parts.push(format!("\"{text}\""));
                text.clear();
            }
            parts.push((ch as u32).to_string());
        } else {
            text.push(ch);
        }
    }
    if !text.is_empty() {
        parts.push(format!("\"{text}\""));
    }
    parts.join(",")
}

/// The data section holding every literal (`lit<i> db ...,0`); empty if there are none
/// (FASM would otherwise write an empty PE section, which Windows rejects).
pub fn data_section(dialect: Dialect, literals: &[String]) -> String {
    if literals.is_empty() {
        return String::new();
    }
    let mut s = dialect.data_section().to_string();
    for (i, operands) in literals.iter().enumerate() {
        if operands.is_empty() {
            s.push_str(&format!("lit{i} db 0\n"));
        } else {
            s.push_str(&format!("lit{i} db {operands},0\n"));
        }
    }
    s
}

/// The printf format for a `print`: its template (if the first argument is a string) and the
/// conversion of each value argument (`%d`, `%f`, `%s`). Panics on a placeholder count mismatch.
pub fn printf_format(template: Option<&String>, specs: &[&str]) -> String {
    match template {
        Some(tmpl) => {
            let brace_cnt = tmpl.matches("{}").count();
            if brace_cnt > 0 {
                if brace_cnt != specs.len() {
                    panic!("{} placeholders but {} argument(s) given", brace_cnt, specs.len());
                }
                with_trailing_nl(fill_placeholders(tmpl, specs))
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
