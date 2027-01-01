//! Pieces shared by the 32-bit (`x86.rs`) and 64-bit (`x64.rs`) code generators.

use crate::frontend::names::Name;
use crate::backend::dialect::Dialect;
use crate::backend::target::{Arch, Os, Target};
use crate::frontend::format::{self, Hole, Piece};
use crate::frontend::runtime;
use crate::frontend::types::Ty;
use crate::frontend::{Data, Expr, IRNode, Literal, PrintArg, Token, Type};
use crate::fast::{HashMap, HashSet};

/// Function name -> (parameters, return type).
pub type Functions = HashMap<Name, (Vec<(Name, Type)>, Type)>;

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
    ("AddVectoredExceptionHandler", "kernel32.lib"),
    ("GetStdHandle", "kernel32.lib"),
    ("WriteFile", "kernel32.lib"),
    ("SetConsoleOutputCP", "kernel32.lib"),
    ("CloseHandle", "kernel32.lib"),
    ("Sleep", "kernel32.lib"),
    ("GetConsoleMode", "kernel32.lib"),
    ("SetConsoleMode", "kernel32.lib"),
    // (threads: see `threads.sf`)
    ("CreateThread", "kernel32.lib"),
    ("WaitForSingleObject", "kernel32.lib"),
    ("ExitThread", "kernel32.lib"),
    ("GetCurrentThreadId", "kernel32.lib"),
    ("TryAcquireSRWLockExclusive", "kernel32.lib"),
    ("AcquireSRWLockExclusive", "kernel32.lib"),
    ("ReleaseSRWLockExclusive", "kernel32.lib"),
    ("SleepConditionVariableSRW", "kernel32.lib"),
    ("WakeConditionVariable", "kernel32.lib"),
    ("WakeAllConditionVariable", "kernel32.lib"),
    ("GetActiveProcessorCount", "kernel32.lib"),
    ("ReadFile", "kernel32.lib"),
    ("GetTickCount", "kernel32.lib"),
    ("GetTickCount64", "kernel32.lib"),
    ("QueryPerformanceCounter", "kernel32.lib"),
    ("QueryPerformanceFrequency", "kernel32.lib"),
    ("InitializeSRWLock", "kernel32.lib"),
    ("InitializeConditionVariable", "kernel32.lib"),
    ("GetLastError", "kernel32.lib"),
    ("ExitProcess", "kernel32.lib"),
    ("GetCommandLineW", "kernel32.lib"),
    ("WideCharToMultiByte", "kernel32.lib"),
];

/// The function called `name` among `nodes` (the program and the runtime).
pub fn function_named<'a>(nodes: &'a [IRNode], name: &str) -> &'a IRNode {
    nodes
        .iter()
        .find(|n| matches!(n, IRNode::Function { name: f, .. } if f == name))
        .unwrap_or_else(|| panic!("the runtime has no function `{name}`"))
}

/// Whether function `name` is Surf's, not one of C's or the system's: the program's or a library's (`functions`), or the
/// runtime's (which the steps after the lowering may call for the first time, so it may be in no list).
pub fn is_surfs(functions: &Functions, name: &str) -> bool {
    functions.contains_key(name) || runtime::written(name)
}

/// The functions of `functions` that those named `from` can come to call, going by the names in them, themselves among
/// them: the nearest last.
pub fn named_from<'n>(functions: &HashMap<&'n str, &'n IRNode>, from: impl Iterator<Item = impl AsRef<str>>, target: Target) -> Vec<&'n str> {
    let mut found: Vec<&'n str> = Vec::new();
    let mut seen: HashSet<&'n str> = HashSet::default();
    let add = |name: &str, found: &mut Vec<&'n str>, seen: &mut HashSet<&'n str>| {
        let name = crate::frontend::runtime::stand_in(name, target).unwrap_or(name);
        if let Some((name, _)) = functions.get_key_value(name)
            && seen.insert(name)
        {
            found.push(name);
        }
    };
    from.for_each(|name| add(name.as_ref(), &mut found, &mut seen));
    let mut at = 0;
    while let Some(name) = found.get(at) {
        at += 1;
        let IRNode::Function { body, .. } = functions[name] else { continue };
        let named = std::cell::RefCell::new((&mut found, &mut seen));
        let mention = |name: &str| {
            let (found, seen) = &mut *named.borrow_mut();
            add(name, found, seen);
        };
        crate::frontend::optimize::visit(
            body,
            &mut |n| if let IRNode::Call { name, .. } = n { mention(name) },
            &mut |e| if let Expr::Call { name, .. } | Expr::Variable(name) = e { mention(name) },
        );
    }
    found.reverse();
    found
}

/// The name of C function `name` on `target`: POSIX's `write` is `_write` in Windows' C runtime, and `strtoll`
/// `_strtoi64`. (`msvcrt.dll`, which every Windows has: a program that imports a name it hasn't got doesn't start.)
pub fn c_function(name: &str, target: Target) -> &str {
    if target.os != Os::Windows {
        return name;
    }
    match name {
        "write" => "_write",
        "read" => "_read",
        "open" => "_open",
        "close" => "_close",
        "lseek" => "_lseek",
        "isatty" => "_isatty",
        "fileno" => "_fileno",
        "getpid" => "_getpid",
        "getch" => "_getch",
        "kbhit" => "_kbhit",
        "strdup" => "_strdup",
        "strtoll" => "_strtoi64",
        "strtoull" => "_strtoui64",
        "atoll" => "_atoi64",
        "llabs" => "_abs64",
        "_Exit" => "_exit",
        "logb" => "_logb",
        "nextafter" => "_nextafter",
        _ => name,
    }
}

/// What a `printf` of text alone is (no `%` in it, nothing else given): one character, which
/// `putchar` prints (`printf("\n")`), or a line, which `puts` prints with its line feed
/// (`printf("Done.\n")`, the text without it). What's printed is the same, and the call is
/// shorter and quicker. (Not where what `printf` returns is used.)
pub enum PlainPrint {
    Char(u8),
    Line(String),
}

pub fn plain_print(name: &str, args: &[Expr]) -> Option<PlainPrint> {
    let [Expr::Literal(Literal::String(text))] = args else { return None };
    if name != "printf" {
        return None;
    }
    let bytes = string_bytes(text);
    if bytes.contains(&b'%') || bytes.contains(&0) {
        return None;
    }
    match &bytes[..] {
        [one] => Some(PlainPrint::Char(*one)),
        // (the text written ends with the escape `\n`, not with an escaped backslash and an `n`)
        [.., b'\n'] if text.ends_with("\\n") && !text.ends_with("\\\\n") && bytes.len() > 1 => Some(PlainPrint::Line(text[..text.len() - 2].to_string())),
        _ => None,
    }
}

/// Add C function `name` to the program's `externs`, and its library to `libraries`.
pub fn add_extern(name: &str, target: Target, externs: &mut Vec<String>, libraries: &mut Vec<String>) {
    let name = c_function(name, target).to_string();
    if !libraries.iter().any(|l| l == library_for(&name)) {
        libraries.push(library_for(&name).to_string());
    }
    if !externs.contains(&name) {
        externs.push(name);
        externs.sort();
    }
}

/// The Windows import library that provides a C runtime / Win32 function (default `msvcrt.lib`).
pub fn library_for(sym: &str) -> &'static str {
    if let Some((_, library)) = runtime::shared_function(sym) {
        return library;
    }
    RUNTIME_LOOKUP
        .iter()
        .find(|(s, _)| *s == sym)
        .map(|(_, lib)| *lib)
        // (one a program of C's declares: as Surf's own headers say)
        .or_else(|| crate::frontend::clib::declared(sym).and_then(|_| crate::frontend::c::library(sym)))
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

/// `jl` etc.: the jump taken when the last `cmp` found `op` true (signed).
pub fn jump_if(op: &Token) -> &'static str {
    match op {
        Token::Less => "jl",
        Token::LessEqual => "jle",
        Token::Greater => "jg",
        Token::GreaterEqual => "jge",
        Token::EqualEqual => "je",
        _ => "jne",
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
            // (its type says it: 4 bytes, whatever it starts with)
            (Type::F32, _) => VarKind::Int,
            (Type::Float, _) | (_, Some(Literal::Float(_))) => VarKind::Float,
            (Type::String, _) | (_, Some(Literal::String(_))) => VarKind::Str,
            _ => VarKind::Int,
        }
    }
}

/// A global variable of the program: its IR name, its symbol, how it's printed, and its bytes.
#[derive(Debug, Clone)]
pub struct Global {
    pub name: Name,
    pub symbol: String,
    pub kind: VarKind,
    pub bytes: i64,
    /// what it starts with, if that's constants (the rest is 0)
    pub data: Option<Data>,
}

/// `globals` without the data no code reads (no word of `code`, nor an address in other data):
/// texts written in the code that nothing made reads (a short one's value is often put in the
/// code itself), and the runtime's tables (`math.sf`'s, where there's no math, and its engine's
/// constants). They're left out
/// as the functions never called are. (`named`: the names in code that isn't given.)
pub fn drop_unread_data<'n>(globals: &mut Vec<Global>, code: &[&str], named: impl Iterator<Item = &'n str>) {
    let droppable = |g: &Global| g.name.starts_with("__sf_short") || g.name.starts_with("__sf_text") || g.name.ends_with("__sf_cpu_fused") || (runtime::is_runtime(&g.name) && (g.data.is_some() || runtime::cold(&g.name)));
    let asked: HashSet<&str> = globals.iter().filter(|g| droppable(g)).flat_map(|g| [g.symbol.as_str(), g.name.as_str()]).collect();
    if asked.is_empty() {
        return;
    }
    let mut used: HashSet<&str> = named.filter_map(|name| asked.get(name).copied()).collect();
    for c in code {
        // (a megabyte or so on each thread, up to the end of a line)
        let mut pieces: Vec<&str> = Vec::new();
        let mut rest = *c;
        while !rest.is_empty() {
            let end = rest.as_bytes().iter().skip(1 << 20).position(|b| *b == b'\n').map_or(rest.len(), |at| at + (1 << 20) + 1);
            let (piece, more) = rest.split_at(end);
            pieces.push(piece);
            rest = more;
        }
        let threads = crate::fast::threads(pieces.len(), 1);
        let found = crate::fast::abreast(threads, |thread| {
            let mine = pieces.iter().skip(thread).step_by(threads);
            mine.flat_map(|piece| piece.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))).filter_map(|word| asked.get(word).copied()).collect::<HashSet<&str>>()
        });
        used.extend(found.into_iter().flatten());
    }
    for g in globals.iter() {
        if let Some(Data::Addresses(parts)) = &g.data {
            used.extend(parts.iter().filter_map(|(name, _)| asked.get(name.as_str()).copied()));
        }
    }
    let kept: Vec<bool> = globals.iter().map(|g| !droppable(g) || used.contains(g.symbol.as_str()) || used.contains(g.name.as_str())).collect();
    let mut kept = kept.into_iter();
    globals.retain(|_| kept.next() == Some(true));
}

/// The program's global variables (`IRNode::VarDecl`s outside functions), for `dialect`: each
/// takes 8 bytes (an int, a pointer or a `float`), or its area's.
pub fn globals(nodes: &[IRNode], dialect: Dialect) -> Vec<Global> {
    let pointer = dialect.target.pointer_size();
    nodes
        .iter()
        .filter_map(|n| match n {
            IRNode::VarDecl(locals) => Some(locals),
            _ => None,
        })
        .flatten()
        .map(|local| Global {
            name: local.name.as_str().into(),
            symbol: dialect.function_symbol(&local.name),
            kind: VarKind::of(&local.ty, local.init.as_ref()),
            bytes: match &local.ty {
                Type::Array(..) => type_size(&local.ty, pointer).max(8),
                _ => 8,
            },
            data: local.data.clone(),
        })
        .collect()
}

/// Every local declared anywhere in a function body, in declaration order, with the bytes of
/// stack it takes if it's an area (a struct's bytes, see `frontend::lower`) rather than a value.
/// The variables of a function's `body` worth keeping in registers (`-O2`), most used first: each
/// use counts once, in a loop 8 times, in a loop in a loop 64 times (up to 4 deep). One whose
/// address is taken (`&x`) stays in memory, and one used fewer than 3 times isn't worth a register
/// (saved and restored once each call). Ties go by name, so the choice is the same every time.
pub fn register_candidates(body: &[IRNode]) -> Vec<Name> {
    register_candidates_used(body, 3)
}

