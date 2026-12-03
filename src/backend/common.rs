//! Pieces shared by the 32-bit (`x86.rs`) and 64-bit (`x64.rs`) code generators.

use crate::backend::dialect::Dialect;
use crate::backend::target::{Os, Target};
use crate::frontend::types::Ty;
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
    ("GetConsoleOutputCP", "kernel32.lib"),
    ("SetConsoleOutputCP", "kernel32.lib"),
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

/// The Windows console's code page while `main` runs (UTF-8), and the slot that keeps the one it
/// had before.
///
/// Sulfur's strings and characters are UTF-8, but a Windows console reads a program's bytes in
/// its code page, which is an old one (437 in the US) unless someone changed it: `é` would show
/// as `├⌐`. So `main` switches the console to UTF-8 (65001) as it starts and, before it ends,
/// writes out everything printed and switches it back, leaving the shell as it was.
pub const UTF8_CODE_PAGE: u32 = 65001;
pub const CONSOLE_CODE_PAGE_SLOT: &str = "sf_console_code_page";

/// Whether `main` sets the console to UTF-8 (see [`UTF8_CODE_PAGE`]).
pub fn main_sets_utf8(target: Target) -> bool {
    target.os == Os::Windows
}

/// The Windows functions `main` calls for [`UTF8_CODE_PAGE`]. They're imported by their plain
/// names, like C functions; on 32-bit Windows they remove their own arguments from the stack
/// (stdcall). See `toolchain::link` for MASM32's linker, whose kernel32.lib names them otherwise.
pub const GET_CODE_PAGE: &str = "GetConsoleOutputCP";
pub const SET_CODE_PAGE: &str = "SetConsoleOutputCP";

pub fn externs_and_libraries(nodes: &[IRNode], functions: &Functions, dialect: Dialect) -> (Vec<String>, Vec<String>) {
    let target = dialect.target;
    let mut libraries = Vec::new();
    let mut externs = HashSet::new();
    if main_calls_exit(target) && functions.contains_key("main") {
        externs.insert("exit".to_string());
        libraries.push(library_for("exit").to_string());
    }
    if main_sets_utf8(target) && functions.contains_key("main") {
        for f in ["fflush", GET_CODE_PAGE, SET_CODE_PAGE] {
            if !libraries.iter().any(|l| l == library_for(f)) {
                libraries.push(library_for(f).to_string());
            }
            externs.insert(f.to_string());
        }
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
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => walk_expr(expr, defined, libs, extrns),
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

/// The bytes of a Sulfur string literal: its text in UTF-8, with escapes replaced. `\n` is a
/// single line feed (C's stdio on Windows turns it into CR LF itself); `\x41` is a byte and
/// `\u{1F600}` a character. An unknown escape keeps its backslash.
pub fn string_bytes(src: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut chars = src.chars().peekable();
    while let Some(ch) = chars.next() {
        let ch = if ch == '\\' {
            match chars.peek().copied() {
                Some('n') => { chars.next(); '\n' }
                Some('r') => { chars.next(); '\r' }
                Some('t') => { chars.next(); '\t' }
                Some('0') => { chars.next(); '\0' }
                Some('\\') => { chars.next(); '\\' }
                Some('"') => { chars.next(); '"' }
                Some('\'') => { chars.next(); '\'' }
                Some('x') => {
                    let digits: String = chars.clone().skip(1).take(2).collect();
                    match u8::from_str_radix(&digits, 16) {
                        Ok(byte) if digits.len() == 2 => {
                            chars.nth(2);
                            bytes.push(byte);
                            continue;
                        }
                        _ => '\\',
                    }
                }
                Some('u') => {
                    let rest: String = chars.clone().skip(1).take_while(|&c| c != '}').collect();
                    let code = rest.strip_prefix('{').and_then(|hex| u32::from_str_radix(hex, 16).ok()).and_then(char::from_u32);
                    match code {
                        Some(c) => {
                            chars.nth(rest.chars().count() + 1); // `u`, `{` and the digits, then `}`
                            c
                        }
                        None => '\\',
                    }
                }
                _ => '\\',
            }
        } else {
            ch
        };
        let mut buf = [0; 4];
        bytes.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
    }
    bytes
}

/// Encode a Sulfur string literal as `db` operands, e.g. `"hi",10`.
/// Printable ASCII goes in double quotes; quotes, control characters and the bytes of other
/// characters become numbers, which MASM, NASM and FASM all accept without dialect-specific
/// escaping.
pub fn encode_string(src: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut text = String::new();
    for byte in string_bytes(src) {
        if byte == b'"' || !(32..127).contains(&byte) {
            if !text.is_empty() {
                parts.push(format!("\"{text}\""));
                text.clear();
            }
            parts.push(byte.to_string());
        } else {
            text.push(char::from(byte));
        }
    }
    if !text.is_empty() {
        parts.push(format!("\"{text}\""));
    }
    parts.join(",")
}

/// How `print` shows one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// a number (`%d`)
    Number,
    /// text a pointer points to (`%s`): strings and pointers to bytes
    Text,
    /// a character, as UTF-8 text made at run time (`%s`)
    Char,
    /// a double (`%f`)
    Float,
}

impl Shown {
    /// How a value of type `ty` is shown: by its type, unless the format's `%` placeholder for it
    /// (`spec`: `d`, `s`, `c` or `f`) says otherwise.
    pub fn of(ty: &Ty, spec: Option<char>) -> Shown {
        match spec {
            Some('d') => Shown::Number,
            Some('c') => Shown::Char,
            Some('s') if *ty == Ty::Char => Shown::Char,
            Some('s') => Shown::Text,
            Some('f') => Shown::Float,
            _ if *ty == Ty::Char => Shown::Char,
            _ if ty.is_text() => Shown::Text,
            _ if *ty == Ty::Float => Shown::Float,
            _ => Shown::Number,
        }
    }

    /// Its printf conversion.
    pub fn spec(self) -> &'static str {
        match self {
            Shown::Number => "%d",
            Shown::Text | Shown::Char => "%s",
            Shown::Float => "%f",
        }
    }
}