/// The variables of a function's `body` that needn't be set to 0 where they're declared: each is
/// given a value by the statements right after its declaration (`int x = f();` is a declaration
/// and an assignment), before anything reads it.
pub fn assigned_at_once(body: &[IRNode]) -> HashSet<Name> {
    fn mentioned(e: &Expr, names: &mut HashSet<Name>) {
        if let Expr::Variable(name) = e {
            names.insert(name.clone());
        }
        for inner in crate::frontend::optimize::children(e) {
            mentioned(inner, names);
        }
    }
    fn block(list: &[IRNode], found: &mut HashSet<Name>) {
        for (i, node) in list.iter().enumerate() {
            match node {
                IRNode::VarDecl(locals) => {
                    // the declared variables not assigned yet
                    let mut waiting: HashSet<Name> = locals.iter().filter(|l| l.init.is_none()).map(|l| l.name.clone()).collect();
                    for next in &list[i + 1..] {
                        let IRNode::Assign { name, value } = next else { break };
                        let mut read = HashSet::default();
                        mentioned(value, &mut read);
                        if !waiting.contains(name) || read.iter().any(|r| waiting.contains(r)) {
                            break;
                        }
                        waiting.remove(name);
                        found.insert(name.clone());
                    }
                }
                IRNode::Loop { body, step, .. } => {
                    block(body, found);
                    block(step, found);
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    block(then_branch, found);
                    if let Some(else_branch) = else_branch {
                        block(else_branch, found);
                    }
                }
                _ => {}
            }
        }
    }
    let mut found = HashSet::default();
    block(body, &mut found);
    found
}

/// Whether `body` mentions variable `name` at all (reads it, assigns it or takes its address).
pub fn mentions(body: &[IRNode], name: &str) -> bool {
    let mut uses: HashMap<Name, u64> = HashMap::default();
    let mut pointed: HashSet<Name> = HashSet::default();
    count_uses(body, 1, &mut uses, &mut pointed);
    uses.contains_key(name) || pointed.contains(name)
}

/// How often each variable is named in `body`, and those whose address is taken (see `pointed`).
pub fn names_used(body: &[IRNode]) -> (HashMap<Name, u64>, HashSet<Name>) {
    let mut uses: HashMap<Name, u64> = HashMap::default();
    let mut pointed: HashSet<Name> = HashSet::default();
    count_uses(body, 1, &mut uses, &mut pointed);
    (uses, pointed)
}

/// The variables of a function's `body` whose address is taken (`&x`): the only ones of its own
/// that a function it calls can change.
pub fn pointed(body: &[IRNode]) -> HashSet<Name> {
    let mut uses: HashMap<Name, u64> = HashMap::default();
    let mut pointed: HashSet<Name> = HashSet::default();
    count_uses(body, 1, &mut uses, &mut pointed);
    pointed
}

/// Like `register_candidates`, for variables used at least `least` times (1: all of them, for
/// registers that cost nothing to use).
pub fn register_candidates_used(body: &[IRNode], least: u64) -> Vec<Name> {
    let mut uses: HashMap<Name, u64> = HashMap::default();
    let mut pointed: HashSet<Name> = HashSet::default();
    count_uses(body, 1, &mut uses, &mut pointed);
    let mut list: Vec<(Name, u64)> = uses.into_iter().filter(|(name, n)| *n >= least && !pointed.contains(name)).collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.into_iter().map(|(name, _)| name).collect()
}

fn count_uses(nodes: &[IRNode], weight: u64, uses: &mut HashMap<Name, u64>, pointed: &mut HashSet<Name>) {
    let inner = (weight * 8).min(4096);
    for node in nodes {
        match node {
            IRNode::Function { .. } | IRNode::Break(_) | IRNode::Continue(_) => {}
            IRNode::VarDecl(locals) => {
                for local in locals {
                    *uses.entry(local.name.clone()).or_default() += weight;
                }
            }
            IRNode::Assign { name, value } => {
                *uses.entry(name.clone()).or_default() += weight;
                count_expr(value, weight, uses, pointed);
            }
            IRNode::Print { args, .. } => {
                for arg in args {
                    match arg {
                        PrintArg::Variable(name) => *uses.entry(name.clone()).or_default() += weight,
                        PrintArg::Expr(e) => count_expr(e, weight, uses, pointed),
                        PrintArg::Literal(_) => {}
                    }
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    count_expr(cond, inner, uses, pointed);
                }
                count_uses(body, inner, uses, pointed);
                count_uses(step, inner, uses, pointed);
            }
            IRNode::If { cond, then_branch, else_branch } => {
                count_expr(cond, weight, uses, pointed);
                count_uses(then_branch, weight, uses, pointed);
                if let Some(else_branch) = else_branch {
                    count_uses(else_branch, weight, uses, pointed);
                }
            }
            IRNode::Call { args, .. } => args.iter().for_each(|a| count_expr(a, weight, uses, pointed)),
            IRNode::Return(value) => {
                if let Some(value) = value {
                    count_expr(value, weight, uses, pointed);
                }
            }
            IRNode::Eval(e) => count_expr(e, weight, uses, pointed),
            IRNode::Store { dst, value } => {
                count_expr(dst, weight, uses, pointed);
                count_expr(value, weight, uses, pointed);
            }
        }
    }
}

fn count_expr(e: &Expr, weight: u64, uses: &mut HashMap<Name, u64>, pointed: &mut HashSet<Name>) {
    match e {
        Expr::Variable(name) => *uses.entry(name.clone()).or_default() += weight,
        Expr::Unary { op: Token::Ampersand, expr } if matches!(**expr, Expr::Variable(_)) => {
            if let Expr::Variable(name) = &**expr {
                pointed.insert(name.clone());
            }
        }
        _ => {
            for inner in crate::frontend::optimize::children(e) {
                count_expr(inner, weight, uses, pointed);
            }
        }
    }
}

/// What the code of a function that calls nothing uses of the registers its variables could live
/// in (64-bit targets): whether it needs rcx (a shift by a variable, a division) and rdx (a
/// division, a store through a pointer) for itself. `None` if the function may call something
/// (a call, `print`, anything with floats, or a shape not known here): then it isn't such a
/// function.
pub fn leaf_facts(body: &[IRNode], types: &crate::frontend::types::Types) -> Option<(bool, bool)> {
    use crate::frontend::lower::{INDEX, NONNULL};
    fn number(e: &Expr) -> Option<i64> {
        match e {
            Expr::Literal(Literal::Int(i)) => Some(*i as i32 as i64),
            Expr::Literal(Literal::Char(c)) => Some(i64::from(*c)),
            Expr::Unary { op: Token::Minus, expr } => number(expr).map(|n| -n),
            _ => None,
        }
    }
    fn expr(e: &Expr, types: &crate::frontend::types::Types, uses: &mut (bool, bool)) -> Option<()> {
        if types.of(e).resolved().is_float() {
            return None;
        }
        match e {
            Expr::Literal(Literal::Float(_)) => return None,
            Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => {}
            Expr::Binary { left, op, right } => {
                match op {
                    Token::Slash => return None,
                    // (a divisor is checked in place; its error never comes back)
                    Token::IntDiv | Token::Percent => *uses = (true, true),
                    Token::Shl | Token::Shr if number(right).is_none() => uses.0 = true,
                    _ => {}
                }
                expr(left, types, uses)?;
                expr(right, types, uses)?;
            }
            Expr::Unary { expr: inner, .. } | Expr::At { expr: inner, .. } => expr(inner, types, uses)?,
            Expr::Cast { expr: inner, ty } => {
                if matches!(ty, Type::Float | Type::F32) {
                    return None;
                }
                expr(inner, types, uses)?;
            }
            Expr::Ternary { cond, then, otherwise } => {
                expr(cond, types, uses)?;
                expr(then, types, uses)?;
                expr(otherwise, types, uses)?;
            }
            // a range check done in place (its error never comes back)
            Expr::Call { name, args } if name == INDEX && args.len() == 3 && number(&args[1]).is_some() => expr(&args[0], types, uses)?,
            // a null check, done in place too
            Expr::Call { name, args } if name == NONNULL && args.len() == 2 => expr(&args[0], types, uses)?,
            _ => return None,
        }
        Some(())
    }
    fn nodes(list: &[IRNode], types: &crate::frontend::types::Types, uses: &mut (bool, bool)) -> Option<()> {
        for node in list {
            match node {
                IRNode::VarDecl(locals) => {
                    if locals.iter().any(|l| matches!(l.init, Some(Literal::Float(_)))) {
                        return None;
                    }
                }
                IRNode::Break(_) | IRNode::Continue(_) => {}
                IRNode::Assign { value, .. } | IRNode::Eval(value) => expr(value, types, uses)?,
                IRNode::Loop { cond, body, step } => {
                    if let Some(cond) = cond {
                        expr(cond, types, uses)?;
                    }
                    nodes(body, types, uses)?;
                    nodes(step, types, uses)?;
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    expr(cond, types, uses)?;
                    nodes(then_branch, types, uses)?;
                    if let Some(else_branch) = else_branch {
                        nodes(else_branch, types, uses)?;
                    }
                }
                IRNode::Return(value) => {
                    if let Some(value) = value {
                        expr(value, types, uses)?;
                    }
                }
                IRNode::Store { dst, value } => {
                    uses.1 = true;
                    expr(dst, types, uses)?;
                    expr(value, types, uses)?;
                }
                IRNode::Function { .. } | IRNode::Print { .. } | IRNode::Call { .. } => return None,
            }
        }
        Some(())
    }
    let mut uses = (false, false);
    nodes(body, types, &mut uses)?;
    Some(uses)
}

/// Callee-saved register `register` (`rbx`, `rsi`, `r12`, ..., or `esi`/`edi` on 32-bit targets)
/// as `bytes` wide: `rbx` as 4 bytes is `ebx`, as 1 `bl`. `None` if it isn't one, or has no such
/// part (`esi` has no byte).
pub fn sized_register(register: &str, bytes: u32) -> Option<String> {
    let (full, dword, word, byte) = match register {
        "rbx" => ("rbx", "ebx", "bx", "bl"),
        "rcx" => ("rcx", "ecx", "cx", "cl"),
        "rdx" => ("rdx", "edx", "dx", "dl"),
        "rsi" => ("rsi", "esi", "si", "sil"),
        "rdi" => ("rdi", "edi", "di", "dil"),
        "r8" | "r9" | "r10" | "r11" | "r12" | "r13" | "r14" | "r15" => {
            return Some(match bytes {
                8 => register.to_string(),
                4 => format!("{register}d"),
                2 => format!("{register}w"),
                _ => format!("{register}b"),
            });
        }
        "esi" => return [(4, "esi"), (2, "si")].iter().find(|(b, _)| *b == bytes).map(|(_, r)| r.to_string()),
        "edi" => return [(4, "edi"), (2, "di")].iter().find(|(b, _)| *b == bytes).map(|(_, r)| r.to_string()),
        _ => return None,
    };
    Some(match bytes {
        8 => full,
        4 => dword,
        2 => word,
        _ => byte,
    }
    .to_string())
}

pub fn locals(body: &[IRNode]) -> Vec<(Name, VarKind, Option<i64>)> {
    fn walk(stmt: &IRNode, out: &mut Vec<(Name, VarKind, Option<i64>)>) {
        match stmt {
            IRNode::VarDecl(locals) => {
                for local in locals {
                    let area = match &local.ty {
                        Type::Array(..) => Some(type_size(&local.ty, 8)),
                        _ => None,
                    };
                    out.push((local.name.clone(), VarKind::of(&local.ty, local.init.as_ref()), area));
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

/// The runtime's functions written by hand: the atomic ones (`is_atomic`) and big numbers' digit
/// runs (`is_limb`). Each code generator writes these itself (`hand_code`), and never puts one in
/// place of a call.
pub fn hand_written(name: &str) -> bool {
    is_atomic(name) || is_limb(name) || name == runtime::CPU_FUSED || crate::frontend::c::entry(name).is_some() || crate::frontend::c::goes_to(name).is_some()
}

/// The entry of a function of C's that takes `...`, for calls by its address (on Windows): it takes what it's given as
/// C's rules have it, and goes on to `function`, which has the address of those after the first `named` as one more
/// argument. Those in registers are put where every caller leaves room for them, right before those on the stack.
fn entry_code(named: usize, function: &str, d: Dialect) -> Vec<String> {
    const REGISTERS: [&str; 4] = ["rcx", "rdx", "r8", "r9"];
    let mut lines: Vec<String> = (named..4).map(|i| format!("mov {}, {}", d.qword(&format!("[rsp+{}]", 8 + 8 * i)), REGISTERS[i])).collect();
    let function = d.function_symbol(function);
    if let Some(register) = REGISTERS.get(named) {
        lines.push(format!("lea {register}, [rsp+{}]", 8 + 8 * named));
        lines.push(format!("jmp {function}"));
        return lines;
    }
    // (those it names on the stack, again, and where the rest is)
    let room = (8 * (named + 1)).next_multiple_of(16) + 8;
    lines.push(format!("sub rsp, {room}"));
    for i in 4..named {
        lines.push(format!("mov rax, {}", d.qword(&format!("[rsp+{}]", room + 8 + 8 * i))));
        lines.push(format!("mov {}, rax", d.qword(&format!("[rsp+{}]", 8 * i))));
    }
    lines.push(format!("lea rax, [rsp+{}]", room + 8 + 8 * named));
    lines.push(format!("mov {}, rax", d.qword(&format!("[rsp+{}]", 8 * named))));
    lines.extend([format!("call {function}"), format!("add rsp, {room}"), "ret".to_string()]);
    lines
}

/// The instructions of hand-written function `name` (see `hand_written`), after its label.
pub fn hand_code(name: &str, d: Dialect) -> Vec<String> {
    if let Some((named, function)) = crate::frontend::c::entry(name) {
        return entry_code(named, function, d);
    }
    if let Some(function) = crate::frontend::c::goes_to(name) {
        return vec![format!("jmp {}", d.called(c_function(function, d.target)))];
    }
    if name == runtime::CPU_FUSED {
        // (a level of 1 or more is 1)
        let wide = d.target.is_64_bit();
        let (level, _, bx) = cpu_registers(wide);
        let done = "__sf_cpu_known";
        let mut lines: Vec<String> = cpu_level(wide, done, 2).lines().map(|l| l.trim_start().to_string()).collect();
        lines.extend(["xor eax, eax".to_string(), format!("test {level}, {level}"), "setne al".to_string()]);
        if !wide {
            lines.extend(["pop edi", "pop esi"].map(str::to_string));
        }
        lines.extend([format!("pop {bx}"), "ret".to_string()]);
        return lines;
    }
    if is_limb(name) { limb_code(name, d) } else { atomic_code(name, d) }
}

/// The runtime's functions that big integers spend their time in (see `runtime.sf`): runs of
/// 32-bit digits added, subtracted, multiplied by a digit and divided by one.
pub fn is_limb(name: &str) -> bool {
    matches!(name, "__sf_limb_add" | "__sf_limb_sub" | "__sf_limb_mul1" | "__sf_limb_addmul1" | "__sf_limb_submul1" | "__sf_limb_div1" | "__sf_limb_mul" | "__sf_limb_divpow10")
}

/// The instructions of digit-run function `name` (see `is_limb`), after its label: the four
/// arguments are two addresses and then two more (a third address and a count for `add` and
/// `sub`; a count and a digit for the others). On 64-bit targets they're put in r8, r9, r10 and
/// r11 first, whatever the calling convention, and the products are 64-bit `imul`s; on 32-bit ones
/// they're read from the stack, and the products are `mul`'s edx:eax.
fn limb_code(name: &str, d: Dialect) -> Vec<String> {
    let symbol = d.function_symbol(name);
    let (top, end) = (format!("{symbol}_loop"), format!("{symbol}_done"));
    let mut c: Vec<String> = Vec::new();
    let mut emit = |line: &str| c.push(line.to_string());
    let dw = |mem: &str| d.dword(mem);
    if d.target.arch == Arch::X64 {
        // (the registers that must be given back, first: `mul`'s and `divpow10`'s, which need
        // more than the rest)
        let kept: &[&str] = match name {
            "__sf_limb_mul" => &["rbx", "rsi", "rdi", "rbp"],
            "__sf_limb_divpow10" => &["rbx"],
            _ => &[],
        };
        for r in kept {
            emit(&format!("push {r}"));
        }
        // (r8, r9: the addresses; r10: the third address or the count; r11: the count or the digit)
        if d.target.os == Os::Windows {
            for line in ["mov r10, r8", "mov r11, r9", "mov r8, rcx", "mov r9, rdx"] {
                emit(line);
            }
        } else {
            for line in ["mov r10, rdx", "mov r11, rcx", "mov r8, rdi", "mov r9, rsi"] {
                emit(line);
            }
        }
        match name {
            "__sf_limb_add" | "__sf_limb_sub" => {
                let op = if name == "__sf_limb_add" { "adc" } else { "sbb" };
                // (`xor` and `test` leave no carry)
                emit("xor ecx, ecx");
                emit("test r11d, r11d");
                emit(&format!("jz {end}"));
                emit(&format!("{top}:"));
                emit(&format!("mov eax, {}", dw("[r9+rcx*4]")));
                emit(&format!("{op} eax, {}", dw("[r10+rcx*4]")));
                emit(&format!("mov {}, eax", dw("[r8+rcx*4]")));
                emit("inc rcx");
                emit("dec r11d");
                emit(&format!("jnz {top}"));
                emit(&format!("{end}:"));
                emit("setc al");
                emit("movzx eax, al");
            }
            "__sf_limb_mul" => {
                // (rsi: `a`'s digits, rdi: `b`'s, rbx: the row, rbp: where it goes, r11: its digit
                // of `b`, rcx: the column, rdx: what's carried; no jump but at a loop's end, as the
                // passes over the code expect of these)
                let [rows, mul, add] = ["rows", "mul", "add"].map(|l| format!("{symbol}_{l}"));
                for line in ["mov esi, r11d", "and esi, 65535", "mov edi, r11d", "shr edi, 16"] {
                    emit(line);
                }
                // (the first row written, each other added to what's below it)
                emit(&format!("mov r11d, {}", dw("[r10]")));
                emit("xor ecx, ecx");
                emit("xor edx, edx");
                emit(&format!("{mul}:"));
                emit(&format!("mov eax, {}", dw("[r9+rcx*4]")));
                emit("imul rax, r11");
                emit("add rax, rdx");
                emit(&format!("mov {}, eax", dw("[r8+rcx*4]")));
                emit("shr rax, 32");
                emit("mov rdx, rax");
                emit("inc rcx");
                emit("cmp ecx, esi");
                emit(&format!("jb {mul}"));
                emit(&format!("mov {}, edx", dw("[r8+rsi*4]")));
                emit("mov ebx, 1");
                emit("cmp ebx, edi");
                emit(&format!("jae {end}"));
                emit(&format!("{rows}:"));
                emit(&format!("mov r11d, {}", dw("[r10+rbx*4]")));
                emit("lea rbp, [r8+rbx*4]");
                emit("xor ecx, ecx");
                emit("xor edx, edx");
                emit(&format!("{add}:"));
                emit(&format!("mov eax, {}", dw("[r9+rcx*4]")));
                emit("imul rax, r11");
                emit("add rax, rdx");
                emit(&format!("mov edx, {}", dw("[rbp+rcx*4]")));
                emit("add rax, rdx");
                emit(&format!("mov {}, eax", dw("[rbp+rcx*4]")));
                emit("shr rax, 32");
                emit("mov rdx, rax");
                emit("inc rcx");
                emit("cmp ecx, esi");
                emit(&format!("jb {add}"));
                emit(&format!("mov {}, edx", dw("[rbp+rsi*4]")));
                emit("inc ebx");
                emit("cmp ebx, edi");
                emit(&format!("jb {rows}"));
                emit(&format!("{end}:"));
                for line in ["xor eax, eax", "pop rbp", "pop rdi", "pop rsi", "pop rbx"] {
                    emit(line);
                }
            }
            "__sf_limb_divpow10" => {
                // (rbx: the divisor, r11: whether a division before the last left anything)
                let [outer, last, pow] = ["outer", "last", "pow"].map(|l| format!("{symbol}_{l}"));
                emit("xor r11d, r11d");
                let divide = |emit: &mut dyn FnMut(&str), k: usize| {
                    let (top, skip) = (format!("{symbol}_div{k}"), format!("{symbol}_skip{k}"));
                    emit("mov ecx, r9d");
                    emit("xor edx, edx");
                    emit("test ecx, ecx");
                    emit(&format!("jz {skip}"));
                    emit(&format!("{top}:"));
                    emit(&format!("mov eax, {}", dw("[r8+rcx*4-4]")));
                    emit("div ebx");
                    emit(&format!("mov {}, eax", dw("[r8+rcx*4-4]")));
                    emit("dec rcx");
                    emit(&format!("jnz {top}"));
                    emit(&format!("{skip}:"));
                };
                emit("cmp r10d, 9");
                emit(&format!("jle {last}"));
                emit("mov ebx, 1000000000");
                emit(&format!("{outer}:"));
                divide(&mut emit, 1);
                emit("or r11d, edx");
                emit("sub r10d, 9");
                emit("cmp r10d, 9");
                emit(&format!("jg {outer}"));
                emit(&format!("{last}:"));
                emit("mov ebx, 1");
                emit("mov ecx, r10d");
                emit(&format!("{pow}:"));
                emit("imul ebx, ebx, 10");
                emit("dec ecx");
                emit(&format!("jnz {pow}"));
                divide(&mut emit, 2);
                emit("mov eax, edx");
                emit("test r11d, r11d");
                emit(&format!("jz {end}"));
                emit("bts eax, 31");
                emit(&format!("{end}:"));
                emit("pop rbx");
            }
            "__sf_limb_div1" => {
                emit("mov r11d, r11d");
                emit("xor edx, edx");
                emit("mov ecx, r10d");
                emit("test ecx, ecx");
                emit(&format!("jz {end}"));
                emit(&format!("{top}:"));
                emit(&format!("mov eax, {}", dw("[r9+rcx*4-4]")));
                emit("div r11d");
                emit(&format!("mov {}, eax", dw("[r8+rcx*4-4]")));
                emit("dec rcx");
                emit(&format!("jnz {top}"));
                emit(&format!("{end}:"));
                emit("mov eax, edx");
            }
            _ => {
                // `mul1`, `addmul1`, `submul1`: rdx is what's carried (or borrowed) to the next digit
                emit("mov r11d, r11d");
                emit("xor ecx, ecx");
                emit("xor edx, edx");
                emit("test r10d, r10d");
                emit(&format!("jz {end}"));
                emit(&format!("{top}:"));
                emit(&format!("mov eax, {}", dw("[r9+rcx*4]")));
                emit("imul rax, r11");
                emit("add rax, rdx");
                match name {
                    "__sf_limb_mul1" => {
                        emit(&format!("mov {}, eax", dw("[r8+rcx*4]")));
                        emit("shr rax, 32");
                        emit("mov rdx, rax");
                    }
                    "__sf_limb_addmul1" => {
                        emit(&format!("mov edx, {}", dw("[r8+rcx*4]")));
                        emit("add rax, rdx");
                        emit(&format!("mov {}, eax", dw("[r8+rcx*4]")));
                        emit("shr rax, 32");
                        emit("mov rdx, rax");
                    }
                    _ => {
                        emit("mov rdx, rax");
                        emit("shr rdx, 32");
                        emit(&format!("sub {}, eax", dw("[r8+rcx*4]")));
                        emit("adc rdx, 0");
                    }
                }
                emit("inc rcx");
                emit("dec r10d");
                emit(&format!("jnz {top}"));
                emit(&format!("{end}:"));
                emit("mov eax, edx");
            }
        }
        emit("ret");
        return c;
    }
    // 32-bit: the arguments on the stack, above the four registers kept for the caller
    for line in ["push esi", "push edi", "push ebx", "push ebp"] {
        emit(line);
    }
    let arg = |k: usize| dw(&format!("[esp+{}]", 20 + 4 * k));
    match name {
        "__sf_limb_add" | "__sf_limb_sub" => {
            let op = if name == "__sf_limb_add" { "adc" } else { "sbb" };
            emit(&format!("mov edi, {}", arg(0)));
            emit(&format!("mov esi, {}", arg(1)));
            emit(&format!("mov ebx, {}", arg(2)));
            emit(&format!("mov ecx, {}", arg(3)));
            emit("xor edx, edx");
            emit("test ecx, ecx");
            emit(&format!("jz {end}"));
            emit(&format!("{top}:"));
            emit(&format!("mov eax, {}", dw("[esi+edx*4]")));
            emit(&format!("{op} eax, {}", dw("[ebx+edx*4]")));
            emit(&format!("mov {}, eax", dw("[edi+edx*4]")));
            emit("inc edx");
            emit("dec ecx");
            emit(&format!("jnz {top}"));
            emit(&format!("{end}:"));
            emit("setc al");
            emit("movzx eax, al");
        }
        "__sf_limb_mul" => {
            // ([esp]: the row, [esp+4]: `a`'s digits; esi, edi: `a` and where the row goes, ebp:
            // its digit of `b`, ecx: digits left, ebx: what's carried; no jump but at a loop's
            // end, as the passes over the code expect of these)
            let [rows, mul, add] = ["rows", "mul", "add"].map(|l| format!("{symbol}_{l}"));
            let arg = |k: usize| dw(&format!("[esp+{}]", 28 + 4 * k));
            emit("sub esp, 8");
            emit(&format!("mov eax, {}", arg(3)));
            emit("and eax, 65535");
            emit(&format!("mov {}, eax", dw("[esp+4]")));
            emit(&format!("mov edi, {}", arg(0)));
            emit(&format!("mov esi, {}", arg(1)));
            emit(&format!("mov ecx, {}", arg(2)));
            emit(&format!("mov ebp, {}", dw("[ecx]")));
            emit(&format!("mov ecx, {}", dw("[esp+4]")));
            emit("xor ebx, ebx");
            emit(&format!("{mul}:"));
            emit(&format!("mov eax, {}", dw("[esi]")));
            emit("mul ebp");
            emit("add eax, ebx");
            emit("adc edx, 0");
            emit(&format!("mov {}, eax", dw("[edi]")));
            emit("mov ebx, edx");
            emit("add esi, 4");
            emit("add edi, 4");
            emit("dec ecx");
            emit(&format!("jnz {mul}"));
            emit(&format!("mov {}, ebx", dw("[edi]")));
            emit(&format!("mov {}, 1", dw("[esp]")));
            emit(&format!("mov eax, {}", arg(3)));
            emit("shr eax, 16");
            emit("cmp eax, 1");
            emit(&format!("jbe {end}"));
            emit(&format!("{rows}:"));
            emit(&format!("mov eax, {}", dw("[esp]")));
            emit(&format!("mov edi, {}", arg(0)));
            emit("lea edi, [edi+eax*4]");
            emit(&format!("mov ecx, {}", arg(2)));
            emit(&format!("mov ebp, {}", dw("[ecx+eax*4]")));
            emit(&format!("mov esi, {}", arg(1)));
            emit(&format!("mov ecx, {}", dw("[esp+4]")));
            emit("xor ebx, ebx");
            emit(&format!("{add}:"));
            emit(&format!("mov eax, {}", dw("[esi]")));
            emit("mul ebp");
            emit("add eax, ebx");
            emit("adc edx, 0");
            emit(&format!("add eax, {}", dw("[edi]")));
            emit("adc edx, 0");
            emit(&format!("mov {}, eax", dw("[edi]")));
            emit("mov ebx, edx");
            emit("add esi, 4");
            emit("add edi, 4");
            emit("dec ecx");
            emit(&format!("jnz {add}"));
            emit(&format!("mov {}, ebx", dw("[edi]")));
            emit(&format!("inc {}", dw("[esp]")));
            emit(&format!("mov eax, {}", dw("[esp]")));
            emit(&format!("mov ecx, {}", arg(3)));
            emit("shr ecx, 16");
            emit("cmp eax, ecx");
            emit(&format!("jb {rows}"));
            emit(&format!("{end}:"));
            emit("add esp, 8");
            emit("xor eax, eax");
        }
        "__sf_limb_divpow10" => {
            // (esi: the digits, ebp: the decimal digits left to drop, ebx: the divisor, edi:
            // whether a division before the last left anything)
            let [outer, last, pow] = ["outer", "last", "pow"].map(|l| format!("{symbol}_{l}"));
            emit(&format!("mov esi, {}", arg(0)));
            emit(&format!("mov ebp, {}", arg(2)));
            emit("xor edi, edi");
            let divide = |emit: &mut dyn FnMut(&str), k: usize| {
                let (top, skip) = (format!("{symbol}_div{k}"), format!("{symbol}_skip{k}"));
                emit(&format!("mov ecx, {}", arg(1)));
                emit("xor edx, edx");
                emit("test ecx, ecx");
                emit(&format!("jz {skip}"));
                emit(&format!("{top}:"));
                emit(&format!("mov eax, {}", dw("[esi+ecx*4-4]")));
                emit("div ebx");
                emit(&format!("mov {}, eax", dw("[esi+ecx*4-4]")));
                emit("dec ecx");
                emit(&format!("jnz {top}"));
                emit(&format!("{skip}:"));
            };
            emit("cmp ebp, 9");
            emit(&format!("jle {last}"));
            emit("mov ebx, 1000000000");
            emit(&format!("{outer}:"));
            divide(&mut emit, 1);
            emit("or edi, edx");
            emit("sub ebp, 9");
            emit("cmp ebp, 9");
            emit(&format!("jg {outer}"));
            emit(&format!("{last}:"));
            emit("mov ebx, 1");
            emit("mov ecx, ebp");
            emit(&format!("{pow}:"));
            emit("imul ebx, ebx, 10");
            emit("dec ecx");
            emit(&format!("jnz {pow}"));
            divide(&mut emit, 2);
            emit("mov eax, edx");
            emit("test edi, edi");
            emit(&format!("jz {end}"));
            emit("bts eax, 31");
            emit(&format!("{end}:"));
        }
        "__sf_limb_div1" => {
            emit(&format!("mov edi, {}", arg(0)));
            emit(&format!("mov esi, {}", arg(1)));
            emit(&format!("mov ecx, {}", arg(2)));
            emit(&format!("mov ebp, {}", arg(3)));
            emit("xor edx, edx");
            emit("test ecx, ecx");
            emit(&format!("jz {end}"));
            emit(&format!("{top}:"));
            emit(&format!("mov eax, {}", dw("[esi+ecx*4-4]")));
            emit("div ebp");
            emit(&format!("mov {}, eax", dw("[edi+ecx*4-4]")));
            emit("dec ecx");
            emit(&format!("jnz {top}"));
            emit(&format!("{end}:"));
            emit("mov eax, edx");
        }
        _ => {
            // ebx is what's carried (or borrowed) to the next digit
            emit(&format!("mov edi, {}", arg(0)));
            emit(&format!("mov esi, {}", arg(1)));
            emit(&format!("mov ecx, {}", arg(2)));
            emit(&format!("mov ebp, {}", arg(3)));
            emit("xor ebx, ebx");
            emit("test ecx, ecx");
            emit(&format!("jz {end}"));
            emit(&format!("{top}:"));
            emit(&format!("mov eax, {}", dw("[esi]")));
            emit("mul ebp");
            emit("add eax, ebx");
            emit("adc edx, 0");
            match name {
                "__sf_limb_mul1" => emit(&format!("mov {}, eax", dw("[edi]"))),
                "__sf_limb_addmul1" => {
                    emit(&format!("add eax, {}", dw("[edi]")));
                    emit("adc edx, 0");
                    emit(&format!("mov {}, eax", dw("[edi]")));
                }
                _ => {
                    emit(&format!("sub {}, eax", dw("[edi]")));
                    emit("adc edx, 0");
                }
            }
            emit("mov ebx, edx");
            emit("add esi, 4");
            emit("add edi, 4");
            emit("dec ecx");
            emit(&format!("jnz {top}"));
            emit(&format!("{end}:"));
            emit("mov eax, ebx");
        }
    }
    for line in ["pop ebp", "pop ebx", "pop edi", "pop esi", "ret"] {
        emit(line);
    }
    c
}

/// The runtime's functions that change an int in memory as one step no other thread can come
/// between (see `runtime.sf`): their Surf bodies say what they do, and each code generator
/// writes them itself with x86's locked instructions instead (`atomic_code`).
pub fn is_atomic(name: &str) -> bool {
    matches!(name, "__sf_atomic_add" | "__sf_atomic_swap" | "__sf_atomic_cas" | "__sf_atomic_load" | "__sf_atomic_store" | "__sf_atomic_load_ptr" | "__sf_atomic_cas_ptr")
        || is_atomic64(name)
        || is_atomic_c(name)
}

/// Those only programs of C use (64-bit targets only), for what's `volatile` or `_Atomic`: of other sizes, and written
/// by a plain `mov`.
fn is_atomic_c(name: &str) -> bool {
    name.strip_prefix("__sf_atomic_").is_some_and(|what| matches!(what, "load8" | "load16" | "load_f" | "store8" | "store16" | "put8" | "put16" | "put" | "put_ptr" | "put_f"))
}

/// The runtime's 64-bit atomic functions (64-bit targets only, see `threads.sf`): each takes the
/// addresses of the place, of what it's given and of where what was there goes, so that they're
/// called as any function of addresses is (`__sf_atomic_add64(at, &n, &old)`).
fn is_atomic64(name: &str) -> bool {
    matches!(name, "__sf_atomic_add64" | "__sf_atomic_swap64" | "__sf_atomic_cas64" | "__sf_atomic_load64" | "__sf_atomic_store64")
}

/// The instructions of atomic function `name` (see `is_atomic`), after its label: `at` is an
/// int's address, the others ints. `add` gives what was there before (`lock xadd`), `swap`
/// puts its value there and gives the old one, `cas(at, expected, new)` puts `new` there if
/// `expected` is, and gives what was there, `load` reads it and `store` writes it (with `xchg`,
/// so nothing written before it is seen after it). The arguments are where the target's calls
/// put them (64-bit Windows: rcx, rdx, r8; System V: rdi, rsi, rdx; 32-bit: the stack), and an
/// int given back is sign-extended in rax, as this generator's own functions leave it.
pub fn atomic_code(name: &str, d: Dialect) -> Vec<String> {
    // (an address's size: on 32-bit targets, an int's)
    let name = match name {
        "__sf_atomic_load_ptr" if d.target.arch == Arch::X86 => "__sf_atomic_load",
        "__sf_atomic_cas_ptr" if d.target.arch == Arch::X86 => "__sf_atomic_cas",
        other => other,
    };
    if is_atomic_c(name) {
        let windows = d.target.os == Os::Windows;
        let (at, [byte, two, four, eight]) = if windows { ("rcx", ["dl", "dx", "edx", "rdx"]) } else { ("rdi", ["sil", "si", "esi", "rsi"]) };
        let double = if windows { "xmm1" } else { "xmm0" };
        let (one, pair, int, wide) = (d.byte(&format!("[{at}]")), d.word(&format!("[{at}]")), d.dword(&format!("[{at}]")), d.qword(&format!("[{at}]")));
        let code = match name.trim_start_matches("__sf_atomic_") {
            "load8" => format!("movzx eax, {one}"),
            "load16" => format!("movzx eax, {pair}"),
            "load_f" => format!("movsd xmm0, {wide}"),
            "store8" => format!("xchg {one}, {byte}"),
            "store16" => format!("xchg {pair}, {two}"),
            "put8" => format!("mov {one}, {byte}"),
            "put16" => format!("mov {pair}, {two}"),
            "put" => format!("mov {int}, {four}"),
            "put_ptr" => format!("mov {wide}, {eight}"),
            _ => format!("movsd {wide}, {double}"),
        };
        return vec![code, "ret".to_string()];
    }
    if is_atomic64(name) {
        // (the arguments' registers: the place, then the others' addresses)
        let [at, a, b, c] = if d.target.os == Os::Windows { ["rcx", "rdx", "r8", "r9"] } else { ["rdi", "rsi", "rdx", "rcx"] };
        let place = d.qword(&format!("[{at}]"));
        let read = |r: &str| d.qword(&format!("[{r}]"));
        let mut code = match name {
            "__sf_atomic_add64" => vec![format!("mov rax, {}", read(a)), format!("lock xadd {place}, rax"), format!("mov {}, rax", read(b))],
            "__sf_atomic_swap64" => vec![format!("mov rax, {}", read(a)), format!("xchg {place}, rax"), format!("mov {}, rax", read(b))],
            // (`at`, `&expected`, `&new`, `&old`)
            "__sf_atomic_cas64" => vec![format!("mov rax, {}", read(a)), format!("mov r10, {}", read(b)), format!("lock cmpxchg {place}, r10"), format!("mov {}, rax", read(c))],
            "__sf_atomic_load64" => vec![format!("mov rax, {place}"), format!("mov {}, rax", read(a))],
            _ => vec![format!("mov rax, {}", read(a)), format!("xchg {place}, rax")],
        };
        code.push("ret".to_string());
        return code;
    }
    if name.ends_with("_ptr") {
        let (at, first, second) = if d.target.os == Os::Windows { ("rcx", "rdx", "r8") } else { ("rdi", "rsi", "rdx") };
        let place = d.qword(&format!("[{at}]"));
        return match name {
            "__sf_atomic_load_ptr" => vec![format!("mov rax, {place}"), "ret".to_string()],
            _ => vec![format!("mov rax, {first}"), format!("lock cmpxchg {place}, {second}"), "ret".to_string()],
        };
    }
    let (at, first, second, mut code) = match (d.target.arch, d.target.os) {
        (Arch::X86, _) => {
            let mut code = vec![format!("mov ecx, {}", d.dword("[esp+4]"))];
            if name == "__sf_atomic_cas" {
                code.push(format!("mov eax, {}", d.dword("[esp+8]")));
                code.push(format!("mov edx, {}", d.dword("[esp+12]")));
            } else if name != "__sf_atomic_load" {
                code.push(format!("mov edx, {}", d.dword("[esp+8]")));
            }
            ("ecx", "edx", "edx", code)
        }
        (_, Os::Windows) => ("rcx", "edx", "r8d", Vec::new()),
        _ => ("rdi", "esi", "edx", Vec::new()),
    };
    let place = d.dword(&format!("[{at}]"));
    match name {
        "__sf_atomic_add" => {
            code.push(format!("mov eax, {first}"));
            code.push(format!("lock xadd {place}, eax"));
        }
        "__sf_atomic_swap" => {
            code.push(format!("mov eax, {first}"));
            code.push(format!("xchg {place}, eax"));
        }
        "__sf_atomic_cas" => {
            if d.target.arch == Arch::X64 {
                code.push(format!("mov eax, {first}"));
            }
            code.push(format!("lock cmpxchg {place}, {second}"));
        }
        "__sf_atomic_load" => code.push(format!("mov eax, {place}")),
        _ => code.push(format!("xchg {place}, {first}")),
    }
    if d.target.arch == Arch::X64 && name != "__sf_atomic_store" {
        code.push("movsxd rax, eax".to_string());
    }
    code.push("ret".to_string());
    code
}

/// The Windows console's code page while `main` runs (UTF-8), and the slot that keeps the one it
/// had before.
///
/// Surf's strings and characters are UTF-8, but a Windows console reads a program's bytes in
/// its code page, which is an old one (437 in the US) unless someone changed it: `é` would show
/// as `├⌐`. So `main` switches the console to UTF-8 (65001) as it starts and, before it ends,
/// writes out everything printed and switches it back, leaving the shell as it was.
pub const UTF8_CODE_PAGE: u32 = 65001;
/// The runtime's global that keeps the console's code page, and the function that gives it back
/// (registered with `atexit`, so it runs however the program ends).
pub const CODE_PAGE_GLOBAL: &str = "__sf_code_page";
pub const RESTORE_CONSOLE: &str = "__sf_restore_console";
/// The runtime's function that `main` calls first on 64-bit Windows: keeps the console's code
/// page, switches it to UTF-8 and registers [`RESTORE_CONSOLE`]. (One call in `main`: the rest
/// is the runtime's, as C's start-up code is the C library's.)
pub const UTF8_CONSOLE: &str = "__sf_utf8_console";

/// The function `main` calls first in a program built for more than SSE2 (`--cpu avx2`,
/// `avx512`): it finds the best level the CPU has (as `Cpu::level` counts: 1 AVX2, 2 AVX-512,
/// each only if the system saves its registers too) and, below the program's, stops it with
/// `runtime::CPU_MISSING`. It keeps every register a function must keep.
pub const CPU_CHECK: &str = "__sf_cpu_check";

/// Code that finds which instruction sets the CPU has (and the system saves the registers of) and
/// puts the level (see `Cpu::level`) in `level`, using `saved` too: `bx`, which `cpuid` changes, is
/// pushed, and the code ends at label `done`. (It looks for no level above `most`.)
fn cpu_level(wide: bool, done: &str, most: u32) -> String {
    // (`cpuid` and `xgetbv` as bytes: MASM32's assembler knows neither)
    let (cpuid, xgetbv) = ("db 15, 162", "db 15, 1, 208");
    let (level, saved, bx) = cpu_registers(wide);
    let mut lines: Vec<String> = Vec::new();
    let mut ins = |s: &str| lines.push(format!("    {s}\n"));
    ins(&format!("push {bx}"));
    if !wide {
        ins("push esi");
        ins("push edi");
    }
    ins(&format!("xor {level}, {level}"));
    ins("xor eax, eax");
    ins(cpuid);
    ins("cmp eax, 7");
    ins(&format!("jb {done}"));
    // AVX and FMA, and the system saving the vector registers (OSXSAVE, then XCR0's SSE and AVX
    // bits)
    ins("mov eax, 1");
    ins(cpuid);
    ins("and ecx, 402657280");
    ins("cmp ecx, 402657280");
    ins(&format!("jne {done}"));
    ins("xor ecx, ecx");
    ins(xgetbv);
    ins(&format!("mov {saved}, eax"));
    ins("and eax, 6");
    ins("cmp eax, 6");
    ins(&format!("jne {done}"));
    // AVX2; then AVX-512 F, DQ, BW and VL, with XCR0's opmask and upper-register bits
    ins("mov eax, 7");
    ins("xor ecx, ecx");
    ins(cpuid);
    ins("test ebx, 32");
    ins(&format!("jz {done}"));
    ins(&format!("mov {level}, 1"));
    if most > 1 {
        ins("and ebx, 3221422080");
        ins("cmp ebx, 3221422080");
        ins(&format!("jne {done}"));
        ins(&format!("and {saved}, 230"));
        ins(&format!("cmp {saved}, 230"));
        ins(&format!("jne {done}"));
        ins(&format!("mov {level}, 2"));
    }
    lines.push(format!("{done}:\n"));
    lines.concat()
}

/// The registers `cpu_level` uses: the level's, the system's register-saving bits', and `cpuid`'s.
fn cpu_registers(wide: bool) -> (&'static str, &'static str, &'static str) {
    if wide { ("r9d", "r10d", "rbx") } else { ("esi", "edi", "ebx") }
}

/// The functions of the shared runtime for 64-bit programs that may run on any CPU, `functions`: each by
/// its name for programs, that of its code for every CPU and that for those with AVX2 and FMA. A
/// function is a jump to where a table says, in one step; the table first has what finds out what the
/// CPU has and writes the right functions there. (Two threads may do that at once: they write the same.)
pub fn cpu_choice(d: Dialect, functions: &[(String, String, String)]) -> String {
    let symbol = |name: &str| d.function_symbol(name);
    let (table, plain, fused, found) = (symbol("cpu_table"), symbol("cpu_plain"), symbol("cpu_fused"), symbol("cpu_found"));
    let first = |i: usize| symbol(&format!("cpu_first_{i}"));
    let (level, saved, bx) = cpu_registers(true);
    let names = |of: fn(&(String, String, String)) -> &String| functions.iter().map(|f| of(f).clone()).collect::<Vec<_>>();
    let addresses = |name: &str, of: Vec<String>| d.addresses(name, &of.into_iter().map(|f| (f, 0)).collect::<Vec<_>>(), 0);
    let go = |i: usize| format!("    jmp {}\n", d.qword(&format!("[{table}+{}]", 8 * i)));
    let mut s = d.runtime_header(&[]);
    s.push_str(&d.exports(&names(|f| &f.0)));
    s.push_str(&d.imports(&[names(|f| &f.1), names(|f| &f.2)].concat(), &[]));
    s.push_str(d.data_section());
    s.push_str(&addresses(&table, (0..functions.len()).map(first).collect()));
    s.push_str(&addresses(&plain, names(|f| &f.1)));
    s.push_str(&addresses(&fused, names(|f| &f.2)));
    s.push_str(d.code_section());
    for (i, (name, ..)) in functions.iter().enumerate() {
        s.push_str(&format!("align 16\n{}{}{}", d.function_start(name), go(i), d.function_end(name)));
    }
    for i in 0..functions.len() {
        s.push_str(&format!("{}    call {found}\n{}{}", d.function_start(&first(i)), go(i), d.function_end(&first(i))));
    }
    // (using no register that has one of a math function's values)
    s.push_str(&d.function_start(&found));
    s.push_str(&cpu_level(true, "surf_cpu_done", 2));
    s.push_str(&format!("    pop {bx}\n    inc {level}\n    cmp {level}, 1\n    lea rax, [{plain}]\n    lea rcx, [{fused}]\n    cmovne rax, rcx\n    lea rcx, [{table}]\n    mov edx, {}\n", functions.len()));
    let saved = saved.trim_end_matches('d');
    s.push_str(&format!("surf_cpu_next:\n    mov {saved}, {}\n    mov {}, {saved}\n    dec edx\n    jnz surf_cpu_next\n    ret\n", d.qword("[rax+rdx*8-8]"), d.qword("[rcx+rdx*8-8]")));
    s.push_str(&d.function_end(&found));
    s.push_str(&d.file_footer(&[]));
    s
}

/// What `main`, with `params` parameters, starts with in a program some of whose loops are done with AVX2 where the CPU
/// has it (see `x64::CodeGen::wider`): `flag` is 1 from there on if it has.
pub fn cpu_look(d: Dialect, flag: &str, params: usize) -> String {
    // (those of the parameters' registers that `cpuid` changes)
    let arriving: &[&str] = if d.target.os == Os::Windows { &["rcx", "rdx"] } else { &["rdi", "rsi", "rdx", "rcx"] };
    let mut kept: Vec<&str> = arriving.iter().take(params).copied().filter(|r| matches!(*r, "rcx" | "rdx")).collect();
    kept.push("rbx");
    let (cpuid, xgetbv, known) = ("db 15, 162", "db 15, 1, 208", "__sf_cpu_known");
    let (missing, flag) = (format!("jnz {known}"), d.dword(&format!("[{flag}]")));
    let mut lines: Vec<String> = kept.iter().map(|r| format!("push {r}")).collect();
    lines.extend(["xor eax, eax", cpuid, "cmp eax, 7"].map(str::to_string));
    lines.push(format!("jb {known}"));
    // AVX and FMA, and the system saving the vector registers (OSXSAVE, then XCR0's SSE and AVX bits)
    lines.extend(["push 1", "pop rax", cpuid, "not ecx", "test ecx, 402657280", &missing].map(str::to_string));
    lines.extend(["xor ecx, ecx", xgetbv, "not eax", "test al, 6", &missing].map(str::to_string));
    // AVX2
    lines.extend(["push 7", "pop rax", "xor ecx, ecx", cpuid, "shr ebx, 5", "and ebx, 1"].map(str::to_string));
    lines.push(format!("mov {flag}, ebx"));
    let mut s: String = lines.iter().map(|line| format!("    {line}\n")).collect();
    s.push_str(&format!("{known}:\n"));
    s.extend(kept.iter().rev().map(|r| format!("    pop {r}\n")));
    s
}

/// The code of [`CPU_CHECK`] for a program that needs level `need`, 64-bit or 32-bit.
pub fn cpu_check(d: Dialect, need: u32) -> String {
    let wide = d.target.is_64_bit();
    let symbol = d.function_symbol(CPU_CHECK);
    let missing = d.function_symbol(runtime::CPU_MISSING);
    let (level, _, bx) = cpu_registers(wide);
    let (done, fail) = ("__sf_cpu_done", "__sf_cpu_fail");
    let mut lines: Vec<String> = vec![cpu_level(wide, done, need)];
    let mut ins = |s: &str| lines.push(format!("    {s}\n"));
    ins(&format!("cmp {level}, {need}"));
    if !wide {
        ins("pop edi");
        ins("pop esi");
    }
    ins(&format!("pop {bx}"));
    ins(&format!("jb {fail}"));
    ins("ret");
    lines.push(format!("{fail}:\n"));
    let mut ins = |s: &str| lines.push(format!("    {s}\n"));
    // (the stack as a call wants it: 16-byte aligned, with Windows' 32 bytes of shadow space)
    if wide {
        let first = if d.target.os == Os::Windows { "ecx" } else { "edi" };
        ins(&format!("mov {first}, {need}"));
        ins("sub rsp, 40");
    } else {
        ins("sub esp, 8");
        ins(&format!("push {need}"));
    }
    ins(&format!("call {missing}"));
    format!("{}{}{}", d.function_start(&symbol), lines.concat(), d.function_end(&symbol))
}

/// Whether `main` sets the console to UTF-8 (see [`UTF8_CODE_PAGE`]): on Windows, for a program
/// that may print text that isn't ASCII. (What's printed is the same bytes either way; only how a
/// console shows them depends on it.)
pub fn main_sets_utf8(d: Dialect) -> bool {
    d.target.os == Os::Windows && d.unicode
}

/// The C functions that read text (typed, from a file, a pipe): what they read may be printed,
/// and may not be ASCII. (Not `_getch` and the like, which read keys: a key's character comes in
/// the console's own code page, shown as it was typed without UTF-8.)
const READ_TEXT: &[&str] = &[
    "getchar", "getc", "fgetc", "fgets", "gets", "gets_s", "scanf", "fscanf", "vscanf", "vfscanf", "fread", "read", "_read", "ReadFile",
    "ReadConsoleA", "ReadConsoleW", "getwchar", "fgetwc", "getline", "getdelim",
];

/// Whether the program may print text that isn't ASCII: the functions `main` reaches (calls, or
/// names) have a string or character that isn't ASCII, use `char` values (any Unicode character),
/// or call a C function that reads text.
pub fn prints_unicode(nodes: &[IRNode]) -> bool {
    let mut functions: HashMap<&str, &IRNode> = HashMap::default();
    for n in nodes {
        if let IRNode::Function { name, .. } = n {
            functions.insert(name.as_str(), n);
        }
    }
    fn ty_is_char(t: &Type) -> bool {
        match t {
            Type::Char => true,
            Type::Array(inner, _) | Type::Pointer(inner) => ty_is_char(inner),
            _ => false,
        }
    }
    // (global variables' first values too)
    let in_globals = nodes.iter().any(|n| match n {
        IRNode::VarDecl(locals) => locals.iter().any(|l| ty_is_char(&l.ty) || matches!(&l.init, Some(Literal::String(s)) if !s.is_ascii()) || matches!(l.init, Some(Literal::Char(c)) if c > 127)),
        _ => false,
    });
    if in_globals {
        return true;
    }
    // each function: whether it may itself, and the functions it names
    let look = |params: &[(Name, Type)], return_type: &Type, body: &[IRNode]| -> Option<Vec<&str>> {
        if ty_is_char(return_type) || params.iter().any(|(_, t)| ty_is_char(t)) {
            return None;
        }
        let mut found = false;
        let mut names: Vec<Name> = Vec::new();
        let mut check = |e: &Expr| {
            walk_expr(e, &mut |e| match e {
                Expr::Literal(Literal::String(s)) if !s.is_ascii() => found = true,
                Expr::Literal(Literal::Char(c)) if *c > 127 => found = true,
                Expr::Cast { ty, .. } if ty_is_char(ty) => found = true,
                Expr::Call { name, .. } => names.push(name.clone()),
                Expr::Variable(v) => names.push(v.clone()),
                _ => {}
            });
        };
        walk_nodes(body, &mut check, &mut |n| match n {
            IRNode::Call { name, .. } => Some(name.to_string()),
            IRNode::VarDecl(locals) => locals.iter().any(|l| ty_is_char(&l.ty) || matches!(&l.init, Some(Literal::String(s)) if !s.is_ascii()) || matches!(l.init, Some(Literal::Char(c)) if c > 127)).then(|| "\u{0}char".to_string()),
            _ => None,
        });
        let mut reached: HashSet<&str> = HashSet::default();
        for n in names {
            if let Some((key, _)) = functions.get_key_value(n.as_str()) {
                reached.insert(*key);
            } else if n == "\u{0}char" || READ_TEXT.contains(&n.as_str()) {
                found = true;
            }
        }
        (!found).then(|| reached.into_iter().collect())
    };
    let facts = crate::fast::parts(nodes, |part| {
        let functions = part.iter().filter_map(|n| match n {
            IRNode::Function { name, params, return_type, body } => Some((name.as_str(), look(params, return_type, body))),
            _ => None,
        });
        functions.collect::<Vec<_>>()
    });
    let facts: HashMap<&str, Option<Vec<&str>>> = facts.into_iter().flatten().collect();
    let mut seen: HashSet<&str> = HashSet::from_iter(["main"]);
    let mut todo: Vec<&str> = vec!["main"];
    while let Some(name) = todo.pop() {
        match facts.get(name) {
            Some(Some(names)) => todo.extend(names.iter().filter(|name| seen.insert(name))),
            Some(None) => return true,
            None => {}
        }
    }
    false
}

/// Calls `expr` with each expression of `nodes` (each part of each, at any depth), and `node`
/// with each statement, which may name a function it calls (or `"\u{0}char"`: see
/// `prints_unicode`).
fn walk_nodes(nodes: &[IRNode], expr: &mut dyn FnMut(&Expr), node: &mut dyn FnMut(&IRNode) -> Option<String>) {
    for n in nodes {
        if let Some(called) = node(n) {
            expr(&Expr::Variable(called.into()));
        }
        match n {
            IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => expr(value),
            IRNode::Store { dst, value } => {
                expr(dst);
                expr(value);
            }
            IRNode::Print { args, .. } => {
                for a in args {
                    match a {
                        PrintArg::Expr(e) => expr(e),
                        PrintArg::Literal(l) => expr(&Expr::Literal(l.clone())),
                        PrintArg::Variable(v) => expr(&Expr::Variable(v.clone())),
                    }
                }
            }
            IRNode::Call { args, .. } => args.iter().for_each(|a| expr(a)),
            IRNode::Loop { cond, body, step } => {
                if let Some(c) = cond {
                    expr(c);
                }
                walk_nodes(body, expr, node);
                walk_nodes(step, expr, node);
            }
            IRNode::If { cond, then_branch, else_branch } => {
                expr(cond);
                walk_nodes(then_branch, expr, node);
                walk_nodes(else_branch.as_deref().unwrap_or_default(), expr, node);
            }
            _ => {}
        }
    }
}

pub fn walk_expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    for c in crate::frontend::optimize::children(e) {
        walk_expr(c, f);
    }
}

/// Failed checks as traps (see `x64::CodeGen::trapping`): what each calls, and the table of where they are.
pub const TRAPPED: &str = "__sf_trapped";
pub const TRAPS: &str = "__sf_traps";

/// Whether `nodes` check anything as the program runs: an index (`INDEX`), a pointer
/// (`NONNULL`), or a divisor (a division that says where it's written, `At`). `--no-checks`
/// leaves none of these.
pub fn has_checks(nodes: &[IRNode]) -> bool {
    use crate::frontend::lower::{INDEX, NONNULL};
    fn expr(e: &Expr) -> bool {
        match e {
            Expr::Call { name, .. } if name == INDEX || name == NONNULL => true,
            Expr::At { expr: inner, .. } if matches!(&**inner, Expr::Binary { op: Token::IntDiv | Token::Percent | Token::Slash, .. }) => true,
            _ => crate::frontend::optimize::children(e).into_iter().any(expr),
        }
    }
    fn statements(list: &[IRNode]) -> bool {
        list.iter().any(|n| match n {
            IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => expr(value),
            IRNode::Store { dst, value } => expr(dst) || expr(value),
            IRNode::Call { name, args } => name == INDEX || name == NONNULL || args.iter().any(expr),
            IRNode::Print { args, .. } => args.iter().any(|a| matches!(a, PrintArg::Expr(e) if expr(e))),
            IRNode::Loop { cond, body, step } => cond.as_ref().is_some_and(expr) || statements(body) || statements(step),
            IRNode::If { cond, then_branch, else_branch } => expr(cond) || statements(then_branch) || else_branch.as_deref().is_some_and(statements),
            IRNode::Function { body, .. } => statements(body),
            _ => false,
        })
    }
    crate::fast::any(nodes, |n| statements(std::slice::from_ref(n)))
}

/// The Windows functions `main` calls for [`UTF8_CODE_PAGE`]. They're imported by their plain
/// names, like C functions; on 32-bit Windows they remove their own arguments from the stack
/// (stdcall). See `toolchain::link` for MASM32's linker, whose kernel32.lib names them otherwise.
pub const GET_CODE_PAGE: &str = "GetConsoleOutputCP";
pub const SET_CODE_PAGE: &str = "SetConsoleOutputCP";

pub fn externs_and_libraries(nodes: &[&IRNode], functions: &Functions, dialect: Dialect) -> (Vec<String>, Vec<String>) {
    let target = dialect.target;
    let mut libraries = Vec::new();
    let mut externs = HashSet::default();
    if main_calls_exit(target) && functions.contains_key("main") {
        externs.insert("exit".to_string());
        libraries.push(library_for("exit").to_string());
    }
    if main_sets_utf8(dialect) && functions.contains_key("main") {
        for f in ["fflush", "atexit", GET_CODE_PAGE, SET_CODE_PAGE] {
            if !libraries.iter().any(|l| l == library_for(f)) {
                libraries.push(library_for(f).to_string());
            }
            externs.insert(f.to_string());
        }
    }
    let found = crate::fast::parts(nodes, |part| {
        let (mut libraries, mut externs) = (Vec::new(), HashSet::default());
        for n in part {
            if let IRNode::Function { body, .. } = n {
                for stmt in body {
                    collect_libs(stmt, functions, target, &mut libraries, &mut externs);
                }
            }
        }
        (libraries, externs)
    });
    for (more, named) in found {
        for library in more {
            if !libraries.contains(&library) {
                libraries.push(library);
            }
        }
        externs.extend(named);
    }
    let mut externs: Vec<String> = externs.into_iter().map(|e| c_function(&e, target).to_string()).collect();
    externs.sort();
    (externs, libraries)
}

fn collect_libs(stmt: &IRNode, defined: &Functions, target: Target, libs: &mut Vec<String>, extrns: &mut HashSet<String>) {
    fn add(name: &str, libs: &mut Vec<String>, extrns: &mut HashSet<String>) {
        extrns.insert(name.to_string());
        let lib = library_for(name);
        if !libs.iter().any(|l| l == lib) {
            libs.push(lib.to_string());
        }
    }
    fn walk_expr(e: &Expr, defined: &Functions, target: Target, libs: &mut Vec<String>, extrns: &mut HashSet<String>) {
        match e {
            Expr::Call { name, args } => {
                // (a call through a function value and a function's address are made in place)
                let made = name == crate::frontend::lower::CALL || name == crate::frontend::lower::CALL_CODE || name == crate::frontend::lower::FN_ADDRESS;
                if !made && !is_surfs(defined, name) && runtime::stand_in(name, target).is_none() && !runtime::typed_builtin(name) {
                    add(name, libs, extrns);
                    // (what a `printf` of text alone may be made with: see `plain_print`)
                    match plain_print(name, args) {
                        Some(PlainPrint::Char(_)) => add("putchar", libs, extrns),
                        Some(PlainPrint::Line(_)) => add("puts", libs, extrns),
                        None => {}
                    }
                }
                for a in args {
                    walk_expr(a, defined, target, libs, extrns);
                }
            }
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::At { expr, .. } => walk_expr(expr, defined, target, libs, extrns),
            Expr::Binary { left, right, .. } => {
                walk_expr(left, defined, target, libs, extrns);
                walk_expr(right, defined, target, libs, extrns);
            }
            Expr::Ternary { cond, then, otherwise } => {
                for e in [cond, then, otherwise] {
                    walk_expr(e, defined, target, libs, extrns);
                }
            }
            Expr::Chain { operands, .. } => {
                for e in operands {
                    walk_expr(e, defined, target, libs, extrns);
                }
            }
            _ => {}
        }
    }

    match stmt {
        IRNode::Assign { value, .. } | IRNode::Return(Some(value)) => walk_expr(value, defined, target, libs, extrns),
        IRNode::Print { args, .. } => {
            add("printf", libs, extrns);
            for p in args {
                if let PrintArg::Expr(e) = p {
                    walk_expr(e, defined, target, libs, extrns);
                }
            }
        }
        IRNode::Store { dst, value } => {
            walk_expr(dst, defined, target, libs, extrns);
            walk_expr(value, defined, target, libs, extrns);
        }
        IRNode::Call { name, args } => {
            let call = Expr::Call { name: name.clone(), args: args.clone() };
            walk_expr(&call, defined, target, libs, extrns);
        }
        IRNode::If { cond, then_branch, else_branch } => {
            walk_expr(cond, defined, target, libs, extrns);
            for n in then_branch.iter().chain(else_branch.iter().flatten()) {
                collect_libs(n, defined, target, libs, extrns);
            }
        }
        IRNode::Loop { cond, body, step } => {
            if let Some(cond) = cond {
                walk_expr(cond, defined, target, libs, extrns);
            }
            for n in body.iter().chain(step) {
                collect_libs(n, defined, target, libs, extrns);
            }
        }
        IRNode::Eval(e) => walk_expr(e, defined, target, libs, extrns),
        IRNode::VarDecl(_) | IRNode::Return(None) | IRNode::Function { .. } | IRNode::Break(_) | IRNode::Continue(_) => {}
    }
}

/// The bytes a value of type `t` takes, with pointers `pointer` bytes. (Structs and trait views
/// are areas by the time code is generated, see `frontend::lower`.)
pub fn type_size(t: &Type, pointer: i64) -> i64 {
    match t {
        Type::Int | Type::Char | Type::F32 | Type::U32 | Type::Enum(_) => 4,
        Type::I8 | Type::U8 | Type::Bool => 1,
        Type::I16 | Type::U16 => 2,
        Type::Float | Type::I64 | Type::U64 => 8,
        Type::I128 | Type::U128 => 16,
        Type::String | Type::Pointer(_) | Type::Function(..) | Type::Cell(_) => pointer,
        Type::Array(inner, n) | Type::Vector(inner, n) => type_size(inner, pointer) * *n as i64,
        // `sizeof(void)`, `sizeof(_)` and `sizeof(auto)` are rejected by the parser
        Type::Void | Type::Infer | Type::Auto | Type::Struct(_) | Type::Trait(_) => 0,
    }
}

/// What a function does before it makes a frame of `bytes` bytes on Windows: it reads a word in
/// each page of the frame, the nearest first (`sp` is the stack pointer, `dword` makes a 32-bit
/// memory operand). Windows gives a stack its memory a page at a time, when the page below the
/// last one it gave is touched: a frame bigger than a page, used from its far end first, would
/// touch memory that isn't there yet, and the program would stop (an access violation).
pub fn stack_probes(target: Target, bytes: u32, sp: &str, dword: impl Fn(&str) -> String) -> Vec<String> {
    const PAGE: u32 = 4096;
    if target.os != Os::Windows {
        return Vec::new();
    }
    (1..=bytes / PAGE).map(|page| format!("test {}, eax", dword(&format!("[{sp}-{}]", page * PAGE)))).collect()
}

/// `stack_probes` for a 64-bit frame: past four pages, a loop (at `label`, a line of its own that
/// ends with `:`) takes a page at a time from rsp and touches it, in 28 bytes rather than 8 for
/// each page. The lines, and the bytes they've taken from rsp (the rest is the caller's to take).
pub fn stack_probes_x64(target: Target, bytes: u32, label: &str, dword: impl Fn(&str) -> String) -> (Vec<String>, u32) {
    const PAGE: u32 = 4096;
    let pages = bytes / PAGE;
    if target.os != Os::Windows || pages <= 4 {
        return (stack_probes(target, bytes, "rsp", dword), 0);
    }
    let lines = vec![
        format!("mov r11d, {pages}"),
        format!("{label}:"),
        format!("sub rsp, {PAGE}"),
        format!("test {}, eax", dword("[rsp]")),
        "dec r11d".to_string(),
        format!("jnz {label}"),
    ];
    (lines, pages * PAGE)
}

/// The bytes of a value of type `t` in memory: what a pointer to it steps over.
pub fn ty_size(t: &Ty, pointer: i64) -> i64 {
    match t {
        Ty::Float => 8,
        Ty::I8 | Ty::U8 => 1,
        Ty::I16 | Ty::U16 => 2,
        t if t.is_ptr() => pointer,
        Ty::Array(inner, n) => ty_size(inner, pointer) * *n as i64,
        _ => 4,
    }
}

/// How to divide by `size` a difference of addresses that's a multiple of it, without dividing:
/// shift right by the power of two in `size`, then multiply by the inverse of the rest (odd)
/// modulo 2^64, which is exact for multiples. Returns (shift, inverse); the inverse is 1 for a
/// power of two.
pub fn exact_division(size: i64) -> (u32, u64) {
    let shift = size.trailing_zeros();
    let odd = (size >> shift) as u64;
    // Newton's iteration: each step doubles the number of correct low bits
    let mut inverse = odd;
    for _ in 0..6 {
        inverse = inverse.wrapping_mul(2u64.wrapping_sub(odd.wrapping_mul(inverse)));
    }
    (shift, inverse)
}

/// The bytes of a Surf string literal: its text in UTF-8, with escapes replaced. `\n` is a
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

/// Encode a Surf string literal as `db` operands, e.g. `"hi",10`.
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

/// The texts of floats program `nodes` makes, as `__sf_floats()` gives them (see `strings.sf`): 1
/// Python's shortest (`2.5`), 2 C's `f`, 4 `e`, 8 `g` (or another letter), 16 any padded to a
/// width. From the prints and the calls of the runtime's float functions in the functions `main`
/// reaches (`types` the program's types); all of them where that can't be told: a conversion
/// worked out while the program runs, a float function's address taken, or no `main`. (The code
/// generators call runtime functions of their own too, but none of those makes a float's text
/// but by a print's, which is counted here.)
pub fn float_kinds(nodes: &[IRNode], types: &crate::frontend::types::Types) -> i64 {
    const ALL: i64 = 31;
    // the runtime's functions that make a float's text: what each is told (the conversion's
    // letter, 0 for the shortest; the width), from its arguments
    fn told(name: &str, args: &[Expr]) -> Option<i64> {
        let int = |at: usize| match args.get(at) {
            Some(Expr::Literal(Literal::Int(n))) => Some(*n),
            _ => None,
        };
        let kinds = |conversion: Option<i64>, width: Option<i64>| match (conversion, width) {
            (Some(c), Some(w)) => kind(c) | if w > 0 { 16 } else { 0 },
            _ => ALL,
        };
        Some(match name {
            "__sf_fmt_float" => kinds(int(3), int(6)),
            "__sf_float_text" => kinds(int(2), int(5)),
            "__sf_float_body" => kinds(int(2), Some(0)),
            "__sf_float_spec" => kinds(int(1).map(|s| s & 255), int(1).map(|s| s >> 24)),
            "__sf_str_of_float" => 1,
            runtime::PRINTF => match args.first() {
                // (`%<spec>r` for each float: see `runtime_print_format`)
                Some(Expr::Literal(Literal::String(format))) => format
                    .split('%')
                    .skip(1)
                    .filter_map(|piece| {
                        let digits = piece.len() - piece.trim_start_matches(|c: char| c.is_ascii_digit()).len();
                        (digits > 0 && piece[digits..].starts_with('r')).then(|| piece[..digits].parse::<i64>().map_or(ALL, |s| kinds(Some(s & 255), Some(s >> 24))))
                    })
                    .fold(0, |all, k| all | k),
                _ => ALL,
            },
            _ => return None,
        })
    }
    fn kind(conversion: i64) -> i64 {
        match conversion {
            0 => 1,
            0x66 | 0x46 => 2,
            0x65 | 0x45 => 4,
            _ => 8,
        }
    }
    let bodies: HashMap<&str, &[IRNode]> = nodes
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, body, .. } => Some((name.as_str(), &body[..])),
            _ => None,
        })
        .collect();
    if !bodies.contains_key("main") {
        return ALL;
    }
    // what each function has: the texts it's seen to make, whether it prints anything, and the
    // functions it names (a float function's address, whose calls can't be seen: every text)
    struct Facts<'n> {
        kinds: i64,
        prints: bool,
        names: Vec<&'n str>,
    }
    let facts = crate::fast::parts(nodes, |part| {
        let mut facts: Vec<(&str, Facts)> = Vec::new();
        for n in part {
            let IRNode::Function { name, body, .. } = n else { continue };
            let kinds = std::cell::Cell::new(0);
            let prints = std::cell::Cell::new(false);
            let names = std::cell::RefCell::new(HashSet::default());
            let mention = |name: &str| {
                if told(name, &[]).is_some() {
                    kinds.set(ALL);
                }
                if let Some((name, _)) = bodies.get_key_value(name) {
                    names.borrow_mut().insert(*name);
                }
            };
            let call = |name: &str, args: &[Expr]| match told(name, args) {
                Some(k) => kinds.set(kinds.get() | k),
                None => mention(name),
            };
            crate::frontend::optimize::visit(
                body,
                &mut |node| match node {
                    IRNode::Print { .. } => prints.set(true),
                    IRNode::Call { name, args } => call(name, args),
                    _ => {}
                },
                &mut |e| match e {
                    // (a function whose address is taken)
                    Expr::Call { name, args } if name == crate::frontend::lower::FN_ADDRESS => {
                        if let Some(Expr::Literal(Literal::String(function))) = args.first() {
                            mention(function);
                        }
                    }
                    Expr::Call { name, args } => call(name, args),
                    Expr::Variable(name) => mention(name),
                    _ => {}
                },
            );
            facts.push((name, Facts { kinds: kinds.get(), prints: prints.get(), names: names.into_inner().into_iter().collect() }));
        }
        facts
    });
    let facts: HashMap<&str, Facts> = facts.into_iter().flatten().collect();
    let mut kinds = 0;
    let mut reached: HashSet<&str> = HashSet::from_iter(["main"]);
    let mut todo = vec!["main"];
    while let Some(name) = todo.pop() {
        let Some(facts) = facts.get(name) else { continue };
        kinds |= facts.kinds;
        todo.extend(facts.names.iter().filter(|name| reached.insert(name)));
        if !facts.prints {
            continue;
        }
        let mut printed_kinds = 0;
        crate::frontend::optimize::visit(
            bodies[name],
            &mut |node| {
                if let IRNode::Print { args, newline } = node {
                    let template = match args.first() {
                        Some(PrintArg::Literal(Literal::String(t))) => Some(t.as_str()),
                        _ => None,
                    };
                    let tys: Vec<Ty> = args[usize::from(template.is_some())..]
                        .iter()
                        .map(|a| match a {
                            PrintArg::Literal(l) => types.of(&Expr::Literal(l.clone())).resolved(),
                            PrintArg::Variable(v) => types.of(&Expr::Variable(v.clone())).resolved(),
                            PrintArg::Expr(e) => types.of(e).resolved(),
                        })
                        .collect();
                    match plan(template, &tys, *newline, false) {
                        Some((shown, _)) => {
                            for how in shown {
                                if let Shown::FloatText { conversion, width, .. } = how {
                                    printed_kinds |= kind(i64::from(conversion)) | if width > 0 { 16 } else { 0 };
                                }
                            }
                        }
                        None => printed_kinds = ALL,
                    }
                }
            },
            &mut |_| {},
        );
        kinds |= printed_kinds;
    }
    kinds
}