/// The `%d`/`%s`/`%c`/`%f` placeholders of a C-style `print` format, in order (the letter of
/// each); `None` for a format with `{}` placeholders or none.
pub fn percent_specs(template: Option<&String>) -> Vec<Option<char>> {
    let Some(t) = template.filter(|t| !t.contains("{}") && t.contains('%')) else { return Vec::new() };
    let mut specs = Vec::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' && let Some(&next) = chars.peek() && matches!(next, 'd' | 's' | 'c' | 'f') {
            specs.push(Some(next));
            chars.next();
        }
    }
    specs
}

/// Instructions that write character `value` (a 32-bit register) as UTF-8, with a 0 after it,
/// to the 5 bytes at register `buf`. A value that isn't a character becomes U+FFFD (�).
/// `tmp` is a scratch register and `tmp8` its low byte; `byte` makes a byte memory operand, and
/// `labels` are five fresh labels. Lines ending in `:` are labels. Leaves `value` changed.
pub fn utf8_encode(value: &str, value8: &str, buf: &str, tmp: &str, tmp8: &str, byte: impl Fn(&str) -> String, labels: [String; 5]) -> Vec<String> {
    let [valid, two, three, four, done] = labels;
    let at = |i: usize| byte(&if i == 0 { format!("[{buf}]") } else { format!("[{buf}+{i}]") });
    let mut code = vec![
        // above U+10FFFF (or negative): U+FFFD
        format!("cmp {value}, 1114112"),
        format!("jb {valid}"),
        format!("mov {value}, 65533"),
        format!("{valid}:"),
        format!("cmp {value}, 128"),
        format!("jae {two}"),
        format!("mov {}, {value8}", at(0)),
        format!("mov {}, 0", at(1)),
        format!("jmp {done}"),
        format!("{two}:"),
        format!("cmp {value}, 2048"),
        format!("jae {three}"),
    ];
    // the lead byte, then 6 bits per continuation byte
    let lead = |code: &mut Vec<String>, shift: u32, mark: u32| {
        code.push(format!("mov {tmp}, {value}"));
        code.push(format!("shr {tmp}, {shift}"));
        code.push(format!("or {tmp}, {mark}"));
        code.push(format!("mov {}, {tmp8}", at(0)));
    };
    let continuation = |code: &mut Vec<String>, shift: u32, i: usize| {
        code.push(format!("mov {tmp}, {value}"));
        if shift > 0 {
            code.push(format!("shr {tmp}, {shift}"));
        }
        code.push(format!("and {tmp}, 63"));
        code.push(format!("or {tmp}, 128"));
        code.push(format!("mov {}, {tmp8}", at(i)));
    };
    lead(&mut code, 6, 192);
    continuation(&mut code, 0, 1);
    code.push(format!("mov {}, 0", at(2)));
    code.push(format!("jmp {done}"));
    code.push(format!("{three}:"));
    code.push(format!("cmp {value}, 65536"));
    code.push(format!("jae {four}"));
    lead(&mut code, 12, 224);
    continuation(&mut code, 6, 1);
    continuation(&mut code, 0, 2);
    code.push(format!("mov {}, 0", at(3)));
    code.push(format!("jmp {done}"));
    code.push(format!("{four}:"));
    lead(&mut code, 18, 240);
    continuation(&mut code, 12, 1);
    continuation(&mut code, 6, 2);
    continuation(&mut code, 0, 3);
    code.push(format!("mov {}, 0", at(4)));
    code.push(format!("{done}:"));
    code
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
                let count = tmpl.matches("%d").count() + tmpl.matches("%f").count() + tmpl.matches("%s").count() + tmpl.matches("%c").count();
                if count != specs.len() {
                    panic!("{} '%-style' specifier(s) but {} argument(s) given", count, specs.len());
                }
                // characters are passed as UTF-8 text
                with_trailing_nl(tmpl.replace("%c", "%s"))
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