/// Whether program `nodes` calls the shared library's functions (`--shared-runtime`).
pub fn uses_shared(nodes: &[IRNode]) -> bool {
    crate::fast::any(nodes, |node| {
        let uses = std::cell::Cell::new(false);
        let look = |name: &str| uses.set(uses.get() || runtime::shared_function(name).is_some());
        crate::frontend::optimize::visit(
            std::slice::from_ref(node),
            &mut |node| {
                if let IRNode::Call { name, .. } = node {
                    look(name);
                }
            },
            &mut |e| {
                if let Expr::Call { name, .. } = e {
                    look(name);
                }
            },
        );
        uses.get()
    })
}

/// About how many bytes the runtime's printf (`runtime::PRINTF`) takes, made for size.
const RUNTIME_PRINTF_BYTES: usize = 260;

/// Whether the runtime's printf pays for itself in program `nodes` (`types` its types), made for
/// size: `lir` prints floats through it where that looks shorter (see its prints), and each such
/// print is then about 20 bytes shorter for each float (8 longer for the call, 3 for each other
/// value: measured on the Math demo), and its format longer or shorter; it's used where
/// those prints save more than it takes.
pub fn runtime_printf_pays(nodes: &[IRNode], types: &crate::frontend::types::Types) -> bool {
    let mut saved = 0usize;
    fn prints(nodes: &[IRNode]) -> bool {
        nodes.iter().any(|n| match n {
            IRNode::Print { .. } => true,
            IRNode::Loop { body, step, .. } => prints(body) || prints(step),
            IRNode::If { then_branch, else_branch, .. } => prints(then_branch) || else_branch.as_deref().is_some_and(prints),
            IRNode::Function { body, .. } => prints(body),
            _ => false,
        })
    }
    let printing = crate::fast::parts(nodes, |part| part.iter().filter(|n| prints(std::slice::from_ref(n))).collect::<Vec<_>>());
    printing.into_iter().flatten().for_each(|node| crate::frontend::optimize::visit(
        std::slice::from_ref(node),
        &mut |node| {
            let IRNode::Print { args, newline } = node else { return };
            let template = match args.first() {
                Some(PrintArg::Literal(Literal::String(t))) => Some(t.as_str()),
                _ => None,
            };
            let tys: Vec<Ty> = args[usize::from(template.is_some())..]
                .iter()
                .map(|a| match a {
                    PrintArg::Literal(l) => types.of(&Expr::Literal(l.clone())).resolved(),
                    PrintArg::Variable(v) => types.of(&Expr::Variable(v.clone())).resolved(),
                    PrintArg::Expr(e) => types.of(e).resolved(),
                })
                .collect();
            let Some((shown, format)) = plan(template, &tys, *newline, false) else { return };
            let floats = shown.iter().filter(|how| matches!(how, Shown::FloatText { .. })).count();
            let others = shown.len() - floats;
            if floats > 0
                && 13 * floats > 8 + 3 * others
                && let Some((_, runtime_format)) = plan(template, &tys, *newline, true)
            {
                saved += (20 * floats + format.len()).saturating_sub(8 + 3 * others + runtime_format.len());
            }
        },
        &mut |_| {},
    ));
    saved > RUNTIME_PRINTF_BYTES
}

/// How `print` shows one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// an int, by printf (`%d`, or the placeholder's own: `%5d`, `%x`)
    Number,
    /// text a pointer points to (`%s`): strings and pointers to bytes
    Text,
    /// a character, as UTF-8 text made at run time (`%s`)
    Char,
    /// a float, as text made at run time by the runtime's `__sf_float_text` (`%s`), not by the C
    /// library, so every system prints the same: Python's shortest text (`2.5`, `0.1`, `3.0`)
    /// for `conversion` 0, else C's `f`, `e`, `g`, `F`, `E` or `G` with `precision` digits (-1:
    /// C's 6). `flags`: 1 `+`, 2 `0`, 4 `#`, 8 `-`; the text is padded to `width`.
    FloatText { conversion: u8, precision: i32, flags: i32, width: i32 },
}

impl Shown {
    /// How a value of type `ty` is shown when nothing says otherwise.
    fn of(ty: &Ty) -> Shown {
        match ty {
            Ty::Char => Shown::Char,
            t if t.is_float() => Shown::FloatText { conversion: 0, precision: -1, flags: 0, width: 0 },
            t if t.is_text() => Shown::Text,
            _ => Shown::Number,
        }
    }

    /// The bytes of stack `print` reserves for this value's text (a multiple of 8): a character's
    /// UTF-8, or a float's text with the runtime's room to work (a `%f` of 1e308 has 309 digits).
    pub fn text_room(self) -> u32 {
        match self {
            Shown::Char => 8,
            Shown::FloatText { conversion, precision, width, .. } => {
                let longest = if conversion == 0 { 32 } else { 336 + precision.max(0) as u32 };
                (longest + width.max(0) as u32).div_ceil(8) * 8
            }
            _ => 0,
        }
    }

    /// Its printf conversion, `width` wide (numbers right-aligned, text left-aligned).
    fn conversion(self, width: &str) -> String {
        match self {
            Shown::Number => format!("%{width}d"),
            Shown::FloatText { .. } => "%s".to_string(),
            Shown::Text | Shown::Char if width.is_empty() => "%s".to_string(),
            Shown::Text | Shown::Char => format!("%-{width}s"),
        }
    }
}

/// How a `print` shows each of its values (of types `types`), and the printf format that does it:
/// the template's placeholders (see `frontend::format`) filled in, or, without placeholders, its
/// text followed by the values. The line is ended unless it already ends with `\n`.
pub fn print_plan(template: Option<&str>, types: &[Ty], newline: bool) -> (Vec<Shown>, String) {
    plan(template, types, newline, false).expect("a format")
}

/// The format of `print_plan` for the runtime's printf (`runtime::PRINTF`): each float's text is
/// `%<spec>r`, what the runtime's `__sf_float_spec` is told; `None` where a float's spec doesn't
/// fit in one int.
pub fn runtime_print_format(template: Option<&str>, types: &[Ty], newline: bool) -> Option<String> {
    plan(template, types, newline, true).map(|(_, format)| format)
}

/// What `runtime::float_spec` gives for `%f` (`%.6f`), the usual one: the runtime's printf is told
/// how a float's differs from it.
const USUAL_SPEC: i64 = 0x70066;

/// `n` in base 16 with the digits `0` to `?`, one after the other in ASCII: the runtime's printf
/// takes each with an `and`.
fn base_16(n: i64) -> String {
    if n == 0 {
        return String::new();
    }
    format!("{n:x}").chars().map(|c| char::from(b'0' + c.to_digit(16).expect("a digit") as u8)).collect()
}

fn plan(template: Option<&str>, types: &[Ty], newline: bool, runtime_floats: bool) -> Option<(Vec<Shown>, String)> {
    // (a float's conversion for the runtime's printf)
    let float = |how: Shown, ty: &Ty, conversion: String| match how {
        Shown::FloatText { conversion: c, precision, flags, width } if runtime_floats => {
            runtime::float_spec(*ty == Ty::F32, i32::from(c), precision, flags, width).map(|spec| format!("%{}r", base_16(spec ^ USUAL_SPEC)))
        }
        _ => Some(conversion),
    };
    let pieces = template.map(format::parse).unwrap_or_default();
    let holes = pieces.iter().any(|p| matches!(p, Piece::Hole(_)));
    let mut shown = Vec::new();
    let mut printf = String::new();
    let mut types = types.iter();
    if holes {
        for piece in &pieces {
            match piece {
                Piece::Text(text) => printf.push_str(&text.replace('%', "%%")),
                Piece::Hole(hole) => {
                    let ty = types.next().unwrap_or(&Ty::Int);
                    let (how, conversion) = hole_conversion(hole, ty);
                    shown.push(how);
                    printf.push_str(&float(how, ty, conversion)?);
                }
            }
        }
    } else {
        // plain text (`%%` is a percent sign there too, as in C)
        for piece in &pieces {
            if let Piece::Text(text) = piece {
                printf.push_str(&text.replace('%', "%%"));
            }
        }
    }
    // values without a placeholder follow
    for ty in types {
        let how = Shown::of(ty);
        shown.push(how);
        printf.push_str(&float(how, ty, how.conversion(""))?);
    }
    // (the format is still source text: `\n` is a backslash and an n)
    if newline && !printf.ends_with(r"\n") {
        printf.push_str(r"\n");
    }
    Some((shown, printf))
}

/// How a value of type `ty` fills `hole`, and the printf conversion for it.
fn hole_conversion(hole: &Hole, ty: &Ty) -> (Shown, String) {
    let width = hole.width.map(|w| w.to_string()).unwrap_or_default();
    let precision = hole.precision.map(|p| format!(".{p}")).unwrap_or_default();
    // a float's text is padded by the runtime
    let float_text = |conversion: char, digits: Option<usize>| Shown::FloatText {
        conversion: conversion as u8,
        precision: digits.map_or(-1, |p| p as i32),
        flags: hole.flags.chars().map(|f| match f {
            '+' => 1,
            '0' => 2,
            '#' => 4,
            _ => 8, // '-'
        }).fold(0, |all, f| all | f),
        width: hole.width.unwrap_or(0) as i32,
    };
    if hole.percent {
        let c = hole.conversion.unwrap_or('d');
        let how = match c {
            'd' | 'i' | 'u' | 'x' | 'X' | 'o' => Shown::Number,
            'c' => Shown::Char,
            's' if ty.is_float() => float_text(char::from(0), None),
            's' => match Shown::of(ty) {
                Shown::Number => Shown::Number, // an int shown by `%s`: its digits
                how => how,
            },
            c => float_text(c, hole.precision),
        };
        let c = match (how, c) {
            (Shown::Char | Shown::FloatText { .. } | Shown::Text, _) => 's',
            (Shown::Number, 's') => 'd',
            (_, c) => c,
        };
        let layout = if matches!(how, Shown::FloatText { .. }) { String::new() } else { format!("{}{width}{precision}", hole.flags) };
        (how, format!("%{layout}{c}"))
    } else if (hole.precision.is_some() || hole.conversion == Some('f')) && ty.is_number() {
        // `{:.2}`: a number with that many decimals, right-aligned
        let how = Shown::FloatText { conversion: b'f', precision: hole.precision.map_or(6, |p| p as i32), flags: 0, width: hole.width.unwrap_or(0) as i32 };
        (how, "%s".to_string())
    } else if ty.is_float() {
        // `{:8}`: Python's text, right-aligned
        let how = Shown::FloatText { conversion: 0, precision: -1, flags: 0, width: hole.width.unwrap_or(0) as i32 };
        (how, "%s".to_string())
    } else {
        let how = Shown::of(ty);
        (how, how.conversion(&width))
    }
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

/// What a literal that's doubles starts with: 8 or 16 bytes, read by one instruction, which start at
/// a multiple of that (`addpd` needs it, and a double across two of the processor's lines is read
/// twice), with no 0 after them.
pub const NUMBERS: &str = "#";

/// The data section holding every literal (`lit<i> db ...,0`), the 4-byte `globals` (0 at first)
/// and the global `variables` that start with values; then the zeroed section with the others,
/// which take no room in the file. A section is left out if it would be empty (FASM would
/// otherwise write an empty PE section, which Windows rejects). What nothing writes to is in a section of its
/// own if the program has no pointers to bytes (a text never changes then, see `Defs::raw_bytes`): `fixed` says whether a
/// global never changes.
pub fn data_section(dialect: Dialect, literals: &[String], globals: &[String], variables: &[Global], fixed: Option<&dyn Fn(&str) -> bool>) -> String {
    let (valued, zeroed): (Vec<&Global>, Vec<&Global>) = variables.iter().partition(|v| v.data.is_some());
    let (fixed, never) = fixed.and_then(|never| dialect.fixed_section().map(|section| (section, never))).unzip();
    let (kept, valued): (Vec<&Global>, Vec<&Global>) = valued.into_iter().partition(|v| never.is_some_and(|never| never_written(v, never)));
    let mut s = String::new();
    if !zeroed.is_empty() {
        // the program's global variables, zeroed (the program sets them where it starts)
        s.push_str(dialect.zeroed_section());
        for v in zeroed {
            s.push_str(&dialect.zeroed(&v.symbol, v.bytes));
        }
    }
    let put = |s: &mut String, v: &Global| match v.data.as_ref().unwrap() {
        Data::Bytes(data) => s.push_str(&dialect.bytes(&v.symbol, data, v.bytes)),
        Data::Addresses(at) => {
            let at: Vec<(String, i64)> = at.iter().map(|(name, offset)| (if name.is_empty() { String::new() } else { dialect.function_symbol(name) }, *offset)).collect();
            s.push_str(&dialect.addresses(&v.symbol, &at, v.bytes));
        }
    };
    if let Some(section) = fixed.filter(|_| !kept.is_empty() || !literals.is_empty()) {
        s.push_str(section);
        for v in kept {
            put(&mut s, v);
        }
        written_literals(&mut s, dialect, literals);
    }
    let literals = if fixed.is_some() { &[] } else { literals };
    if literals.is_empty() && globals.is_empty() && valued.is_empty() {
        return s;
    }
    s.push_str(dialect.data_section());
    for v in valued {
        put(&mut s, v);
    }
    for global in globals {
        s.push_str(&format!("{global} dd 0\n"));
    }
    written_literals(&mut s, dialect, literals);
    s
}

/// Whether nothing in a program without pointers to bytes writes to `v`: a text written in the code (but for a
/// long one with characters of more than one byte, which has a place for the last one looked up: see
/// `lower::string_literal`), a short one's value, a table made of an array that's only read, or a global `never` says
/// so of. (Not one with addresses in it, which change with where the program is loaded.)
fn never_written(v: &Global, never: &dyn Fn(&str) -> bool) -> bool {
    match &v.data {
        Some(Data::Bytes(data)) if v.name.starts_with("__sf_text") => matches!(data.get(8..12), Some([0, 0, 0, _])),
        Some(Data::Bytes(_)) => v.name.starts_with("__sf_short") || v.name.starts_with("__sf_table") || never(&v.name),
        Some(Data::Addresses(at)) => at.iter().all(|(name, _)| name.is_empty()) && never(&v.name),
        None => false,
    }
}

/// The `literals`, each labelled `lit<i>`.
fn written_literals(s: &mut String, dialect: Dialect, literals: &[String]) {
    // (the biggest first: each starts where the one before ends)
    for bytes in [16, 8] {
        let mut aligned = false;
        for (i, operands) in literals.iter().enumerate() {
            let Some(numbers) = operands.strip_prefix(NUMBERS).filter(|n| n.split(',').count() == bytes) else { continue };
            if !std::mem::replace(&mut aligned, true) {
                s.push_str(&match dialect.syntax {
                    crate::backend::Syntax::Nasm => format!("align {bytes}, db 0\n"),
                    _ => format!("align {bytes}\n"),
                });
            }
            s.push_str(&format!("lit{i} db {numbers}\n"));
        }
    }
    for (i, operands) in literals.iter().enumerate() {
        if operands.starts_with(NUMBERS) {
            continue;
        }
        let all = if operands.is_empty() { "0".to_string() } else { format!("{operands},0") };
        for (n, line) in db_lines(&all).iter().enumerate() {
            let label = if n == 0 { format!("lit{i}") } else { "   ".to_string() };
            s.push_str(&format!("{label} db {line}\n"));
        }
    }
}

/// The operands of a `db` (`"text",10,0`) as lines short enough for every assembler (MASM takes
/// lines of a few hundred characters at most): text in pieces of up to 64 characters, and at
/// most about 100 characters a line.
pub fn db_lines(operands: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut rest = operands.trim_start();
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('"') {
            // (text holds no `"`: `encode_string` writes it as a number)
            let end = after.find('"').unwrap_or(after.len());
            let text: Vec<char> = after[..end].chars().collect();
            for piece in text.chunks(64) {
                items.push(format!("\"{}\"", piece.iter().collect::<String>()));
            }
            rest = after.get(end + 1..).unwrap_or_default();
        } else {
            let end = rest.find(',').unwrap_or(rest.len());
            items.push(rest[..end].trim().to_string());
            rest = &rest[end..];
        }
        rest = rest.strip_prefix(',').unwrap_or(rest).trim_start();
    }
    let mut lines: Vec<String> = Vec::new();
    for item in items {
        match lines.last_mut() {
            Some(line) if line.len() + item.len() < 100 => {
                line.push(',');
                line.push_str(&item);
            }
            _ => lines.push(item),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    #[test]
    fn long_literals_are_split_into_short_lines() {
        let text = "x".repeat(150);
        let lines = super::db_lines(&format!("\"{text}\",10,\"ab\",0"));
        assert!(lines.iter().all(|l| l.len() <= 100), "{lines:?}");
        let joined: String = lines.join(",");
        assert_eq!(joined, format!("\"{}\",\"{}\",\"{}\",10,\"ab\",0", "x".repeat(64), "x".repeat(64), "x".repeat(22)));
        assert_eq!(super::db_lines("3, 0, 0, 0, \"a.sf:1:2\""), vec!["3,0,0,0,\"a.sf:1:2\"".to_string()]);
    }
}
