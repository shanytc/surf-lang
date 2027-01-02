//! Parser: tokens -> IR, checking names, scopes, calls and `print` formats on the way.
//!
//! Every problem becomes a [`Diagnostic`] pointing at the source. After an error the parser skips
//! to the next statement (or function) and carries on, so one run reports every mistake it can.
//!
//! Loops are written the way C, Go, Rust or Python write them (`for (;;)`, `for x > 0 {}`,
//! `for i in 0..n`, `for i in range(n)`, `loop`, `do ... while`, ...); they all become one IR
//! [`IRNode::Loop`]. So are declarations (`let x`, `let x: int`, `int x`, `auto x`, `x: int`,
//! `dim x as Integer`; read-only with `const`, `imut`, `enum` or `as const`) and functions
//! (`fn add(a: int, b: int) -> int`, `int add(int a, int b)`).
//!
//! Types are checked once the whole program is read (see `typecheck`).

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet, Pieces};
use std::collections::VecDeque;

use crate::diagnostics::{Diagnostic, Sources, Span};
use crate::shared::VAR_NAME_EXTENSION;
use super::{
    token::Token,
    lexer::Lexer,
    preprocess::{self, TokenStream},
    ast::{Expr, Heap, Literal, Part, PrintArg, Type},
    ir::{IRNode, Local},
    typecheck::{self, Check, Declared, Flow, FuncInfo, Into, Moved, VarInfo},
    runtime,
    format,
    structs::{self, Defs},
};

mod ahead;
mod channels;
pub use channels::{GO_RANGE, GO_VALUE};

/// The name of the marker C++'s `for (auto& x : xs)` gives `x` (see `Parser::cpp_range`): each
/// value of a list, array or string `xs`, or each key and value of a map (a pair: `x.first`,
/// `x.second`), whichever `xs` turns out to be (see `threads::channel_loops`).
pub const CPP_EACH: &str = "#cpp_each";
/// Where C++'s `auto&` loop variable is (`CPP_EACH`'s place, a map's value), as the place a
/// `Store` puts it back after it changes.
pub const CPP_PLACE: &str = "#cpp_place";
mod races;
mod enums;
mod items;
mod lambdas;
mod matching;
mod tuples;

type PResult<T> = Result<T, Diagnostic>;

/// Reserved words; they can't name variables or functions.
const KEYWORDS: &[&str] = &[
    "fn", "let", "if", "else", "while", "for", "in", "loop", "do", "break", "continue", "return", "print", "true", "false",
    "True", "False", "and", "or", "not", "const", "mut", "imut", "enum", "dim", "Dim", "div",
];

/// The keywords that start a declaration (see `parse_declaration`).
const DECLARATION_KEYWORDS: &[&str] = &["let", "var", "const", "imut", "enum", "mut", "dim", "Dim", "static"];

/// The start of a global variable's IR name (`__sf_g_count`), which no program can write.
pub const GLOBAL_PREFIX: &str = "__sf_g_";

/// The function that sets the global variables, top to bottom; `main` calls it first.
pub const GLOBALS_FUNCTION: &str = "__sf_globals";

/// The type names, from C (`int`, `double`), Rust (`i32`, `f64`, `u8`), Go (`rune`, `byte`),
/// Python (`str`) and Visual Basic (`Integer`, `Byte`), plus `auto` (C++) and `_` (Rust), whose
/// types are worked out.
pub(crate) fn type_named(name: &str) -> Option<Type> {
    Some(match name {
        "int" | "i32" | "Integer" => Type::Int,
        "float" | "f64" | "double" | "Double" => Type::Float,
        "f32" | "float32" | "Single" => Type::F32,
        "string" | "str" | "String" => Type::String,
        "char" | "Char" | "rune" => Type::Char,
        "i8" | "int8" | "int8_t" | "sbyte" | "SByte" => Type::I8,
        "u8" | "uint8" | "uint8_t" | "byte" | "Byte" => Type::U8,
        "bool" | "boolean" | "Boolean" | "_Bool" => Type::Bool,
        "i16" | "int16" | "int16_t" | "short" | "Short" => Type::I16,
        "u16" | "uint16" | "uint16_t" | "ushort" | "UShort" => Type::U16,
        "u32" | "uint" | "uint32" | "uint32_t" | "unsigned" | "UInteger" => Type::U32,
        // (64 bits on every system, so that a program gives the same results on each)
        "i64" | "int64" | "int64_t" | "long" | "Long" | "isize" | "ssize_t" | "intptr_t" | "ptrdiff_t" => Type::I64,
        "u64" | "uint64" | "uint64_t" | "ulong" | "ULong" | "usize" | "size_t" | "uintptr_t" => Type::U64,
        "i128" | "int128" | "int128_t" | "__int128" => Type::I128,
        "u128" | "uint128" | "uint128_t" => Type::U128,
        "void" => Type::Void,
        "auto" => Type::Auto,
        "_" => Type::Infer,
        _ => return None,
    })
}

/// The name C's `typedef` gives a vector, and its type written as Surf's (`Simd<i32, 4>`), from the
/// typedef's words after `typedef`: `int v4si __attribute__((vector_size(16)))`. The size is in
/// bytes; a lane's type is a number's (`float` is C's: 4 bytes).
fn c_vector(written: &[Token]) -> Option<(Name, Vec<Token>)> {
    let at = written.iter().position(|t| matches!(t, Token::Identifier(w) if w == "__attribute__"))?;
    let Token::Identifier(name) = written.get(at.checked_sub(1)?)? else { return None };
    let words: Vec<Name> = written[..at - 1].iter().map(|t| if let Token::Identifier(w) = t { Some(w.clone()) } else { None }).collect::<Option<_>>()?;
    // (C's `float` is 4 bytes: what a C programmer writing this typedef means, though Surf's own
    // `float` is 8)
    let lane = match words.as_slice() {
        [one] if one == "float" => Type::F32,
        [one] if !C_NUMBER_WORDS.contains(&one.as_str()) || one == "int" => type_named(one)?,
        _ => c_number_type(&words),
    };
    let size = written[at..].windows(3).find_map(|w| match w {
        [Token::Identifier(word), Token::LParen, Token::NumberLiteral(n)] if word == "vector_size" || word == "__vector_size__" => n.parse::<usize>().ok(),
        _ => None,
    })?;
    let lanes = size / super::vectors::lane_bytes(&lane)?;
    let lane_word = super::vectors::lane_name(&lane).to_string();
    Some((name.clone(), vec![Token::Identifier(("Simd").into()), Token::Less, Token::Identifier(lane_word.into()), Token::Comma, Token::NumberLiteral(lanes.to_string().into()), Token::Greater]))
}

/// Whether C format `text` shows a float (`%f`, `%e`, `%g`, `%a`) and is written with `%`s only.
fn float_format(text: &str) -> bool {
    !text.contains('{')
        && format::all_known(text)
        && format::parse(text).iter().any(|p| matches!(p, format::Piece::Hole(h) if h.percent && matches!(h.conversion, Some('f' | 'F' | 'e' | 'E' | 'g' | 'G' | 'a' | 'A'))))
}

/// Types other languages have that Surf doesn't (yet): what to use instead.
fn missing_type(name: &str) -> Option<&'static str> {
    Some(match name {
        "wchar_t" | "char16_t" | "char32_t" => "use `char`: it holds any Unicode character",
        "i256" | "u256" | "i512" | "u512" => "the biggest whole numbers are `i128` and `u128`",
        "f16" | "f128" => "floats are `float` (8 bytes, also `f64`, `double`) and `f32` (4 bytes)",
        _ => return None,
    })
}

const TYPES_HELP: &str =
    "the types are `int`, `u32`, `i64`, `u64`, `i128`, `u128`, `i16`, `u16`, `i8`, `u8`, `float`, `f32`, `char`, `bool`, `string`, and pointers to them: `*int` (or `int*`), `**int`, ...";

/// C's words that make a whole number's type together: `unsigned int`, `long long`, `short int`,
/// `unsigned char`, ...
const C_NUMBER_WORDS: &[&str] = &["unsigned", "signed", "long", "short", "int", "char"];

/// The type C's `words` name together (the first is `unsigned`, `signed`, `long` or `short`).
fn c_number_type(words: &[Name]) -> Type {
    let has = |word: &str| words.iter().any(|w| w == word);
    let unsigned = has("unsigned");
    if has("char") {
        if unsigned { Type::U8 } else { Type::I8 }
    } else if has("short") {
        if unsigned { Type::U16 } else { Type::I16 }
    } else if has("long") {
        if unsigned { Type::U64 } else { Type::I64 }
    } else if unsigned {
        Type::U32
    } else {
        Type::Int
    }
}

/// The type a number's suffix names: `u` and `l` (C), `u64` (Rust), ...
fn suffix_type(suffix: &str) -> Type {
    match suffix.to_ascii_lowercase().as_str() {
        "u" | "u32" => Type::U32,
        "l" | "ll" | "i64" | "isize" => Type::I64,
        "ul" | "lu" | "ull" | "llu" | "u64" | "usize" => Type::U64,
        "i128" => Type::I128,
        "u128" => Type::U128,
        "i8" => Type::I8,
        "u8" => Type::U8,
        "i16" => Type::I16,
        "u16" => Type::U16,
        _ => Type::Int,
    }
}

/// A type values can have (not `_`, `auto` or `void`): what a conversion can turn a value into.
fn is_value_type(name: &str) -> bool {
    type_named(name).is_some_and(|t| !matches!(t, Type::Infer | Type::Auto | Type::Void))
}

/// Types a value can be turned into with `T(x)` (Go, Python): `int(c)`, `char(65)`, `u8(x)`,
/// `float(n)`.
fn conversion_type(name: &str) -> Option<Type> {
    type_named(name).filter(|ty| {
        matches!(
            ty,
            Type::Int | Type::Char | Type::I8 | Type::U8 | Type::I16 | Type::U16 | Type::U32 | Type::I64 | Type::U64 | Type::I128 | Type::U128 | Type::Bool | Type::Float | Type::F32 | Type::String
        )
    })
}

/// The names an optional type is written with before its `<int>` (or Python's `[int]`).
const OPTIONAL_TYPES: &[&str] = &["Option", "Optional", "optional"];
/// The names other languages give the type of a function as a value, each followed by what it
/// takes and gives in `<...>` or `[...]`: C++'s `std::function<int(int)>`, Python's
/// `Callable[[int], int]`, C#'s `Func<int, int>` and `Action<int>`, Java's `Function<int, int>`,
/// `BiFunction`, `Predicate`, `Supplier` and `Consumer`.
const FUNCTION_TYPES: &[&str] = &["function", "Callable", "Func", "Function", "BiFunction", "Action", "Predicate", "Supplier", "Consumer"];

/// Where statements start: after an error the parser skips ahead to one of these.
const STATEMENT_STARTS: &[&str] = &[
    "fn", "let", "var", "if", "while", "for", "loop", "do", "break", "continue", "return", "print", "const", "mut", "imut", "enum", "dim", "Dim",
];

/// A call, kept until every function is known so its argument count can be checked.
#[derive(Debug, Clone)]
struct CallSite {
    name: Name,
    args: usize,
    span: Span,
    /// its result is used (it's not a statement of its own)
    used: bool,
    /// the function it's in
    from: Name,
    /// how many checks were noted when the call had been read: those of its values are the
    /// last ones before that
    checks: usize,
    /// it's what the function it's in ends with, without a `;`: what that gives (see `last_value`)
    last: bool,
}

/// The functions that end the program: they never come back.
const NEVER_BACK: [&str; 7] = ["exit", "abort", "_exit", "_Exit", "quick_exit", "ExitProcess", "__sf_exit"];

/// Whether function `name` never comes back: it ends with one that doesn't, and has no `return`.
fn never_back(name: &str, nodes: &[IRNode], seen: &mut Vec<Name>) -> bool {
    if NEVER_BACK.contains(&name) {
        return true;
    }
    if seen.iter().any(|s| s == name) {
        return false;
    }
    seen.push(name.into());
    let body = nodes.iter().find_map(|node| match node {
        IRNode::Function { name: n, body, .. } if n == name => Some(body),
        _ => None,
    });
    // (a function's body isn't there where it's compiled already: nothing is said of it)
    body.is_some_and(|body| body.is_empty() || (!returns_somewhere(body) && ends(body, &mut |called| never_back(called, nodes, seen))))
}

fn returns_somewhere(body: &[IRNode]) -> bool {
    body.iter().any(|node| match node {
        IRNode::Return(_) => true,
        IRNode::If { then_branch, else_branch, .. } => returns_somewhere(then_branch) || else_branch.as_ref().is_some_and(|b| returns_somewhere(b)),
        IRNode::Loop { body, .. } => returns_somewhere(body),
        _ => false,
    })
}

/// Whether what follows `body` is never come to: it ends with a `return`, a call that never comes back (`never`
/// says which functions' don't), a loop nothing leaves, or an `if` whose branches both do.
fn ends(body: &[IRNode], never: &mut dyn FnMut(&str) -> bool) -> bool {
    body.iter().enumerate().any(|(at, node)| match node {
        IRNode::Return(_) | IRNode::Break(_) | IRNode::Continue(_) => true,
        // (a library's method, left without its body: nothing is said of it)
        IRNode::Call { name, .. } => name.starts_with(super::generics::UNWRITTEN) || never(name),
        // (the last case of a `match` with conditions, taken if no other was: they end too, see `arms_chain`)
        IRNode::If { cond: Expr::Binary { left, op: Token::EqualEqual, .. }, then_branch, else_branch: None } => {
            matches!(&**left, Expr::Variable(done) if done.contains(&format!("_.{CASE_TAKEN}")) && ends(then_branch, never) && cases_end(&body[..at], done, never))
        }
        IRNode::If { then_branch, else_branch: Some(other), .. } => ends(then_branch, never) && ends(other, never),
        IRNode::Loop { cond, body, .. } => cond.as_ref().is_none_or(always) && !left(body, 0, never),
        _ => false,
    })
}

/// The hidden variable that says whether a case of a `match` has run.
const CASE_TAKEN: &str = "done";

/// Whether each case of a `match` that says in `done` that it has run ends (see `ends`).
fn cases_end(nodes: &[IRNode], done: &str, never: &mut dyn FnMut(&str) -> bool) -> bool {
    nodes.iter().all(|node| match node {
        IRNode::If { then_branch, .. } if then_branch.iter().any(|n| matches!(n, IRNode::Assign { name, .. } if name == done)) => ends(then_branch, never),
        IRNode::If { then_branch, .. } => cases_end(then_branch, done, never),
        _ => true,
    })
}

/// Whether condition `e` is always true: `while true`, `while (1)`.
fn always(e: &Expr) -> bool {
    match e {
        Expr::At { expr, .. } | Expr::Cast { expr, .. } => always(expr),
        Expr::Literal(Literal::Int(n)) => *n != 0,
        _ => false,
    }
}

/// Whether the loop `depth` loops around `body` can be left from it.
fn left(body: &[IRNode], depth: usize, never: &mut dyn FnMut(&str) -> bool) -> bool {
    for node in body {
        let leaves = match node {
            IRNode::Break(n) => *n >= depth,
            IRNode::Continue(n) => *n > depth,
            IRNode::If { then_branch, else_branch, .. } => left(then_branch, depth, never) || else_branch.as_ref().is_some_and(|b| left(b, depth, never)),
            IRNode::Loop { body, .. } => left(body, depth + 1, never),
            _ => false,
        };
        if leaves {
            return true;
        }
        if ends(std::slice::from_ref(node), never) {
            return false;
        }
    }
    false
}

/// `return f();` made `f();` in `body`, for each such call of function `called`.
fn calls_as_statements(body: &mut [IRNode], called: &str) {
    for node in body {
        match node {
            IRNode::Return(Some(Expr::Call { name, args })) if name == called => *node = IRNode::Call { name: std::mem::take(name), args: std::mem::take(args) },
            IRNode::If { then_branch, else_branch, .. } => {
                calls_as_statements(then_branch, called);
                if let Some(other) = else_branch {
                    calls_as_statements(other, called);
                }
            }
            _ => {}
        }
    }
}

fn unused_value(span: Span) -> Diagnostic {
    Diagnostic::error("this value isn't used").label(span, "computed, then thrown away").help("assign it (`x = ...;`), print it (`print(...);`) or remove it")
}

/// What a function may give: a call at the end of a block that may be its last (see `last_value`).
#[derive(Debug, Clone)]
struct LastCall {
    value: Expr,
    span: Span,
    /// its number in `calls`
    site: Option<usize>,
}

/// A variable in scope: its IR name and where it was declared.
#[derive(Debug, Clone)]
struct Var {
    ir: Name,
    span: Span,
}

/// A `{ ... }` block (or a function's top level, or a `for` header): the variables declared in it.
#[derive(Debug, Clone, Default)]
struct Scope {
    vars: HashMap<Name, Var>,
    /// indexes into `Parser::decls`
    decls: Vec<usize>,
}

/// A declaration in the current function, kept to explain uses that can't see it.
#[derive(Debug, Clone)]
struct Decl {
    name: Name,
    span: Span,
    /// where its block ends (`usize::MAX` while the block is open)
    scope_end: usize,
    /// declared by a `for` loop's header: it ends with the loop
    for_loop: bool,
    /// declared by a statement that had an error: uses of it aren't reported again
    poisoned: bool,
}

/// An expression with what the `|`/`^`/`&`-next-to-a-comparison rule needs to know about it.
struct Operand {
    expr: Expr,
    span: Span,
    /// set if it's a comparison not in parentheses
    comparison: Option<Comparison>,
}

struct Comparison {
    /// the first comparison operator
    op: Token,
    /// where its first and last operands are
    first: Span,
    last: Span,
}

fn is_comparison(token: &Token) -> bool {
    matches!(token, Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual)
}

/// What a `for ... in` loop goes over.
enum Iterable {
    /// `a..b` or `a..=b`
    Range { start: Expr, end: Expr, inclusive: bool },
    /// Python's `range(stop)`, `range(start, stop)` and `range(start, stop, step)`
    PyRange { start: Expr, stop: Expr, step: Option<(Expr, Span)> },
    /// `.rev()` or `reversed(...)`
    Rev(Box<Iterable>),
    /// `.step_by(n)`
    StepBy(Box<Iterable>, Expr, Span),
    /// an array's values (`for x in a`), with their indexes for Python's `enumerate(a)`
    Each { items: Expr, span: Span, enumerate: bool },
}

/// How C++'s `for (T x : xs)` gives its variables (see `Parser::cpp_range`).
#[derive(Debug, Clone, Copy)]
struct CppEach {
    /// `[k, v]`: each key and value of a map
    pairs: bool,
    /// `auto&` (not `const`): what's put in the variable is put where the value is too
    write_through: bool,
    /// `const`: the variable can't be given another value
    read_only: bool,
}

/// Where a range counting by one stops (see `by_one`).
enum Stop {
    /// before this value
    At(Expr),
    /// at this number, counting down: `(a..b).rev()`, whose start is `b - 1`
    Down(i64),
}

/// A range that counts by one, up or down: its start, where it stops and whether it counts up.
/// Any other iterable comes back as it was.
fn by_one(iterable: Iterable) -> Result<(Expr, Stop, bool), Iterable> {
    let number = |e: &Expr| match is_const_expr(e).then(|| const_eval(e)) {
        Some(Ok(Literal::Int(c))) => Some(c),
        _ => None,
    };
    match iterable {
        Iterable::Range { start, end, inclusive: false } => Ok((start, Stop::At(end), true)),
        Iterable::PyRange { start, stop, step: None } => Ok((start, Stop::At(stop), true)),
        Iterable::PyRange { start, stop, step: Some((step, span)) } => match number(&step) {
            Some(1) => Ok((start, Stop::At(stop), true)),
            Some(-1) => Ok((start, Stop::At(stop), false)),
            _ => Err(Iterable::PyRange { start, stop, step: Some((step, span)) }),
        },
        Iterable::Rev(inner) => match *inner {
            Iterable::Range { start, end, inclusive: false } if number(&start).is_some_and(|a| a > i64::from(i32::MIN)) => {
                let a = number(&start).unwrap();
                Ok((end, Stop::Down(a), false))
            }
            inner => Err(Iterable::Rev(Box::new(inner))),
        },
        other => Err(other),
    }
}

/// What a declaration says about whether its variables can change.
#[derive(Debug, Clone, Default)]
struct Mutability {
    /// read-only (`const`, `imut`, `enum`, `: const`, `as const`): where that's written, and how
    readonly: Option<(Span, Name)>,
    /// `mut`: can change (as every variable can by default)
    mutable: Option<Span>,
    /// C's `const int *p`: what the pointer points to is read-only (where the `const` is)
    pointee: Option<Span>,
}

impl Mutability {
    /// The error for `mut` together with read-only, if both are given.
    fn conflict(&self) -> Option<Diagnostic> {
        let ((readonly, word), mutable) = (self.readonly.as_ref()?, self.mutable?);
        Some(
            Diagnostic::error(format!("a variable can't be both `mut` and `{word}`"))
                .label(mutable, "can change")
                .label(*readonly, "read-only")
                .help("variables can change unless they're declared read-only; `mut` just says so"),
        )
    }
}

#[derive(Debug, Clone)]
pub struct Parser {
    /// the program's tokens, preprocessed (its `#define`s, imports, ... done)
    lexer: TokenStream,
    cur_token: Token,
    cur_span: Span,
    /// tokens read ahead (see `peek_nth`)
    peeked: VecDeque<(Token, Span)>,
    /// where the previous token ended (a missing `;` goes there)
    prev_end: usize,
    pub functions: HashMap<Name, (Vec<(Name, Type)>, Type)>, // function name -> (params, return type)
    /// where each function's name is written in its definition
    function_spans: HashMap<Name, Span>,
    /// each function and method: its IR name, and where that, its `{` (or `:`) and the end of its body
    /// are (see `incremental`)
    pub written: Vec<(Name, usize, usize, usize)>,
    function_info: HashMap<Name, FuncInfo>,
    /// every variable (by IR name): its name as written and how its type is given
    vars: HashMap<Name, VarInfo>,
    /// type checks, run once the whole program is read
    checks: Pieces<Check>,
    current_func: Option<Name>, // the current function being parsed
    /// the return type of the current function
    return_type: Type,
    /// the current function's return type isn't written (`fn f()`, `def f()`): a `return` with a
    /// value makes it return what that `return`s give, as `-> _` would
    return_unwritten: bool,
    /// the scopes open at this point of the current function, innermost last
    scopes: Vec<Scope>,
    /// every declaration in the current function
    decls: Vec<Decl>,
    /// each function's declarations, once it's parsed
    func_decls: HashMap<Name, Vec<Decl>>,
    /// how many variables of the current function have each name (to give each its own IR name)
    name_counts: HashMap<Name, usize>,
    /// hidden variables made for `for ... in` loops in the current function
    hidden_count: usize,
    /// the loop's names given a tuple's values (`for i, (a, b) in ...`: see `parser::tuples`),
    /// and how many such loops there have been (each one's value has a name of its own)
    loop_pattern: Vec<(usize, Vec<(Name, Span)>)>,
    part_count: usize,
    /// `for ... in` loop variables (by IR name): their name as written and where; they can't be assigned
    loop_vars: HashMap<Name, (Name, Span)>,
    /// the loops around the current statement, innermost last, with their labels
    loops: Vec<Option<Name>>,
    /// parameters declared `const T *p` (C), by IR name: what they point to can't be written
    const_pointees: HashMap<Name, Span>,
    /// the `const` of a `const T *p` declaration being read (see `const_pointees`)
    pending_pointee: Option<Span>,
    /// a C header in parentheses was just read (`if (x)`, `while (x)`, `for (;;)`) and one
    /// statement follows instead of a block
    single_body: bool,
    /// set while a `for` header's `let` is parsed
    in_for_header: bool,
    /// how many brackets (`(`, `[`) the current expression is inside
    nesting: usize,
    /// uses of names that weren't declared (yet): (function, name, where), checked at the end
    undeclared: Vec<(Name, String, Span)>,
    calls: Vec<CallSite>,
    /// where each function the program calls that isn't its own is first called (`sorted`,
    /// `printf`): one that's neither Surf's nor the C library's is an error, see `unknown_calls`
    foreign_calls: HashMap<Name, Span>,
    /// the source file's name, for the locations of run-time errors (`prog.sf:12:9`)
    file: Name,
    /// this is the runtime itself (see `runtime`), whose names start with `__sf_`
    is_runtime: bool,
    /// the runtime again, which a test of the compiler's has found to have no errors: not looked for
    trusted: bool,
    errors: Vec<Diagnostic>,
    /// an unclosed `{` was reported; the blocks around it shouldn't report it again
    unclosed_reported: bool,
    /// the program's structs and traits (see `frontend::structs`)
    pub defs: Defs,
    /// names of structs and traits, found before parsing (see `items::prescan`), so a struct can
    /// be used above its declaration
    struct_names: HashSet<Name>,
    trait_names: HashSet<Name>,
    /// C's `typedef struct Tag {...} Name`: `Tag` -> `Name`
    struct_aliases: HashMap<Name, Name>,
    /// other names for types (`typedef float Meters;`, `type Meters = float;`, `using`), found
    /// before parsing (see `items::prescan`), and those defined through themselves
    aliases: HashMap<Name, Type>,
    alias_cycles: HashSet<Name>,
    /// where each alias is declared
    alias_spans: HashMap<Name, Span>,
    /// new types (Go's `type Meters float`), which are kept as structs
    newtype_names: HashSet<Name>,
    /// the program's enums, found before parsing (see `enums::prescan_enums`): each one's values,
    /// and for each value's name the enums that have it (`Red` alone names `Color::Red`)
    enum_infos: HashMap<Name, enums::EnumInfo>,
    variant_owners: HashMap<Name, Vec<Name>>,
    /// the names C's `enum { A, B };` gives to ints
    enum_constants: HashMap<Name, i64>,
    /// reading the one statement of a `match`'s case (`1 => return 2,`): a `,` ends it
    in_arm: bool,
    /// the optionals (IR names of variables declared as one) that hold something where the code
    /// being read is: a condition around says so (`if x != null { ... }`)
    narrowed: Vec<Name>,
    /// statements to run before the statement being read: a `match` used as a value whose cases
    /// are blocks (see `matching::match_value`)
    hoisted: Vec<IRNode>,
    /// reading a block that's a value (a case's): an expression right before its `}` is that
    /// value, kept in `block_value`
    want_value: bool,
    block_value: Option<Expr>,
    /// the block or statement about to be read is the last of a function written `-> T`: an expression it ends
    /// with, without a `;`, is what the function gives (Rust)
    last: bool,
    /// the calls such blocks end with, each followed by its number here (see `settle_last`), and where the
    /// other values are
    last_calls: Vec<LastCall>,
    last_values: Vec<Span>,
    /// reading a case's value where `->` may follow it (Java's `case RED -> ...`, Kotlin's
    /// `1 -> ...`): it's not C's `p->field` there
    case_value: bool,
    /// names of every function and method, found before parsing: `x.sqrt()` is Rust's float method
    /// only if no struct has a method `sqrt`
    method_names: HashSet<Name>,
    /// what `Self` is: the struct or trait whose body is being read
    self_type: Option<Type>,
    /// methods written in `impl Trait for Struct` blocks: (struct, trait, method, where), each
    /// checked to be one of the trait's
    impl_methods: Vec<(Name, String, String, Span)>,
    /// global variables by name (see `GLOBAL_PREFIX`), and the names of those declared anywhere
    /// in the file (found before parsing, so a function can use one declared below it)
    globals: HashMap<Name, Var>,
    global_names: HashSet<Name>,
    /// the names of the program's functions, declared anywhere (read ahead, as `global_names`
    /// are): one that isn't a variable where it's written is the function, as a value
    pub(crate) function_names: HashSet<Name>,
    /// lambdas read so far (each one's function is named by its number), the functions made of
    /// them, and what's known of how their variables are used (see `lambdas.rs`)
    lambda_count: usize,
    /// the calls (their place among `calls`) that are a lambda's value (`|| work(5)`), with the
    /// lambda: one of a function that gives nothing makes the lambda give nothing
    lambda_values: Vec<(usize, Name)>,
    /// the lambdas made so
    void_lambdas: HashSet<Name>,
    /// the functions that end with the call of one that gives nothing, where what they give is expected: the
    /// two, and where the call is written
    void_lasts: Vec<(Name, String, Span)>,
    /// C11's `_Atomic int` variables (C++'s `std::atomic<int>`): each use one atomic step (see
    /// `rewrite_atomics`)
    atomic_vars: HashSet<Name>,
    lifted: Vec<IRNode>,
    lifted_flows: Pieces<Flow>,
    /// the lambda being read is what a value is piped into (`x |> |v| v * 2 |> print`): its
    /// value ends where the next `|>` starts
    stage_lambda: bool,
    /// in a call's arguments: the names standing for the arguments written `_`, which make the
    /// call a function of them (`add(5, _)`), each with where it's written
    holes: Option<Vec<(Name, Span)>>,
    /// the lambda being read is a function written inside another, Python's way: its body is
    /// the lines indented under its `:`
    def_block: bool,
    /// this reading of the program is only to find what types the calls of generic functions
    /// without types are made with (see `generics`): what was found, each call by the function
    /// it's in and where it's written
    probing: bool,
    /// whether it adds lists: see `typecheck::adds_lists`
    adds_lists: bool,
    /// whether what its values are used for has no errors, where that's looked at beside what else is done with it
    values_checked: Option<crate::practice::Checked>,
    probed: Vec<(Name, usize, Name, Vec<Name>)>,
    /// (and the copies of generics it turns out to need: a `List<int>` for an array that grows)
    probed_copies: Vec<Name>,
    /// each `x.name(...)` read: the function it's in, and which of the checks is its own
    pub(crate) method_sites: Vec<(Name, usize)>,
    /// uses of globals declared below them: checked to be declared once the file is read
    global_uses: Vec<(Name, String, Span)>,
    /// what sets each global, in order (the body of `GLOBALS_FUNCTION`)
    global_inits: Vec<IRNode>,
    /// set while a global declaration is read
    at_top_level: bool,
    /// read-only variables with an int written in the code (by IR name): usable as array sizes
    constants: HashMap<Name, i64>,
    /// set while a `var` declaration is read: Go's `var a [10]int` writes the type after the name
    go_var: bool,
    /// the method being read, and the IR name of its `self` (none in a `static` one)
    method: Option<items::MethodCtx>,
    self_var: Option<Name>,
    /// what each struct's methods can use by name alone, without `self.` (C++, Java): its fields and
    /// methods, found by reading the program once before (see `items::members_of`)
    class_members: HashMap<Name, items::ClassMembers>,
    /// set while the program is read the first time, to find `class_members`
    first_pass: bool,
    /// (all of it, not only what the program's own structs say: see `past_unneeded`)
    first_whole: bool,
    /// whether the program has structs of its own
    own_structs: bool,
    /// Whether the bodies of the libraries' functions say nothing a read for the generics' copies looks for
    /// (see `generics::WRITTEN_OUT`).
    written_out: bool,
    /// fields made by assigning to them in a constructor (Python's `self.x = x`): (struct, field,
    /// where), in order; each becomes a field unless the struct declares it (see `resolve_defs`)
    assigned_fields: Vec<(Name, String, Span)>,
    /// what each function does with its variables, in order (see `typecheck::Flow`)
    flows: Pieces<Flow>,
    /// set by a block opened with `:` (Python): how far its header's line is indented (its lines
    /// are indented more); the block's parser takes it
    pending_indent: Option<usize>,
    /// for each block being read, whether it's indented (Python), where a line's end ends a statement
    layout: Vec<bool>,
    /// the first block in this function whose `}` is indented differently from its `{`: if a `}`
    /// turns out to be missing, probably this block's
    misaligned: Option<(Span, Span)>,
    /// the values being piped into what's read now (`value |> ...`), the innermost last: what
    /// `_` stands for
    pipes: Vec<Piped>,
    /// a piped value (written at the span) that is the first argument of the call whose `(` is
    /// at this place
    pipe_first: Option<(Expr, Span, usize)>,
    /// a piped value (written at the span) for the function whose name alone is at this place:
    /// `x |> twice`
    pipe_bare: Option<(Expr, Span, usize)>,
    /// how many hidden variables have been made for piped values
    pipe_temps: usize,
    /// set while a statement's own expression is read: a pipe may end in `print` there
    simple_target: bool,
    /// the `print` a statement's pipe ended in
    piped_print: Option<IRNode>,
    /// how deep in brackets the operand of a `*` or `&` before it is being read: a `**` there
    /// comes after the whole of it (`*p ** 2` is `(*p) ** 2`)
    deref_operand: Option<usize>,
    /// set while the type after `as` is read: a `*` after it multiplies
    after_as: bool,
    /// set while Go's `for v := range x` is read: `v` is what `channels::GO_RANGE` gives
    go_range_each: bool,
    /// set while C++'s `for (auto& x : xs)` is read (see `cpp_range`)
    cpp_each: Option<CppEach>,
    /// set when a loop is C#'s `foreach`
    csharp_each: bool,
    /// a variable declared a map is given the braces about to be read: `{k: v}` is a map's key
    /// `k` (a variable), not a struct's field (see `braces`)
    map_wanted: bool,
    /// braces about to be read where a set may be wanted (see `braces`): `Some(true)` where the
    /// type says it's a set (`{}` is an empty one), `Some(false)` where values in braces would
    /// be one (`s = {1, 2}`, `x in {1, 2}`, `a | {1, 2}`), not a struct
    set_wanted: Option<bool>,
    /// each variable of a function around a lambda that the lambda gives a value (the lambda,
    /// the variable, where): checked for threads changing what others use (see `races`)
    lambda_writes: Vec<(Name, String, Span)>,
    /// where this parser reads functions ahead of their turn (see `ahead.rs`): the program's functions by
    /// where they start, and where the part it reads does
    before: Option<(std::sync::Arc<HashMap<Name, usize>>, usize)>,
}

/// A value being piped (`value |> ...`): what `_` is replaced by (the value itself, or the hidden
/// variable that keeps it), and how many times it has been.
#[derive(Debug, Clone)]
struct Piped {
    value: Expr,
    uses: usize,
}

/// What a pipe goes into, from the tokens after `|>` (see `Parser::pipe_head`).
enum Head {
    /// a name alone: `x |> double`
    Bare,
    /// a call (maybe of a method: `list.push(...)`), whose `(` is at `open`; `placeholder` if
    /// `_` is written among its arguments
    Call { open: usize, placeholder: bool },
    /// anything else: an expression that says where the value goes with `_`
    Other,
}

/// The name of the call that stands for a pipe ended by `print` (a statement, not a value) until
/// the statement it's in is finished.
const PIPED_PRINT: &str = "__sf_piped_print";

impl Parser {
    /// A parser for the text `lexer` reads (a program of one file, for the machine the compiler
    /// runs on; what it imports is looked for in the current folder).
    pub fn new(lexer: Lexer) -> Self {
        let text: String = lexer.input.iter().collect();
        Parser::from_source("input.sf", &text, None, &preprocess::Options::default())
    }

    /// A parser for program file `name` (its `text`, at `path` if it's a file: the files it uses
    /// are looked for next to it), preprocessed with `options`.
    pub fn from_source(name: &str, text: &str, path: Option<&std::path::Path>, options: &preprocess::Options) -> Self {
        let mut parser = Parser::from_stream(preprocess::preprocess(name, text, path, options));
        parser.defs.windows = options.target.os == crate::backend::Os::Windows;
        parser
    }

    /// Whether methods of the libraries' may have been left without their bodies (see `generics::UNWRITTEN`): what's wrong
    /// with the program may be told by what's in them.
    pub fn abridged(&self) -> bool {
        self.lexer.reading.is_some() || self.lexer.generics.as_ref().is_some_and(|g| g.abridged())
    }

    /// Whether the program `stream` has no errors.
    pub(crate) fn has_no_errors(stream: TokenStream, windows: bool) -> bool {
        let mut parser = Parser::from_stream(stream);
        parser.defs.windows = windows;
        parser.parse_program().is_ok()
    }

    /// Whether there are errors in what the program's values are used for, where that's looked at while it's lowered: it's to
    /// be read again then, whole. (No code is made of one that has any, nor are other errors told of it.)
    pub fn has_wrong_values(&self) -> bool {
        self.values_checked.as_ref().is_some_and(|checked| !checked.is_right())
    }

    /// Whether there are errors in what never runs, or something was asked of the libraries for it that wasn't read (see
    /// `generics::never_run`), known once that's looked through: the program is to be read again, whole.
    pub fn is_wrong_apart(&self) -> bool {
        self.lexer.checked.as_ref().is_some_and(|checked| !checked.is_right() || self.asked_for_more())
    }

    /// Whether something was asked of the libraries that wasn't read: the program is to be read again, whole.
    pub fn asked_for_more(&self) -> bool {
        self.lexer.reading.as_ref().is_some_and(|r| r.asked())
    }

    /// `ir`, the lowered program, with a function for each struct of the libraries' that says what its methods that weren't
    /// read call: what's put in place of its calls doesn't depend on what the program at hand came to read (see
    /// `optimize::drop_unreached`).
    pub fn stand_ins(&self, ir: &mut Vec<IRNode>) {
        // (without a `main`, all there is is made)
        let Some(reading) = self.lexer.reading.as_ref().filter(|_| self.functions.contains_key("main")) else { return };
        for s in &self.defs.structs {
            let said = reading.said(s.name.split('<').next().unwrap_or(&s.name));
            if !said.is_empty() {
                let body = vec![IRNode::Call { name: format!("{}{said}", super::generics::UNWRITTEN).into(), args: Vec::new() }];
                ir.push(IRNode::Function { name: super::structs::method_function(&s.name, "__unread__").into(), params: Vec::new(), return_type: Type::Void, body });
            }
        }
    }

    /// Whether those of the runtime are: the program may have to be read again, but has no other errors for it.
    pub fn runtime_abridged(&self) -> bool {
        self.lexer.runtime_abridged
    }

    /// The text of the program's files.
    pub fn sources(&self) -> &Sources {
        &self.lexer.sources
    }

    fn from_stream(mut lexer: TokenStream) -> Self {
        let (cur_token, cur_span) = lexer.next_token();
        let mut defs = Defs::default();
        defs.methods.reading = lexer.reading.clone();
        Parser {
            lexer,
            cur_token,
            cur_span,
            peeked: VecDeque::new(),
            prev_end: 0,
            functions: HashMap::default(),
            function_spans: HashMap::default(),
            written: Vec::new(),
            function_info: HashMap::default(),
            vars: HashMap::default(),
            checks: Pieces::default(),
            current_func: None,
            return_type: Type::Void,
            return_unwritten: false,
            scopes: Vec::new(),
            decls: Vec::new(),
            func_decls: HashMap::default(),
            name_counts: HashMap::default(),
            hidden_count: 0,
            loop_pattern: Vec::new(),
            part_count: 0,
            loop_vars: HashMap::default(),
            loops: Vec::new(),
            const_pointees: HashMap::default(),
            pending_pointee: None,
            single_body: false,
            in_for_header: false,
            nesting: 0,
            undeclared: Vec::new(),
            calls: Vec::new(),
            foreign_calls: HashMap::default(),
            file: ("input.sf").into(),
            is_runtime: false,
            trusted: false,
            errors: Vec::new(),
            unclosed_reported: false,
            misaligned: None,
            defs,
            struct_names: HashSet::default(),
            trait_names: HashSet::default(),
            struct_aliases: HashMap::default(),
            aliases: HashMap::default(),
            alias_cycles: HashSet::default(),
            alias_spans: HashMap::default(),
            newtype_names: HashSet::default(),
            enum_infos: HashMap::default(),
            variant_owners: HashMap::default(),
            enum_constants: HashMap::default(),
            in_arm: false,
            case_value: false,
            hoisted: Vec::new(),
            narrowed: Vec::new(),
            want_value: false,
            block_value: None,
            last: false,
            last_calls: Vec::new(),
            last_values: Vec::new(),
            method_names: HashSet::default(),
            self_type: None,
            impl_methods: Vec::new(),
            globals: HashMap::default(),
            global_names: HashSet::default(),
            function_names: HashSet::default(),
            lambda_count: 0,
            lambda_values: Vec::new(),
            void_lambdas: HashSet::default(),
            void_lasts: Vec::new(),
            atomic_vars: HashSet::default(),
            lifted: Vec::new(),
            lifted_flows: Pieces::default(),
            stage_lambda: false,
            holes: None,
            def_block: false,
            probing: false,
            adds_lists: false,
            values_checked: None,
            probed: Vec::new(),
            probed_copies: Vec::new(),
            method_sites: Vec::new(),
            global_uses: Vec::new(),
            global_inits: Vec::new(),
            at_top_level: false,
            constants: HashMap::default(),
            go_var: false,
            method: None,
            self_var: None,
            class_members: HashMap::default(),
            first_pass: false,
            first_whole: false,
            own_structs: false,
            written_out: false,
            assigned_fields: Vec::new(),
            flows: Pieces::default(),
            pending_indent: None,
            layout: Vec::new(),
            pipes: Vec::new(),
            pipe_first: None,
            pipe_bare: None,
            pipe_temps: 0,
            simple_target: false,
            piped_print: None,
            deref_operand: None,
            after_as: false,
            go_range_each: false,
            cpp_each: None,
            csharp_each: false,
            map_wanted: false,
            set_wanted: None,
            lambda_writes: Vec::new(),
            before: None,
        }
    }

    /// Name the source file, for the locations in run-time errors (`prog.sf:12:9`); `input.sf`
    /// if not named.
    pub fn named(mut self, file: &str) -> Self {
        self.file = file.into();
        let main = self.lexer.sources.main;
        if let Some(f) = std::sync::Arc::make_mut(&mut self.lexer.sources).files.get_mut(main) {
            f.name = file.to_string();
        }
        self
    }

    /// `file:line:column` of the character at `offset`, for run-time errors.
    fn location(&self, offset: usize) -> String {
        self.lexer.sources.location(offset)
    }

    /// `left op right`; a division (`/`, `div`, `~/`, `%`) keeps where its operator is (at
    /// `op_span`), for the error when it divides by zero while the program runs.
    fn binary(&self, left: impl std::convert::Into<Part<Expr>>, op: Token, right: impl std::convert::Into<Part<Expr>>, op_span: Span) -> Expr {
        let divides = matches!(op, Token::Slash | Token::IntDiv | Token::Percent);
        let expr = bin(left, op, right);
        if divides { Expr::At { expr: Part::new(expr), at: self.location(op_span.start).into() } } else { expr }
    }

    /// The operator at the current token, if it's one of `ops`: `div` (a word) is integer
    /// division, like `~/`.
    fn operator_here(&mut self, ops: &[Token]) -> Option<Token> {
        if ops.contains(&Token::IntDiv) && self.at_keyword("div") {
            // `x div= 2` is an assignment
            return (*self.peek() != Token::Assign).then_some(Token::IntDiv);
        }
        ops.contains(&self.cur_token).then(|| self.cur_token.clone())
    }

    /// Parse a whole source file: the IR, or every error found, in source order.
    pub fn parse_program(&mut self) -> Result<Vec<IRNode>, Vec<Diagnostic>> {
        // calls of generic functions without their types (`max(1, 2)`): the program is read
        // once with each such function standing for all its copies, the types of each call's
        // values say which copy it calls, and the program is read again with those calls named
        // (and once more for the calls in the copies that makes, until none is left)
        // (the runtime is read meanwhile: with the math in it, if the program's text says it may be used)
        let runtime = (!self.is_runtime && !self.probing).then(|| {
            let (sources, abridged) = (self.lexer.sources.clone(), self.lexer.runtime_abridged);
            crate::fast::begin(move || {
                let math = sources.want_math();
                (math, Parser::runtime_for(math, abridged))
            })
        });
        // (what the last reading found of the structs, if the program is still the same: see `find_class_members`)
        let mut members = None;
        let mut read = None;
        const FEW: usize = 50_000;
        if !self.probing && !self.first_pass {
            for round in 0..8 {
                let Some(stream) = self.lexer.probe() else { break };
                // (most programs have all their copies after the first reading: a small one is read for good while the
                // second finds that out)
                let good = (round > 0 && self.lexer.tokens().len() < FEW).then(|| {
                    let mut parser = self.again();
                    crate::fast::begin(move || {
                        let nodes = parser.read_items(None);
                        (parser, nodes)
                    })
                });
                let mut probe = Parser::from_stream(stream);
                probe.probing = true;
                probe.is_runtime = self.is_runtime;
                let _ = probe.parse_program();
                // (it has the generics too, which are changed in place if no one else has)
                probe.lexer.generics = None;
                let changed = self.lexer.resolve(&probe.probed, &probe.probed_copies);
                crate::fast::done("read for its types");
                if !changed {
                    // (it's the program that's read now)
                    members = Some(std::mem::take(&mut probe.class_members));
                    read = good.map(crate::fast::Later::get);
                    break;
                }
                *self = self.again();
            }
        }
        crate::fast::done("tokens made, generics found");
        // (and what's left out of it is looked through beside what else is done)
        let checked = if self.probing || self.first_pass { None } else { self.lexer.apart(self.defs.windows) };
        let mut nodes = match read {
            Some((parser, nodes)) => {
                *self = parser;
                nodes
            }
            None => self.read_items(members),
        };
        self.lexer.checked = checked;
        if self.probing && !self.first_pass {
            let types = super::types::Types::infer_with(&nodes, HashMap::default(), &self.defs);
            self.probed = self.generic_calls(&nodes, &types);
            let copies = self.operator_copies(&nodes, &types);
            self.probed_copies.extend(copies);
            // an array that grows is a list: its copy of `List`
            for (_, index) in &self.method_sites {
                if let Some(Check::Method { receiver, method, args, .. }) = self.checks.get(*index) {
                    let values: Vec<Expr> = args.iter().map(|(value, _)| value.clone()).collect();
                    if let Some(list) = types.grows(&types.of(receiver), method, &values) {
                        self.probed_copies.push(list);
                    }
                }
            }
            // and a map written out without a type is of what's put in it first
            self.probed_copies.extend(types.wanted_maps());
            // an array's method (`a.reverse()`, `x in a`): its copy of `arrays.sf`'s function
            if let Some(generics) = self.lexer.generics.as_ref() {
                for check in self.checks.iter() {
                    if let Check::Method { receiver, method, .. } = check
                        && let Some((element, _)) = types.of(receiver).array()
                        && element != super::types::Ty::Unknown
                        && generics.is_function(&format!("array_{method}"))
                    {
                        let copy = super::types::array_function(&element, method);
                        if !self.probed_copies.contains(&Name::from(&copy)) {
                            self.probed_copies.push(copy.into());
                        }
                    }
                    // (two `Counter`s added or taken from each other, `a + b`: see `maps::brackets`)
                    if let Check::Operator { op: op @ (Token::Plus | Token::Minus), left, right } = check
                        && let Some((key, _)) = types.map_types(&types.of(&left.0))
                        && types.map_types(&types.of(&right.0)).is_some()
                        && key != super::types::Ty::Unknown
                    {
                        let copy = format!("{}<{}>", if *op == Token::Plus { "map_counter_add" } else { "map_counter_sub" }, super::types::generic_arg(&key));
                        if !self.probed_copies.contains(&Name::from(&copy)) {
                            self.probed_copies.push(copy.into());
                        }
                    }
                    // (two arrays put together, `a + b`: the list of each's values, see `maps::brackets`)
                    if let Check::Operator { op: Token::Plus, left, right } = check
                        && let (Some((a, _)), Some((b, _))) = (types.of(&left.0).array(), types.of(&right.0).array())
                        && a == b
                        && a != super::types::Ty::Unknown
                    {
                        for copy in [super::types::array_function(&a, "to_vec"), format!("List<{}>", super::types::generic_arg(&a))] {
                            if !self.probed_copies.contains(&Name::from(&copy)) {
                                self.probed_copies.push(copy.into());
                            }
                        }
                    }
                }
            }
            return Err(Vec::new());
        }
        self.defs.borrowed = self.loop_vars.keys().cloned().collect();
        crate::fast::done("parsed");
        // (a list, a map or a set of the program's own, not Surf's: it may do anything as it's cleaned up)
        let theirs = |s: &super::structs::StructDef| (["List<", "Map<", "Set<"].iter().any(|name| s.name.starts_with(name)) || super::algorithms::counted_queue(&s.name)) && !self.in_library(s.span);
        self.defs.own_collections = self.defs.structs.iter().any(theirs);
        if self.trusted {
            self.defs.vectors = Some(runtime::VECTORS);
            return Ok(nodes);
        }
        self.rewrite_atomics(&mut nodes);
        self.check_undeclared();
        crate::fast::done("names checked");
        self.check_calls();
        crate::fast::done("calls checked");
        self.make_void_lambdas(&mut nodes);
        self.make_void_lasts(&mut nodes);
        self.check_ends(&nodes);
        let types = typecheck::types(&nodes, &self.vars, &mut self.defs);
        self.adds_lists = self.abridged() && typecheck::adds_lists(&types, &self.checks);
        // (a program that's read again, whole, if there are any errors in it is made meanwhile)
        let again = (self.abridged() || self.runtime_abridged()) && self.errors.is_empty() && self.lexer.errors.is_empty();
        let beside = again && crate::practice::has_room() && !crate::practice::is_here() && typecheck::Checks::are_few(&self.checks);
        if !beside {
            self.errors.extend(typecheck::errors(&types, &self.checks, &self.vars, &self.functions, &self.function_info, &self.flows, &self.lexer.input));
        }
        crate::fast::done("types checked");
        let runtime = runtime.map(|begun| match begun.get() {
            (false, _) if runtime::nodes_want_math(&nodes) => Parser::runtime_for(true, self.lexer.runtime_abridged),
            (_, runtime) => runtime,
        });
        // (done with, and no longer the other holders of the program's expressions: see `ast::Part`)
        let (checks, flows) = (std::mem::take(&mut self.checks), std::mem::take(&mut self.flows));
        let races = self.races(&nodes);
        self.errors.extend(races);
        if beside {
            let (vars, function_info) = (std::mem::take(&mut self.vars), std::mem::take(&mut self.function_info));
            let all = typecheck::Checks { types, checks, vars, functions: self.functions.clone(), function_info, flows, source: self.lexer.input.clone() };
            self.values_checked = Some(crate::practice::Checked::of_values(move || all.find_none()));
        } else {
            checks.free();
            flows.free();
        }

        crate::fast::done("checked");
        let mut errors = std::mem::take(&mut self.lexer.errors);
        errors.append(&mut self.errors);
        // (an error inside a generic is in one of its copies: which ones there are)
        if let Some(generics) = self.lexer.generics.as_ref() {
            errors = errors
                .into_iter()
                .map(|e| match e.span().and_then(|s| generics.note_for(s.start)) {
                    Some(note) => e.note(note),
                    None => e,
                })
                .collect();
        }
        errors.sort_by_key(|e| e.span().map_or(usize::MAX, |s| s.start));
        if !errors.is_empty() {
            return Err(errors);
        }
        if let Some((mut functions, signatures, vectors)) = runtime {
            // (one function sets the globals: the runtime's first, then the program's)
            let is_globals = |n: &IRNode| matches!(n, IRNode::Function { name, .. } if name == GLOBALS_FUNCTION);
            if let Some(i) = functions.iter().position(is_globals) {
                let IRNode::Function { body: runtime_body, .. } = functions.remove(i) else { unreachable!("found above") };
                match nodes.iter_mut().find(|n| is_globals(n)) {
                    Some(IRNode::Function { body, .. }) => {
                        let mine = std::mem::replace(body, runtime_body);
                        body.extend(mine);
                    }
                    _ => nodes.push(IRNode::Function { name: GLOBALS_FUNCTION.into(), params: Vec::new(), return_type: Type::Void, body: runtime_body }),
                }
            }
            // (or they're put in once it's known which it uses)
            self.defs.runtime = functions.last().and_then(runtime::is_place);
            // (the runtime's may have what the program hasn't)
            self.defs.vectors = self.defs.vectors.map(|known| known || vectors);
            nodes.extend(functions);
            self.functions.extend(signatures);
        }
        Ok(nodes)
    }

    /// Leave out what nothing in the program, `nodes`, comes to call, if it can be read again with it.
    pub fn leave_unreached(&self, nodes: &mut [IRNode]) {
        if self.abridged() {
            super::unreached::leave_unreached(nodes, self.adds_lists);
        }
    }

    /// The runtime's functions for a program, the math's too if `math`; if `abridged`, what stands for them all.
    fn runtime_for(math: bool, abridged: bool) -> (Vec<IRNode>, HashMap<Name, (Vec<(Name, Type)>, Type)>, bool) {
        if abridged && !crate::ready::making() {
            let (mut nodes, signatures, vectors) = Parser::runtime(&runtime::variables(math), true);
            nodes.push(runtime::place(math));
            return (nodes, signatures, vectors);
        }
        if abridged {
            let mut functions = runtime::heads(math);
            let (mut nodes, mut signatures, vectors) = Parser::runtime(&runtime::variables(math), true);
            signatures.extend(functions.iter().filter_map(|n| match n {
                IRNode::Function { name, params, return_type, .. } => Some((name.clone(), (params.clone(), return_type.clone()))),
                _ => None,
            }));
            nodes.append(&mut functions);
            return (nodes, signatures, vectors);
        }
        Parser::runtime(if math { runtime::SOURCE } else { runtime::SOURCE_WITHOUT_MATH }, true)
    }

    /// The runtime's functions (its text: `source`), which the code generators emit only if they're used, and
    /// what they take and give; and whether it has vectors. Its errors are looked for only if it isn't `trusted`: it's
    /// the same in every program (see the test `the_runtime_has_no_errors`).
    pub(crate) fn runtime(source: &str, trusted: bool) -> (Vec<IRNode>, HashMap<Name, (Vec<(Name, Type)>, Type)>, bool) {
        // (its text is Surf's own: nothing of other languages' to look for in it)
        let mut runtime = if trusted {
            let mut quick = Parser::from_stream(preprocess::own(runtime::FILE, source));
            quick.defs.windows = preprocess::Options::default().target.os == crate::backend::Os::Windows;
            quick
        } else {
            Parser::from_source(runtime::FILE, source, None, &preprocess::Options::default())
        }
        .named(runtime::FILE);
        runtime.is_runtime = true;
        runtime.trusted = trusted;
        if trusted {
            (runtime.checks, runtime.flows, runtime.lifted_flows) = (Pieces::none(), Pieces::none(), Pieces::none());
        }
        let mut functions = runtime.parse_program().unwrap_or_else(|errors| {
            panic!("the runtime doesn't compile:\n{}", crate::diagnostics::CompileError::new(source, errors).render("runtime.sf"))
        });
        // (the math's tables, where they're without their numbers: see `runtime::table`)
        let set: HashSet<Name> = functions
            .iter()
            .filter_map(|n| match n {
                IRNode::Function { name, body, .. } if name == GLOBALS_FUNCTION => Some(body.iter().filter_map(|s| if let IRNode::Assign { name, .. } = s { Some(*name) } else { None })),
                _ => None,
            })
            .flatten()
            .collect();
        for local in functions.iter_mut().filter_map(|n| if let IRNode::VarDecl(locals) = n { Some(locals) } else { None }).flatten().filter(|local| !set.contains(&local.name)) {
            local.data = local.name.strip_prefix(GLOBAL_PREFIX).and_then(runtime::table).map(|bytes| super::ir::Data::Bytes(bytes.to_vec()));
        }
        (functions, runtime.functions, runtime.defs.vectors.unwrap_or(true))
    }

    /// A parser for the same program, that has read nothing of it.
    fn again(&self) -> Parser {
        let mut parser = Parser::from_stream(self.lexer.from_the_start());
        parser.file = self.file;
        parser.is_runtime = self.is_runtime;
        parser.defs.windows = self.defs.windows;
        parser
    }

    /// All the program has, as IR. `members` is what's known of its structs, if they were looked through (see
    /// `find_class_members`).
    fn read_items(&mut self, members: Option<HashMap<Name, items::ClassMembers>>) -> Vec<IRNode> {
        self.written_out = self.probing && self.lexer.written_out();
        self.prescan();
        if let Some(members) = members {
            self.class_members = members;
        } else if !self.first_pass && !self.struct_names.is_empty() {
            self.find_class_members();
        }
        let mut nodes = self.parse_items();
        // the functions made of lambdas
        nodes.append(&mut self.lifted);
        self.flows.append(std::mem::take(&mut self.lifted_flows));
        if !self.global_inits.is_empty() {
            // sets the globals, top to bottom; `main` calls it first (see `lower`)
            let body = std::mem::take(&mut self.global_inits);
            nodes.push(IRNode::Function { name: GLOBALS_FUNCTION.into(), params: Vec::new(), return_type: Type::Void, body });
            self.functions.insert(GLOBALS_FUNCTION.into(), (Vec::new(), Type::Void));
        }
        // globals used above their declaration must be declared after all
        for (func, source, span) in std::mem::take(&mut self.global_uses) {
            if !self.globals.contains_key(source.as_str()) {
                self.undeclared.push((func, source, span));
            }
        }
        self.resolve_defs();
        nodes
    }

    /// Every function, struct, trait and global of the file, as IR.
    fn parse_items(&mut self) -> Vec<IRNode> {
        let mut nodes = Vec::new();
        let mut runs = if self.first_pass { VecDeque::new() } else { self.runs() };
        while self.cur_token != Token::EOF {
            // (a big program's functions, on several threads)
            let parts = if runs.is_empty() { VecDeque::new() } else { self.read_ahead(&mut runs) };
            if parts.is_empty() {
                self.parse_item(&mut nodes);
                continue;
            }
            let mut parts = parts;
            if self.take_parts(&mut parts, &mut nodes) {
                continue;
            }
            let known = self.items_read();
            for mut part in parts {
                // (what was read ahead counts while nothing else than functions is)
                if self.items_read() != known || !self.at_part(&part) {
                    break;
                }
                if !self.take_part(&mut part, &mut nodes) && !self.read_part(&part, &mut nodes) {
                    break;
                }
            }
        }
        nodes
    }

    /// The next item of the file, as IR added to `nodes`.
    fn parse_item(&mut self, nodes: &mut Vec<IRNode>) {
        self.skip_visibility(); // Rust's `pub fn`, TypeScript's `export function`
        if self.past_unneeded() {
            return;
        }
        let item = if self.at_keyword("fn") {
            self.parse_function().map(|f| vec![f])
        } else if self.at_enum_item() {
            self.parse_enum()
        } else if self.at_c_function() && !self.at_construction() {
            self.parse_c_function().map(|f| vec![f])
        } else if self.at_type_item() {
            self.parse_type_item()
        } else if self.at_declaration_start() || self.at_keyword("_Atomic") {
            self.parse_global()
        } else {
            Err(self.top_level_error())
        };
        self.finish_function();
        self.self_type = None;
        match item {
            Ok(item) => nodes.extend(item),
            Err(error) => {
                self.report(error);
                self.skip_to_next_function();
            }
        }
    }

    /// An error if `name` (written at `span`) is one of the runtime's (see `runtime`).
    fn check_reserved(&mut self, name: &str, span: Span) {
        // (Surf's libraries written in Surf may use them: `threads.sf`)
        let sources = &self.lexer.sources;
        let library = sources.in_library(span.start);
        if runtime::is_runtime(name) && !self.is_runtime && !library {
            self.report(
                Diagnostic::error(format!("names starting with `{}` are reserved", runtime::PREFIX))
                    .label(span, "Surf's runtime uses these names")
                    .help("give it another name"),
            );
        }
    }

    /// Note whether the type `ty`, just read, is a pointer to bytes, or to what isn't said (see `Defs::raw_bytes`).
    fn pointed(&mut self, ty: &Type) {
        if let Type::Pointer(to) = ty
            && matches!(**to, Type::U8 | Type::I8 | Type::Void | Type::Infer | Type::Auto | Type::Pointer(_))
            && !self.in_library(self.cur_span)
        {
            self.defs.raw_bytes = true;
        }
    }

    // ---------------------------------------------------------------- tokens

    fn advance(&mut self) {
        self.prev_end = self.cur_span.end;
        let (token, span) = self.peeked.pop_front().unwrap_or_else(|| self.lexer.next_token());
        self.cur_token = token;
        self.cur_span = span;
        if let Token::Identifier(name) = &self.cur_token {
            let heap = matches!(name.as_str(), "malloc" | "calloc" | "realloc" | "free" | "aligned_alloc" | "strdup");
            // (a text's bytes as C has them are a pointer to them)
            let bytes = matches!(name.as_str(), "bytes" | "as_bytes" | "as_ptr" | "c_str") || super::clib::may_change(name);
            if (heap || bytes) && !self.in_library(span) {
                self.defs.c_heap |= heap;
                self.defs.raw_bytes |= bytes;
            }
        }
        // `board.draw` (a file's name, then something it declares) is `draw`, unless `board` is a
        // variable or struct
        while let Token::Identifier(m) = self.cur_token.clone()
            && self.lexer.modules.contains(&m)
            && *self.peek() == Token::Dot
            && matches!(self.peek_nth(1), Token::Identifier(_))
            && self.lookup(&m).is_none()
            && !self.global_names.contains(&m)
            && !self.struct_names.contains(&m)
        {
            self.peeked.pop_front(); // `.`
            let (token, span) = self.peeked.pop_front().unwrap_or_else(|| self.lexer.next_token());
            self.cur_token = token;
            self.cur_span = span;
        }
    }

    /// Parse something inside brackets.
    fn nested<T>(&mut self, parse: fn(&mut Self) -> PResult<T>) -> PResult<T> {
        self.nesting += 1;
        let result = parse(self);
        self.nesting -= 1;
        result
    }

    /// Whether a line break comes right before the current token.
    fn on_new_line(&self) -> bool {
        // a token of another file is on another line (a file is read where it's first used, so
        // the token before one of the file using it can be further on in the text)
        let sources = &self.lexer.sources;
        if self.prev_end > 0 && sources.file_at(self.prev_end - 1) != sources.file_at(self.cur_span.start) {
            return true;
        }
        self.lexer.input.get(self.prev_end..self.cur_span.start).is_some_and(|gap| gap.contains(&'\n'))
    }

    /// A `*` at the start of a line, outside brackets, starts the next statement (`*p = 1`) rather
    /// than multiplying: statements other than `let` and `return` can leave out their `;`
    /// (`x: int = 5` in Python style).
    fn star_starts_statement(&self) -> bool {
        self.cur_token == Token::Star && self.nesting == 0 && self.on_new_line()
    }

    /// The token after the current one.
    fn peek(&mut self) -> &Token {
        self.peek_nth(0)
    }

    /// Where the next token is.
    fn peek_span(&mut self) -> Span {
        self.peek_nth(0);
        self.peeked[0].1
    }

    /// How far the line holding the character at `pos` is indented (a tab counts 4).
    fn line_indent(&self, pos: usize) -> usize {
        let input = &self.lexer.input;
        let start = input[..pos.min(input.len())].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
        input[start..].iter().take_while(|c| **c == ' ' || **c == '\t').map(|&c| if c == '\t' { 4 } else { 1 }).sum()
    }

    /// In an indented block (Python), whether the statement ends here: at the end of its line,
    /// or of the block.
    fn line_ends_statement(&self) -> bool {
        self.layout.last() == Some(&true) && (self.on_new_line() || matches!(self.cur_token, Token::RBrace | Token::EOF))
    }

    /// At `:` (the current token) ending its line.
    fn colon_ends_line(&mut self) -> bool {
        let next = self.peek_span();
        self.cur_token == Token::Colon && self.lexer.input.get(self.cur_span.end..next.start).is_some_and(|gap| gap.contains(&'\n'))
    }

    /// At `:` (the current token) opening an indented block (Python), not a return type: `:` at the
    /// end of a line, or followed by something that isn't a type (`def f(x): return x`).
    fn colon_opens_block(&mut self) -> bool {
        if self.cur_token != Token::Colon {
            return false;
        }
        if self.colon_ends_line() {
            return true;
        }
        match self.peek().clone() {
            Token::Identifier(w) => self.type_named(&w).is_none() && missing_type(&w).is_none(),
            Token::Star | Token::LBracket | Token::Ampersand => false,
            _ => true,
        }
    }

    /// `:` (the current token) opening an indented block (Python): its lines are those after it
    /// indented more than the `:`'s line. Returns where the `:` is.
    fn indented_start(&mut self) -> Span {
        let span = self.cur_span;
        self.pending_indent = Some(self.line_indent(span.start));
        self.advance();
        span
    }

    /// The token `n + 1` places after the current one.
    fn peek_nth(&mut self, n: usize) -> &Token {
        while self.peeked.len() <= n {
            let next = self.lexer.next_token();
            self.peeked.push_back(next);
        }
        &self.peeked[n].0
    }

    fn at_keyword(&self, keyword: &str) -> bool {
        matches!(&self.cur_token, Token::Identifier(id) if id == keyword)
    }

    fn report(&mut self, error: Diagnostic) {
        if !error.is_silent() {
            self.errors.push(error);
        }
    }

    /// "expected X, found Y" at the current token.
    fn unexpected(&self, expected: &str) -> Diagnostic {
        self.unexpected_labelled(expected, &format!("expected {expected}"))
    }

    /// "expected X, found Y", with `label` under the current token.
    fn unexpected_labelled(&self, expected: &str, label: &str) -> Diagnostic {
        if self.cur_token == Token::Invalid {
            return Diagnostic::silent(); // the lexer reported it
        }
        let found = match &self.cur_token {
            Token::Identifier(id) if KEYWORDS.contains(&id.as_str()) => format!("keyword `{id}`"),
            other => other.describe(),
        };
        let error = Diagnostic::error(format!("expected {expected}, found {found}")).label(self.cur_span, label);
        match self.cur_token {
            Token::PlusPlus | Token::MinusMinus => {
                error.help("`++` and `--` are statements of their own (`i++;`); inside an expression write `i + 1`")
            }
            _ => error,
        }
    }

    /// A missing `;` (or `,`): pointed at right after the previous token, where it goes.
    fn missing_separator(&self, expected: &str) -> Diagnostic {
        if self.cur_token == Token::Invalid {
            return Diagnostic::silent();
        }
        let here = if expected == "`;`" { "add `;` here".to_string() } else { format!("expected {expected}") };
        let error = Diagnostic::error(format!("expected {expected}, found {}", self.cur_token.describe())).label(Span::at(self.prev_end), here);
        if self.star_starts_statement() {
            return error.help("a line that starts with `*` starts a new statement; to multiply, end this line with the `*`");
        }
        if self.at_keyword("if") {
            // Python's `a if cond else b`
            return error.help("for a value that depends on a condition, use `cond ? a : b`");
        }
        match self.cur_token {
            Token::EOF => error,
            Token::PlusPlus | Token::MinusMinus => error
                .secondary(self.cur_span, "unexpected here")
                .help("`++` and `--` are statements of their own (`i++;`); inside an expression write `i + 1`"),
            _ => error.secondary(self.cur_span, "unexpected here"),
        }
    }

    fn expect(&mut self, token: Token, expected: &str) -> PResult<Span> {
        if self.cur_token == token {
            let span = self.cur_span;
            self.advance();
            Ok(span)
        } else {
            Err(self.unexpected(expected))
        }
    }

    /// The `)` or `]` matching the one at `open`.
    fn expect_closing(&mut self, close: Token, open: Span, expected: &str) -> PResult<()> {
        if self.cur_token == close {
            self.advance();
            return Ok(());
        }
        let opener = if close == Token::RBracket { "[" } else { "(" };
        let error = self.unexpected(expected);
        // point at the `(` too when it's on an earlier line
        let lines_apart = self.lexer.input.get(open.start..self.cur_span.start).is_some_and(|between| between.contains(&'\n'));
        Err(if lines_apart { error.secondary(open, format!("this `{opener}` isn't closed")) } else { error })
    }

    fn optional_semicolon(&mut self) {
        if self.cur_token == Token::SemiColon {
            self.advance();
        }
    }

    /// A name (not a keyword); `what` describes it in the error.
    fn identifier(&mut self, what: &str) -> PResult<(Name, Span)> {
        match &self.cur_token {
            Token::Identifier(id) if !KEYWORDS.contains(&id.as_str()) => {
                let found = (id.clone(), self.cur_span);
                self.advance();
                Ok(found)
            }
            Token::Identifier(id) => {
                let error = Diagnostic::error(format!("expected {what}, found keyword `{id}`"))
                    .label(self.cur_span, "this is a keyword, so it can't be used as a name");
                self.advance(); // it was meant as a name: recover after it
                Err(error)
            }
            _ => Err(self.unexpected(what)),
        }
    }

    // ---------------------------------------------------------------- recovery

    /// The function just read is done: keep its declarations for `check_undeclared`.
    fn finish_function(&mut self) {
        self.method = None;
        self.self_var = None;
        if let Some(func) = self.current_func.take() {
            let decls = std::mem::take(&mut self.decls);
            self.func_decls.entry(func).or_default().extend(decls);
        }
    }

    /// After an error outside a function body: skip to the next `fn` (or struct, trait, ...) that
    /// isn't inside braces.
    fn skip_to_next_function(&mut self) {
        let mut depth = 0usize;
        loop {
            if depth == 0 && (self.at_c_function() || self.at_type_item() || (self.on_new_line() && self.at_declaration_start())) {
                return;
            }
            match &self.cur_token {
                Token::EOF => return,
                Token::Identifier(id) if id == "fn" && depth == 0 => return,
                Token::LBrace => depth += 1,
                Token::RBrace => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.advance();
        }
    }

    /// After an error in a statement: skip to where the next statement probably starts (past the
    /// next `;` or `{...}` block, or to a statement keyword or the `}` ending this block).
    fn synchronize(&mut self) {
        if self.layout.last() == Some(&true) {
            // an indented block (Python): on with the next line
            while !matches!(self.cur_token, Token::EOF | Token::RBrace) {
                self.advance();
                if self.on_new_line() {
                    return;
                }
            }
            return;
        }
        let mut depth = 0usize;
        loop {
            match &self.cur_token {
                Token::EOF => return,
                Token::SemiColon if depth == 0 => {
                    self.advance();
                    return;
                }
                Token::RBrace if depth == 0 => return,
                Token::Identifier(id) if depth == 0 && STATEMENT_STARTS.contains(&id.as_str()) => return,
                Token::Label(_) if depth == 0 => return,
                Token::LBrace => depth += 1,
                Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        self.advance();
                        if self.at_keyword("else") {
                            continue; // skip the `else` part too
                        }
                        return;
                    }
                }
                _ => {}
            }
            self.advance();
        }
    }

    fn top_level_error(&mut self) -> Diagnostic {
        if self.cur_token == Token::Invalid {
            return Diagnostic::silent();
        }
        // Python's `count = 0` at the top level
        if let Token::Identifier(name) = self.cur_token.clone()
            && *self.peek() == Token::Assign
        {
            return Diagnostic::error(format!("expected `fn`, found `{name}`"))
                .label(self.cur_span, "assigned outside any function")
                .help(format!("to declare a global variable, write `let {name} = ...;` (or `int {name} = ...;`, `const {name} = ...;`)"));
        }
        Diagnostic::error(format!("expected `fn`, found {}", self.cur_token.describe()))
            .label(self.cur_span, "expected a function definition")
            .help("statements go inside functions; the program starts in `fn main() { ... }`; structs and traits are declared outside them")
    }

    /// The `{` at `open` is never closed: the file ends first, or (at `next_fn`) another
    /// function starts inside it.
    fn unclosed(&mut self, open: Span, next_fn: Option<Span>) -> Diagnostic {
        if self.unclosed_reported || self.lexer.hit_unterminated_string {
            return Diagnostic::silent();
        }
        self.unclosed_reported = true;
        let func = structs::display_name(&self.current_func.clone().unwrap_or_default());
        let mut error = Diagnostic::error(format!("unclosed `{{` in `{func}`")).label(open, "this `{` is never closed");
        if let Some((inner_open, inner_close)) = self.misaligned {
            error = error
                .secondary(inner_open, "this `{` might be the one missing its `}`...")
                .secondary(inner_close, "...since this `}` is indented differently");
        }
        // where the file ends, unless that's right after the misaligned `}` just shown
        let ends_after_misaligned = self.misaligned.is_some_and(|(_, close)| {
            self.lexer.input.get(close.end..self.cur_span.start).is_some_and(|gap| gap.iter().all(|c| c.is_whitespace()))
        });
        match next_fn {
            None if ends_after_misaligned => error.help("add a `}` where the block should end"),
            None => error.secondary(self.cur_span, "the file ends here").help("add a `}` where the block should end"),
            Some(at) => error
                .secondary(at, format!("the next function starts here, inside `{func}`"))
                .help("add a `}` where the block should end; functions can't be defined inside other functions"),
        }
    }

    // ---------------------------------------------------------------- scopes and names

    fn push_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    /// Close the innermost scope; its block ends at `end`.
    fn pop_scope(&mut self, end: usize) {
        if let Some(scope) = self.scopes.pop() {
            for i in scope.decls {
                self.decls[i].scope_end = end;
            }
        }
    }

    /// Declare `source` (as written) in the innermost scope; returns its IR name. The first
    /// variable of a function with a name is `<function>_<name>_var` (parameters always are);
    /// later ones in inner blocks get `.1`, `.2`, ... so each has its own place on the stack.
    fn declare(&mut self, source: &str, span: Span) -> String {
        self.check_reserved(source, span);
        if self.at_top_level {
            let ir = format!("{GLOBAL_PREFIX}{source}");
            self.globals.insert(source.into(), Var { ir: ir.as_str().into(), span });
            return ir;
        }
        let func = self.current_func.clone().unwrap_or_default();
        let base = format!("{func}_{source}{VAR_NAME_EXTENSION}");
        let count = self.name_counts.entry(source.into()).or_insert(0);
        let ir = if *count == 0 { base } else { format!("{base}.{count}") };
        *count += 1;
        self.flows.push(Flow::Declare(ir.clone()));

        self.decls.push(Decl { name: source.into(), span, scope_end: usize::MAX, for_loop: self.in_for_header, poisoned: false });
        let index = self.decls.len() - 1;
        if self.scopes.is_empty() {
            self.push_scope();
        }
        let scope = self.scopes.last_mut().unwrap();
        scope.vars.insert(source.into(), Var { ir: ir.as_str().into(), span });
        scope.decls.push(index);
        ir
    }

    /// A variable for the compiler's own use (`for ... in` bookkeeping): a name no program can write.
    fn hidden(&mut self, what: &str) -> String {
        self.hidden_count += 1;
        let func = self.current_func.clone().unwrap_or_default();
        format!("{func}_.{what}{}{VAR_NAME_EXTENSION}", self.hidden_count)
    }

    fn lookup(&self, source: &str) -> Option<&Var> {
        self.scopes.iter().rev().find_map(|scope| scope.vars.get(source)).or_else(|| self.globals.get(source))
    }

    /// A use of variable `source` (as written): its IR name. Names that can't be seen here are
    /// reported once the whole file is read, when it's known whether they're declared later, in
    /// a block that has ended, are functions or are typos (see `check_undeclared`).
    fn variable(&mut self, source: &str, span: Span) -> String {
        if let Some(var) = self.lookup(source) {
            let var = var.ir.clone();
            self.flows.push(Flow::Use { var: var.to_string(), span });
            return var.to_string();
        }
        let func = self.current_func.clone().unwrap_or_default();
        if self.global_names.contains(source) {
            // a global declared further down
            self.global_uses.push((func, source.to_string(), span));
            return format!("{GLOBAL_PREFIX}{source}");
        }
        self.undeclared.push((func.clone(), source.to_string(), span));
        format!("{func}_{source}{VAR_NAME_EXTENSION}")
    }

    fn check_undeclared(&mut self) {
        for (func, source, span) in std::mem::take(&mut self.undeclared) {
            let decls = self.func_decls.get(&func).map(Vec::as_slice).unwrap_or(&[]);
            let same_name: Vec<&Decl> = decls.iter().filter(|d| d.name == source).collect();
            // declared before the use, and its block still open: the use is in its own initial value
            let unfinished = same_name.iter().find(|d| d.span.start < span.start && d.scope_end > span.start);
            let later = same_name.iter().filter(|d| d.span.start > span.start).min_by_key(|d| d.span.start);
            let ended = same_name.iter().filter(|d| d.scope_end <= span.start).max_by_key(|d| d.span.start);

            if same_name.iter().any(|d| d.poisoned) {
                continue; // the statement declaring it already has an error
            }
            let error = if let Some(decl) = unfinished {
                Diagnostic::error(format!("`{source}` can't be used in its own initial value"))
                    .label(span, "used here")
                    .secondary(decl.span, "while declaring it here")
                    .help(format!("give `{source}` a value that doesn't use it, then change it: `{source} = {source} + ...;`"))
            } else if let Some(decl) = later {
                Diagnostic::error(format!("`{source}` is used before it's declared"))
                    .label(span, "used here")
                    .secondary(decl.span, "declared here, later")
                    .help("move the `let` above the first use")
            } else if let Some(decl) = ended {
                let error = Diagnostic::error(format!("cannot find variable `{source}` in this scope")).label(span, "not found in this scope");
                if decl.for_loop {
                    error
                        .secondary(decl.span, format!("`{source}` belongs to this loop, and ends with it"))
                        .help(format!("to keep a value after the loop, declare a variable before the loop and assign `{source}` to it"))
                } else {
                    error
                        .secondary(decl.span, format!("`{source}` is declared here, but only exists until the end of its block"))
                        .help(format!("to use `{source}` after the block, declare it before the block"))
                }
            } else {
                let error = Diagnostic::error(format!("cannot find variable `{source}` in this scope")).label(span, "not found in this scope");
                // names visible at the use
                let visible: Vec<Name> = decls
                    .iter()
                    .filter(|d| d.span.start < span.start && d.scope_end > span.start)
                    .map(|d| d.name.clone())
                    .collect();
                if self.functions.contains_key(source.as_str()) {
                    error.help(format!("`{source}` is a function; call it with `{source}(...)`"))
                } else if let Some(similar) = closest(&source, &visible) {
                    error.help(format!("a variable with a similar name exists: `{similar}`"))
                } else {
                    error.help(format!("declare it first: `let {source} = ...;`"))
                }
            };
            self.errors.push(error);
        }
    }

    /// Calls to Surf functions must pass as many arguments as the function has parameters.
    /// (Other names are C library functions, which aren't checked.)
    /// The calls of generic functions without types in the program just read (`nodes`), each
    /// with the function it's in, where it's written, and the types its values say it's made
    /// with.
    /// The copies the operators on structs in `nodes` need (see `Types::free_operator`): the
    /// struct a number on one side is made (`Matrix<float>` for `m * 2.5`) and the generic
    /// function of the operator for the two sides (`__mul__<int,float>`).
    fn operator_copies(&self, nodes: &[IRNode], types: &super::types::Types) -> Vec<Name> {
        let Some(generics) = self.lexer.generics.as_ref() else { return Vec::new() };
        let mut copies: Vec<Name> = Vec::new();
        super::operators::each_expr(nodes, &mut |e| {
            // `-m`: the generic `__neg__`'s copy for it
            if let Expr::Unary { op: Token::Minus, expr } = e {
                let t = types.of(expr);
                if matches!(&t, super::types::Ty::Struct(s) if s.contains('<') && !s.contains('_')) && generics.is_function("__neg__") {
                    // (or one of its alternates for other types: see `Generics::alternates`)
                    let names = std::iter::once(Name::from("__neg__")).chain(generics.alternates("__neg__"));
                    if let Some((name, found)) = names.into_iter().find_map(|name| generics.types_for(&name, &[Some(t.name().into())]).map(|found| (name, found))) {
                        copies.push(format!("{name}<{}>", found.join(",")).into());
                    }
                }
                return;
            }
            let Expr::Binary { left, op, right } = e else { return };
            let Some(python) = super::operators::python_name(op) else { return };
            let (l, r) = (types.of(left), types.of(right));
            let generic = |t: &super::types::Ty| matches!(t, super::types::Ty::Struct(s) if s.contains('<'));
            if !(generic(&l) || generic(&r)) || types.operator_method(&l, &r, op).is_some() || !generics.is_function(python) {
                return;
            }
            // (a number: the struct of the other side's kind made for it)
            let made = |number: &super::types::Ty, other: &super::types::Ty| -> Option<Name> {
                let super::types::Ty::Struct(s) = other else { return None };
                let number = match number {
                    super::types::Ty::Struct(n) => n.to_string(),
                    t => t.name(),
                };
                Some(format!("{}<{number}>", &s[..s.find('<')?]).into())
            };
            let side = |t: &super::types::Ty, other: &super::types::Ty, copies: &mut Vec<Name>| -> Option<Name> {
                if super::operators::scalar(t) && generic(other) {
                    let name = made(t, other)?;
                    copies.push(name.clone());
                    return Some(name);
                }
                ((*t != super::types::Ty::Unknown).then(|| t.name())).map(Name::from)
            };
            // (a side whose type isn't known yet: a later reading, once it is)
            let unknown = |t: &super::types::Ty| {
                let name = t.name();
                *t == super::types::Ty::Unknown || name == "_" || name.contains("<_") || name.contains(",_") || name.contains("_>")
            };
            if unknown(&l) || unknown(&r) {
                return;
            }
            // (a number on one side, with an alternate for it, `__mul___matrix_scalar`: the number
            // as it is, see `Types::free_operator`)
            if super::operators::scalar(&l) != super::operators::scalar(&r)
                && let Some((name, found)) = generics.alternates(python).into_iter().filter(|n| n.contains("_scalar")).find_map(|name| generics.types_for(&name, &[Some(l.name().into()), Some(r.name().into())]).map(|found| (name, found)))
            {
                copies.push(format!("{name}<{}>", found.join(",")).into());
                return;
            }
            let (ln, rn) = (side(&l, &r, &mut copies), side(&r, &l, &mut copies));
            // (or one of its alternates for other types: see `Generics::alternates`)
            let names = std::iter::once(Name::from(python)).chain(generics.alternates(python).into_iter().filter(|n| !n.contains("_scalar")));
            if let Some((name, found)) = names.into_iter().find_map(|name| generics.types_for(&name, &[ln.clone(), rn.clone()]).map(|found| (name, found))) {
                copies.push(format!("{name}<{}>", found.join(",")).into());
            }
        });
        copies.into_iter().map(Name::from).collect()
    }

    /// What lambda `value`, which takes one value of a type not written (`|p| p.age`), gives when
    /// it's given an `element` (`int`, for a struct `P` with an int `age`): worked out from the
    /// program with that written. None if it isn't such a lambda, or that says nothing either.
    fn lambda_gives(&self, nodes: &[IRNode], types: &super::types::Types, value: &Expr, element: &super::types::Ty) -> Option<super::types::Ty> {
        use super::types::Ty;
        let Expr::Call { name, args } = value else { return None };
        if name != structs::CLOSURE {
            return None;
        }
        let Some(Expr::Literal(Literal::String(function))) = args.first() else { return None };
        let Ty::Fn(params, result) = types.of(value) else { return None };
        if params.len() != 1 || (params[0] != Ty::Unknown && *result != Ty::Unknown) || *element == Ty::Unknown {
            return None;
        }
        let typed: Vec<IRNode> = nodes
            .iter()
            .map(|n| match n {
                IRNode::Function { name, params, return_type, body } if name == function && params.len() == 2 => {
                    let mut params = params.clone();
                    params[1].1 = element.declared();
                    IRNode::Function { name: name.clone(), params, return_type: return_type.clone(), body: body.clone() }
                }
                other => other.clone(),
            })
            .collect();
        let again = super::types::Types::infer_with(&typed, HashMap::default(), &self.defs);
        let mut gives = again.returns(function);
        // (a tuple written out, whose struct isn't made yet: its values' types say which it is,
        // `|x| (x, x * x)` a `Tuple2<int,int>`)
        if gives == Ty::Unknown
            && let Some(IRNode::Function { body, .. }) = typed.iter().find(|n| matches!(n, IRNode::Function { name, .. } if name == function))
            && let Some(IRNode::Return(Some(Expr::Call { name, args }))) = body.last()
            && name == super::tuples::LITERAL
        {
            let types: Vec<Ty> = args.iter().map(|a| again.by_value(a)).collect();
            if types.iter().all(|t| !matches!(t, Ty::Unknown | Ty::Void)) {
                gives = Ty::Struct(super::tuples::of(&types).into());
            }
        }
        (gives != Ty::Unknown).then_some(gives)
    }

    /// Whether `value` is a lambda with a parameter whose type isn't written.
    fn takes_guessed(nodes: &[IRNode], value: &Expr) -> bool {
        let Expr::Call { name, args } = value else { return false };
        let Some(Expr::Literal(Literal::String(function))) = args.first().filter(|_| name == structs::CLOSURE) else { return false };
        nodes.iter().any(|n| matches!(n, IRNode::Function { name, params, .. } if name == function && params.iter().skip(1).any(|(_, ty)| matches!(ty, Type::Infer | Type::Auto))))
    }

    fn generic_calls(&self, nodes: &[IRNode], types: &super::types::Types) -> Vec<(Name, usize, Name, Vec<Name>)> {
        let Some(generics) = self.lexer.generics.as_ref() else { return Vec::new() };
        let mut found = Vec::new();
        for call in &self.calls {
            // (`sum(xs)`, `sorted(xs)`: a list's function, called Python's way: see `lists.sf`)
            let listed = format!("list_{}", call.name);
            let of_lists = !generics.is_function(&call.name) && !self.functions.contains_key(&call.name) && (generics.is_function(&listed) || self.functions.contains_key(listed.as_str()));
            let of_matrices = !generics.is_function(&call.name) && !self.functions.contains_key(&call.name) && generics.is_function(&format!("matrix_{}", call.name));
            let of_set_name = format!("set_{}", call.name);
            let of_sets = !generics.is_function(&call.name) && !self.functions.contains_key(&call.name) && generics.is_function(&of_set_name);
            let of_map_name = format!("map_{}", call.name);
            let of_maps = !generics.is_function(&call.name) && !self.functions.contains_key(&call.name) && generics.is_function(&of_map_name);
            // (and a vector's, `dot(v, w)`; and numpy's `np.array(x)`, see `numpy_spellings`)
            let of_vectors = !generics.is_function(&call.name) && !self.functions.contains_key(&call.name) && (generics.is_function(&format!("vector_{}", call.name)) || call.name == "numpy_array");
            if !generics.is_function(&call.name) && !of_lists && !of_matrices && !of_sets && !of_maps && !of_vectors {
                continue;
            }
            // (a value that's a call of the same function has its own values checked first:
            // the last check at a place among the values is this call's)
            let mut args: Vec<Option<Name>> = vec![None; call.args];
            let mut values: Vec<Option<Expr>> = vec![None; call.args];
            let mut seen = vec![false; call.args];
            for check in self.checks.back_from(call.checks) {
                if seen.iter().all(|s| *s) {
                    break;
                }
                if let Check::Arg { func, index, value, span } = check
                    && *func == call.name
                    && span.start >= call.span.start
                    && span.end <= call.span.end
                    && *index < args.len()
                    && !seen[*index]
                {
                    seen[*index] = true;
                    values[*index] = Some(value.clone());
                    let ty = types.of(value);
                    // (an array given to a list's function: a list of its values, which it's
                    // made into where it's given, see `Lowering::args`: `sum([1, 2])`, `zip(a, b)`)
                    args[*index] = match ty.array() {
                        Some((element, _)) if of_lists && element != super::types::Ty::Unknown => Some(format!("List<{}>", super::types::generic_arg(&element)).into()),
                        _ => ((ty != super::types::Ty::Unknown).then(|| ty.name())).map(Name::from),
                    };
                }
            }
            // (what a lambda takes is a guess where it isn't written, `[](auto& a, auto& b) { ... }`: not one to go by
            // while the type of another value, `v.begin()`, isn't known yet)
            if args.iter().any(Option::is_none) {
                for (arg, value) in args.iter_mut().zip(&values) {
                    if arg.is_some() && value.as_ref().is_some_and(|v| Self::takes_guessed(nodes, v)) {
                        *arg = None;
                    }
                }
            }
            // (a lambda after the first value whose parameter's type isn't written, `key=lambda p:
            // p[0]`: what it gives for one of the first value's values, or keys)
            if let Some(Some(first)) = values.first() {
                let ty = types.of(first);
                let element = ty
                    .array()
                    .map(|(element, _)| element)
                    .or_else(|| types.list_element(&ty))
                    .or_else(|| types.set_element(&ty))
                    .or_else(|| types.map_types(&ty).map(|(key, _)| key));
                if let Some(element) = element {
                    for k in 1..values.len() {
                        if let Some(value) = &values[k]
                            && let Some(gives) = self.lambda_gives(nodes, types, value, &element)
                        {
                            args[k] = Some(super::types::Ty::Fn(super::names::kept_list(vec![element]), super::names::kept(gives)).name().into());
                        }
                    }
                }
            }
            // (Python's `Counter("text")`, of a string's characters: see `maps.sf`)
            if call.name == "counter" && values.first().cloned().flatten().is_some_and(|v| types.of(&v) == super::types::Ty::Str) && generics.is_function("text_counter") {
                found.push((call.from.clone(), call.span.start, "text_counter".into(), vec!["string".into()]));
                continue;
            }
            // (Python's `list("text")`: its characters, a text each)
            if call.name == "list" && values.first().cloned().flatten().is_some_and(|v| types.of(&v) == super::types::Ty::Str) && self.functions.contains_key("list_chars") {
                found.push((call.from.clone(), call.span.start, "list_chars".into(), Vec::new()));
                continue;
            }
            // (numpy's `np.array(x)` of a list, a list of lists, a matrix or a vector: see
            // `preprocess::numpy_spellings`)
            if call.name == "numpy_array" {
                let target = match args.first().cloned().flatten() {
                    Some(ty) if ty.starts_with("List<List<") => "matrix_rows",
                    Some(ty) if ty.starts_with("List<") => "vector_list",
                    Some(ty) if ty.starts_with("Matrix<") => "matrix_numpy_copy",
                    Some(ty) if ty.starts_with("Vector<") => "vector_numpy_copy",
                    _ => "",
                };
                if let Some(types) = (!target.is_empty()).then(|| generics.types_for(target, &args)).flatten() {
                    found.push((call.from.clone(), call.span.start, target.into(), types));
                }
                continue;
            }
            // (`det(m)`: a matrix's function, called numpy's way: see `matrix.sf`)
            let of_matrix_name = format!("matrix_{}", call.name);
            if !generics.is_function(&call.name)
                && !self.functions.contains_key(&call.name)
                && generics.is_function(&of_matrix_name)
                && args.first().is_some_and(|a| a.as_ref().is_some_and(|ty| ty.starts_with("Matrix<")))
            {
                if let Some(types) = generics.types_for(&of_matrix_name, &args) {
                    found.push((call.from.clone(), call.span.start, of_matrix_name.into(), types));
                }
                continue;
            }
            // (and a vector's: `sum(v)` is `vector_sum(v)`)
            let of_vector_name = format!("vector_{}", call.name);
            if !generics.is_function(&call.name)
                && !self.functions.contains_key(&call.name)
                && generics.is_function(&of_vector_name)
                && args.first().is_some_and(|a| a.as_ref().is_some_and(|ty| ty.starts_with("Vector<") || ty.starts_with("MatrixVector<")))
            {
                if let Some(types) = generics.types_for(&of_vector_name, &args) {
                    found.push((call.from.clone(), call.span.start, of_vector_name.into(), types));
                }
                continue;
            }
            // (`sorted(s)`, `min(s)`, `list(s)`: a set's function, called Python's way: see `sets.sf`)
            if of_sets && args.first().is_some_and(|a| a.as_ref().is_some_and(|ty| ty.starts_with("Set<"))) {
                if let Some(types) = generics.types_for(&of_set_name, &args) {
                    found.push((call.from.clone(), call.span.start, of_set_name.into(), types));
                }
                continue;
            }
            // (`sorted(m)`, `list(m)`, `reversed(m)`: a map's function, of its keys, see `maps.sf`)
            if of_maps && args.first().is_some_and(|a| a.as_ref().is_some_and(|ty| ty.starts_with("Map<"))) {
                if let Some(types) = generics.types_for(&of_map_name, &args) {
                    found.push((call.from.clone(), call.span.start, of_map_name.into(), types));
                }
                continue;
            }
            if of_lists {
                // (only of a list)
                if !args.first().is_some_and(|a| a.as_ref().is_some_and(|ty| ty.starts_with("List<"))) {
                    continue;
                }
                if !generics.is_function(&listed) {
                    found.push((call.from.clone(), call.span.start, listed.into(), Vec::new()));
                } else if let Some(types) = generics.types_for(&listed, &args) {
                    found.push((call.from.clone(), call.span.start, listed.into(), types));
                }
                continue;
            }
            // (a thread started on a function that gives nothing: `threads.sf` starts it another way)
            if call.name == "thread_spawn" && args.first().is_some_and(|a| a.as_deref() == Some("fn()")) {
                found.push((call.from.clone(), call.span.start, "thread_spawn_void".into(), Vec::new()));
                continue;
            }
            // (a channel made without saying what it carries: what's sent on it says)
            if matches!(call.name.as_str(), "channel_new" | "queue_new") {
                if let Some(ty) = self.channel_carries(nodes, types, call) {
                    found.push((call.from.clone(), call.span.start, call.name, vec![Name::from(ty)]));
                }
                continue;
            }
            if let Some(types) = generics.types_for(&call.name, &args) {
                found.push((call.from.clone(), call.span.start, call.name, types));
            }
        }
        // a generic function called as a method of its first value (`xs.sort()` is `sort(xs)`)
        for (from, index) in &self.method_sites {
            let Some(Check::Method { receiver, method, args, span, .. }) = self.checks.get(*index) else { continue };
            let ty = types.of(receiver);
            // what lists do that isn't a method of every list, and what strings do with lists:
            // functions of `lists.sf` (`xs.map(f)` is `list_map(xs, f)`, `s.split(",")` is
            // `list_split(s, ",")`)
            let of_matrix = matches!(&ty, super::types::Ty::Struct(s) if s.starts_with("Matrix<"));
            let of_list = types.list_element(&ty).is_some() || of_matrix;
            // (and a channel's: `rx.iter()` is `channel_iter(rx)`; a parallel iterator's,
            // `it.map(f)` is `par_map(it, f)`; a pool's: see `threads.sf`)
            let of_channel = types.channel_element(&ty).is_some();
            // (and a set's: `s.filter(f)` is `set_filter(s, f)`, see `sets.sf`; and a map's,
            // `m.items()` is `map_items(m)`, see `maps.sf`)
            let of_set = types.set_element(&ty).is_some();
            let of_map = types.map_types(&ty).is_some();
            // (and an array's: `a.map(f)` is `array_map(a, n, f)`, see `arrays.sf`)
            let array_element = ty.array().map(|(element, _)| element).filter(|e| *e != super::types::Ty::Unknown);
            // (not where the program has a function by that name, `fn first(a: *int)`, which
            // `a.first()` calls; nor of an array that the call makes a list, `xs.sort()` of
            // `let xs = [3, 1]`)
            let of_array = array_element.is_some()
                && generics.is_function(&format!("array_{method}"))
                && !self.functions.contains_key(method.as_str())
                && types.grows(&ty, method, &args.iter().map(|(value, _)| value.clone()).collect::<Vec<_>>()).is_none();
            let library = super::types::Types::library_prefix(&ty);
            let of_number = ty.is_integer() && !matches!(ty, super::types::Ty::I128 | super::types::Ty::U128) && !self.functions.contains_key(method.as_str()) && !generics.is_function(method);
            let listed = match (method.as_str(), &ty) {
                ("join", super::types::Ty::Str) => "list_join_py".to_string(),
                // (Python's `s.split()`: its words)
                ("split", super::types::Ty::Str) if args.is_empty() => "list_split_whitespace".to_string(),
                ("splitlines", super::types::Ty::Str) => "list_lines".to_string(),
                ("random_choice", super::types::Ty::Str) => "text_random_choice".to_string(),
                ("split" | "split_whitespace" | "lines" | "chars", super::types::Ty::Str) => format!("list_{method}"),
                // (a matrix's: `m.det()` is `matrix_det(m)`, see `matrix.sf`)
                _ if of_matrix => format!("matrix_{method}"),
                _ if of_list => format!("list_{method}"),
                _ if of_channel => format!("channel_{method}"),
                _ if of_set => format!("set_{method}"),
                _ if of_map => format!("map_{method}"),
                _ if of_array => format!("array_{method}"),
                _ if library.is_some() => format!("{}{method}", library.unwrap_or_default()),
                // (a number's: `x.leading_zeros()`, see `bits.sf`)
                _ if of_number => format!("__sf_number_{method}"),
                _ => String::new(),
            };
            // (settled as an array's before it turned out to be a list, by something else done to it: `v.push(x)` or `v =
            // v.filter(f)` after `let v = [1, 2];`)
            let listed = match method.strip_prefix("array_").and_then(|m| m.split_once('<')) {
                Some((name, _)) if of_list => format!("list_{name}"),
                _ => listed,
            };
            let target = if !listed.is_empty() && (generics.is_function(&listed) || self.functions.contains_key(listed.as_str())) { listed } else { method.clone() };
            if target == *method {
                if !generics.is_function(method) || !matches!(types.method_target(&ty, method), super::types::MethodTarget::Function(_) | super::types::MethodTarget::Missing) {
                    continue;
                }
            } else if (of_list || of_channel || of_set || of_map || library.is_some()) && matches!(types.method_target(&ty, method), super::types::MethodTarget::Struct { .. }) {
                continue;
            }
            let known = |ty: super::types::Ty| (ty != super::types::Ty::Unknown).then(|| Name::from(ty.name()));
            // (an array's function takes the address of its first value, and how many it has)
            let mut given = match &array_element {
                Some(element) if of_array => vec![Some(format!("*{}", super::types::generic_arg(element)).into()), Some("int".into())],
                _ => vec![known(ty.clone())],
            };
            given.extend(args.iter().map(|(value, _)| known(types.of(value))));
            // (a lambda whose parameter's type isn't written, `|p| p.age`: what it gives when it's
            // given one of the values, a `P`, worked out from that)
            let element = array_element.clone().or_else(|| types.list_element(&ty)).or_else(|| types.set_element(&ty));
            if let Some(element) = element {
                let first = given.len() - args.len();
                for (k, (value, _)) in args.iter().enumerate() {
                    if let Some(gives) = self.lambda_gives(nodes, types, value, &element) {
                        given[first + k] = Some(super::types::Ty::Fn(super::names::kept_list(vec![element]), super::names::kept(gives)).name().into());
                    }
                }
            }
            if !generics.is_function(&target) {
                found.push((*from, span.start, target.into(), Vec::new()));
            } else if let Some(types) = generics.types_for(&target, &given) {
                found.push((*from, span.start, target.into(), types));
            }
        }
        found
    }

    /// What the channel made by `call` carries when it doesn't say (Rust's `mpsc::channel()`,
    /// Python's `queue.Queue()`, see `threads.sf`): the type of the first value sent on it, through
    /// the variable it's put in, the `Sender`s made for that and their clones.
    fn channel_carries(&self, nodes: &[IRNode], types: &super::types::Types, call: &CallSite) -> Option<Name> {
        use std::cell::RefCell;
        let func = if call.from.is_empty() { GLOBALS_FUNCTION } else { call.from.as_str() };
        let body = nodes.iter().find_map(|n| match n {
            IRNode::Function { name, body, .. } if name == func => Some(body),
            _ => None,
        })?;
        // which of the function's calls of it this is, and the variable each one's value is put in
        let nth = self.calls.iter().filter(|c| c.from == call.from && c.name == call.name).position(|c| c.span == call.span)?;
        let direct: RefCell<HashMap<*const Expr, String>> = RefCell::new(HashMap::default());
        let made: RefCell<Vec<Option<Name>>> = RefCell::new(Vec::new());
        crate::frontend::optimize::visit(
            body,
            &mut |node| {
                if let IRNode::Assign { name, value } = node
                    && matches!(value, Expr::Call { name: n, .. } if *n == call.name)
                {
                    direct.borrow_mut().insert(value as *const Expr, name.to_string());
                }
            },
            &mut |e| {
                if let Expr::Call { name: n, .. } = e
                    && *n == call.name
                {
                    made.borrow_mut().push(direct.borrow().get(&(e as *const Expr)).cloned().map(Name::from));
                }
            },
        );
        let channel = made.into_inner().get(nth).cloned().flatten()?;
        // the variables that send on it: it, its `Sender`s (`channel_sender(rx)`), their clones
        let mut senders = vec![channel];
        loop {
            let found = std::cell::Cell::new(false);
            let more: RefCell<Vec<Name>> = RefCell::new(Vec::new());
            crate::frontend::optimize::visit(
                nodes,
                &mut |node| {
                    if let IRNode::Assign { name, value } = node
                        && !senders.contains(name)
                    {
                        let from = match value {
                            Expr::Call { name: f, args } if f.starts_with("channel_sender") => args.first(),
                            Expr::Method { receiver, method, .. } if method == "clone" => Some(&**receiver),
                            _ => None,
                        };
                        if matches!(from, Some(Expr::Variable(v)) if senders.contains(v)) {
                            more.borrow_mut().push(name.clone());
                            found.set(true);
                        }
                    }
                },
                &mut |_| {},
            );
            senders.extend(more.into_inner());
            if !found.get() {
                break;
            }
        }
        self.checks.iter().find_map(|check| match check {
            Check::Method { receiver, method, args, .. }
                if matches!(method.as_str(), "send" | "put" | "put_nowait" | "try_send") && matches!(&**receiver, Expr::Variable(v) if senders.contains(v)) =>
            {
                let ty = types.of(&args.first()?.0);
                (ty != super::types::Ty::Unknown).then(|| ty.name())
            }
            _ => None,
        }).map(Name::from)
    }

    /// The variables declared by `nodes` (after C11's `_Atomic`, written at `at`) noted as atomic.
    fn mark_atomic(&mut self, nodes: &[IRNode], at: Span) -> PResult<()> {
        for node in nodes {
            if let IRNode::VarDecl(locals) = node {
                for local in locals {
                    if !matches!(local.ty, Type::Int | Type::U32 | Type::Infer) {
                        return Err(Diagnostic::error("C's and C++'s atomics are ints for now")
                            .label(at, "an atomic of another type")
                            .help("for a 64-bit one, use Rust's `AtomicI64::new(0)` or Go's `atomic.Int64`"));
                    }
                    self.atomic_vars.insert(local.name.clone());
                }
            }
        }
        Ok(())
    }

    /// Each use of an atomic variable (see `mark_atomic`) made one atomic step: its value read with
    /// `__sf_atomic_load(&n)`, `n = x` a store, `n += x` (`-=`, `&=`, `|=`, `^=`, `++`, `--`) one
    /// step, and C++'s methods (`n.fetch_add(x)`, ...) C11's functions (see `threads.sf`).
    fn rewrite_atomics(&mut self, nodes: &mut [IRNode]) {
        if self.atomic_vars.is_empty() {
            return;
        }
        let atomic = std::mem::take(&mut self.atomic_vars);
        for node in nodes.iter_mut() {
            if let IRNode::Function { body, .. } = node {
                atomic_stmts(body, &atomic);
            }
        }
        // (the methods aren't an int's: they're C11's functions now)
        self.checks.retain(|c| !matches!(c, Check::Method { receiver, .. } if matches!(&**receiver, Expr::Variable(v) if atomic.contains(v))));
        self.atomic_vars = atomic;
    }

    /// The lambdas whose value is the call of a function that gives nothing (see `check_calls`)
    /// made to make the call and give nothing.
    fn make_void_lambdas(&mut self, nodes: &mut [IRNode]) {
        if self.void_lambdas.is_empty() {
            return;
        }
        for node in nodes.iter_mut() {
            let IRNode::Function { name, return_type, body, .. } = node else { continue };
            if !self.void_lambdas.contains(name) {
                continue;
            }
            *return_type = Type::Void;
            for stmt in body.iter_mut() {
                if let IRNode::Return(Some(Expr::Call { name, args })) = stmt {
                    *stmt = IRNode::Call { name: std::mem::take(name), args: std::mem::take(args) };
                }
            }
            if let Some(entry) = self.functions.get_mut(name) {
                entry.1 = Type::Void;
            }
        }
        let lambdas = &self.void_lambdas;
        self.checks.retain(|c| !matches!(c, Check::Return { func, .. } if lambdas.contains(func.as_str())));
    }

    /// The functions that end with the call of one that gives nothing (see `check_calls`): fine if that never comes
    /// back (`fn at(i: int) -> int { if i < 3 { return i; } fail("too big") }`), else there's nothing to give.
    fn make_void_lasts(&mut self, nodes: &mut [IRNode]) {
        for (func, called, span) in std::mem::take(&mut self.void_lasts) {
            if !never_back(&called, nodes, &mut Vec::new()) {
                let (shown, name) = (structs::display_name(&func), structs::display_name(&called));
                let gives = self.functions.get(&func).map_or_else(String::new, |(_, returns)| format!(" returns `{}`, but it", returns.name()));
                self.errors.push(
                    Diagnostic::error(format!("`{shown}`{gives} ends with `{name}`, which gives nothing"))
                        .label(span, "gives nothing")
                        .help("end the function with its value, or `return` one"),
                );
                continue;
            }
            let body = nodes.iter_mut().find_map(|node| match node {
                IRNode::Function { name, body, .. } if *name == func => Some(body),
                _ => None,
            });
            if let Some(body) = body {
                calls_as_statements(body, &called);
            }
            self.checks.retain(|c| !matches!(c, Check::Return { func: f, value: Expr::Call { name, .. }, .. } if *f == func && *name == called));
        }
    }

    /// The functions that give a value but may end without one (see `FuncInfo::runs_out`): what they'd give is whatever
    /// was in the register.
    fn check_ends(&mut self, nodes: &[IRNode]) {
        let mut out: Vec<(Span, &Name, Option<Span>)> = Vec::new();
        for (name, info) in &self.function_info {
            let Some((span, always)) = info.runs_out else { continue };
            // (one that calls something there may never come back from it)
            let body = || nodes.iter().find_map(|node| match node {
                IRNode::Function { name: n, body, .. } if n == name => Some(body),
                _ => None,
            });
            if always || body().is_some_and(|body| !ends(body, &mut |called| never_back(called, nodes, &mut Vec::new()))) {
                out.push((span, name, info.returns_span));
            }
        }
        out.sort_by_key(|(span, ..)| (span.start, span.end));
        out.dedup_by_key(|(span, ..)| (span.start, span.end));
        let errors: Vec<Diagnostic> = out
            .into_iter()
            .map(|(span, name, returns)| {
                let shown = structs::display_name(name);
                let error = Diagnostic::error(format!("`{shown}` can end without giving its value")).label(span, "comes here with nothing to give");
                let error = match (returns, self.functions.get(name)) {
                    (Some(at), Some((_, ty))) => error.secondary(at, format!("it's declared to return `{}`", ty.name())),
                    _ => error.note(format!("`{shown}` returns a value elsewhere")),
                };
                error.help("end it with the value (`return x;`, or `x` without a `;`)")
            })
            .collect();
        self.errors.extend(errors);
    }

    fn check_calls(&mut self) {
        let lambda_values: HashMap<usize, Name> = std::mem::take(&mut self.lambda_values).into_iter().collect();
        let calls = std::mem::take(&mut self.calls);
        // (nearly all are of the program's functions with as many values as they take: nothing to say of them)
        let fine: Vec<bool> = crate::fast::parts_of(&calls[..], 4000, |part| {
            let fine = part.iter().map(|call| structs::method_parts(&call.name).is_none() && self.functions.get(&call.name).is_some_and(|(params, returns)| params.len() == call.args && !(call.used && *returns == Type::Void)));
            fine.collect::<Vec<_>>()
        })
        .concat();
        for (index, call) in calls.into_iter().enumerate().filter(|(index, _)| !fine[*index]) {
            // a generic function whose types this call doesn't say, and its values don't either
            if self.lexer.generics.as_ref().is_some_and(|g| g.is_function(&call.name)) && !self.functions.contains_key(&call.name) {
                let name = &call.name;
                // (a channel nothing is sent on, see `channel_carries`)
                if matches!(name.as_str(), "channel_new" | "queue_new" | "channel_sender") {
                    if name != "channel_sender" {
                        self.errors.push(
                            Diagnostic::error("can't tell what this channel carries")
                                .label(call.span, "nothing is sent on it here")
                                .help("say it where it's made: `mpsc::channel::<int>()`, `queue.Queue[int]()`, `make(chan int)`"),
                        );
                    }
                    continue;
                }
                self.errors.push(
                    Diagnostic::error(format!("can't tell what types `{name}` is used with here"))
                        .label(call.span, "its values don't say")
                        .help(format!("write them: `{name}<int>(...)`")),
                );
                continue;
            }
            if let Some((owner, method)) = structs::method_parts(&call.name) {
                // `Point::new(...)`: a method of the struct that doesn't take one
                let error = match self.defs.method(owner, method) {
                    None => {
                        let methods = self.defs.method_names(owner);
                        let error = Diagnostic::error(format!("no function `{method}` in `{owner}`")).label(call.span, format!("not a function of `{owner}`"));
                        Some(match closest(method, &methods) {
                            Some(similar) => error.help(format!("a method with a similar name exists: `{similar}`")),
                            None => error,
                        })
                    }
                    Some(m) if m.receiver => Some(
                        Diagnostic::error(format!("`{method}` is called on a `{owner}`"))
                            .label(call.span, "called on the struct's name")
                            .secondary(m.span, format!("`{method}` takes `self`"))
                            .help(format!("call it on one: `p.{method}(...)`")),
                    ),
                    Some(m) if m.access != structs::Access::Public && structs::method_parts(&call.from).map(|(o, _)| o) != Some(owner)
                        && !(m.access == structs::Access::Protected
                            && structs::method_parts(&call.from).is_some_and(|(o, _)| self.defs.is_made_from(o, owner))) =>
                    {
                        Some(
                            Diagnostic::error(format!("the method `{method}` of `{owner}` is {}", m.access.word()))
                                .label(call.span, format!("{} to `{owner}`", m.access.word()))
                                .secondary(m.span, format!("declared `{}` here", m.access.word()))
                                .help("only its class's methods can call it; to call it anywhere, make it `public`"),
                        )
                    }
                    Some(_) => None,
                };
                if let Some(error) = error {
                    self.errors.push(error);
                    continue;
                }
            }
            let Some((params, returns)) = self.functions.get(&call.name) else {
                self.foreign_calls.entry(call.name.clone()).or_insert(call.span);
                // Python's built-ins and C's math functions take so many values
                if let Some((least, most)) = runtime::builtin_arity(&call.name)
                    && (call.args < least || call.args > most)
                {
                    let expected = if most == usize::MAX {
                        format!("at least {}", count(least, "value"))
                    } else {
                        count(least, "value")
                    };
                    let error = Diagnostic::error(format!("`{}` takes {expected} but {}", call.name, given(call.args)))
                        .label(call.span, format!("{} given", call.args));
                    self.errors.push(if call.name == "round" && call.args == 2 {
                        error.note("Python's round(x, digits) isn't supported yet").help("to show a number with 2 decimals, write `{:.2}` (or `%.2f`)")
                    } else {
                        error
                    });
                }
                continue;
            };
            let shown = structs::display_name(&call.name);
            // (a lambda whose value is the call of a function that gives nothing gives nothing:
            // Rust's `|| work(5)`)
            if call.used
                && *returns == Type::Void
                && let Some(lambda) = lambda_values.get(&index)
            {
                self.void_lambdas.insert(lambda.clone());
                continue;
            }
            if call.last && call.used && *returns == Type::Void {
                self.void_lasts.push((call.from.clone(), call.name.to_string(), call.span));
                continue;
            }
            if call.used && *returns == Type::Void {
                let name = &call.name;
                self.errors.push(
                    Diagnostic::error(format!("`{shown}` doesn't return a value"))
                        .label(call.span, "used as a value here")
                        .secondary(self.function_spans[name], format!("`{shown}` has no return type"))
                        .help(format!("to return a value, declare its type: `fn {}(...) -> int`", shown.rsplit('.').next().unwrap_or(&shown))),
                );
                continue;
            }
            if params.len() != call.args {
                let expected = count(params.len(), "argument");
                let error = Diagnostic::error(format!(
                    "`{shown}` takes {expected} but {} {} given",
                    call.args,
                    if call.args == 1 { "was" } else { "were" }
                ))
                .label(call.span, format!("expected {expected}"))
                .secondary(self.function_spans[&call.name], format!("`{shown}` is defined here"));
                self.errors.push(error);
            }
        }
    }

    // ---------------------------------------------------------------- functions and blocks

    /// `fn add(a: int, b: int) -> int { ... }` (Rust); the parameters' and result's types can be
    /// left out.
    fn parse_function(&mut self) -> PResult<IRNode> {
        self.advance(); // `fn`
        let (name, name_span) = self.identifier("a function name after `fn`")?;
        self.function_rest(name.to_string(), name_span, None)
    }

    /// `int add(int a, int b) { ... }` (C).
    fn parse_c_function(&mut self) -> PResult<IRNode> {
        let (returns, span) = self.parse_type()?;
        let (name, name_span) = self.identifier("a function name")?;
        self.function_rest(name.to_string(), name_span, Some((returns, span)))
    }

    /// Whether C++'s `Point p(1, 2);` starts here (a struct made by its constructor), not a
    /// function returning a `Point`: no `{` after the `)`.
    fn at_construction(&mut self) -> bool {
        let Token::Identifier(word) = self.cur_token.clone() else { return false };
        if self.struct_here(&word).is_none() || !matches!(self.peek(), Token::Identifier(_)) || *self.peek_nth(1) != Token::LParen {
            return false;
        }
        let mut depth = 0usize;
        let mut n = 1;
        loop {
            match self.peek_nth(n) {
                Token::LParen => depth += 1,
                Token::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return *self.peek_nth(n + 1) != Token::LBrace;
                    }
                }
                Token::EOF => return false,
                _ => {}
            }
            n += 1;
        }
    }

    /// Whether a C-style function starts here: a type, a name and `(` (`int add(`, `int* make(`).
    fn at_c_function(&mut self) -> bool {
        // `struct Point make(...)` (C)
        let skip = usize::from(self.at_keyword("struct"));
        let first = if skip == 1 { self.peek().clone() } else { self.cur_token.clone() };
        if !matches!(&first, Token::Identifier(word) if word != "_" && (self.type_named(word).is_some() || missing_type(word).is_some())) {
            return false;
        }
        let mut n = skip;
        while *self.peek_nth(n) == Token::Star {
            n += 1;
        }
        matches!(self.peek_nth(n), Token::Identifier(name) if !KEYWORDS.contains(&name.as_str())) && *self.peek_nth(n + 1) == Token::LParen
    }

    /// The name here of the function written `name` at `span`: another one if it's the program's own, and named as one of
    /// C's that the runtime calls (see `clib::OWN`).
    fn own_name(&self, name: String, span: Span) -> String {
        match super::clib::own(&name) {
            Some(own) if !self.is_runtime && self.function_names.contains(&own) && !self.in_library(span) => own.to_string(),
            _ => name,
        }
    }

    /// A function after its name: parameters, return type (unless C style gave it before the
    /// name) and body.
    fn function_rest(&mut self, name: String, name_span: Span, c_returns: Option<(Type, Span)>) -> PResult<IRNode> {
        let name = self.own_name(name, name_span);
        let parsed = self.function_def(name, name_span, c_returns, None)?;
        Ok(parsed.node.expect("a function outside a trait has a body"))
    }

    /// A function or method after its name (`name` is its IR name): parameters, return type
    /// (unless C style gave it before the name) and body. A method (`method`) can take its
    /// struct (`self`, `&self`, `&mut self`, `this`, or without a parameter for it in TypeScript's
    /// and C++'s style) and write its return type after `:` (TypeScript); a trait's method can
    /// end with `;` instead of a body.
    fn function_def(&mut self, name: String, name_span: Span, c_returns: Option<(Type, Span)>, method: Option<&items::MethodCtx>) -> PResult<items::FnDef> {
        let shown = method.map_or_else(|| name.clone(), |m| format!("{}.{}", m.owner, m.method));
        match method {
            Some(m) => self.check_reserved(&m.method, name_span),
            None => self.check_reserved(&name, name_span),
        }
        if method.is_none()
            && let Some(builtin) = builtin_conversion(&name).or_else(|| conversion_type(&name).map(|ty| (ty, "a type")))
        {
            let (ty, what) = builtin;
            self.report(
                Diagnostic::error(format!("`{name}` is {what}, so it can't name a function"))
                    .label(name_span, format!("`{name}(x)` turns a value into `{}`", ty.name()))
                    .help("give the function another name"),
            );
        }
        let first = self.function_spans.get(name.as_str()).copied();
        if let Some(first) = first {
            let what = if method.is_some() { "method" } else { "function" };
            self.report(
                Diagnostic::error(format!("the {what} `{shown}` is defined twice"))
                    .label(name_span, "defined again here")
                    .secondary(first, "first defined here"),
            );
        }
        self.current_func = Some(name.as_str().into());
        self.flows.push(Flow::Function);
        self.scopes = vec![Scope::default()]; // parameters and the body's top level
        self.name_counts.clear();
        self.hidden_count = 0;
        (self.pipe_temps, self.part_count) = (0, 0);
        self.loops.clear();
        self.unclosed_reported = false;
        self.misaligned = None;

        let open = self.expect(Token::LParen, &format!("`(` after `{}`", method.map_or(name.as_str(), |m| m.method.as_str())))?;
        let mut params: Vec<(Name, Type)> = Vec::new();
        let mut param_spans: Vec<Span> = Vec::new();
        let mut param_vars = Vec::new();
        let mut receiver = false;
        if let Some(m) = method
            && m.implicit
            && !m.is_static
        {
            // TypeScript, C++: `this` is there without a parameter for it
            let var = self.receiver(m, name_span);
            params.push((("self").into(), m.self_type()));
            param_spans.push(name_span);
            param_vars.push(var);
            receiver = true;
        }
        if self.at_keyword("void") && *self.peek() == Token::RParen {
            self.advance(); // C's `(void)`: no parameters
        }
        if self.cur_token != Token::RParen {
            loop {
                if let Some(m) = method
                    && params.is_empty()
                    && !m.is_static
                    && let Some(span) = self.at_receiver()?
                {
                    // `self`, `&self`, `&mut self`, `this`: the struct the method is called on
                    let var = self.receiver(m, span);
                    params.push((("self").into(), m.self_type()));
                    param_spans.push(span);
                    param_vars.push(var);
                    receiver = true;
                } else {
                    let (param, span, ty, ty_span, how) = self.parameter()?;
                    // (in a program built again, as it was worked out)
                    let ty = if ty == Type::Infer { crate::incremental::signature(&name, Some(params.len())).unwrap_or(ty) } else { ty };
                    if let Some(i) = params.iter().position(|(p, _)| *p == param) {
                        self.report(
                            Diagnostic::error(format!("`{shown}` has two parameters named `{param}`"))
                                .label(span, "used again here")
                                .secondary(param_spans[i], "first used here"),
                        );
                    } else {
                        let var = self.declare(&param, span);
                        let declared = match ty_span {
                            Some(at) => Declared::Type(ty.clone(), at),
                            None => Declared::No,
                        };
                        if let Some(at) = how.pointee {
                            self.const_pointees.insert(var.as_str().into(), at);
                        }
                        self.vars.insert(var.as_str().into(), VarInfo { source: param.clone(), declared, readonly: how.readonly, span });
                        param_vars.push(var);
                    }
                    params.push((param, ty));
                    param_spans.push(span);
                }
                if self.cur_token == Token::Comma {
                    self.advance();
                    continue;
                }
                break;
            }
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        self.method = method.cloned();
        self.self_var = if receiver { param_vars.first().cloned().map(Name::from) } else { None };
        if method.is_some() {
            // C++'s `int area() const { ... }`, `void draw() override { ... }`
            while matches!(&self.cur_token, Token::Identifier(w) if matches!(w.as_str(), "const" | "override" | "final" | "noexcept")) {
                self.advance();
            }
        }
        // C++'s member initializer list: `Point(int x, int y) : x(x), y(y) { ... }`
        let mut inits = Vec::new();
        // (not Python's `:` opening the body: a list is `name(` or `name{` after the `:`)
        let init_list = self.cur_token == Token::Colon
            && !self.colon_ends_line()
            && matches!(self.peek(), Token::Identifier(_))
            && matches!(self.peek_nth(1), Token::LParen | Token::LBrace);
        if method.is_some_and(|m| m.method == structs::CONSTRUCTOR && !m.in_trait)
            && init_list
            && let Some(me) = self.self_var.clone()
        {
            self.advance(); // `:`
            loop {
                let (field, field_span) = self.identifier("a field name")?;
                // `Cpu(int a) : Base(a) { ... }`: the constructor of the class it's made from
                let owner = method.map(|m| m.owner.clone()).unwrap_or_default();
                if self.class_members.get(&owner).and_then(|c| c.base.as_ref()) == Some(&field)
                    && self.cur_token == Token::LParen
                    && let Some(receiver) = self.self_as(&field)
                {
                    let call = self.method_call(receiver, structs::CONSTRUCTOR.to_string(), field_span, field_span)?;
                    inits.push(IRNode::Eval(call));
                    if self.cur_token != Token::Comma {
                        break;
                    }
                    self.advance();
                    continue;
                }
                let close = match self.cur_token {
                    Token::LParen => Token::RParen,
                    Token::LBrace => Token::RBrace,
                    _ => return Err(self.unexpected("`(` and the field's value").help(format!("for example `{field}({field})`"))),
                };
                let open = self.cur_span;
                self.advance();
                let start = self.cur_span.start;
                let value = self.nested(Self::parse_logic)?;
                let value_span = Span::new(start, self.prev_end);
                self.expect_closing(close, open, "`)`")?;
                let base = Expr::Variable(me.clone());
                self.checks.push(Check::Field { base: Part::new(base.clone()), field: field.to_string(), span: field_span, base_span: field_span });
                let target = Expr::Field { base: Part::new(base), field };
                inits.push(self.assignment(target, field_span, None, value, value_span));
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
        }

        // `-> int` (Rust), or `: int` after a method's parameters (TypeScript), not `:` opening the
        // body (Python)
        let arrow = self.cur_token == Token::Arrow || (self.cur_token == Token::Colon && !self.colon_opens_block());
        let c_returns_none = c_returns.is_none() && self.cur_token == Token::Arrow;
        let (return_type, returns_span) = match c_returns {
            Some((_, span)) if arrow => {
                return Err(Diagnostic::error(format!("the return type of `{shown}` is written twice"))
                    .label(self.cur_span, "a second return type")
                    .secondary(span, "first return type")
                    .help(format!("write it once: `fn {name}(...) -> type` or `type {name}(...)`")));
            }
            Some((ty, span)) => (ty, Some(span)),
            None if arrow => {
                let written = self.cur_token.symbol();
                self.advance();
                if !self.maybe_type() {
                    return Err(self.unexpected(&format!("a return type after `{written}`")).help("for example `fn add(a: int, b: int) -> int { ... }`"));
                }
                let (ty, span) = self.parse_type()?;
                (ty, Some(span))
            }
            None => (Type::Void, None),
        };
        // `auto f()` (C++): worked out from the `return`s, like `-> _`
        let return_type = if return_type == Type::Auto { Type::Infer } else { return_type };
        let known = if return_type.has_holes() || (returns_span.is_none() && return_type == Type::Void) { crate::incremental::signature(&name, None) } else { None };
        let unwritten = known.is_none();
        let return_type = known.unwrap_or(return_type);
        // the parameters after the struct, as a trait's signature lists them
        let others: Vec<(Name, Type)> = params.iter().skip(usize::from(receiver)).cloned().collect();

        if method.is_some_and(|m| m.in_trait) && (self.cur_token == Token::SemiColon || (self.cur_token != Token::Colon && self.line_ends_statement())) {
            // a trait's method without a default body (in an indented one, the line's end ends it)
            self.optional_semicolon();
            self.pop_scope(self.prev_end);
            return Ok(items::FnDef { node: None, params: others, returns: return_type, receiver });
        }
        if first.is_none() {
            self.functions.insert(name.as_str().into(), (params.clone(), return_type.clone()));
            self.function_spans.insert(name.as_str().into(), name_span);
            self.function_info.insert(name.as_str().into(), FuncInfo { params: param_vars.into_iter().map(Name::from).collect(), returns_span, runs_out: None });
        }
        self.return_type = return_type.clone();
        self.return_unwritten = unwritten && returns_span.is_none() && return_type == Type::Void && !arrow && name != "main";

        let open = self.cur_span;
        // Rust's: what the body ends with is what the function gives
        let gives_last = arrow && c_returns_none && return_type != Type::Void && self.cur_token == Token::LBrace;
        let (last_calls, last_values) = (self.last_calls.len(), self.last_values.len());
        let mistakes = self.errors.len();
        // (a constructor may make its struct's fields)
        let apart = method.is_none_or(|m| !m.in_trait && m.method != super::structs::CONSTRUCTOR && !m.owner.contains('<'));
        let braces = (self.cur_token == Token::LBrace || (self.cur_token == Token::Colon && self.colon_ends_line())) && first.is_none() && apart;
        let fields = self.assigned_fields.len();
        if self.cur_token == Token::Colon {
            self.indented_start(); // Python: `def area(self):` and the lines indented under it
        } else if self.cur_token != Token::LBrace {
            let what = if method.is_some_and(|m| m.in_trait) { "`{` or `;`" } else { "`{`" };
            return Err(self.unexpected_labelled(&format!("{what} to start the body of `{shown}`"), &format!("expected {what}")));
        } else {
            self.advance();
            // (what others need to know of a library's function is before the `{`)
            if (self.first_pass || self.written_out) && !return_type.has_holes() && self.in_library(name_span) {
                let mut depth = 1usize;
                while depth > 0 && self.cur_token != Token::EOF {
                    match self.cur_token {
                        Token::LBrace => depth += 1,
                        Token::RBrace => depth -= 1,
                        _ => {}
                    }
                    self.advance();
                }
                self.pop_scope(self.prev_end);
                self.return_unwritten = false;
                let node = IRNode::Function { name: name.into(), params, return_type: return_type.clone(), body: Vec::new() };
                return Ok(items::FnDef { node: Some(node), params: others, returns: return_type, receiver });
            }
        }
        // the body's top level shares the parameters' scope: `let x` can't hide parameter `x`
        let mut body = inits;
        if let Token::Identifier(w) = &self.cur_token
            && w.starts_with(super::generics::UNWRITTEN)
        {
            // (a library's method, left without its body)
            let name = w.clone();
            self.advance();
            self.expect(Token::RBrace, "`}`")?;
            body.push(IRNode::Call { name, args: Vec::new() });
        } else {
            self.last = gives_last;
            let block = self.parse_block_in_scope(open);
            self.last = false;
            let mut block = block?;
            if self.last_calls.len() > last_calls {
                self.settle_last(&mut block, true);
                self.last_calls.truncate(last_calls);
            }
            self.last_values.truncate(last_values);
            if body.is_empty() {
                body = block;
            } else {
                body.extend(block);
            }
        }
        self.pop_scope(self.prev_end);
        if braces && self.assigned_fields.len() == fields {
            self.written.push((name.as_str().into(), name_span.start, open.start, self.prev_end));
        }
        // a `return` with a value may have made it return something
        let return_type = self.return_type.clone();
        // (after a mistake in it, a statement may be missing)
        if return_type != Type::Void
            && name != "main"
            && self.errors.len() == mistakes
            && !ends(&body, &mut |called| NEVER_BACK.contains(&called))
            && !crate::incremental::is_stub(&name)
        {
            let always = !ends(&body, &mut |_| true);
            if let Some(info) = self.function_info.get_mut(name.as_str()) {
                info.runs_out = Some((Span::new(self.prev_end.saturating_sub(1), self.prev_end), always));
            }
        }
        // (C's and C++'s `int main() { .. }` gives 0 where it ends without a `return`)
        if name == "main" && return_type != Type::Void && !ends(&body, &mut |called| NEVER_BACK.contains(&called)) {
            body.push(IRNode::Return(Some(Expr::Literal(Literal::Int(0)))));
        }
        self.return_unwritten = false;
        let node = IRNode::Function { name: name.into(), params, return_type: return_type.clone(), body };
        Ok(items::FnDef { node: Some(node), params: others, returns: return_type, receiver })
    }

    /// One parameter: `x`, `x: int` (Rust), `x as Integer` (Visual Basic), `int x` or `int *p`
    /// (C), or `*p` (a pointer to something worked out), maybe after `mut`, `const` or `imut`.
    /// Returns its name and where, its type ([`Type::Infer`] if none), where that's written, and
    /// whether it's read-only.
    fn parameter(&mut self) -> PResult<(Name, Span, Type, Option<Span>, Mutability)> {
        let mut how = Mutability::default();
        loop {
            match &self.cur_token {
                Token::Identifier(word) if word == "const" || word == "imut" => how.readonly = Some((self.cur_span, word.clone())),
                Token::Identifier(word) if word == "mut" => how.mutable = Some(self.cur_span),
                _ => break,
            }
            self.advance();
        }
        if let Some(error) = how.conflict() {
            return Err(error);
        }
        // C's `int (*f)(int, int)`: a function
        if self.at_c_function_pointer() {
            let (name, span, ty, at) = self.c_function_pointer()?;
            return Ok((name, span, ty, Some(at), how));
        }
        let start = self.cur_span.start;
        // (C++'s `const Complex& o`: a reference, taken as the value)
        let c_style = self.at_type_name() && matches!(self.peek(), Token::Identifier(_) | Token::Star | Token::Ampersand);
        let mut ty = if c_style { self.c_base_type()?.0 } else { Type::Infer };
        // `*p`, `**pp`; `&` is accepted and ignored
        let stars_start = self.cur_span.start;
        while matches!(self.cur_token, Token::Star | Token::Ampersand) {
            if self.cur_token == Token::Star {
                ty = Type::Pointer(Box::new(ty));
            }
            self.advance();
        }
        let mut ty_span = if c_style {
            Some(Span::new(start, self.prev_end))
        } else if ty != Type::Infer {
            Some(Span::new(stars_start, self.prev_end))
        } else {
            None
        };
        if c_style && matches!(ty, Type::Pointer(_)) && matches!(&how.readonly, Some((_, word)) if word == "const") {
            // C's `const int *p` makes what `p` points to read-only, not `p`
            how.pointee = how.readonly.take().map(|(at, _)| at);
        }
        let (name, span) = self.identifier("a parameter name")?;
        if c_style && self.cur_token == Token::LBracket {
            if *self.peek() == Token::RBracket {
                // C's `int a[]`: a pointer to the first value
                self.advance();
                self.advance();
                ty = Type::Pointer(Box::new(ty));
            } else {
                ty = self.c_array(ty)?;
            }
            ty_span = Some(Span::new(start, self.prev_end));
        }
        self.pointed(&ty);
        if self.cur_token == Token::Colon || self.at_as() {
            self.advance();
            let (written, at) = self.parse_type()?;
            if let Some(first) = ty_span {
                return Err(Diagnostic::error(format!("the type of `{name}` is written twice"))
                    .label(at, "second type")
                    .secondary(first, "first type")
                    .help(format!("write it once: `{name}: {}` or `{} {name}`", written.name(), written.name())));
            }
            ty = written;
            ty_span = Some(at);
        }
        if let Some(at) = ty_span {
            let problem = match &ty {
                Type::Auto => Some(("a parameter can't be `auto`", "leave the type out (`fn f(x)`), or write `_`, to have it worked out")),
                Type::Void => Some(("a parameter can't be `void`", "`void` is for functions that return nothing; `*void` is a pointer to anything")),
                _ => None,
            };
            if let Some((message, help)) = problem {
                return Err(Diagnostic::error(message).label(at, "this type").help(help));
            }
        }
        Ok((name, span, ty, ty_span, how))
    }

    // ---------------------------------------------------------------- types

    /// Whether the current token is a type name (`int`, `auto`, `char`, ...), not counting `_`.
    fn at_type_name(&mut self) -> bool {
        if self.at_keyword("struct") || self.at_keyword("dyn") {
            // `struct Point p` (C), `dyn Shape` (Rust)
            return matches!(self.peek().clone(), Token::Identifier(word) if self.type_named(&word).is_some());
        }
        matches!(&self.cur_token, Token::Identifier(word) if word != "_" && (self.type_named(word).is_some() || missing_type(word).is_some()))
    }

    /// Whether Go's names `, b, c T` follow a declaration's first name, with a type after the
    /// last (not `var a, b = 1, 2`).
    fn go_shared_type(&mut self) -> bool {
        let mut k = 0;
        loop {
            if !matches!(self.peek_nth(k), Token::Identifier(_)) {
                return false;
            }
            if *self.peek_nth(k + 1) != Token::Comma {
                break;
            }
            k += 2;
        }
        match self.peek_nth(k + 1).clone() {
            Token::LBracket | Token::Star => true,
            Token::Identifier(word) => self.type_named(&word).is_some() || missing_type(&word).is_some() || matches!(word.as_str(), "map" | "chan"),
            _ => false,
        }
    }

    /// Whether C's way of declaring a function held in a variable starts here:
    /// `int (*name)(int, int)`.
    fn at_c_function_pointer(&mut self) -> bool {
        let named = matches!(&self.cur_token, Token::Identifier(word) if self.lookup(word).is_none()) && self.at_type_name();
        named
            && *self.peek() == Token::LParen
            && *self.peek_nth(1) == Token::Star
            && matches!(self.peek_nth(2), Token::Identifier(_))
            && *self.peek_nth(3) == Token::RParen
            && *self.peek_nth(4) == Token::LParen
    }

    /// C's `int (*name)(int, int)`: the name and where it's written, the function's type, and
    /// where the whole is written.
    fn c_function_pointer(&mut self) -> PResult<(Name, Span, Type, Span)> {
        let start = self.cur_span.start;
        let (result, _) = self.base_type()?;
        self.advance(); // `(`
        self.advance(); // `*`
        let (name, span) = self.identifier("a name")?;
        self.advance(); // `)`
        let params = self.type_list(Token::RParen)?;
        Ok((name, span, Type::Function(params.into(), Box::new(result)), Span::new(start, self.prev_end)))
    }

    /// The type named `name`: a built-in one, a struct or trait, or `Self` in one's body.
    fn type_named(&self, name: &str) -> Option<Type> {
        if let Some(ty) = type_named(name) {
            return Some(ty);
        }
        if name == "Self" {
            return self.self_type.clone();
        }
        if let Some(ty) = self.aliases.get(name) {
            return Some(ty.clone());
        }
        if let Some(ty) = self.enum_type(name) {
            return Some(ty);
        }
        let name = self.struct_aliases.get(name).map_or(name, |n| n.as_str());
        let shared = ["List<", "Map<", "Set<", "Thread<", "Mutex<", "Channel<", "Sender<"].iter().any(|p| name.starts_with(p)) || super::algorithms::counted_queue(name) || matches!(name, "WaitGroup" | "Lock" | "Atomic" | "__sf_Random");
        if self.struct_names.contains(name) && shared {
            // a list: the address of a counted place that holds its struct (see `lists.sf`); and
            // so a thread (see `threads.sf`)
            Some(Type::Cell(Box::new(Type::Struct(name.into()))))
        } else if self.struct_names.contains(name) {
            Some(Type::Struct(name.into()))
        } else if self.trait_names.contains(name) {
            Some(Type::Trait(name.into()))
        } else {
            // `i32x4`, `f64x2`, ...: a vector (see `vectors`)
            super::vectors::named(name)
        }
    }

    /// A type values can have, by any name: a built-in one, an alias of one, or a new type (for
    /// `x as T` and `(T)x`).
    fn value_type_here(&self, name: &str) -> bool {
        is_value_type(name)
            || super::vectors::named(name).is_some()
            || (name == "Simd" && self.type_named(name).is_none())
            || self.newtype_names.contains(name)
            || matches!(self.enum_type(name), Some(Type::Enum(_)))
            || self.aliases.get(name).is_some_and(|t| !matches!(t, Type::Infer | Type::Auto | Type::Void | Type::Struct(_) | Type::Trait(_)))
    }

    /// The type `name(x)` turns a value into: `int(c)`, and aliases of such types (`Meters(2)`
    /// for `type Meters = float`).
    fn conversion_type_here(&self, name: &str) -> Option<Type> {
        // (`Color(2)`: the value of an enum with that number)
        if let Some(ty @ Type::Enum(_)) = self.enum_type(name) {
            return Some(ty);
        }
        conversion_type(name).or_else(|| {
            self.aliases
                .get(name)
                .filter(|t| {
                    matches!(
                        t,
                        Type::Int | Type::Char | Type::I8 | Type::U8 | Type::I16 | Type::U16 | Type::U32 | Type::I64 | Type::U64 | Type::I128 | Type::U128 | Type::Bool | Type::Float | Type::F32 | Type::String
                    )
                })
                .cloned()
        })
    }

    /// Whether `name` is a struct here (not hidden by a variable of that name): `Point { ... }`,
    /// `Point(...)` and `Point::new()` use it.
    fn struct_here(&self, name: &str) -> Option<Name> {
        if self.lookup(name).is_some() {
            return None;
        }
        match self.type_named(name)? {
            Type::Struct(s) if name != "Self" || self.self_type.is_some() => Some(s),
            // (a list's struct: `List<int>::new()`)
            Type::Cell(inner) => match *inner {
                Type::Struct(s) => Some(s),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a type starts here: a type name, `_` or `*`.
    fn at_type_start(&mut self) -> bool {
        self.at_type_name() || self.at_keyword("_") || self.cur_token == Token::Star
    }

    /// Where a type is expected: whether this could be one (any name that isn't a keyword, or
    /// `*`), so that an unknown name is reported as an unknown type.
    fn maybe_type(&self) -> bool {
        matches!(self.cur_token, Token::Star | Token::Ampersand | Token::AndAnd | Token::LBracket | Token::LParen)
            || matches!(&self.cur_token, Token::Identifier(id) if !KEYWORDS.contains(&id.as_str()) || matches!(id.as_str(), "fn" | "func"))
    }

    /// A type, maybe an optional one: `Option<int>` (Rust), `Optional<int>`, `std::optional<int>`
    /// (Java, C++), `Optional[int]` (Python), `int?` (Kotlin, Swift, C#), `int | null`,
    /// `int | undefined` (TypeScript), `int | None` (Python).
    fn parse_type(&mut self) -> PResult<(Type, Span)> {
        let start = self.cur_span.start;
        if self.at_keyword("std") && *self.peek() == Token::ColonColon && matches!(self.peek_nth(1), Token::Identifier(w) if w == "optional") {
            self.advance();
            self.advance();
        }
        let wrapper = matches!(&self.cur_token, Token::Identifier(w) if OPTIONAL_TYPES.contains(&w.as_str()) && self.lookup(w).is_none())
            && matches!(self.peek(), Token::Less | Token::LBracket);
        let mut ty = if wrapper {
            self.advance();
            let open = self.cur_span;
            let close = if self.cur_token == Token::Less { Token::Greater } else { Token::RBracket };
            self.advance();
            let (inner, _) = self.parse_type()?;
            // (`Option<Option<int>>` ends in a `>>`: its first `>` closes the inner one)
            if close == Token::Greater && self.cur_token == Token::Shr {
                self.cur_token = Token::Greater;
            } else {
                self.expect_closing(close, open, "the type's closing bracket")?;
            }
            self.optional_type(inner)
        } else {
            self.plain_type()?.0
        };
        loop {
            let nothing = |t: &Token| matches!(t, Token::Identifier(w) if matches!(w.as_str(), "null" | "undefined" | "None" | "nil"));
            if self.cur_token == Token::Question && !self.after_as {
                self.advance();
            } else if self.cur_token == Token::Pipe && nothing(self.peek()) {
                self.advance();
                self.advance();
            } else {
                break;
            }
            ty = self.optional_type(ty);
        }
        Ok((ty, Span::new(start, self.prev_end)))
    }

    /// The optional type of `inner`: an optional pointer is the pointer (null is its nothing).
    fn optional_type(&mut self, inner: Type) -> Type {
        match inner {
            Type::Pointer(_) => inner,
            other => Type::Struct(self.defs.optional(&other).into()),
        }
    }

    /// The type a C-style declaration starts with (`int x`, `Option<int> x`, `int? x`): its `*`s
    /// belong to each name after it.
    pub(crate) fn c_base_type(&mut self) -> PResult<(Type, Span)> {
        if self.long_type_ahead().is_some() { self.parse_type() } else { self.base_type() }
    }

    /// How many tokens the type starting here takes, if it's written with more than a name:
    /// `Option<int>`, `Optional[int]`, `int?`, `int | null`.
    fn long_type_ahead(&mut self) -> Option<usize> {
        let at = |p: &mut Self, n: usize| if n == 0 { p.cur_token.clone() } else { p.peek_nth(n - 1).clone() };
        // C#'s `(int, string) t`: a tuple's type, types in parentheses with a comma between them
        if self.cur_token == Token::LParen {
            let (mut depth, mut n, mut comma) = (0, 0, false);
            loop {
                match at(self, n) {
                    Token::LParen => depth += 1,
                    Token::RParen => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    Token::Comma if depth == 1 => comma = true,
                    Token::EOF | Token::SemiColon | Token::LBrace | Token::Assign => return None,
                    _ => {}
                }
                n += 1;
            }
            let typed = match at(self, 1) {
                Token::Identifier(w) => self.lookup(&w).is_none() && (self.type_named(&w).is_some() || missing_type(&w).is_some()),
                Token::LParen => true,
                _ => false,
            };
            return (comma && typed).then_some(n + 1);
        }
        let mut n = 0;
        if matches!(at(self, 0), Token::Identifier(w) if w == "std") && at(self, 1) == Token::ColonColon {
            n = 2;
        }
        let Token::Identifier(name) = at(self, n) else { return None };
        // (`std::function`: the lexer reads `function` as `fn`, JavaScript's word for it)
        let name = if n == 2 && name == "fn" { "function".to_string() } else { name.to_string() };
        n += 1;
        let mut long = false;
        // (`Simd<i32, 4>`: a vector)
        let simd = name == "Simd" && self.type_named("Simd").is_none();
        if (simd || OPTIONAL_TYPES.contains(&name.as_str()) || FUNCTION_TYPES.contains(&name.as_str())) && matches!(at(self, n), Token::Less | Token::LBracket) {
            let mut depth = 0usize;
            loop {
                match at(self, n) {
                    Token::Less | Token::LBracket => depth += 1,
                    Token::Greater | Token::RBracket => depth -= 1,
                    Token::Shr => depth = depth.saturating_sub(2),
                    Token::EOF | Token::SemiColon | Token::LBrace => return None,
                    _ => {}
                }
                n += 1;
                if depth == 0 {
                    break;
                }
            }
            long = true;
        } else if self.type_named(&name).is_none() {
            return None;
        }
        loop {
            if at(self, n) == Token::Question {
                n += 1;
            } else if at(self, n) == Token::Pipe && matches!(at(self, n + 1), Token::Identifier(w) if matches!(w.as_str(), "null" | "undefined" | "None" | "nil")) {
                n += 2;
            } else {
                break;
            }
            long = true;
        }
        long.then_some(n)
    }

    /// A type: a name with `*`s before it (Rust, Go: `*int`, `**int`) or after it (C: `int*`),
    /// each making a pointer.
    fn plain_type(&mut self) -> PResult<(Type, Span)> {
        let start = self.cur_span.start;
        if self.cur_token == Token::LBracket {
            return self.array_type();
        }
        if let Some(ty) = self.function_type()? {
            return Ok((ty, Span::new(start, self.prev_end)));
        }
        // `(int, str)`: a tuple's type (Rust's, C#'s, whose values may be named: `(int x, int y)`)
        if self.cur_token == Token::LParen {
            return self.tuple_type();
        }
        // Rust's references: `&Point` and `&mut Point` are pointers, `&dyn Shape` a trait view
        if self.cur_token == Token::Ampersand || self.cur_token == Token::AndAnd {
            let double = self.cur_token == Token::AndAnd;
            self.advance();
            let shared = !self.at_keyword("mut");
            if !shared {
                self.advance();
            }
            let (inner, _) = self.parse_type()?;
            let span = Span::new(start, self.prev_end);
            // (`&BigInt`: a number, which can't be changed through it, is passed as it is)
            if shared && !double && matches!(&inner, Type::Struct(s) if super::operators::NUMBER_STRUCTS.contains(&s.as_str())) {
                return Ok((inner, span));
            }
            // (`&str`, `&String`: the text, which can't be changed through it)
            if shared && !self.is_runtime && inner == Type::String {
                return Ok((inner, span));
            }
            // (`&mut Vec<int>`, `&HashMap<K, V>`: the list or the map itself, whose address it's held by)
            let held = |s: &str| ["List<", "Map<", "Set<"].iter().any(|of| s.starts_with(of)) || super::algorithms::counted_queue(s);
            if !self.is_runtime && matches!(&inner, Type::Cell(of) if matches!(&**of, Type::Struct(s) if held(s))) {
                return Ok((inner, span));
            }
            let pointer = |t: Type| if matches!(t, Type::Trait(_)) { t } else { Type::Pointer(Box::new(t)) };
            let ty = pointer(inner);
            self.pointed(&ty);
            return Ok((if double { pointer(ty) } else { ty }, span));
        }
        let mut stars = 0;
        while self.cur_token == Token::Star {
            stars += 1;
            self.advance();
        }
        // (a pointer to a function's type: `*fn(int) -> int`)
        let base = match self.function_type()? {
            Some(function) if stars > 0 => function,
            // (a pointer to arrays: `*[int; 3]`, where a list's or a set's of them are)
            _ if stars > 0 && self.cur_token == Token::LBracket => self.array_type()?.0,
            _ => self.base_type()?.0,
        };
        // C's `int*`; but after `as`, a `*` multiplies (`n as i64 * 2`, as in Rust)
        while self.cur_token == Token::Star && !self.after_as {
            stars += 1;
            self.advance();
        }
        let span = Span::new(start, self.prev_end);
        if base == Type::Auto && stars > 0 {
            return Err(Diagnostic::error("`auto` can't be part of another type")
                .label(span, "a pointer to `auto`")
                .help("write `_` for a type to be worked out: `*_`"));
        }
        let ty = (0..stars).fold(base, |ty, _| Type::Pointer(Box::new(ty)));
        self.pointed(&ty);
        Ok((ty, span))
    }

    /// The type of a function as a value, if one starts here, in any language's spelling:
    /// `fn(int, int) -> int` (Rust), `func(int, int) int` (Go), `(int, int) -> int` (Kotlin,
    /// Swift), `(a: int, b: int) => int` (TypeScript), and the named ones (see `FUNCTION_TYPES`).
    fn function_type(&mut self) -> PResult<Option<Type>> {
        let function = |params: Vec<Type>, result: Type| Some(Type::Function(params.into(), Box::new(result)));
        // `fn(...) -> T`, `func(...) T`
        if (self.at_keyword("fn") || self.at_keyword("func")) && *self.peek() == Token::LParen {
            let go = self.at_keyword("func");
            self.advance();
            let params = self.type_list(Token::RParen)?;
            let result = if self.cur_token == Token::Arrow {
                self.advance();
                self.parse_type()?.0
            } else if go && !self.on_new_line() && matches!(&self.cur_token, Token::Identifier(w) if self.type_named(w).is_some()) {
                self.parse_type()?.0
            } else {
                Type::Void
            };
            return Ok(function(params, result));
        }
        // `(...) -> T`, `(...) => T` (without the arrow, `(int, str)`, a tuple's type)
        if self.cur_token == Token::LParen && self.arrow_after_parens() {
            let params = self.type_list(Token::RParen)?;
            if self.cur_token == Token::Arrow {
                self.advance();
            } else if self.cur_token == Token::Assign && *self.peek() == Token::Greater {
                self.advance();
                self.advance();
            } else {
                return Err(self.unexpected("`->` and what the function gives").help("a function's type is written `fn(int, int) -> int` or `(int, int) -> int`"));
            }
            let (result, _) = self.parse_type()?;
            return Ok(function(params, result));
        }
        // the named ones
        // (the lexer reads `function` as `fn`, JavaScript's word for it)
        let std = self.at_keyword("std") && *self.peek() == Token::ColonColon && matches!(self.peek_nth(1), Token::Identifier(w) if w == "function" || w == "fn");
        let Some(name) = (match &self.cur_token {
            _ if std => Some("function".to_string()),
            Token::Identifier(w) if FUNCTION_TYPES.contains(&w.as_str()) && w != "function" && self.lookup(w).is_none() && self.type_named(w).is_none() => Some(w.clone()).map(String::from),
            _ => None,
        }) else {
            return Ok(None);
        };
        if !matches!(if std { self.peek_nth(2) } else { self.peek() }, Token::Less | Token::LBracket) {
            return Ok(None);
        }
        if std {
            self.advance();
            self.advance();
        }
        self.advance(); // the name
        let open = self.cur_span;
        let close = if self.cur_token == Token::Less { Token::Greater } else { Token::RBracket };
        self.advance();
        let (params, result) = match name.as_str() {
            // `std::function<int(int, int)>`
            "function" => {
                let (result, _) = self.parse_type()?;
                (self.type_list(Token::RParen)?, result)
            }
            // `Callable[[int, int], int]`
            "Callable" => {
                let params = self.type_list(Token::RBracket)?;
                self.expect(Token::Comma, "`,` and what the function gives")?;
                (params, self.parse_type()?.0)
            }
            _ => {
                let mut types = Vec::new();
                while self.cur_token != close && self.cur_token != Token::Shr {
                    types.push(self.parse_type()?.0);
                    if self.cur_token != Token::Comma {
                        break;
                    }
                    self.advance();
                }
                match name.as_str() {
                    "Action" | "Consumer" => (types, Type::Void),
                    "Predicate" => (types, Type::Bool),
                    // (`Func<int, int, int>`, `Function<int, int>`, `Supplier<int>`: the last is what it gives)
                    _ => match types.pop() {
                        Some(result) => (types, result),
                        None => return Err(self.unexpected("what the function gives")),
                    },
                }
            }
        };
        // (a `>>` ends this type and the one around it)
        if close == Token::Greater && self.cur_token == Token::Shr {
            self.cur_token = Token::Greater;
        } else {
            self.expect_closing(close, open, "the type's closing bracket")?;
        }
        Ok(function(params, result))
    }

    /// Types between brackets, up to `close` (the current token opens them): `(int, int)`. Each
    /// may have a name before it (`a: int`).
    fn type_list(&mut self, close: Token) -> PResult<Vec<Type>> {
        let open = self.cur_span;
        self.advance();
        let mut types = Vec::new();
        while self.cur_token != close {
            if matches!(self.cur_token, Token::Identifier(_)) && *self.peek() == Token::Colon {
                self.advance();
                self.advance();
            }
            types.push(self.parse_type()?.0);
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing(close, open, "the closing bracket")?;
        Ok(types)
    }

    /// An array type: `[int; 3]` (Rust) or `[3]int` (Go); the current token is `[`.
    /// Whether the parentheses opened here are followed by an arrow, `->` or `=>` (a function's
    /// type: `(int, int) -> int`).
    fn arrow_after_parens(&mut self) -> bool {
        let mut depth = 1;
        let mut k = 0;
        while depth > 0 {
            match self.peek_nth(k) {
                Token::LParen => depth += 1,
                Token::RParen => depth -= 1,
                Token::EOF | Token::SemiColon | Token::LBrace => return false,
                _ => {}
            }
            k += 1;
        }
        *self.peek_nth(k) == Token::Arrow || (*self.peek_nth(k) == Token::Assign && *self.peek_nth(k + 1) == Token::Greater)
    }

    /// A tuple's type, `(int, str)` (see `tuples`): its copy of `TupleN` for those types, which
    /// the program's first reading asks for. One type in parentheses is that type.
    fn tuple_type(&mut self) -> PResult<(Type, Span)> {
        let start = self.cur_span.start;
        let open = self.cur_span;
        self.advance(); // `(`
        let mut types = Vec::new();
        loop {
            let (ty, _) = self.parse_type()?;
            types.push(ty);
            // (C#'s name for the value, `(int x, int y)`: the value is still `Item1` and `.0`)
            if matches!(self.cur_token, Token::Identifier(_)) && matches!(self.peek(), Token::Comma | Token::RParen) {
                self.advance();
            }
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
            if self.cur_token == Token::RParen {
                break;
            }
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        let span = Span::new(start, self.prev_end);
        if types.len() == 1 && self.lexer.input.get(self.prev_end.saturating_sub(2)) != Some(&',') {
            return Ok((types.remove(0), span));
        }
        Ok((self.tuple_named(&types, span)?, span))
    }

    /// The type of a tuple of values of types `types` (written at `span`): its copy of `TupleN`,
    /// asked for in the program's first reading (see `Parser::parse_program`).
    fn tuple_named(&mut self, types: &[Type], span: Span) -> PResult<Type> {
        if types.len() > super::tuples::MOST {
            return Err(Diagnostic::error(format!("a tuple holds at most {} values", super::tuples::MOST))
                .label(span, format!("{} values", types.len()))
                .help("put them in a struct, or a list"));
        }
        let names: Vec<Name> = types.iter().map(|t| super::types::generic_arg(&super::types::Ty::from_declared(t))).map(Name::from).collect();
        let name = super::tuples::struct_name(&names);
        if !self.probed_copies.contains(&Name::from(&name)) {
            self.probed_copies.push(name.as_str().into());
        }
        Ok(Type::Struct(name.into()))
    }

    /// A tuple written out, of `values` (at `span`): `#tuple(a, b)`, its struct written out when
    /// its values' types are known (see `tuples`).
    fn tuple_of(&mut self, values: Vec<Expr>, span: Span) -> PResult<Expr> {
        if values.len() > super::tuples::MOST {
            return Err(Diagnostic::error(format!("a tuple holds at most {} values", super::tuples::MOST))
                .label(span, format!("{} values", values.len()))
                .help("put them in a struct, or a list"));
        }
        Ok(Expr::Call { name: super::tuples::LITERAL.into(), args: values })
    }

    fn array_type(&mut self) -> PResult<(Type, Span)> {
        let start = self.cur_span.start;
        let open = self.cur_span;
        self.advance(); // `[`
        if self.cur_token == Token::RBracket {
            return Err(Diagnostic::error("arrays have a size")
                .label(Span::new(start, self.cur_span.end), "Go's slice, which can grow")
                .help("write the size: `[10]int` (or `[int; 10]`); for a size known only while running, use `malloc`"));
        }
        let go = matches!(self.cur_token, Token::NumberLiteral(_))
            || matches!(&self.cur_token, Token::Identifier(w) if self.type_named(w).is_none() && missing_type(w).is_none() && !matches!(w.as_str(), "fn" | "func") && !FUNCTION_TYPES.contains(&w.as_str()));
        if go {
            let size = self.array_size()?;
            self.expect_closing(Token::RBracket, open, "`]`")?;
            let (elem, _) = self.parse_type()?;
            return Ok((Type::Array(Box::new(elem), size), Span::new(start, self.prev_end)));
        }
        let (elem, _) = self.parse_type()?;
        if self.cur_token != Token::SemiColon {
            return Err(self.unexpected("`;` and the array's size").help(format!("for example `[{}; 10]`", elem.name())));
        }
        self.advance(); // `;`
        let size = self.array_size()?;
        self.expect_closing(Token::RBracket, open, "`]`")?;
        Ok((Type::Array(Box::new(elem), size), Span::new(start, self.prev_end)))
    }

    /// An array's size: a number, or a constant (`const N = 10;`) or arithmetic on them.
    fn array_size(&mut self) -> PResult<usize> {
        let start = self.cur_span.start;
        let size = self.parse_expression()?;
        let span = Span::new(start, self.prev_end);
        let known = |p: &Self, e: &Expr| -> Option<Expr> {
            fn fold(p: &Parser, e: &Expr) -> Option<Expr> {
                Some(match e {
                    Expr::Variable(v) => int(*p.constants.get(v)?),
                    Expr::Binary { left, op, right } => bin(fold(p, left)?, op.clone(), fold(p, right)?),
                    Expr::At { expr, .. } => fold(p, expr)?,
                    Expr::Literal(_) => e.clone(),
                    _ => return None,
                })
            }
            fold(p, e)
        };
        let value = known(self, &size).filter(is_const_expr).map(|e| const_eval(&e));
        match value {
            Some(Ok(Literal::Int(n))) if n >= 1 && n <= 1 << 24 => Ok(n as usize),
            Some(Ok(Literal::Int(n))) if n < 1 => Err(Diagnostic::error("an array holds at least one value").label(span, format!("this is {n}"))),
            Some(Ok(Literal::Int(_))) => Err(Diagnostic::error("this array is too big for the stack").label(span, "more than 16777216").help("for a big array, use `malloc`")),
            _ => Err(Diagnostic::error("an array's size must be a constant")
                .label(span, "not known before the program runs")
                .help("write a number, or a constant: `const N = 10;` then `[int; N]`; for a size known only while running, use `malloc`")),
        }
    }

    /// C's sizes after a name: `a[10]`, `m[3][4]`, `a[]` (counted from its values, the first
    /// only); `base` is the type before the name.
    fn c_array(&mut self, base: Type) -> PResult<Type> {
        let mut sizes = Vec::new();
        while self.cur_token == Token::LBracket {
            let open = self.cur_span;
            self.advance();
            if self.cur_token == Token::RBracket && sizes.is_empty() {
                sizes.push(0); // counted later
            } else {
                sizes.push(self.array_size()?);
            }
            self.expect_closing(Token::RBracket, open, "`]`")?;
        }
        Ok(sizes.into_iter().rev().fold(base, |t, n| Type::Array(Box::new(t), n)))
    }

    /// A type name: `int`, `i32`, `float`, `f64`, `double`, `string`, `str`, `void`, `auto`, `_`.
    fn base_type(&mut self) -> PResult<(Type, Span)> {
        let span = self.cur_span;
        // `struct Point` (C), `dyn Shape` and `impl Shape` (Rust): the struct, the trait
        if (self.at_keyword("struct") || self.at_keyword("dyn") || self.at_keyword("impl"))
            && matches!(self.peek(), Token::Identifier(_))
        {
            let word = match &self.cur_token {
                Token::Identifier(w) => w.clone(),
                _ => unreachable!(),
            };
            self.advance();
            let (ty, at) = self.base_type()?;
            let span = Span::new(span.start, at.end);
            return match (&ty, word.as_str()) {
                (Type::Struct(_), "struct") | (Type::Trait(_), "dyn" | "impl") => Ok((ty, span)),
                (Type::Trait(name), _) => Err(Diagnostic::error(format!("`{name}` is a trait, not a struct"))
                    .label(at, "a trait")
                    .help(format!("for a value of any struct that fits `{name}`, write `{name}` (or `dyn {name}`)"))),
                _ => Err(Diagnostic::error(format!("`{word}` goes before a {}", if word == "struct" { "struct" } else { "trait" }))
                    .label(at, format!("`{}` isn't one", ty.name()))),
            };
        }
        let Token::Identifier(name) = &self.cur_token else {
            return Err(self.unexpected("a type").help(TYPES_HELP));
        };
        if KEYWORDS.contains(&name.as_str()) {
            return Err(self.unexpected("a type").help(TYPES_HELP));
        }
        let name = name.clone();
        self.advance();
        // Rust's `Simd<i32, 4>`: a vector (see `vectors`)
        if name == "Simd" && self.cur_token == Token::Less && self.type_named(&name).is_none() {
            return self.simd_type(span);
        }
        // C's `unsigned int`, `long long`, `short int`, `unsigned char`: its words together
        if matches!(name.as_str(), "unsigned" | "signed" | "long" | "short") && self.aliases.get(&name).is_none() {
            let mut words = vec![name.clone()];
            while let Token::Identifier(word) = &self.cur_token
                && C_NUMBER_WORDS.contains(&word.as_str())
                && self.lookup(word).is_none()
            {
                words.push(word.clone());
                self.advance();
            }
            return Ok((c_number_type(&words), Span::new(span.start, self.prev_end)));
        }
        if let Some(ty) = self.type_named(&name) {
            return Ok((ty, span));
        }
        if let Some(help) = missing_type(&name) {
            return Err(Diagnostic::error(format!("the type `{name}` isn't supported yet")).label(span, "not supported yet").help(help));
        }
        let error = Diagnostic::error(format!("unknown type `{name}`")).label(span, "not a type");
        let known: Vec<Name> = [
            "int", "float", "f32", "string", "char", "u8", "i8", "byte", "rune", "void", "auto", "i32", "f64", "double", "str", "Integer", "Double",
            "String", "Single", "bool", "i16", "u16", "u32", "i64", "u64", "short", "long", "unsigned", "usize", "size_t",
        ]
        .iter()
        .map(|t| t.to_string())
        .map(Name::from).collect();
        Err(match closest(&name, &known) {
            Some(similar) => error.help(format!("a type with a similar name exists: `{similar}`")),
            None => error.help(TYPES_HELP),
        })
    }

    /// `Simd<i32, 4>` after `Simd` (at `span`): a vector of 4 `i32`s.
    fn simd_type(&mut self, span: Span) -> PResult<(Type, Span)> {
        let open = self.cur_span;
        self.advance(); // `<`
        let (lane, lane_span) = self.parse_type()?;
        self.expect(Token::Comma, "`,` and how many lanes")?;
        let lanes = match self.cur_token.clone() {
            Token::NumberLiteral(text) => text.parse::<usize>().ok(),
            _ => None,
        };
        let count_span = self.cur_span;
        let Some(lanes) = lanes else {
            return Err(self.unexpected("how many lanes (a number)").help("for example `Simd<i32, 4>`"));
        };
        self.advance();
        self.expect_closing(Token::Greater, open, "`>`")?;
        let whole = Span::new(span.start, self.prev_end);
        if super::vectors::lane_bytes(&lane).is_none() {
            return Err(Diagnostic::error(format!("a vector's lanes can't be `{}`", lane.name()))
                .label(lane_span, "not a lane's type")
                .help("lanes are `i8`, `u8`, `i16`, `u16`, `i32`, `u32`, `i64`, `u64`, `f32` or `f64`"));
        }
        if !super::vectors::fits(&lane, lanes) {
            return Err(Diagnostic::error(format!("a vector can't have {lanes} lanes of `{}`", lane.name()))
                .label(count_span, "not a number of lanes it can have")
                .help("a vector has 2, 4, 8, 16, 32 or 64 lanes, in at most 512 bits (64 bytes)"));
        }
        Ok((Type::Vector(Box::new(lane), lanes), whole))
    }

    /// `value`, which a block that may be the last of its function ends with (without a `;`): the function's
    /// value, unless more follows the statement the block is in. That's an error of any value but a call's, which
    /// is a statement then; `node` is the call as one, and a mark after it says which of `last_calls` it is.
    fn last_value(&mut self, value: Expr, span: Span) -> PResult<Vec<IRNode>> {
        let mut call = &value;
        while let Expr::At { expr: inner, .. } | Expr::Bind { body: inner, .. } = call {
            call = inner;
        }
        let site = match call {
            // (it never comes back)
            Expr::Call { name, .. } if NEVER_BACK.contains(&name.as_str()) => return Ok(vec![self.parse_simple_from(value, span)?]),
            Expr::Call { name, .. } => self.calls.len().checked_sub(1).filter(|&at| self.calls[at].name == *name),
            Expr::Method { .. } => None,
            _ => {
                let func = self.current_func.clone().unwrap_or_default();
                self.checks.push(Check::Return { func: func.to_string(), value: value.clone(), span });
                self.moving(&value, span, Into::Other);
                self.flows.push(Flow::Exit { next_round: false });
                self.last_values.push(span);
                return Ok(vec![IRNode::Return(Some(value))]);
            }
        };
        let node = self.parse_simple_from(value.clone(), span)?;
        self.last_calls.push(LastCall { value, span, site });
        Ok(vec![node, IRNode::Eval(int(self.last_calls.len() as i64 - 1))])
    }

    /// The calls that end the blocks of a statement (see `last_value`): what the function gives, if it `gives`
    /// them (nothing follows the statement), else statements like any other.
    fn settle_last(&mut self, block: &mut Vec<IRNode>, gives: bool) {
        if let Some(IRNode::Eval(Expr::Literal(Literal::Int(at)))) = block.last() {
            let at = *at as usize;
            block.pop();
            if gives {
                block.pop();
                let LastCall { value, span, site } = self.last_calls[at].clone();
                if let Some(site) = site {
                    (self.calls[site].used, self.calls[site].last) = (true, true);
                }
                let func = self.current_func.clone().unwrap_or_default();
                self.checks.push(Check::Return { func: func.to_string(), value: value.clone(), span });
                block.push(IRNode::Return(Some(value)));
            }
            return;
        }
        for node in block {
            if let IRNode::If { then_branch, else_branch, .. } = node {
                self.settle_last(then_branch, gives);
                if let Some(other) = else_branch {
                    self.settle_last(other, gives);
                }
            }
        }
    }

    /// The statement `nodes`, read as if it were its function's last, isn't: `calls` and `values` had been noted
    /// before it.
    fn not_the_last(&mut self, nodes: &mut Vec<IRNode>, calls: usize, values: usize) {
        if self.last_calls.len() > calls {
            self.settle_last(nodes, false);
            self.last_calls.truncate(calls);
        }
        for span in self.last_values.split_off(values) {
            self.report(unused_value(span));
        }
    }

    /// A block whose `{` (at `open`) was just read, in a scope of its own.
    fn parse_block(&mut self, open: Span) -> PResult<Vec<IRNode>> {
        self.push_scope();
        let known = self.narrowed.len();
        let block = self.parse_block_in_scope(open);
        self.narrowed.truncate(known);
        self.pop_scope(self.prev_end);
        block
    }

    /// The statements of a block whose `{` (at `open`) was just read, up to and including its `}`.
    /// A statement with an error is reported and skipped, and the rest of the block still checked.
    fn parse_block_in_scope(&mut self, open: Span) -> PResult<Vec<IRNode>> {
        let indent = self.pending_indent.take();
        self.layout.push(indent.is_some());
        let mut block = match indent {
            Some(indent) => self.indented_block(indent),
            None => self.braced_block(open),
        };
        self.layout.pop();
        // (what was added one by one left room for as many more)
        if let Ok(block) = &mut block {
            block.shrink_to_fit();
        }
        block
    }

    /// The statements of a block opened by `:` (Python): those on the lines indented more than
    /// `indent` (or the rest of the `:`'s line), up to a line that isn't, a `}` or the end.
    fn indented_block(&mut self, indent: usize) -> PResult<Vec<IRNode>> {
        let mut stmts = Vec::new();
        loop {
            if self.indented_block_ends(indent) {
                return Ok(stmts);
            }
            match self.parse_statement() {
                Ok(mut nodes) => stmts.append(&mut nodes),
                Err(error) => {
                    self.report(error);
                    self.synchronize();
                }
            }
        }
    }

    /// Whether a block indented more than `indent` ends here.
    fn indented_block_ends(&self, indent: usize) -> bool {
        matches!(self.cur_token, Token::EOF | Token::RBrace) || (self.on_new_line() && self.line_indent(self.cur_span.start) <= indent)
    }

    fn braced_block(&mut self, open: Span) -> PResult<Vec<IRNode>> {
        let mut stmts = Vec::new();
        let last = std::mem::take(&mut self.last);
        loop {
            if self.at_c_function() && !self.at_construction() {
                // `int f(...) {` inside a function: most likely a missing `}`, as with `fn`
                let error = self.unclosed(open, Some(self.cur_span));
                self.report(error);
                return Ok(stmts);
            }
            // (`fn name(`: a function written inside this one; any other `fn` here is misplaced)
            let named_fn = matches!(self.peek(), Token::Identifier(_));
            match &self.cur_token {
                Token::RBrace => {
                    if self.misaligned.is_none() && !self.same_indentation(open, self.cur_span) {
                        self.misaligned = Some((open, self.cur_span));
                    }
                    self.advance();
                    return Ok(stmts);
                }
                Token::EOF => return Err(self.unclosed(open, None)),
                // (a `fn` that's indented is a function written inside this one: a statement)
                Token::Identifier(id) if id == "fn" && (self.line_indent(self.cur_span.start) == 0 || !named_fn) => {
                    // most likely a missing `}`: end the function here and go on with the next one
                    let error = self.unclosed(open, Some(self.cur_span));
                    self.report(error);
                    return Ok(stmts);
                }
                _ => {}
            }
            let (calls, values) = (self.last_calls.len(), self.last_values.len());
            self.last = last;
            let parsed = self.parse_statement();
            self.last = false;
            match parsed {
                Ok(mut nodes) => {
                    if last && self.cur_token != Token::RBrace {
                        self.not_the_last(&mut nodes, calls, values);
                    }
                    stmts.append(&mut nodes)
                }
                Err(error) => {
                    self.report(error);
                    self.synchronize();
                }
            }
        }
    }

    /// Whether the `}` at `close` is indented like the line its `{` (at `open`) is on. A `}` after
    /// other code on its line (`{ x = 1; }`) counts as matching.
    fn same_indentation(&self, open: Span, close: Span) -> bool {
        let input = &self.lexer.input;
        let line_start = |pos: usize| input[..pos].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
        let indent = |from: usize| -> usize {
            input[from..].iter().take_while(|c| **c == ' ' || **c == '\t').map(|&c| if c == '\t' { 4 } else { 1 }).sum()
        };
        let close_line = line_start(close.start);
        if input[close_line..close.start].iter().any(|c| !c.is_whitespace()) {
            return true;
        }
        indent(line_start(open.start)) == indent(close_line)
    }

    /// The `{` that starts a block after `after` (e.g. "the `if` condition").
    fn block_start(&mut self, after: &str) -> PResult<Span> {
        let span = self.cur_span;
        if self.cur_token == Token::LBrace {
            self.advance();
            return Ok(span);
        }
        // Python: `if x > 0:` and the lines indented under it
        if self.cur_token == Token::Colon {
            return Ok(self.indented_start());
        }
        let error = self.unexpected_labelled(&format!("`{{` after {after}"), "expected `{`");
        if self.at_keyword("else") {
            // `x = a if cond else b` (Python) reads as `x = a` and then an `if` statement
            return Err(error.help("for a value that depends on a condition, use `cond ? a : b` (Python's `a if cond else b` isn't supported)"));
        }
        Err(match self.cur_token {
            Token::Assign => error.help("to compare two values, use `==`"),
            _ => error.help("a block needs braces, even for one statement: `if x > 0 { ... }`"),
        })
    }

    // ---------------------------------------------------------------- statements

    /// A statement; what a `match` used as a value in it needs done first comes before it.
    fn parse_statement(&mut self) -> PResult<Vec<IRNode>> {
        let outer = std::mem::take(&mut self.hoisted);
        let outer_want = std::mem::take(&mut self.want_value);
        let start = self.cur_span;
        let loops = matches!(&self.cur_token, Token::Identifier(w) if matches!(w.as_str(), "while" | "for" | "loop" | "do"));
        let nodes = self.statement();
        self.want_value = outer_want;
        let mut before = std::mem::replace(&mut self.hoisted, outer);
        let mut nodes = nodes?;
        if !nodes.is_empty() && !self.is_runtime {
            nodes.insert(0, self.place_marker(start));
        }
        if before.is_empty() {
            return Ok(nodes);
        }
        // (a variable only declared, C#'s `while (q.TryDequeue(out int x))`, may be before the loop)
        if loops && !before.iter().all(|node| matches!(node, IRNode::VarDecl(_))) {
            return Err(Diagnostic::error("a `match` or `if` whose cases are blocks can't be in a loop's header")
                .label(start, "this loop's header is worked out each time around")
                .help("give each case a single expression, or work the value out inside the loop"));
        }
        before.append(&mut nodes);
        Ok(before)
    }

    /// Where the statement starting at `start` is written, as a statement of its own before it:
    /// `lower` reads it (and leaves it out), to say where a null pointer was used.
    fn place_marker(&self, start: Span) -> IRNode {
        IRNode::Eval(Expr::At { expr: Part::new(int(0)), at: self.location(start.start).into() })
    }

    fn statement(&mut self) -> PResult<Vec<IRNode>> {
        let last = std::mem::take(&mut self.last);
        // (nothing is piped across statements: a statement that failed leaves none of it behind)
        self.pipes.clear();
        self.pipe_first = None;
        self.pipe_bare = None;
        self.piped_print = None;
        // C's `int (*f)(int, int) = add;`: a variable that holds a function
        if self.current_func.is_some() && self.at_c_function_pointer() {
            let (name, span, ty, at) = self.c_function_pointer()?;
            let (local, init) = self.declarator(name.to_string(), span, Some((ty, at)), Mutability::default())?;
            self.optional_semicolon();
            let mut nodes = vec![IRNode::VarDecl(vec![local])];
            nodes.extend(init);
            return Ok(nodes);
        }
        // a function written inside this one: a variable that holds it
        if self.at_keyword("fn") && self.current_func.is_some() && matches!(self.peek(), Token::Identifier(_)) && *self.peek_nth(1) == Token::LParen {
            return self.nested_function();
        }
        let java_label = matches!(&self.cur_token, Token::Identifier(id) if !KEYWORDS.contains(&id.as_str())) && *self.peek() == Token::Colon;
        match &self.cur_token {
            Token::SemiColon => {
                self.advance(); // an empty statement
                return Ok(Vec::new());
            }
            Token::Label(_) => return self.parse_labelled(),
            Token::Identifier(_) if java_label => return self.parse_labelled(),
            _ => {}
        }
        if self.at_let_else() {
            return self.parse_let_else(); // `let Some(x) = opt else { return; };`, `guard let x = opt else { ... }`
        }
        // C++'s `std::thread t(f, x);`
        if self.at_cpp_thread() && matches!(self.peek_nth(2), Token::Identifier(_)) {
            return self.parse_cpp_thread();
        }
        // C11's `_Atomic int n = 0;` (and C++'s `std::atomic<int> n{0};`, see `preprocess`)
        if self.at_keyword("_Atomic") && self.lookup("_Atomic").is_none() {
            let start = self.cur_span;
            self.advance();
            let nodes = self.parse_declaration()?;
            self.mark_atomic(&nodes, start)?;
            return Ok(nodes);
        }
        // `a, b = t`, `(a, b) = t`, `auto [a, b] = t`: a tuple's values given out
        if self.current_func.is_some()
            && let Some(nodes) = self.unpacking()?
        {
            self.optional_semicolon();
            return Ok(nodes);
        }
        if self.at_declaration_start() {
            return self.parse_declaration(); // `let x = 1;`, `int x = 1;`, `const x = 1;`, ...
        }
        // Go's `x := 1` and `v, ok := <-ch`
        if self.current_func.is_some() && self.at_short_declaration() {
            let nodes = self.parse_short_declaration()?;
            self.optional_semicolon();
            return Ok(nodes);
        }
        // Go's `select { case v := <-ch: ... }`
        if self.at_keyword("select") && self.lookup("select").is_none() && *self.peek() == Token::LBrace {
            return self.parse_select();
        }
        let word = match &self.cur_token {
            Token::Identifier(id) => id.clone(),
            _ => String::new().into(),
        };
        if self.at_match() {
            self.last = last;
            return self.parse_match(); // `match x { ... }`, `switch (x) { ... }`, `when (x) { ... }`
        }
        if self.at_keyword("if") && self.let_follows() {
            self.last = last;
            return self.parse_if_let(); // `if let Some(x) = opt { ... }`
        }
        if self.at_keyword("while") && self.let_follows() {
            return self.parse_while_let(None); // `while let Some(x) = next() { ... }`
        }
        match word.as_str() {
            "print" => Ok(vec![self.parse_print()?]),
            // Python's `pass`: nothing
            "pass" if self.lookup("pass").is_none() => {
                self.advance();
                self.optional_semicolon();
                Ok(Vec::new())
            }
            // Python's `del m[k]` (and `del xs[i]`): the key taken out of the map, the value out of
            // the list (`__delitem__`, see `maps.sf` and `lists.sf`)
            "del" if self.lookup("del").is_none() && matches!(self.peek(), Token::Identifier(_) | Token::LParen) => {
                let at = self.cur_span;
                self.advance();
                let target = self.parse_logic()?;
                self.optional_semicolon();
                let mut inner = &target;
                while let Expr::At { expr, .. } = inner {
                    inner = expr;
                }
                match inner {
                    Expr::Unary { op: Token::Star, expr } if matches!(&**expr, Expr::Binary { op: Token::Plus, right, .. } if matches!(&**right, Expr::Bounds { .. })) => {
                        let Expr::Binary { left, right, .. } = &**expr else { unreachable!() };
                        let Expr::Bounds { index, .. } = &**right else { unreachable!() };
                        let call = Expr::Method { receiver: left.clone(), method: ("__delitem__").into(), args: vec![(**index).clone()].into() };
                        Ok(vec![IRNode::Eval(call)])
                    }
                    _ => Err(Diagnostic::error("`del` takes out a map's key or a list's value").label(Span::new(at.start, self.prev_end), "not `m[key]` or `xs[i]`").help("write `del m[key]`")),
                }
            }
            // C++'s `delete p;` (also `delete[] p;`)
            "delete" if self.lookup("delete").is_none() && matches!(self.peek(), Token::Identifier(_) | Token::LBracket | Token::Star | Token::LParen) => {
                Ok(vec![self.parse_delete()?])
            }
            "if" => {
                self.last = last;
                self.parse_if()
            }
            // Go's `go f(x)`: the call on a new thread (see `threads.sf`)
            "go" if self.lookup("go").is_none() && self.current_func.is_some() && matches!(self.peek(), Token::Identifier(_)) => self.parse_go(),
            // Python's `with lock:`
            "with" if self.lookup("with").is_none() && self.current_func.is_some() && !matches!(self.peek(), Token::Assign | Token::Dot | Token::LParen) => self.parse_with(),
            // Go's `defer f(x)`, Swift's and Zig's `defer { ... }`
            "defer" if self.lookup("defer").is_none() && self.current_func.is_some() && !matches!(self.peek(), Token::Assign | Token::Dot | Token::LParen) => self.parse_defer(),
            "return" => Ok(vec![self.parse_return()?]),
            "while" | "for" | "loop" | "do" => self.parse_loop(None),
            // C#'s `foreach (var x in xs)`
            "foreach" if self.lookup("foreach").is_none() && *self.peek() == Token::LParen => self.parse_loop(None),
            "break" | "continue" => Ok(vec![self.parse_break()?]),
            "else" => Err(Diagnostic::error("`else` without an `if`").label(self.cur_span, "this `else` doesn't follow an `if` block")),
            _ => {
                let start = self.cur_span.start;
                self.want_value = last;
                let node = self.parse_simple();
                self.want_value = false;
                let node = node?;
                if let Some(value) = self.block_value.take() {
                    return self.last_value(value, Span::new(start, self.prev_end));
                }
                self.optional_semicolon();
                Ok(vec![node])
            }
        }
    }

    /// Whether C++'s `std::thread` starts here.
    fn at_cpp_thread(&mut self) -> bool {
        self.at_keyword("std") && self.lookup("std").is_none() && *self.peek() == Token::ColonColon && matches!(self.peek_nth(1), Token::Identifier(w) if w == "thread")
    }

    /// C++'s `std::thread t(f, x);` (or `{f, x}`): variable `t`, holding a thread that runs `f(x)`.
    fn parse_cpp_thread(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `std`
        self.advance(); // `::`
        self.advance(); // `thread`
        let Token::Identifier(name) = self.cur_token.clone() else { return Err(self.unexpected("the thread's name")) };
        let span = self.cur_span;
        self.advance();
        let thread = self.cpp_thread_value()?;
        self.optional_semicolon();
        let var = self.declare(&name, span);
        self.vars.insert(var.as_str().into(), VarInfo { source: name, declared: Declared::No, readonly: None, span });
        Ok(vec![IRNode::VarDecl(vec![local(&var, None)]), assign(&var, thread)])
    }

    /// What follows C++'s `std::thread`: `(f, x)` or `{f, x}`, a thread that runs `f(x)`, started
    /// now (its values worked out first, as C++ copies them: see `thread_work`).
    fn cpp_thread_value(&mut self) -> PResult<Expr> {
        let open = self.cur_span;
        let close = match self.cur_token {
            Token::LParen => Token::RParen,
            Token::LBrace => Token::RBrace,
            _ => return Err(self.unexpected("`(`")),
        };
        self.advance();
        let mut values = Vec::new();
        while self.cur_token != close && self.cur_token != Token::EOF {
            values.push(self.nested(Self::parse_logic)?);
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect(close, "the end of the thread's values")?;
        if values.is_empty() {
            return Err(Diagnostic::error("a thread needs a function to run").label(open, "nothing given here").help("for example `std::thread t(work, 5);`"));
        }
        let callee = values.remove(0);
        let call = self.call_of(callee, values);
        let work = self.thread_work(call);
        Ok(Expr::Call { name: ("thread_spawn_void").into(), args: vec![work] })
    }

    /// Whether Python's `threading.Thread(` starts here (or `Thread(target=`, after `from
    /// threading import Thread`).
    fn at_python_thread(&mut self) -> bool {
        let dotted = self.at_keyword("threading")
            && self.lookup("threading").is_none()
            && *self.peek() == Token::Dot
            && matches!(self.peek_nth(1), Token::Identifier(w) if w == "Thread")
            && *self.peek_nth(2) == Token::LParen;
        let bare = self.at_keyword("Thread") && *self.peek() == Token::LParen && matches!(self.peek_nth(1), Token::Identifier(w) if w == "target") && *self.peek_nth(2) == Token::Assign;
        dotted || bare
    }

    /// Python's `threading.Thread(target=f, args=(x,))`: a thread that will run `f(x)` once it's
    /// started (`t.start()`); its values are worked out now, as Python does.
    fn python_thread(&mut self) -> PResult<Expr> {
        let start = self.cur_span;
        if self.at_keyword("threading") {
            self.advance(); // `threading`
            self.advance(); // `.`
        }
        self.advance(); // `Thread`
        self.expect(Token::LParen, "`(`")?;
        let mut target = None;
        let mut given = Vec::new();
        while self.cur_token != Token::RParen && self.cur_token != Token::EOF {
            let Token::Identifier(key) = self.cur_token.clone() else { return Err(self.unexpected("`target=`")) };
            let key_span = self.cur_span;
            self.advance();
            self.expect(Token::Assign, "`=`")?;
            match key.as_str() {
                "target" => target = Some(self.nested(Self::parse_logic)?),
                "args" => given = self.python_values()?,
                // (what it's called, and whether the program waits for it: Surf's programs end with `main`)
                "name" | "daemon" => {
                    self.nested(Self::parse_logic)?;
                }
                _ => {
                    return Err(Diagnostic::error(format!("a thread doesn't take `{key}`"))
                        .label(key_span, "not one of `target`, `args`, `name`, `daemon`")
                        .help("give the values in `args=(...)`"));
                }
            }
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect(Token::RParen, "`)`")?;
        let Some(target) = target else {
            return Err(Diagnostic::error("a thread needs a function to run")
                .label(Span::new(start.start, self.prev_end), "no `target=` here")
                .help("for example `threading.Thread(target=work, args=(5,))`"));
        };
        let call = self.call_of(target, given);
        let work = self.thread_work(call);
        Ok(Expr::Call { name: ("__sf_thread_made").into(), args: vec![work] })
    }

    /// Python's values in `(a, b)`, `(a,)` or `[a, b]`.
    fn python_values(&mut self) -> PResult<Vec<Expr>> {
        let close = match self.cur_token {
            Token::LParen => Token::RParen,
            Token::LBracket => Token::RBracket,
            _ => return Ok(vec![self.nested(Self::parse_logic)?]),
        };
        self.advance();
        let mut values = Vec::new();
        while self.cur_token != close && self.cur_token != Token::EOF {
            values.push(self.nested(Self::parse_logic)?);
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect(close, "the end of the values")?;
        Ok(values)
    }

    /// A call of `callee` (a function's name, or a function as a value: a lambda, a variable
    /// holding one) with `args`.
    fn call_of(&mut self, callee: Expr, args: Vec<Expr>) -> Expr {
        match callee {
            Expr::Call { name, args: named } if name == structs::FUNCTION && matches!(named.first(), Some(Expr::Literal(Literal::String(_)))) => {
                let Some(Expr::Literal(Literal::String(function))) = named.into_iter().next() else { unreachable!("checked above") };
                Expr::Call { name: function, args }
            }
            other => Expr::Method { receiver: Part::new(other), method: structs::CALL_VALUE.into(), args: args.into() },
        }
    }

    /// Python's `with x:` (and `with x as name:`): `x.__enter__()` (given to `name`), the block,
    /// and `x.__exit__()` where the block ends, however it ends (see `parse_defer`). A `Lock`
    /// takes and lets go of the lock so.
    fn parse_with(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `with`
        let value = self.nested(Self::parse_logic)?;
        let named = if self.at_keyword("as") {
            self.advance();
            let Token::Identifier(name) = self.cur_token.clone() else { return Err(self.unexpected("a name")) };
            let span = self.cur_span;
            self.advance();
            Some((name, span))
        } else {
            None
        };
        let open = self.block_start("`with`")?;
        let held = self.hidden("with");
        let mut nodes = vec![IRNode::VarDecl(vec![local(&held, None)]), assign(&held, value)];
        let method = |name: &str| Expr::Method { receiver: Part::new(Expr::Variable(held.as_str().into())), method: name.into(), args: Vec::new().into() };
        self.push_scope();
        let mut inner = Vec::new();
        match named {
            Some((name, span)) => {
                let var = self.declare(&name, span);
                self.vars.insert(var.as_str().into(), VarInfo { source: name, declared: Declared::No, readonly: None, span });
                inner.push(IRNode::VarDecl(vec![local(&var, None)]));
                inner.push(assign(&var, method("__enter__")));
            }
            None => inner.push(IRNode::Eval(method("__enter__"))),
        }
        inner.push(deferred(vec![IRNode::Eval(method("__exit__"))]));
        let body = self.parse_block_in_scope(open);
        self.pop_scope(self.prev_end);
        inner.extend(body?);
        // (a block of its own, which the `__exit__` ends)
        nodes.push(IRNode::If { cond: int(1), then_branch: inner, else_branch: None });
        Ok(nodes)
    }

    /// Go's `go f(x)`: `f(x)` on a new thread that nothing waits for, its values (and `f`)
    /// worked out first (see `thread_work`).
    fn parse_go(&mut self) -> PResult<Vec<IRNode>> {
        let start = self.cur_span;
        self.advance(); // `go`
        let call = self.parse_logic()?;
        // (a call made for what it does: what it gives isn't used)
        if matches!(call, Expr::Call { .. })
            && let Some(made) = self.calls.last_mut()
        {
            made.used = false;
        }
        if !matches!(call, Expr::Call { .. } | Expr::Method { .. }) {
            return Err(Diagnostic::error("`go` starts a call on a new thread")
                .label(Span::new(start.start, self.prev_end), "this isn't a call")
                .help("for example `go work(i)` or `go func() { ... }()`"));
        }
        self.optional_semicolon();
        let work = self.thread_work(call);
        Ok(vec![IRNode::Call { name: ("__sf_go").into(), args: vec![work] }])
    }

    /// `defer`: what runs where the block it's written in ends, however it ends (its last
    /// statement, `return`, `break`, `continue`), the last `defer` first. Swift's and Zig's
    /// `defer { ... }`, and Go's `defer f(x)`, whose values (`x`) are worked out here, when the
    /// `defer` is reached, and the call made at the end. (Go waits for the function's end: the
    /// same thing for a `defer` in a function's own block, where Go's are written.)
    fn parse_defer(&mut self) -> PResult<Vec<IRNode>> {
        let start = self.cur_span;
        self.advance(); // `defer`
        if self.cur_token == Token::LBrace {
            let open = self.cur_span;
            self.advance();
            let body = self.parse_block(open)?;
            return Ok(vec![deferred(body)]);
        }
        // (each value worked out now, into a variable of its own)
        let mut nodes = Vec::new();
        let mut now = |parser: &mut Self, arg: Expr| -> Expr {
            if matches!(arg, Expr::Literal(_) | Expr::Sizeof(_)) {
                return arg;
            }
            let v = parser.hidden("deferred");
            nodes.push(IRNode::VarDecl(vec![local(&v, None)]));
            nodes.push(assign(&v, arg));
            Expr::Variable(v.into())
        };
        // `defer print(x)`
        if self.at_keyword("print") {
            let IRNode::Print { args, newline } = self.parse_print()? else { unreachable!("a print") };
            let args = args.into_iter().map(|a| match a {
                PrintArg::Expr(e) => PrintArg::Expr(now(self, e)),
                other => other,
            }).collect();
            nodes.push(deferred(vec![IRNode::Print { args, newline }]));
            return Ok(nodes);
        }
        let call_start = self.cur_span.start;
        let e = self.parse_logic()?;
        let span = Span::new(call_start, self.prev_end);
        let args = match &e {
            Expr::Call { args, .. } => args.clone(),
            Expr::Method { args, .. } => args.to_vec(),
            _ => {
                return Err(Diagnostic::error("`defer` puts off a call or a block")
                    .label(Span::new(start.start, self.prev_end), "this isn't a call")
                    .help("write the call, `defer f(x)`, or a block, `defer { ... }`"));
            }
        };
        let kept: Vec<Expr> = args.into_iter().map(|arg| now(self, arg)).collect();
        let e = match e {
            Expr::Call { name, .. } => Expr::Call { name, args: kept },
            Expr::Method { receiver, method, .. } => Expr::Method { receiver, method, args: kept.into() },
            other => other,
        };
        let call = self.parse_simple_from(e, span)?;
        self.optional_semicolon();
        nodes.push(deferred(vec![call]));
        Ok(nodes)
    }

    /// An assignment (`x = 1`, `x += 1`, `*p = 1`, `a[i] = 1`), an increment (`i++`, `--i`) or a
    /// call, without a `;` after it.
    fn parse_simple(&mut self) -> PResult<IRNode> {
        if matches!(self.cur_token, Token::PlusPlus | Token::MinusMinus) {
            // ++x, --x
            let op_span = self.cur_span;
            let op = if self.cur_token == Token::PlusPlus { Token::Plus } else { Token::Minus };
            self.advance();
            let start = self.cur_span.start;
            let target = self.parse_factor()?;
            let target_span = Span::new(start, self.prev_end);
            self.check_assignable(&target, target_span, op_span)?;
            return Ok(self.assignment(target, target_span, Some((op, op_span)), int(1), op_span));
        }
        let start = self.cur_span.start;
        let outer = std::mem::replace(&mut self.simple_target, true);
        let target = self.parse_logic();
        self.simple_target = outer;
        let target = target?;
        // `x |> double |> print`: the statement is the `print`
        if let Some(print) = self.piped_print.take() {
            return match target {
                Expr::Call { ref name, .. } if name == PIPED_PRINT => Ok(print),
                _ => Err(Diagnostic::error("`print` ends a pipe")
                    .label(Span::new(start, self.prev_end), "the printed value is used here")
                    .help("`print` gives no value: put it last, or print the whole expression with `print(...)`")),
            };
        }
        self.parse_simple_from(target, Span::new(start, self.prev_end))
    }

    /// The rest of a simple statement whose first expression, `target`, has been read.
    fn parse_simple_from(&mut self, target: Expr, target_span: Span) -> PResult<IRNode> {
        // the last line of a block that's a value: the value
        if self.want_value && (self.cur_token == Token::RBrace || (self.in_arm && self.cur_token == Token::Comma)) {
            self.block_value = Some(target);
            return Ok(IRNode::Eval(int(0)));
        }
        // an optional given a new value is the optional again (not what a condition said it holds)
        let target = match target {
            Expr::Field { base, field } if field == structs::VALUE && matches!(*base, Expr::Variable(_)) && !matches!(self.cur_token, Token::SemiColon | Token::RBrace) => {
                if let Expr::Variable(v) = &*base {
                    self.narrowed.retain(|n| n != v);
                }
                base.take()
            }
            other => other,
        };
        let op_span = self.cur_span;
        // Go's `ch <- v`: `v` sent on channel `ch`
        if self.cur_token == Token::ChanArrow {
            self.advance();
            let start = self.cur_span.start;
            let value = self.nested(Self::parse_logic)?;
            let value_span = Span::new(start, self.prev_end);
            let send = self.channel_call(target, target_span, "send", vec![(value, value_span)], Span::new(target_span.start, self.prev_end));
            return Ok(IRNode::Eval(send));
        }
        // `x div= 2`: the `=` is skipped below, like `+=`
        let div_assign = self.at_keyword("div") && *self.peek() == Token::Assign;
        if div_assign {
            self.advance();
        }
        let operator = match self.cur_token {
            _ if div_assign => Some(Token::IntDiv),
            Token::Assign => None,
            Token::PlusAssign => Some(Token::Plus),
            Token::MinusAssign => Some(Token::Minus),
            Token::StarAssign => Some(Token::Star),
            Token::SlashAssign => Some(Token::Slash),
            Token::PercentAssign => Some(Token::Percent),
            Token::IntDivAssign => Some(Token::IntDiv),
            Token::AmpersandAssign => Some(Token::Ampersand),
            Token::PipeAssign => Some(Token::Pipe),
            Token::CaretAssign => Some(Token::Caret),
            Token::ShlAssign => Some(Token::Shl),
            Token::ShrAssign => Some(Token::Shr),
            Token::PlusPlus | Token::MinusMinus => {
                // x++, x--. In C `*p++` moves the pointer (it's `*(p++)`); make the meaning explicit
                if matches!(target, Expr::Unary { op: Token::Star, .. }) && self.lexer.input.get(target_span.start) == Some(&'*') {
                    let op = self.cur_token.symbol();
                    let pointer: String = self.lexer.input[target_span.start + 1..target_span.end].iter().collect();
                    return Err(Diagnostic::error(format!("`*{pointer}{op}` is ambiguous"))
                        .label(Span::new(target_span.start, op_span.end), "change the value, or move the pointer?")
                        .help(format!("write `(*{pointer}){op}` to change the value it points to, or `{pointer}{op}` to move the pointer")));
                }
                self.check_assignable(&target, target_span, op_span)?;
                let op = if self.cur_token == Token::PlusPlus { Token::Plus } else { Token::Minus };
                self.advance();
                return Ok(self.assignment(target, target_span, Some((op, op_span)), int(1), op_span));
            }
            _ => {
                return match target {
                    // C's `printf` with a float in its format: printed by Surf (as `print` does,
                    // without its line's end), so that every system shows a float the same way
                    // (C libraries differ: Windows' writes `1e-015` and rounds halves its own way)
                    Expr::Call { name, args }
                        if name == "printf"
                            && self.lookup("printf").is_none()
                            && !self.defined("printf")
                            && matches!(args.first(), Some(Expr::Literal(Literal::String(f))) if float_format(f)) =>
                    {
                        if let Some(call) = self.calls.last_mut() {
                            call.used = false;
                        }
                        let mut printed = args.into_iter();
                        let Some(Expr::Literal(format)) = printed.next() else { unreachable!("checked above") };
                        let mut values = vec![PrintArg::Literal(format)];
                        values.extend(printed.map(PrintArg::Expr));
                        Ok(IRNode::Print { args: values, newline: false })
                    }
                    Expr::Call { name, args } => {
                        if let Some(call) = self.calls.last_mut() {
                            call.used = false; // a statement of its own
                        }
                        Ok(IRNode::Call { name, args })
                    }
                    Expr::Method { .. } => Ok(IRNode::Eval(target)),
                    // (one that keeps where it's written: `v.store(a, i)`)
                    Expr::At { ref expr, .. } if matches!(**expr, Expr::Method { .. }) => Ok(IRNode::Eval(target)),
                    // `make() |> show(_, _);`: a call with a piped value kept for it
                    Expr::Bind { ref body, .. } if matches!(**body, Expr::Call { .. } | Expr::Method { .. } | Expr::Bind { .. }) => {
                        if let Some(call) = self.calls.last_mut() {
                            call.used = false;
                        }
                        Ok(IRNode::Eval(target))
                    }
                    _ if matches!(self.cur_token, Token::SemiColon | Token::RBrace | Token::EOF) => Err(unused_value(target_span)),
                    _ => Err(self.unexpected("`=`")),
                };
            }
        };
        self.check_assignable(&target, target_span, op_span)?;
        self.advance(); // the `=` or `+=`, ...
        let start = self.cur_span.start;
        // (values in braces given to a variable that isn't a struct's: a set's)
        if self.cur_token == Token::LBrace
            && let Expr::Variable(var) = &target
        {
            self.set_wanted = match self.vars.get(var).map(|info| &info.declared) {
                Some(Declared::Type(Type::Cell(inner), _)) if matches!(&**inner, Type::Struct(s) if s.starts_with("Set<")) => Some(true),
                Some(Declared::Type(..)) => None,
                _ => Some(false),
            };
        }
        let value = self.parse_logic();
        self.set_wanted = None;
        let value = value?;
        let value_span = Span::new(start, self.prev_end);
        Ok(self.assignment(target, target_span, operator.map(|op| (op, op_span)), value, value_span))
    }

    /// Whether `name` alone is a field of the struct whose method is being read (see `bare_field`).
    fn names_field(&self, name: &str) -> bool {
        self.method.as_ref().is_some_and(|m| {
            !m.in_trait
                && self.self_var.is_some()
                && !self.scopes.iter().any(|s| s.vars.contains_key(name))
                && self.class_members.get(&m.owner).is_some_and(|c| c.fields.contains(name))
        })
    }

    /// `value` (written at `span`) goes into a place that holds it from now on (see `Flow::Move`).
    fn moving(&mut self, value: &Expr, span: Span, into: Into) {
        if matches!(value, Expr::Variable(_) | Expr::Field { .. } | Expr::Unary { op: Token::Star, .. }) {
            self.flows.push(Flow::Move(Box::new(Moved { value: value.clone(), span, into })));
        }
    }

    /// `target op= value` (or `target = value` without `op`) as IR, with its type checks.
    fn assignment(&mut self, target: Expr, target_span: Span, operator: Option<(Token, Span)>, value: Expr, value_span: Span) -> IRNode {
        // a variable assigned isn't used: it's given a new value (after the value is worked out)
        if let Expr::Variable(name) = &target
            && let Some(i) = self.flows.latest().iter().rposition(|f| matches!(f, Flow::Use { var, span } if var == name && *span == target_span))
        {
            self.flows.latest().remove(i);
        }
        if operator.is_none() {
            let into = match &target {
                Expr::Variable(name) => Into::Var(name.to_string()),
                _ => Into::Other,
            };
            self.moving(&value, value_span, into);
        }
        if let Expr::Variable(name) = &target {
            if operator.is_some() {
                self.flows.push(Flow::Use { var: name.to_string(), span: target_span });
            }
            self.flows.push(Flow::Assign(name.to_string()));
            // (a lambda changing a variable of the function around it: see `races`)
            if let Some(func) = self.current_func.clone().filter(|f| f.starts_with("__sf_lambda"))
                && !name.starts_with(&format!("{func}_"))
                && !name.starts_with(GLOBAL_PREFIX)
            {
                self.lambda_writes.push((func, name.to_string(), target_span));
            }
        }
        // `self.x = ...` in a constructor makes field `x` if the struct doesn't declare it (Python)
        if let (Some(m), Some(me), Expr::Field { base, field }) = (&self.method, &self.self_var, &target)
            && m.method == structs::CONSTRUCTOR
            && !m.in_trait
            && matches!(&**base, Expr::Variable(v) if v == me)
        {
            self.assigned_fields.push((m.owner.clone(), field.to_string(), target_span));
        }
        // `*f() += 1`: the place worked out once, before the statement (Rust's `*m.lock().unwrap() += 1`
        // takes the lock once)
        let target = match (&operator, target) {
            // `m[f()] += 1`, `xs[f()] += 1`: the key (or index) worked out once, before the
            // statement, and the place written as it is (a map's value is found by its key, see
            // `maps::brackets`: its place is no address to keep)
            (Some(_), Expr::Unary { op: Token::Star, expr })
                if matches!(&*expr, Expr::Binary { left, op: Token::Plus, right } if !makes_calls(left) && matches!(&**right, Expr::Bounds { index, .. } if makes_calls(index))) =>
            {
                let Expr::Binary { left, right, .. } = expr.take() else { unreachable!("matched above") };
                let Expr::Bounds { index, at } = right.take() else { unreachable!("matched above") };
                let kept = self.hidden("key");
                self.hoisted.push(IRNode::VarDecl(vec![local(&kept, None)]));
                self.hoisted.push(assign(&kept, index.take()));
                let right = Part::new(Expr::Bounds { index: Part::new(Expr::Variable(kept.into())), at });
                Expr::Unary { op: Token::Star, expr: Part::new(Expr::Binary { left, op: Token::Plus, right }) }
            }
            (Some(_), Expr::Unary { op: Token::Star, expr }) if makes_calls(&expr) => {
                let kept = self.hidden("place");
                self.hoisted.push(IRNode::VarDecl(vec![local(&kept, None)]));
                self.hoisted.push(assign(&kept, expr.take()));
                Expr::Unary { op: Token::Star, expr: Part::new(Expr::Variable(kept.into())) }
            }
            (_, target) => target,
        };
        let value = match operator {
            None => value,
            Some((op, op_span)) => {
                self.checks.push(Check::Operator { op: op.clone(), left: (Part::new(target.clone()), target_span), right: (Part::new(value.clone()), value_span) });
                self.binary(target.clone(), op, value, op_span)
            }
        };
        match target {
            Expr::Variable(name) => {
                self.checks.push(Check::IntoVar { var: name.to_string(), value: value.clone(), span: value_span });
                IRNode::Assign { name, value }
            }
            _ => {
                self.checks.push(Check::IntoPlace { place: target.clone(), value: Part::new(value.clone()), span: value_span });
                IRNode::Store { dst: target, value }
            }
        }
    }

    /// Only variables, `*pointer` and `a[i]` can be assigned, and not `for ... in` loop variables.
    fn check_assignable(&self, target: &Expr, span: Span, op_span: Span) -> PResult<()> {
        match target {
            Expr::Variable(name) => match self.loop_vars.get(name) {
                Some((source, declared)) => Err(Diagnostic::error(format!("can't assign to `{source}`, the variable of a `for ... in` loop"))
                    .label(Span::new(span.start.min(op_span.start), span.end.max(op_span.end)), "assigned here")
                    .secondary(*declared, "the loop sets it each time round")
                    .help(format!("to change `{source}` yourself, use a C-style loop: `for (let {source} = 0; {source} < n; {source}++) {{ ... }}`"))),
                None => match self.vars.get(name) {
                    Some(VarInfo { source, readonly: Some((at, word)), .. }) => {
                        let func = self.current_func.as_ref().and_then(|f| self.function_info.get(f));
                        let help = if func.is_some_and(|f| f.params.contains(name)) {
                            format!("to change `{source}`, remove the `{word}` from the parameter")
                        } else {
                            format!("to change `{source}`, declare it as a variable: `let {source} = ...;` (or `mut {source} = ...;`)")
                        };
                        Err(Diagnostic::error(format!("can't assign to `{source}`: it's read-only"))
                            .label(Span::new(span.start.min(op_span.start), span.end.max(op_span.end)), "assigned here")
                            .secondary(*at, format!("`{source}` is read-only because of this `{word}`"))
                            .help(help))
                    }
                    _ => Ok(()),
                },
            },
            Expr::Unary { op: Token::Star, expr: through } | Expr::Field { base: through, .. } => {
                // through a pointer declared `const T *p` (C): what it points to is read-only
                let mut root = &**through;
                while let Expr::Binary { left: inner, .. } | Expr::Cast { expr: inner, .. } | Expr::Field { base: inner, .. } | Expr::Bounds { index: inner, .. } = root {
                    root = inner;
                }
                match root {
                    Expr::Variable(name) if self.const_pointees.contains_key(name) => {
                        let source = self.vars.get(name).map_or(name.as_str(), |v| v.source.as_str());
                        Err(Diagnostic::error(format!("can't write through `{source}`: it points to read-only values"))
                            .label(Span::new(span.start.min(op_span.start), span.end.max(op_span.end)), "written here")
                            .secondary(self.const_pointees[name], format!("what `{source}` points to is read-only because of this `const`"))
                            .help(format!("to write through `{source}`, remove the `const` where it's declared")))
                    }
                    _ => Ok(()),
                }
            }
            // (numpy's `m[i, j] = x`, `m[:, 1] = x`, and a part `v[1:3] = x`: see `matrices`)
            Expr::Method { method, .. } if method == super::matrices::INDEX || method == "slice" => Ok(()),
            _ => Err(Diagnostic::error("can't assign to this expression")
                .label(span, "not a variable or a place in memory")
                .help("assign to a variable (`x = ...`), through a pointer (`*p = ...`), to an element (`a[i] = ...`) or to a field (`p.x = ...`)")),
        }
    }

    /// A declaration: keywords saying whether its variables can change, then either a C type and
    /// its variables (`int x = 1, *p;`) or variables with optional types (`x: int = 1`,
    /// `x as Integer = 1`). The keywords, alone or together:
    ///
    /// - `let` (Rust, JavaScript), `dim` (Visual Basic), `mut` (Rust's `let mut`): variables, which
    ///   can change (as every variable can, unless declared read-only)
    /// - `const` (C, JavaScript, Rust), `imut`, `enum` (D): read-only
    ///
    /// A C type alone starts a declaration too: `int x = 1;`, `auto x = ...;` (C++).
    fn parse_declaration(&mut self) -> PResult<Vec<IRNode>> {
        let mut how = Mutability::default();
        let mut visual_basic = false;
        let mut is_static = None;
        let mut seen: Vec<(Name, Span)> = Vec::new();
        while let Token::Identifier(word) = &self.cur_token {
            if !DECLARATION_KEYWORDS.contains(&word.as_str()) {
                break;
            }
            let (word, span) = (word.clone(), self.cur_span);
            if let Some((_, first)) = seen.iter().find(|(w, _)| *w == word) {
                return Err(Diagnostic::error(format!("`{word}` is written twice")).label(span, "again").secondary(*first, "first here"));
            }
            match word.as_str() {
                "const" | "imut" | "enum" => how.readonly = Some((span, word.clone())),
                "mut" => how.mutable = Some(span),
                "dim" | "Dim" => visual_basic = true,
                "static" => is_static = Some(span),
                _ => {} // `let`
            }
            seen.push((word, span));
            self.advance();
        }
        if let Some(at) = is_static {
            if !self.at_top_level {
                return Err(Diagnostic::error("`static` variables inside functions aren't supported yet")
                    .label(at, "a `static` local")
                    .help("declare it outside every function: a global keeps its value between calls"));
            }
            // Rust's `static` is read-only, `static mut` isn't
            if how.mutable.is_none() && how.readonly.is_none() {
                how.readonly = Some((at, ("static").into()));
            }
        }
        if let Some(error) = how.conflict() {
            return Err(error);
        }
        // Rust's `let (a, b) = t;`, C#'s `var (a, b) = t;`: a tuple's values given out
        if !seen.is_empty() && self.cur_token == Token::LParen && self.current_func.is_some() {
            let names = self.unpack_names()?;
            let nodes = self.unpacked(names, true, how.readonly.clone())?;
            self.optional_semicolon();
            return Ok(nodes);
        }
        let enum_type = matches!(&how.readonly, Some((_, word)) if word == "enum")
            && matches!(self.cur_token, Token::Identifier(_))
            && *self.peek() == Token::LBrace;
        if enum_type {
            return Err(Diagnostic::error("enum types aren't supported yet")
                .label(self.cur_span, "an enum type")
                .help("for a named constant, write `enum x = 5;` (or `const x = 5;`)"));
        }
        let c_base = if self.at_c_declaration() { Some(self.c_base_type()?) } else { None };
        self.go_var = seen.iter().any(|(w, _)| w == "var");
        let parsed = self.declarators(c_base, how, visual_basic);
        self.go_var = false;
        parsed
    }

    /// Whether a declaration starts here: a declaration keyword or a C type.
    fn at_declaration_start(&mut self) -> bool {
        matches!(&self.cur_token, Token::Identifier(word) if DECLARATION_KEYWORDS.contains(&word.as_str())) || self.at_c_declaration()
    }

    /// Whether a C-style declaration starts here: a type name and then a name or `*` (`int x`,
    /// `int *p`, `auto x`), unless the type name is a variable here.
    fn at_c_declaration(&mut self) -> bool {
        // (C#'s `(int, string) t`)
        if self.cur_token == Token::LParen {
            return self.long_type_ahead().is_some_and(|n| matches!(self.peek_nth(n - 1), Token::Identifier(name) if !KEYWORDS.contains(&name.as_str())));
        }
        let Token::Identifier(word) = self.cur_token.clone() else { return false };
        if self.lookup(&word).is_some() {
            return false;
        }
        // `Option<int> x`, `int? x`: a type written with more than a name, then the variable's
        if let Some(n) = self.long_type_ahead() {
            return matches!(self.peek_nth(n - 1), Token::Identifier(name) if !KEYWORDS.contains(&name.as_str()));
        }
        if !self.at_type_name() {
            return false;
        }
        match self.peek() {
            Token::Star => true,
            Token::Identifier(name) => !KEYWORDS.contains(&name.as_str()),
            _ => false,
        }
    }

    /// `as` (Visual Basic's `Dim x As Integer`, TypeScript's `as const`).
    fn at_as(&self) -> bool {
        self.at_keyword("as") || self.at_keyword("As")
    }

    /// The variables of a declaration, after its keywords and (`c_base`) C type: each a name,
    /// maybe a type and maybe `= value`, separated by `,` and ended by `;` (or, in Visual Basic
    /// style, by the end of the line). As in C, each `*` belongs to the name after it: in
    /// `int* p, q` only `p` is a pointer.
    fn declarators(&mut self, c_base: Option<(Type, Span)>, how: Mutability, visual_basic: bool) -> PResult<Vec<IRNode>> {
        let mut locals = Vec::new();
        let mut init_stmts = Vec::new();
        loop {
            let mut written = None;
            if let Some((base, base_span)) = &c_base {
                let stars_start = self.cur_span.start;
                let mut ty = base.clone();
                while self.cur_token == Token::Star {
                    ty = Type::Pointer(Box::new(ty));
                    self.advance();
                }
                self.pointed(&ty);
                let span = if ty == *base {
                    *base_span
                } else if locals.is_empty() {
                    Span::new(base_span.start, self.prev_end) // `int *` in `int *p`
                } else {
                    Span::new(stars_start, self.prev_end) // `*` in `int a, *p`
                };
                if *base == Type::Auto && ty != Type::Auto {
                    return Err(Diagnostic::error("`auto` can't be part of another type")
                        .label(span, "a pointer to `auto`")
                        .help("leave out the `*`: `auto` takes the type of the value, pointer or not"));
                }
                // C's `const int *p` makes what `p` points to read-only, not `p`
                let pointee = match &how.readonly {
                    Some((at, word)) if ty != *base && word == "const" => Some(*at),
                    _ => None,
                };
                self.pending_pointee = pointee;
                written = Some((ty, span));
            }
            let (source, span) = self.identifier("a variable name")?;
            let mut how = how.clone();
            // Go's `var a, b, c T`: the type after the last name is every name's
            if self.go_var && written.is_none() && self.cur_token == Token::Comma && self.go_shared_type() {
                let mut names = vec![(source, span)];
                while self.cur_token == Token::Comma {
                    self.advance();
                    names.push(self.identifier("a variable name")?);
                }
                let ty = self.parse_type()?;
                for (source, span) in names {
                    let (local, init) = self.declarator(source.to_string(), span, Some(ty.clone()), how.clone())?;
                    locals.push(local);
                    init_stmts.extend(init);
                }
            } else {
                let pointee = self.pending_pointee.take();
                if pointee.is_some() {
                    how.readonly = None;
                }
                // C's `int a[10]`, `int m[3][4]`, `int a[] = {...}`
                if self.cur_token == Token::LBracket
                    && let Some((ty, at)) = written.clone()
                {
                    let ty = self.c_array(ty)?;
                    written = Some((ty, Span::new(at.start, self.prev_end)));
                }
                // Go's `var a [10]int`, `var x int = 5`: the type right after the name
                if self.go_var && written.is_none() && (self.cur_token == Token::LBracket || self.cur_token == Token::Star || self.at_type_name()) {
                    written = Some(self.parse_type()?);
                }
                // `x: int` (Rust, TypeScript), `x as Integer` (Visual Basic), `x: const`
                if self.cur_token == Token::Colon || self.at_as() {
                    self.advance(); // `:` or `as`
                    let (ty, readonly) = self.parse_annotation()?;
                    if let Some((ty, at)) = ty {
                        if let Some((_, first)) = written {
                            self.declare(&source, span);
                            return Err(Diagnostic::error(format!("the type of `{source}` is written twice"))
                                .label(at, "second type")
                                .secondary(first, "first type")
                                .help(format!("write it once: `let {source}: {}` or `{} {source}`", ty.name(), ty.name())));
                        }
                        written = Some((ty, at));
                    }
                    if readonly.is_some() {
                        how.readonly = readonly;
                    }
                }
                let (local, init) = self.declarator(source.to_string(), span, written, how)?;
                if let Some(at) = pointee {
                    self.const_pointees.insert(local.name.clone(), at);
                }
                locals.push(local);
                init_stmts.extend(init);

            }
            match self.cur_token {
                Token::Comma => self.advance(),
                Token::SemiColon => {
                    self.advance();
                    break;
                }
                // Visual Basic has no `;`: the line ends the declaration (as in an indented block)
                _ if visual_basic && (self.on_new_line() || matches!(self.cur_token, Token::RBrace | Token::EOF)) => break,
                _ if self.line_ends_statement() => break,
                _ => {
                    let error = self.missing_separator("`;`");
                    if self.at_keyword("if") {
                        // Python's `a if cond else b`: one error is enough
                        while !matches!(self.cur_token, Token::SemiColon | Token::RBrace | Token::EOF) {
                            self.advance();
                        }
                    }
                    return Err(error);
                }
            }
        }
        let mut nodes = vec![IRNode::VarDecl(locals)];
        nodes.extend(init_stmts);
        Ok(nodes)
    }

    /// A variable's type after `:` or `as`: a type, `const` (read-only, its type worked out), or
    /// both (`const int`). Returns the type and where it's written, and where `const` is.
    fn parse_annotation(&mut self) -> PResult<(Option<(Type, Span)>, Option<(Span, Name)>)> {
        let mut readonly = None;
        if self.at_keyword("const") {
            readonly = Some((self.cur_span, Name::from("const")));
            self.advance();
            if !self.maybe_type() {
                return Ok((None, readonly));
            }
        }
        Ok((Some(self.parse_type()?), readonly))
    }

    /// One variable of a declaration, after its name (`source`, at `span`) and type (if written):
    /// `= value` (maybe followed by `as const`), or nothing. Returns the variable, and the
    /// statement setting it if its value is computed at run time.
    fn declarator(&mut self, source: String, span: Span, written: Option<(Type, Span)>, mut how: Mutability) -> PResult<(Local, Option<IRNode>)> {
        let first = if self.at_top_level { self.globals.get(source.as_str()) } else { self.scopes.last().and_then(|scope| scope.vars.get(source.as_str())) };
        if let Some(first) = first {
            let place = if self.at_top_level {
                "the program".to_string()
            } else if self.scopes.len() == 1 {
                format!("`{}`", structs::display_name(&self.current_func.clone().unwrap_or_default()))
            } else {
                "this block".to_string()
            };
            return Err(Diagnostic::error(format!("`{source}` is already declared in {place}"))
                .label(span, "declared again here")
                .secondary(first.span, "first declared here")
                .help(format!("to change its value, assign it: `{source} = ...;`")));
        }
        let ty = written.as_ref().map_or(Type::Infer, |(ty, _)| ty.clone());
        if let Some((Type::Void, at)) = &written {
            self.declare(&source, span);
            return Err(Diagnostic::error("a variable can't be `void`")
                .label(*at, "no values have this type")
                .help("`void` is for functions that return nothing; `*void` is a pointer to anything"));
        }

        // the initial value is read before the new variable exists: `let x = x + 1` in an inner
        // block uses the outer `x`
        let mut value = None;
        let mut runtime = None;
        let mut checked = None;
        // C++: `Point p(1, 2);` and `Point p{1, 2};` make it; `Point p;` runs a constructor taking nothing
        let constructed = match &ty {
            Type::Struct(s) if matches!(self.cur_token, Token::LParen | Token::LBrace) => Some(s.clone()),
            _ => None,
        };
        let default_made = match &ty {
            Type::Struct(s) if self.cur_token != Token::Assign && constructed.is_none() => {
                self.class_members.get(s).filter(|c| c.constructor == Some(0)).map(|_| s.clone())
            }
            _ => None,
        };
        if self.cur_token == Token::Assign || constructed.is_some() || default_made.is_some() {
            if self.cur_token == Token::Assign {
                self.advance(); // `=`
            }
            let start = self.cur_span.start;
            let by_default = default_made.is_some();
            let parsed = match (constructed, default_made) {
                (Some(s), _) if self.cur_token == Token::LParen => self.call_literal(s.to_string(), start),
                (Some(s), _) => self.brace_literal(Some(s), start),
                (None, Some(s)) => Ok(self.made_by_default(s.to_string(), span)),
                (None, None) => {
                    // (and `{}` given to a variable of no type written: a map, of what's put in it
                    // first, `d[k] = v`, see `Types::new_map`)
                    self.map_wanted = self.cur_token == Token::LBrace
                        && (matches!(&ty, Type::Cell(inner) if matches!(&**inner, Type::Struct(s) if s.starts_with("Map<")))
                            || (ty == Type::Infer && *self.peek() == Token::RBrace && self.lexer.generics.as_ref().is_some_and(|g| g.is_template("Map"))));
                    self.set_wanted = match &ty {
                        _ if self.cur_token != Token::LBrace => None,
                        Type::Cell(inner) if matches!(&**inner, Type::Struct(s) if s.starts_with("Set<")) => Some(true),
                        Type::Infer => Some(false),
                        _ => None,
                    };
                    let parsed = self.parse_logic();
                    self.map_wanted = false;
                    self.set_wanted = None;
                    parsed
                }
            };
            let mut expr = match parsed {
                Ok(expr) => expr,
                Err(error) => {
                    self.declare(&source, span); // so later uses aren't reported too
                    return Err(error);
                }
            };
            // C++'s `auto p = new Point(...)` is a pointer
            if ty == Type::Auto
                && let Expr::StructLit { heap: heap @ Heap::IfPointer, .. } = &mut expr
            {
                *heap = Heap::Yes;
            }
            let expr_span = if by_default { span } else { Span::new(start, self.prev_end) };
            // `= value as const` (TypeScript): read-only
            if self.at_as() && matches!(self.peek(), Token::Identifier(word) if word == "const") {
                let start = self.cur_span.start;
                self.advance(); // `as`
                self.advance(); // `const`
                how.readonly = Some((Span::new(start, self.prev_end), ("as const").into()));
            }

            // a constant initialiser is computed now; anything else at run time (a bool too: its
            // constant would be an int; and a number for a struct, which makes it its own: `let n:
            // bigint = 5`, see `operators::coerce`)
            let for_struct = matches!(&ty, Type::Struct(s) if !self.newtype_names.contains(s));
            match (is_const_expr(&expr) && !boolean(&expr) && !for_struct).then(|| const_eval(&expr)) {
                Some(Ok(literal)) => {
                    // a `float` set to an int constant gets the same number as a float
                    let literal = match literal {
                        Literal::Int(i) if ty == Type::Float => Literal::Float(i as f64),
                        other => other,
                    };
                    checked = Some((Expr::Literal(literal.clone()), expr_span));
                    value = Some(literal);
                }
                Some(Err(ConstError::DivideByZero)) => {
                    self.declare(&source, span);
                    return Err(Diagnostic::error("division by zero").label(expr_span, "this divides by zero"));
                }
                // (strings are joined, repeated and compared by the program as it runs)
                Some(Err(ConstError::NotConstant | ConstError::String)) | None => {
                    checked = Some((expr.clone(), expr_span));
                    runtime = Some(expr);
                }
            }
        } else if let Some((Type::Auto, at)) = &written {
            self.declare(&source, span);
            return Err(Diagnostic::error(format!("`auto` needs an initial value: `{source}` has none"))
                .label(*at, "takes its type from the initial value")
                .help(format!("give it one (`auto {source} = 0;`), or write its type (`int {source};`)")));
        } else if let Some((at, word)) = &how.readonly {
            self.declare(&source, span);
            return Err(Diagnostic::error(format!("read-only `{source}` needs a value"))
                .label(*at, "it can't be set later")
                .help(format!("give it one: `{word} {source} = 0;`")));
        }
        if let Some(error) = how.conflict() {
            self.declare(&source, span);
            return Err(error);
        }

        // `int a[] = {1, 2, 3}`: as many as the values
        let (ty, written) = match (&written, &checked) {
            (Some((Type::Array(elem, 0), at)), Some((value, _))) => {
                let count = match value {
                    Expr::StructLit { name: None, fields, .. } => fields.len(),
                    Expr::ArrayLit { len, .. } => *len,
                    _ => 0,
                };
                if count == 0 {
                    self.declare(&source, span);
                    return Err(Diagnostic::error(format!("can't tell how many values `{source}` holds"))
                        .label(*at, "`[]` counts the values in `{ ... }`")
                        .help(format!("write its size: `{source}[10]`, or its values: `= {{1, 2, 3}}`")));
                }
                let fixed = Type::Array(elem.clone(), count);
                (fixed.clone(), Some((fixed, *at)))
            }
            (Some((Type::Array(_, 0), at)), None) => {
                self.declare(&source, span);
                return Err(Diagnostic::error(format!("can't tell how many values `{source}` holds"))
                    .label(*at, "`[]` counts the values in `{ ... }`")
                    .help(format!("write its size: `{source}[10]`, or its values: `= {{1, 2, 3}}`")));
            }
            _ => (ty, written),
        };
        let name = self.declare(&source, span);
        if how.readonly.is_some()
            && let Some(Literal::Int(n)) = &value
        {
            self.constants.insert(name.as_str().into(), *n);
            if matches!(&written, None | Some((Type::Int, _))) && i32::try_from(*n).is_ok() {
                self.defs.numbers.insert(name.as_str().into(), *n);
            }
            if matches!(&written, Some((Type::I64, _))) || matches!(&written, Some((Type::U64, _))) && *n >= 0 {
                self.defs.wide_numbers.insert(name.as_str().into(), *n);
            }
        }
        if let Some((value, at)) = &checked {
            self.moving(value, *at, Into::Var(name.clone()));
        }
        let declared = match (written, &checked) {
            (Some((Type::Auto, _)), Some((value, at))) => Declared::Auto(value.clone(), *at),
            (Some((ty, at)), _) => Declared::Type(ty, at),
            (None, _) => Declared::No,
        };
        if let (Declared::Type(..) | Declared::No, Some((value, at))) = (&declared, checked) {
            self.checks.push(Check::IntoVar { var: name.clone(), value, span: at });
        }
        self.vars.insert(name.as_str().into(), VarInfo { source: source.into(), declared, readonly: how.readonly, span });
        let init = runtime.map(|expr| IRNode::Assign { name: name.as_str().into(), value: expr });
        Ok((Local { name: name.into(), ty, init: value, data: None }, init))
    }

    /// `delete p` (C++): runs the destructor of the struct `p` points to, if it has one, then frees it.
    fn parse_delete(&mut self) -> PResult<IRNode> {
        self.advance(); // `delete`
        if self.cur_token == Token::LBracket && *self.peek() == Token::RBracket {
            self.advance(); // `delete[] p`: the same here
            self.advance();
        }
        let start = self.cur_span.start;
        let value = self.parse_logic()?;
        let span = Span::new(start, self.prev_end);
        self.checks.push(Check::Delete { value: value.clone(), span });
        self.optional_semicolon();
        Ok(IRNode::Call { name: crate::frontend::lower::DELETE.into(), args: vec![value] })
    }

    fn parse_return(&mut self) -> PResult<IRNode> {
        let start = self.cur_span.start;
        self.advance(); // `return`
        let value_start = self.cur_span.start;
        let ended = matches!(self.cur_token, Token::SemiColon | Token::RBrace) || (self.in_arm && self.cur_token == Token::Comma);
        let value = if ended || self.line_ends_statement() { None } else { Some(self.parse_logic()?) };
        // Python's and Go's `return a, b`: a tuple
        let value = match value {
            Some(first) if self.cur_token == Token::Comma && !self.in_arm => {
                let mut values = vec![first];
                while self.cur_token == Token::Comma {
                    self.advance();
                    values.push(self.parse_logic()?);
                }
                Some(self.tuple_of(values, Span::new(value_start, self.prev_end))?)
            }
            other => other,
        };
        let span = Span::new(start, self.prev_end);
        let func = self.current_func.clone().unwrap_or_default();
        let shown = structs::display_name(&func);
        if value.is_some() && self.return_unwritten && self.return_type == Type::Void {
            // `def area(self) { return ...; }`: returns what its `return`s give
            self.return_type = Type::Infer;
            if let Some(entry) = self.functions.get_mut(&func) {
                entry.1 = Type::Infer;
            }
        }
        match (&value, &self.return_type) {
            (None, Type::Infer) if self.return_unwritten => {
                return Err(Diagnostic::error(format!("`{shown}` returns a value, but this `return` has none"))
                    .label(span, "needs a value")
                    .help("return a value here too, or none anywhere"));
            }
            (Some(_), Type::Void) => {
                let written = if shown == func { format!("fn {func}(...) -> int") } else { format!("fn {}(...) -> int", shown.rsplit('.').next().unwrap_or(&shown)) };
                return Err(Diagnostic::error(format!("`{shown}` doesn't return a value, but this `return` has one"))
                    .label(span, "returns a value")
                    .help(format!("declare what `{shown}` returns: `{written}`")));
            }
            (None, ty) if *ty != Type::Void => {
                return Err(Diagnostic::error(format!("`{shown}` returns `{}`, but this `return` has no value", ty.name()))
                    .label(span, "needs a value"));
            }
            (Some(value), _) => {
                let at = Span::new(value_start, self.prev_end);
                self.checks.push(Check::Return { func: func.to_string(), value: value.clone(), span: at });
                self.moving(value, at, Into::Other);
            }
            _ => {}
        }
        self.flows.push(Flow::Exit { next_round: false });
        if self.cur_token == Token::SemiColon {
            self.advance();
        } else if !self.line_ends_statement() && !(self.in_arm && self.cur_token == Token::Comma) && !(self.cur_token == Token::RBrace && !self.on_new_line()) {
            // (`{ return x }` on one line: the `}` ends it)
            return Err(self.missing_separator("`;`"));
        }
        Ok(IRNode::Return(value))
    }

    fn parse_if(&mut self) -> PResult<Vec<IRNode>> {
        let last = std::mem::take(&mut self.last);
        self.advance(); // `if`
        // Go's `if v, ok := m[k]; ok { ... }`: the names belong to the `if` (and its `else`)
        let mut nodes = Vec::new();
        let go_names = self.current_func.is_some() && self.at_short_declaration();
        if go_names {
            self.push_scope();
            nodes = self.parse_short_declaration()?;
            self.expect(Token::SemiColon, "`;` and the condition after the names")?;
        }
        let cond = self.condition_before_body()?;
        let open = if std::mem::take(&mut self.single_body) { None } else { Some(self.block_start("the `if` condition")?) };
        self.flows.push(Flow::If);
        // (inside, an optional the condition says isn't nothing is what it holds)
        let outside = self.narrowed.len();
        let inside = self.narrows(&cond, true);
        self.narrowed.extend(inside);
        self.last = last && open.is_some();
        let then_branch = match open {
            Some(open) => self.parse_block(open),
            None => self.single_statement(),
        };
        self.narrowed.truncate(outside);
        let after = self.narrows(&cond, false);
        self.narrowed.extend(after.clone());
        let else_branch = if then_branch.is_ok() && (self.at_keyword("else") || self.at_keyword("elif")) {
            // Python's `elif` is `else if`
            if self.at_keyword("else") {
                self.advance(); // `else`
            }
            self.flows.push(Flow::Else);
            self.last = last;
            if self.at_keyword("if") && self.let_follows() {
                self.parse_if_let().map(Some)
            } else if self.at_keyword("if") || self.at_keyword("elif") {
                self.parse_if().map(Some)
            } else if matches!(self.cur_token, Token::LBrace | Token::Colon) {
                self.block_start("`else`").and_then(|open| self.parse_block(open)).map(Some)
            } else {
                // C's `else statement;`
                self.single_statement().map(Some)
            }
        } else {
            Ok(None)
        };
        self.flows.push(Flow::EndIf);
        // (after `if x == null { return; }`, `x` is what it holds for the rest of the block)
        self.narrowed.truncate(outside);
        if else_branch.as_ref().is_ok_and(|e| e.is_none()) && then_branch.as_ref().is_ok_and(|b| matches!(b.last(), Some(IRNode::Return(_) | IRNode::Break(_) | IRNode::Continue(_)))) {
            self.narrowed.extend(after);
        }
        nodes.push(IRNode::If { cond, then_branch: then_branch?, else_branch: else_branch? });
        if go_names {
            self.pop_scope(self.prev_end);
        }
        Ok(nodes)
    }

    /// The variables declared as optionals (`x: int?`) that condition `cond` says hold something
    /// when it's true (or, with `!holds`, when it's false): `x != null`, both sides of `&&`.
    fn narrows(&self, cond: &Expr, holds: bool) -> Vec<Name> {
        let optional = |e: &Expr| {
            let v = match e {
                Expr::Variable(v) => v,
                Expr::Field { base, field } if field == structs::VALUE => match &**base {
                    Expr::Variable(v) => v,
                    _ => return None,
                },
                _ => return None,
            };
            let declared = matches!(self.vars.get(v).map(|info| &info.declared), Some(Declared::Type(Type::Struct(name), _)) if name.starts_with("Option<"));
            // (and a lambda's parameter of no type written, which may be one: Java's `(k, v) -> v
            // == null ? 1 : v + 1`; what one that isn't holds is itself, see `structs::VALUE`)
            let lambda = v.starts_with("__sf_lambda") && matches!(self.vars.get(v).map(|info| &info.declared), Some(Declared::No));
            (declared || lambda).then(|| v.clone())
        };
        let nothing = |e: &Expr| matches!(e, Expr::Variant { enum_name, variant, .. } if enum_name == structs::OPTION && variant == structs::NONE);
        let test = |left: &Expr, right: &Expr| match (optional(left), optional(right)) {
            (Some(v), _) if nothing(right) => vec![v],
            (_, Some(v)) if nothing(left) => vec![v],
            _ => Vec::new(),
        };
        match cond {
            Expr::At { expr, .. } => self.narrows(expr, holds),
            Expr::Unary { op: Token::Bang, expr } => self.narrows(expr, !holds),
            Expr::Binary { left, op: Token::BangEqual, right } if holds => test(left, right),
            Expr::Binary { left, op: Token::EqualEqual, right } if !holds => test(left, right),
            Expr::Binary { left, op: Token::AndAnd, right } if holds => [self.narrows(left, true), self.narrows(right, true)].concat(),
            Expr::Binary { left, op: Token::OrOr, right } if !holds => [self.narrows(left, false), self.narrows(right, false)].concat(),
            _ => Vec::new(),
        }
    }

    /// `print(...)`: a format string and values, or just values.
    fn parse_print(&mut self) -> PResult<IRNode> {
        self.print_with(None)
    }

    /// `print(...)`, the current token being `print`. With `piped` (a value and where it's
    /// written), it's what a pipe ends in: `x |> print`, `x |> print()`, `x |> print("{} items")`;
    /// the value is the first one printed, or goes where `_` is.
    fn print_with(&mut self, mut piped: Option<(Expr, Span)>) -> PResult<IRNode> {
        let start = self.cur_span.start;
        let in_pipe = piped.is_some();
        self.advance(); // `print`
        if in_pipe && self.cur_token != Token::LParen {
            let (value, span) = piped.take().unwrap();
            self.checks.push(Check::Printed { value: value.clone(), span, hole: None });
            return Ok(IRNode::Print { args: vec![PrintArg::Expr(value)], newline: true });
        }
        let open = self.expect(Token::LParen, "`(` after `print`")?;
        if in_pipe && self.cur_token == Token::RParen {
            self.advance(); // `)`
            let (value, span) = piped.take().unwrap();
            self.checks.push(Check::Printed { value: value.clone(), span, hole: None });
            return Ok(IRNode::Print { args: vec![PrintArg::Expr(value)], newline: true });
        }
        if self.cur_token == Token::RParen {
            return Err(Diagnostic::error("`print` needs something to print")
                .label(Span::new(start, self.cur_span.end), "nothing to print")
                .help("for example `print(\"hello\\n\");` or `print(\"x is {}\\n\", x);`"));
        }
        // `x |> print("{} of {}", _, n)`: the value goes where `_` is
        let placed = in_pipe && self.placeholder_ahead();
        if placed {
            let (value, span) = piped.take().unwrap();
            if !repeatable(&value) && self.placeholders_ahead() > 1 {
                return Err(Diagnostic::error("a piped value that's printed twice has to be kept first")
                    .label(span, "working this out calls a function")
                    .help("keep it in a variable, and print that: `let value = ...;`"));
            }
            self.pipes.push(Piped { value, uses: 0 });
        }
        let node = self.print_arguments(open, piped);
        if placed {
            self.pipes.pop();
        }
        let node = node?;
        if !in_pipe {
            self.optional_semicolon();
        }
        Ok(node)
    }

    /// The arguments of a `print` whose `(` (at `open`) has been read, and the statement. A
    /// `piped` value is the first value printed.
    fn print_arguments(&mut self, open: Span, mut piped: Option<(Expr, Span)>) -> PResult<IRNode> {

        // the first argument: a format string, a variable, or any expression
        let mut args = Vec::new();
        let mut arg_spans = Vec::new();
        let mut template = None;
        let alone = matches!(self.peek(), Token::Comma | Token::RParen);
        let first = self.cur_span;
        match self.cur_token.clone() {
            Token::StringLiteral(text) if alone => {
                template = Some((text.clone(), self.cur_span));
                args.push(PrintArg::Literal(Literal::String(text)));
                self.advance();
            }
            Token::Identifier(id) if alone && !KEYWORDS.contains(&id.as_str()) && !self.names_field(&id) => {
                let name = self.variable(&id, self.cur_span);
                args.push(PrintArg::Variable(name.into()));
                self.advance();
                arg_spans.push(first);
            }
            _ => {
                args.push(PrintArg::Expr(self.nested(Self::parse_logic)?));
                arg_spans.push(Span::new(first.start, self.prev_end));
            }
        }
        let mut values = 0;
        if let Some((value, span)) = piped.take() {
            // after the format if there's one, else before the other values
            let at = usize::from(template.is_some());
            args.insert(at, PrintArg::Expr(value));
            arg_spans.insert(0, span);
            values += at;
        }
        while self.cur_token == Token::Comma {
            self.advance();
            let start = self.cur_span.start;
            args.push(PrintArg::Expr(self.nested(Self::parse_logic)?));
            arg_spans.push(Span::new(start, self.prev_end));
            values += 1;
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;

        if let Some((text, span)) = &template {
            check_format(text, *span, values)?;
        }
        // structs can be shown by `{}` and `{:?}` only (see `typecheck`)
        let holes: Vec<format::Hole> = template
            .as_ref()
            .map(|(text, _)| format::parse(text).into_iter().filter_map(|p| match p {
                format::Piece::Hole(hole) => Some(hole),
                format::Piece::Text(_) => None,
            }).collect())
            .unwrap_or_default();
        let shown = args.iter().skip(usize::from(template.is_some()));
        for ((arg, span), i) in shown.zip(&arg_spans).zip(0..) {
            let value = match arg {
                PrintArg::Variable(name) => Expr::Variable(name.clone()),
                PrintArg::Expr(e) => e.clone(),
                PrintArg::Literal(l) => Expr::Literal(l.clone()),
            };
            self.checks.push(Check::Printed { value, span: *span, hole: holes.get(i).cloned() });
        }
        Ok(IRNode::Print { args, newline: true })
    }

    // ---------------------------------------------------------------- loops

    /// `'outer: for ...` (Rust) or `outer: for ...` (C, Java, Go): a loop with a name that
    /// `break` and `continue` can use. A name, `:` and a type is a declaration (Python's `x: int = 5`).
    fn parse_labelled(&mut self) -> PResult<Vec<IRNode>> {
        let span = self.cur_span;
        let (name, written) = match &self.cur_token {
            Token::Label(name) => (name.clone(), format!("'{name}")),
            Token::Identifier(name) => (*name, name.to_string()),
            _ => unreachable!("parse_labelled is called at a label"),
        };
        self.advance(); // the label
        self.expect(Token::Colon, "`:` after the label")?;
        if written == name && (self.at_type_start() || self.at_keyword("const")) {
            // `x: int = 5` (Python), `x: const = 5`: a declaration, not a label
            let (ty, readonly) = self.parse_annotation()?;
            let (local, init) = self.declarator(name.to_string(), span, ty, Mutability { readonly, mutable: None, pointee: None })?;
            self.optional_semicolon();
            let mut nodes = vec![IRNode::VarDecl(vec![local])];
            nodes.extend(init);
            return Ok(nodes);
        }
        if !matches!(&self.cur_token, Token::Identifier(id) if matches!(id.as_str(), "while" | "for" | "loop" | "do")) {
            return Err(Diagnostic::error(format!("the label `{written}` isn't on a loop"))
                .label(span, "label")
                .help(format!("a label names a loop for `break` and `continue`: `{written}: for i in 0..n {{ ... break {written}; ... }}`")));
        }
        self.parse_loop(Some(name.into()))
    }

    fn parse_loop(&mut self, label: Option<Name>) -> PResult<Vec<IRNode>> {
        if self.at_keyword("while") && self.let_follows() {
            self.parse_while_let(label)
        } else if self.at_keyword("while") {
            // while cond { ... }
            self.advance();
            let cond = self.condition_before_body()?;
            let body = self.loop_body("the `while` condition", label)?;
            Ok(vec![IRNode::Loop { cond: Some(cond), body, step: Vec::new() }])
        } else if self.at_keyword("loop") {
            // loop { ... } (Rust): forever, until `break` or `return`
            self.advance();
            let body = self.loop_body("`loop`", label)?;
            Ok(vec![IRNode::Loop { cond: None, body, step: Vec::new() }])
        } else if self.at_keyword("do") {
            self.parse_do_while(label)
        } else {
            // (C#'s `foreach (T x in xs)`, read as C++'s `for (T x : xs)`: see `cpp_range`)
            self.csharp_each = self.at_keyword("foreach");
            self.advance(); // `for`
            self.push_scope(); // for the variables the header declares
            let first_decl = self.decls.len();
            let result = self.parse_for(label);
            self.pop_scope(self.prev_end);
            if result.is_err() {
                for decl in &mut self.decls[first_decl..] {
                    decl.poisoned = true;
                }
            }
            result
        }
    }

    /// A loop's `{ body }`, in which `break` and `continue` refer to this loop (or, by `label`, to it).
    fn loop_body(&mut self, after: &str, label: Option<Name>) -> PResult<Vec<IRNode>> {
        let open = if std::mem::take(&mut self.single_body) { None } else { Some(self.block_start(after)?) };
        self.loops.push(label);
        self.flows.push(Flow::Loop);
        let body = match open {
            Some(open) => self.parse_block(open),
            None => self.single_statement(),
        };
        self.flows.push(Flow::EndLoop);
        self.loops.pop();
        body
    }

    /// `do { ... } while (cond);` (C): the body runs once before the condition is checked.
    fn parse_do_while(&mut self, label: Option<Name>) -> PResult<Vec<IRNode>> {
        self.advance(); // `do`
        let body = self.loop_body("`do`", label)?;
        if !self.at_keyword("while") {
            return Err(self
                .unexpected_labelled("`while` after the `do` block", "expected `while`")
                .help("a `do` loop ends with its condition: `do { ... } while (x < 10);`"));
        }
        self.advance(); // `while`
        let cond = self.condition()?;
        self.optional_semicolon();
        // the condition is checked where `continue` goes, after the body
        let stop = IRNode::If { cond: bin(cond, Token::EqualEqual, int(0)), then_branch: vec![IRNode::Break(0)], else_branch: None };
        Ok(vec![IRNode::Loop { cond: None, body, step: vec![stop] }])
    }

    /// Everything after `for`:
    ///
    /// - `for { ... }`: forever (Go)
    /// - `for cond { ... }` and `for (cond) { ... }`: a `while` (Go)
    /// - `for (init; cond; step) { ... }` (C) and `for init; cond; step { ... }` (Go); each part
    ///   can be empty
    /// - `for x in ... { ... }` and `for (x in ...) { ... }`: see `parse_for_in`
    fn parse_for(&mut self, label: Option<Name>) -> PResult<Vec<IRNode>> {
        if self.cur_token == Token::LBrace {
            let body = self.loop_body("`for`", label)?;
            return Ok(vec![IRNode::Loop { cond: None, body, step: Vec::new() }]);
        }
        let paren = if self.cur_token == Token::LParen {
            let span = self.cur_span;
            self.advance();
            Some(span)
        } else {
            None
        };
        // C#'s `foreach (var x in xs)`, `foreach (var (k, v) in d)` (see `cpp_range`)
        if std::mem::take(&mut self.csharp_each)
            && let Some(open) = paren
        {
            return self.cpp_range(label, open, true);
        }
        // `for x in`, `for i, x in` (Python), `for (x of a)` and `for (const x of a)` (JavaScript)
        let name = |t: &Token| matches!(t, Token::Identifier(id) if !KEYWORDS.contains(&id.as_str()));
        let in_or_of = |t: &Token| matches!(t, Token::Identifier(word) if word == "in" || word == "of");
        let js_declared = matches!(&self.cur_token, Token::Identifier(w) if w == "let" || w == "const" || w == "var")
            && name(&self.peek().clone())
            && in_or_of(&self.peek_nth(1).clone());
        // (and a tuple's values, `for a, b, c in xs`, `for i, (a, b) in enumerate(xs)`)
        let at = |p: &mut Self, n: usize| if n == 0 { p.cur_token.clone() } else { p.peek_nth(n - 1).clone() };
        let names = self.loop_names_ahead();
        let in_loop = names.is_some_and(|n| in_or_of(&at(self, n))) || js_declared;
        if in_loop {
            return self.parse_for_in(label, paren, false);
        }
        // Rust's `for (k, v) in &m`, `for (i, x) in xs.iter().enumerate()`, `for (i, (a, b)) in
        // ...`: the names in the parentheses, the rest after them
        let pattern = paren.is_some() && names.is_some_and(|n| n > 1 && at(self, n) == Token::RParen && in_or_of(&at(self, n + 1)));
        if pattern {
            return self.parse_for_in(label, paren, true);
        }
        // JavaScript's `for (const [k, v] of m)`: each key and value of a map (each index and value
        // of an array, after `.entries()`), as Go's `for k, v := range m` gives them
        let js_pairs = paren.is_some()
            && matches!(&self.cur_token, Token::Identifier(w) if w == "let" || w == "const" || w == "var")
            && *self.peek() == Token::LBracket
            && name(&self.peek_nth(1).clone())
            && *self.peek_nth(2) == Token::Comma
            && name(&self.peek_nth(3).clone())
            && *self.peek_nth(4) == Token::RBracket
            && in_or_of(&self.peek_nth(5).clone());
        if let Some(open) = paren
            && js_pairs
        {
            self.advance(); // `const`
            self.advance(); // `[`
            let first = self.identifier("a loop variable")?;
            self.advance(); // `,`
            let second = self.identifier("a loop variable")?;
            self.advance(); // `]`
            self.advance(); // `of`
            let start = self.cur_span.start;
            let items = self.nested(Self::parse_logic)?;
            let span = Span::new(start, self.prev_end);
            self.expect_closing(Token::RParen, open, "`)` after the loop header")?;
            let items = match items {
                Expr::Method { receiver, method, args } if method == "entries" && args.is_empty() => {
                    if let Some(at) = self.checks.latest().iter().rposition(|c| matches!(c, Check::Method { method, .. } if method == "entries")) {
                        self.checks.latest().remove(at);
                    }
                    receiver.take()
                }
                items => items,
            };
            self.go_range_each = true;
            let made = self.for_each(label, first, Some(second), items, span, true);
            self.go_range_each = false;
            return made;
        }
        // C++'s `for (auto& x : xs)`, `for (const auto& [k, v] : m)`, `for (int x : xs)`, and C#'s
        // `foreach (var x in xs)`, `foreach (var (k, v) in d)`
        if let Some(open) = paren
            && self.at_cpp_range()
        {
            return self.cpp_range(label, open, false);
        }
        if paren.is_none() && self.at_go_range() {
            return self.parse_go_range(label);
        }
        // the header ends with `)` in C, `{` in Go
        let header_end = if paren.is_some() { Token::RParen } else { Token::LBrace };

        let mut init = Vec::new();
        let mut cond = None;
        let mut step = Vec::new();
        let three_parts = if self.cur_token == Token::SemiColon {
            self.advance();
            true
        } else if self.at_short_declaration() {
            // Go's `for i := 0; i < n; i++`
            self.in_for_header = true;
            let decls = self.parse_short_declaration();
            self.in_for_header = false;
            init = decls?;
            self.expect(Token::SemiColon, "`;` after the loop's first part")?;
            true
        } else if self.at_declaration_start() {
            // `let i = 0;`, `int i = 0;`, ...
            self.in_for_header = true;
            let decls = self.parse_declaration(); // reads the `;` too
            self.in_for_header = false;
            init = decls?;
            true
        } else {
            let first_start = self.cur_span.start;
            let first = self.parse_logic()?;
            if self.cur_token == header_end {
                cond = Some(first); // `for cond {`: a while loop
                false
            } else {
                init.push(self.parse_simple_from(first, Span::new(first_start, self.prev_end))?);
                while self.cur_token == Token::Comma {
                    self.advance();
                    init.push(self.parse_simple()?);
                }
                self.expect(Token::SemiColon, "`;` after the loop's first part")?;
                true
            }
        };
        if three_parts {
            if self.cur_token != Token::SemiColon {
                cond = Some(self.condition()?);
            }
            self.expect(Token::SemiColon, "`;` after the loop condition")?;
            if self.cur_token != header_end {
                loop {
                    step.push(self.parse_simple()?);
                    if self.cur_token != Token::Comma {
                        break;
                    }
                    self.advance();
                }
            }
        }
        if let Some(open) = paren {
            self.expect_closing(Token::RParen, open, "`)` after the loop header")?;
            // C's `for (...) statement;`
            self.single_body = three_parts && !matches!(self.cur_token, Token::LBrace | Token::Colon);
        }
        let body = self.loop_body("the `for` header", label)?;
        init.push(IRNode::Loop { cond, body, step });
        Ok(init)
    }

    /// How many tokens a loop's names take from here, if they're its names: `x`, `i, x`, `a, b, c`,
    /// `i, (a, b)` (a tuple's values given out: see `parse_for_in`).
    fn loop_names_ahead(&mut self) -> Option<usize> {
        let name = |t: &Token| matches!(t, Token::Identifier(id) if !KEYWORDS.contains(&id.as_str()));
        let at = |p: &mut Self, n: usize| if n == 0 { p.cur_token.clone() } else { p.peek_nth(n - 1).clone() };
        let mut n = 0;
        loop {
            match at(self, n) {
                t if name(&t) => n += 1,
                Token::LParen => {
                    n += 1;
                    loop {
                        if !name(&at(self, n)) {
                            return None;
                        }
                        n += 1;
                        match at(self, n) {
                            Token::Comma => n += 1,
                            Token::RParen => {
                                n += 1;
                                break;
                            }
                            _ => return None,
                        }
                    }
                }
                _ => return None,
            }
            if at(self, n) != Token::Comma {
                return Some(n);
            }
            n += 1;
        }
    }

    /// `for x in <iterable> { ... }` (Rust, Python), `for (x in <iterable>) { ... }`. The iterable is
    /// a range (`a..b`, `a..=b`, `range(...)`) with any `.rev()`/`.step_by(n)`, or `reversed(...)`.
    ///
    /// It becomes a counted loop: the start, step and number of rounds are worked out once, before
    /// the loop, and `x` is set from them each round, so `x` can't be assigned in the body.
    fn parse_for_in(&mut self, label: Option<Name>, paren: Option<Span>, pattern: bool) -> PResult<Vec<IRNode>> {
        if self.at_keyword("let") || self.at_keyword("const") || self.at_keyword("var") {
            self.advance(); // JavaScript's `for (const x of a)`
        }
        // the loop's names: one, two (an index and a value, a key and its value, a pair's two
        // values) or more (a tuple's values); either of two may be a tuple's in parentheses, given
        // out (`for i, (a, b) in enumerate(pairs)`, `for ((a, b), v) in &m`: see `parser::tuples`)
        let mut names = Vec::new();
        let mut given = Vec::new();
        loop {
            if self.cur_token == Token::LParen {
                let at = self.cur_span;
                given.push((names.len(), self.unpack_names()?));
                self.part_count += 1;
                names.push((format!("#part{}", self.part_count).into(), at));
            } else {
                names.push(self.identifier("a loop variable")?);
            }
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        // (three or more: each value of a tuple)
        if names.len() > 2 {
            if let Some((_, (_, at))) = given.first().map(|(i, _)| (i, names[*i].clone())) {
                return Err(Diagnostic::error("a loop's three or more names are a tuple's values, each a name").label(at, "a tuple's in parentheses"));
            }
            let at = names[0].1;
            given = vec![(0, names)];
            self.part_count += 1;
            names = vec![(format!("#part{}", self.part_count).into(), at)];
        }
        self.loop_pattern = given;
        let mut names = names.into_iter();
        let (name, name_span) = names.next().expect("a loop has a name");
        let second = names.next();
        // (Rust's `(k, v)`: its parentheses close here)
        let paren = match (pattern, paren) {
            (true, Some(open)) => {
                self.expect_closing(Token::RParen, open, "`)` after the loop variables")?;
                None
            }
            (_, paren) => paren,
        };
        let of = self.at_keyword("of");
        let word_span = self.cur_span;
        self.advance(); // `in` or `of`
        let iterable = self.parse_iterable()?;
        if let Some(open) = paren {
            self.expect_closing(Token::RParen, open, "`)` after the loop header")?;
        }
        if let Iterable::Each { items, span, enumerate } = iterable {
            return self.for_each(label, (name.into(), name_span), second, items, span, enumerate);
        }
        if of {
            return Err(Diagnostic::error("`of` goes through an array's values")
                .label(word_span, "a range follows")
                .help("for a range, write `in`: `for i in 0..n`"));
        }
        if let Some((_, at)) = second {
            return Err(Diagnostic::error("two loop variables need `enumerate(...)`")
                .label(at, "a second variable")
                .help("`for i, x in enumerate(a)` goes through each index and value of array `a`"));
        }

        let mut nodes = Vec::new();
        // a range counting by one tests the loop variable itself: `i < stop`, with the stop worked
        // out once, and `i` moved by 1 after each round (it can't wrap: it was past `stop` first)
        let iterable = match by_one(iterable) {
            Ok((start, stop, up)) => {
                let (s, e) = (self.hidden("start"), self.hidden("stop"));
                nodes.push(IRNode::VarDecl(vec![local(&s, None), local(&e, None)]));
                let (test, move_by, stop) = match stop {
                    // `(a..b).rev()`, `a` a number above the least int: from `b - 1` while at
                    // least `a` (or from `a - 1`, no rounds, if `b` isn't above `a`)
                    Stop::Down(a) => {
                        nodes.push(assign(&e, start));
                        let last = bin(Expr::Variable(e.as_str().into()), Token::Minus, int(1));
                        nodes.push(assign(&s, int(a - 1)));
                        nodes.push(if_then(bin(Expr::Variable(e.into()), Token::Greater, int(a)), vec![assign(&s, last)]));
                        (Token::GreaterEqual, Token::Minus, int(a))
                    }
                    Stop::At(stop) => {
                        nodes.push(assign(&s, start));
                        let stop = if is_const_expr(&stop) {
                            stop
                        } else {
                            nodes.push(assign(&e, stop));
                            Expr::Variable(e.into())
                        };
                        if up { (Token::Less, Token::Plus, stop) } else { (Token::Greater, Token::Minus, stop) }
                    }
                };
                self.in_for_header = true;
                let var = self.declare(&name, name_span);
                self.in_for_header = false;
                self.loop_vars.insert(var.as_str().into(), (name.as_str().into(), name_span));
                self.vars.insert(var.as_str().into(), VarInfo { source: name.as_str().into(), declared: Declared::No, readonly: None, span: name_span });
                nodes.push(IRNode::VarDecl(vec![local(&var, None)]));
                nodes.push(assign(&var, Expr::Variable(s.into())));
                let body = self.loop_body("the `for` header", label)?;
                nodes.push(IRNode::Loop {
                    cond: Some(bin(Expr::Variable(var.as_str().into()), test, stop)),
                    body,
                    step: vec![assign(&var, bin(Expr::Variable(var.as_str().into()), move_by, int(1)))],
                });
                return Ok(nodes);
            }
            Err(iterable) => iterable,
        };
        let (start, step, rounds) = self.lower_iterable(iterable, &mut nodes)?;

        // the loop variable belongs to the loop; the iterable was read before it existed
        self.in_for_header = true;
        let var = self.declare(&name, name_span);
        self.in_for_header = false;
        self.loop_vars.insert(var.as_str().into(), (name.as_str().into(), name_span));
        self.vars.insert(var.as_str().into(), VarInfo { source: name.as_str().into(), declared: Declared::No, readonly: None, span: name_span });
        nodes.push(IRNode::VarDecl(vec![local(&var, None)]));
        nodes.push(assign(&var, Expr::Variable(start)));

        let body = self.loop_body("the `for` header", label)?;
        nodes.push(IRNode::Loop {
            cond: Some(bin(Expr::Variable(rounds.clone()), Token::Greater, int(0))),
            body,
            step: vec![
                assign(&rounds, bin(Expr::Variable(rounds.clone()), Token::Minus, int(1))),
                assign(&var, bin(Expr::Variable(var.as_str().into()), Token::Plus, Expr::Variable(step.into()))),
            ],
        });
        Ok(nodes)
    }

    /// Whether C++'s `for (T x : xs)` follows the `(` of a `for`: a `:` before its `)`, and no `;`.
    fn at_cpp_range(&mut self) -> bool {
        // (not `for (let i: int = 0; ...)`, whose `:` is a type's)
        let (mut depth, mut colon) = (0i32, false);
        for k in 0..64 {
            let token = if k == 0 { self.cur_token.clone() } else { self.peek_nth(k - 1).clone() };
            match token {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen if depth == 0 => return colon,
                Token::RParen | Token::RBracket | Token::RBrace if depth == 0 => return false,
                Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                Token::Colon if depth == 0 => colon |= k > 0,
                Token::SemiColon | Token::EOF => return false,
                _ => {}
            }
        }
        false
    }

    /// C++'s `for (T x : xs) { ... }` (after its `(`, at `open`): each value of `xs`, a list, an
    /// array, a string or a map (whose values are pairs, `x.first` and `x.second`); with
    /// `[k, v]`, each key and value of map `xs`. Whatever type is written, the values are what
    /// they are. A variable declared `&` (and not `const`) is where the value is: what's put in
    /// it is put there too, after each statement that changes it (see `cpp_write_back`).
    fn cpp_range(&mut self, label: Option<Name>, open: Span, csharp: bool) -> PResult<Vec<IRNode>> {
        // (C#'s `foreach` variables are read-only)
        let read_only = csharp || self.at_keyword("const") || self.at_keyword("constexpr");
        let mut by_reference = false;
        let mut names: Vec<(Name, Span)> = Vec::new();
        // (the type, `&` or `&&`, then the name, the last word before the `:` (C#'s `in`), or
        // `[names]` (C#'s `(names)`))
        while !(if csharp { self.at_keyword("in") } else { self.cur_token == Token::Colon }) {
            match self.cur_token.clone() {
                Token::Ampersand | Token::AndAnd => by_reference = true,
                Token::LBracket | Token::LParen => {
                    let close = if self.cur_token == Token::LBracket { Token::RBracket } else { Token::RParen };
                    self.advance();
                    names.clear();
                    loop {
                        names.push(self.identifier("a name for each part")?);
                        if self.cur_token != Token::Comma {
                            break;
                        }
                        self.advance();
                    }
                    self.expect(close, "the end of the names")?;
                    continue;
                }
                Token::Identifier(word) => names = vec![(word, self.cur_span)],
                Token::EOF => return Err(self.unexpected("`:` and what the loop goes through")),
                _ => {}
            }
            self.advance();
        }
        self.advance(); // `:` or `in`
        let start = self.cur_span.start;
        let items = self.nested(Self::parse_logic)?;
        let span = Span::new(start, self.prev_end);
        self.expect_closing(Token::RParen, open, "`)` after the loop header")?;
        // (Java's `m.entrySet()`: the map's pairs, as the map itself gives them)
        let items = match items {
            Expr::Method { receiver, method, args } if method == "entrySet" && args.is_empty() => {
                if let Some(at) = self.checks.latest().iter().rposition(|c| matches!(c, Check::Method { method, .. } if method == "entrySet")) {
                    self.checks.latest().remove(at);
                }
                receiver.take()
            }
            items => items,
        };
        let mut names = names.into_iter();
        let (first, second) = match (names.next(), names.next(), names.next()) {
            (Some(first), second, None) => (first, second),
            (_, _, Some((_, at))) => {
                return Err(Diagnostic::error("a map's pairs have two parts").label(at, "a third name").help("name the key and the value: `for (auto& [k, v] : m)`"));
            }
            (None, ..) => return Err(self.unexpected("a loop variable before the `:`")),
        };
        self.cpp_each = Some(CppEach { pairs: second.is_some(), write_through: by_reference && !read_only, read_only });
        self.for_each(label, first, second, items, span, false)
    }

    /// A loop through each value of an array (`items`, written at `span`): `value` is each one,
    /// and with `enumerate` (Python), the first name is its index.
    fn for_each(&mut self, label: Option<Name>, first: (Name, Span), second: Option<(Name, Span)>, items: Expr, span: Span, enumerate: bool) -> PResult<Vec<IRNode>> {
        // (Go's `for v := range x`, not the loops inside it)
        let go_range = std::mem::take(&mut self.go_range_each);
        // (C++'s `for (auto& x : xs)`, see `cpp_range`)
        let cpp = self.cpp_each.take();
        // `for k, v in m.items()` (Python), `for (k, v) in &m` and `in m.iter()` (Rust): each key
        // of map `m` and its value; `for (i, x) in xs.iter().enumerate()` (Rust): each index and
        // value
        let mut enumerate = enumerate;
        let forget = |parser: &mut Self, name: &str| {
            if let Some(at) = parser.checks.latest().iter().rposition(|c| matches!(c, Check::Method { method, .. } if method == name)) {
                parser.checks.latest().remove(at);
            }
        };
        // (not `m.iter_mut()`, which gives where each value is: see `maps.sf`)
        let iterated = |parser: &mut Self, e: Expr| match e {
            Expr::Method { receiver, method, args } if matches!(method.as_str(), "iter" | "into_iter") && args.is_empty() => {
                forget(parser, &method);
                receiver.take()
            }
            Expr::Unary { op: Token::Ampersand, expr } => expr.take(),
            other => other,
        };
        // (Rust's `for x in &xs` and `&mut xs`: through `xs` itself)
        let items = match items {
            Expr::Unary { op: Token::Ampersand, expr } if second.is_none() && !enumerate => expr.take(),
            items => items,
        };
        let (items, pairs) = match (items, &second) {
            (items, Some(_)) if cpp.is_some_and(|c| c.pairs) => (items, true),
            (Expr::Method { receiver, method, args }, Some(_)) if !enumerate && method == "items" && args.is_empty() => {
                forget(self, "items");
                (receiver.take(), true)
            }
            (Expr::Method { receiver, method, args }, Some(_)) if !enumerate && method == "enumerate" && args.is_empty() => {
                forget(self, "enumerate");
                enumerate = true;
                (iterated(self, receiver.take()), false)
            }
            (items, _) => (items, false),
        };
        // two names (not an index and a value): a map's key and value, or a tuple's two values,
        // as the type of what's gone through says (Python's `for a, b in pairs`, Rust's `for (k,
        // v) in &m`, `in pairs.iter()`): see `tuples::EACH_PART`
        let (items, by_type) = match (items, &second) {
            (items, Some(_)) if !enumerate && !pairs => {
                let items = if rust_pairs(&items) { iterated(self, items) } else { items };
                self.checks.push(Check::EachUnpacked { items: items.clone(), span });
                (items, true)
            }
            (items, _) => (items, false),
        };
        let pairs = pairs || by_type;
        let (enumerate, second) = if pairs { (true, second) } else { (enumerate, second) };
        let (index, value) = match (enumerate, second) {
            (true, Some(value)) => (Some(first), value),
            (true, None) => {
                return Err(Diagnostic::error("`enumerate` gives each index and value")
                    .label(first.1, "one variable")
                    .help("write two: `for i, x in enumerate(...)`"));
            }
            (false, Some((_, at))) => {
                return Err(Diagnostic::error("two loop variables need `enumerate(...)`")
                    .label(at, "a second variable")
                    .help("`for i, x in enumerate(a)` goes through each index and value of array `a`"));
            }
            (false, None) => (None, first),
        };
        // `for b in s.bytes()` (Rust): each byte of string `s`
        let (items, bytes) = match items {
            Expr::Method { receiver, method, args } if matches!(method.as_str(), "bytes" | "as_bytes") && args.is_empty() => (receiver.take(), true),
            items => (items, false),
        };
        if !bytes {
            self.checks.push(Check::Iterate { value: items.clone(), span });
        }
        // a copy of the array, gone through with a hidden index (C++'s `auto&` changes the array
        // itself, where it's a variable)
        let write_through = cpp.is_some_and(|c| c.write_through);
        let itself = (write_through && matches!(items, Expr::Variable(_))).then(|| items.clone());
        let (all, at) = (self.hidden("items"), self.hidden("at"));
        let mut nodes = vec![IRNode::VarDecl(vec![local(&all, None), local(&at, Some(0))]), assign(&all, items)];
        // the loop's variables belong to it, and are set by it (C++'s, unless `const`, can be
        // given other values as other variables can)
        let mut vars = Vec::new();
        for (name, name_span) in index.iter().chain(std::iter::once(&value)) {
            self.in_for_header = true;
            let var = self.declare(name, *name_span);
            self.in_for_header = false;
            self.defs.lent.insert(var.as_str().into());
            if !cpp.is_some_and(|c| !c.read_only) {
                self.loop_vars.insert(var.as_str().into(), (name.clone(), *name_span));
            }
            self.vars.insert(var.as_str().into(), VarInfo { source: name.clone(), declared: Declared::No, readonly: None, span: *name_span });
            vars.push(var);
        }
        nodes.push(IRNode::VarDecl(vars.iter().map(|v| local(v, None)).collect()));
        // (a tuple's values given out of a loop variable: `for i, (a, b) in ...`)
        let mut given_out = Vec::new();
        for (i, names) in std::mem::take(&mut self.loop_pattern) {
            if let Some(var) = vars.get(i) {
                let var = var.clone();
                given_out.extend(self.give_out(names, Expr::Variable(var.into()), span, true, None));
            }
        }
        let body = self.loop_body("the `for` header", label)?;
        let method = |name: &str| Expr::Method { receiver: Part::new(Expr::Variable(all.as_str().into())), method: name.into(), args: Vec::new().into() };
        // (a string's bytes: where they are and how many worked out once, before the loop: it holds
        // the string, whose text then stays as it is)
        let count = if bytes { method("byte_len") } else { Expr::Call { name: ("len").into(), args: vec![Expr::Variable(all.as_str().into())] } };
        let (first, many) = (self.hidden("first"), self.hidden("many"));
        let count = if bytes {
            nodes.push(IRNode::VarDecl(vec![local(&first, None), local(&many, None)]));
            nodes.push(assign(&first, method("bytes")));
            nodes.push(assign(&many, count));
            Expr::Variable(many.into())
        } else {
            count
        };
        let from = if bytes { Expr::Variable(first.into()) } else { itself.unwrap_or_else(|| Expr::Variable(all.as_str().into())) };
        let go_marker = |name: &str| Expr::Call { name: name.into(), args: vec![from.clone(), Expr::Variable(at.as_str().into())] };
        let element = if go_range && index.is_some() {
            // (Go's `for k, v := range x`: a map's value, or an array's, see `channels::GO_VALUE`)
            go_marker(channels::GO_VALUE)
        } else if go_range {
            // (Go's `for v := range x`: a channel's value, a map's key or the index, see
            // `channels::GO_RANGE`)
            go_marker(channels::GO_RANGE)
        } else if cpp.is_some() {
            // (C++'s `for (auto x : xs)`: an array's value, or a map's key and value, see `CPP_EACH`)
            go_marker(CPP_EACH)
        } else {
            Expr::Unary { op: Token::Star, expr: Part::new(bin(from.clone(), Token::Plus, Expr::Variable(at.as_str().into()))) }
        };
        let mut each = vec![assign(vars.last().unwrap(), element)];
        if by_type {
            // (a map's key and value, or a tuple's two values: see `tuples::EACH_PART`)
            let part = |k: i64| Expr::Call { name: super::tuples::EACH_PART.into(), args: vec![Expr::Variable(all.as_str().into()), Expr::Variable(at.as_str().into()), int(k)] };
            each = vec![assign(&vars[0], part(0)), assign(&vars[1], part(1))];
        } else if pairs {
            // (the key, and its value: see `maps.sf`)
            let all = Expr::Variable(all.as_str().into());
            let at = Expr::Variable(at.as_str().into());
            each = vec![
                assign(&vars[0], Expr::Method { receiver: Part::new(all.clone()), method: ("key_at").into(), args: vec![at.clone()].into() }),
                assign(&vars[1], Expr::Method { receiver: Part::new(all), method: ("value_at").into(), args: vec![at].into() }),
            ];
        } else if index.is_some() && go_range {
            // (a map's key, or the index)
            each.push(assign(&vars[0], go_marker(channels::GO_RANGE)));
        } else if index.is_some() {
            each.push(assign(&vars[0], Expr::Variable(at.as_str().into())));
        }
        each.extend(given_out);
        // (C++'s `auto&`: what's put in the variable put back where it came from)
        let body = match (write_through, pairs) {
            (true, false) => {
                // (with where the loop goes through them, for the index's check)
                let mut place = go_marker(CPP_PLACE);
                if let Expr::Call { args, .. } = &mut place {
                    args.push(Expr::Literal(Literal::String(self.location(span.start).into())));
                }
                cpp_write_back(body, vars.last().unwrap(), &|value| IRNode::Store { dst: place.clone(), value })
            }
            (true, true) => {
                let place = Expr::Unary {
                    op: Token::Star,
                    expr: Part::new(Expr::Method { receiver: Part::new(Expr::Variable(all.as_str().into())), method: ("__value_at__").into(), args: vec![Expr::Variable(at.as_str().into())].into() }),
                };
                cpp_write_back(body, &vars[1], &|value| IRNode::Store { dst: place.clone(), value })
            }
            _ => body,
        };
        each.extend(body);
        nodes.push(IRNode::Loop {
            cond: Some(bin(Expr::Variable(at.as_str().into()), Token::Less, count)),
            body: each,
            step: vec![assign(&at, bin(Expr::Variable(at.as_str().into()), Token::Plus, int(1)))],
        });
        Ok(nodes)
    }

    fn parse_iterable(&mut self) -> PResult<Iterable> {
        let peek_is_paren = *self.peek() == Token::LParen;
        let mut iterable = match &self.cur_token {
            // Python's `enumerate(a)`
            Token::Identifier(id) if id == "enumerate" && peek_is_paren => {
                self.advance(); // `enumerate`
                let open = self.cur_span;
                self.advance(); // `(`
                let start = self.cur_span.start;
                let items = self.nested(Self::parse_logic)?;
                let span = Span::new(start, self.prev_end);
                self.expect_closing(Token::RParen, open, "`)`")?;
                return Ok(Iterable::Each { items, span, enumerate: true });
            }
            Token::Identifier(id) if id == "range" && peek_is_paren => self.parse_py_range()?,
            Token::Identifier(id) if id == "reversed" && peek_is_paren => {
                let name = self.cur_span;
                self.advance(); // `reversed`
                let open = self.cur_span;
                self.advance(); // `(`
                let inner = self.parse_iterable()?;
                self.expect_closing(Token::RParen, open, "`)`")?;
                self.reversed_values(inner, "reversed", Span::new(name.start, self.prev_end))
            }
            Token::LParen if self.parenthesized_range() => {
                let open = self.cur_span;
                self.advance();
                let inner = self.parse_iterable()?;
                self.expect_closing(Token::RParen, open, "`)`")?;
                inner
            }
            _ => {
                let at = self.cur_span.start;
                let start = self.parse_logic()?;
                let inclusive = match self.cur_token {
                    Token::DotDot => false,
                    Token::DotDotEq => true,
                    // an array's values
                    _ => return Ok(Iterable::Each { items: start, span: Span::new(at, self.prev_end), enumerate: false }),
                };
                self.advance();
                let end = self.parse_logic()?;
                Iterable::Range { start, end, inclusive }
            }
        };

        // .rev() and .step_by(n), any number, in any order
        while self.cur_token == Token::Dot {
            self.advance();
            let span = self.cur_span;
            let method = match &self.cur_token {
                Token::Identifier(name) => name.clone(),
                _ => return Err(self.unexpected("a method name after `.`")),
            };
            self.advance();
            let open = self.expect(Token::LParen, &format!("`(` after `.{method}`"))?;
            iterable = match method.as_str() {
                "rev" => {
                    self.expect_closing(Token::RParen, open, "`)`")?;
                    self.reversed_values(iterable, "rev", span)
                }
                "step_by" => {
                    let start = self.cur_span.start;
                    let by = self.parse_logic()?;
                    let by_span = Span::new(start, self.prev_end);
                    self.expect_closing(Token::RParen, open, "`)`")?;
                    Iterable::StepBy(Box::new(iterable), by, by_span)
                }
                other => {
                    return Err(Diagnostic::error(format!("a range has no `.{other}()`"))
                        .label(span, "unknown method")
                        .help("ranges have `.rev()` and `.step_by(n)`"));
                }
            };
        }
        Ok(iterable)
    }

    /// `range(stop)`, `range(start, stop)`, `range(start, stop, step)` (Python).
    fn parse_py_range(&mut self) -> PResult<Iterable> {
        let start = self.cur_span.start;
        self.advance(); // `range`
        let open = self.cur_span;
        self.advance(); // `(`
        let mut args = Vec::new();
        if self.cur_token != Token::RParen {
            loop {
                let arg_start = self.cur_span.start;
                let arg = self.parse_logic()?;
                args.push((arg, Span::new(arg_start, self.prev_end)));
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        let mut args = args.into_iter();
        Ok(match (args.next(), args.next(), args.next(), args.next()) {
            (Some((stop, _)), None, None, None) => Iterable::PyRange { start: int(0), stop, step: None },
            (Some((start, _)), Some((stop, _)), None, None) => Iterable::PyRange { start, stop, step: None },
            (Some((start, _)), Some((stop, _)), Some(step), None) => Iterable::PyRange { start, stop, step: Some(step) },
            _ => {
                return Err(Diagnostic::error("`range()` takes 1 to 3 values")
                    .label(Span::new(start, self.prev_end), "wrong number of values")
                    .help("`range(stop)`, `range(start, stop)` or `range(start, stop, step)`"));
            }
        })
    }

    /// Whether the `(` here holds a range (`(0..n).rev()`) rather than starting an expression
    /// (`(a + b)..c`).
    fn parenthesized_range(&self) -> bool {
        let input = &self.lexer.input;
        let mut depth = 0usize;
        let mut in_string = false;
        let mut i = self.cur_span.start;
        while i < input.len() {
            let c = input[i];
            if in_string {
                match c {
                    '\\' => i += 1,
                    '"' => in_string = false,
                    _ => {}
                }
            } else {
                match c {
                    '"' => in_string = true,
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            return false;
                        }
                    }
                    '.' if depth == 1 && input.get(i + 1) == Some(&'.') => return true,
                    '{' | ';' => return false,
                    _ => {}
                }
            }
            i += 1;
        }
        false
    }

    /// What `reversed(...)` or `.rev()` of `inner` goes through: a range the other way, or a list of
    /// a list's or an array's values the other way round (Python's `reversed(xs)`, see
    /// `list_reversed`).
    /// (`name` is how it's written, `reversed` or `rev`; `name_span` is where the call is, from the name.)
    fn reversed_values(&mut self, inner: Iterable, name: &str, name_span: Span) -> Iterable {
        match inner {
            Iterable::Each { items, span, enumerate: false } => {
                let call = self.call_with(name.to_string(), name_span, vec![(items, span)]);
                Iterable::Each { items: call, span, enumerate: false }
            }
            other => Iterable::Rev(Box::new(other)),
        }
    }

    /// Statements (appended to `out`) that work out where a `for ... in` loop starts, its step and
    /// how many rounds it makes; returns the hidden variables holding them: (start, step, rounds).
    fn lower_iterable(&mut self, iterable: Iterable, out: &mut Vec<IRNode>) -> PResult<(Name, String, Name)> {
        let v = |name: &str| Expr::Variable(name.into());
        match iterable {
            // (`.rev()` or `.step_by()` after an array)
            Iterable::Each { span, .. } => Err(Diagnostic::error("`.rev()` and `.step_by()` work on ranges")
                .label(span, "an array")
                .help("go through its indexes instead: `for i in (0..len(a)).rev() { ... a[i] ... }`")),
            Iterable::Range { start, end, inclusive } => {
                let (s, e, step, n) = (self.hidden("start"), self.hidden("end"), self.hidden("step"), self.hidden("rounds"));
                out.push(IRNode::VarDecl(vec![local(&s, None), local(&e, None), local(&step, Some(1)), local(&n, None)]));
                // (a number written in the code is of the end's type: of `2..n` with a `usize` `n`, the rounds are one too. Not
                // of `0..=n`, whose rounds may be one more than that holds)
                let from = match &start {
                    Expr::Literal(Literal::Int(c)) if *c >= i64::from(inclusive) => start.clone(),
                    _ => v(&s),
                };
                out.push(assign(&s, start));
                out.push(assign(&e, end));
                // a..b: b - a rounds; a..=b: one more
                let (nonempty, rounds) = if inclusive {
                    (bin(v(&e), Token::GreaterEqual, from.clone()), bin(bin(v(&e), Token::Minus, from), Token::Plus, int(1)))
                } else {
                    (bin(v(&e), Token::Greater, from.clone()), bin(v(&e), Token::Minus, from))
                };
                out.push(if_then(nonempty, vec![assign(&n, rounds)]));
                Ok((s.into(), step, n.into()))
            }
            Iterable::PyRange { start, stop, step } => {
                let (s, e, st, n) = (self.hidden("start"), self.hidden("stop"), self.hidden("step"), self.hidden("rounds"));
                out.push(IRNode::VarDecl(vec![local(&s, None), local(&e, None), local(&st, Some(1)), local(&n, None)]));
                out.push(assign(&s, start));
                out.push(assign(&e, stop));
                // counting up: (stop - start - 1) / step + 1 rounds, if start < stop; down: the mirror
                let up = if_then(
                    bin(v(&e), Token::Greater, v(&s)),
                    vec![assign(&n, bin(bin(bin(bin(v(&e), Token::Minus, v(&s)), Token::Minus, int(1)), Token::IntDiv, v(&st)), Token::Plus, int(1)))],
                );
                let down = if_then(
                    bin(v(&s), Token::Greater, v(&e)),
                    vec![assign(&n, bin(bin(bin(bin(v(&s), Token::Minus, v(&e)), Token::Minus, int(1)), Token::IntDiv, bin(int(0), Token::Minus, v(&st))), Token::Plus, int(1)))],
                );
                match step {
                    None => out.push(up),
                    Some((step, span)) => match is_const_expr(&step).then(|| const_eval(&step)) {
                        Some(Ok(Literal::Int(0))) => {
                            return Err(Diagnostic::error("`range()` can't have a step of 0").label(span, "this is 0").help("count up with a positive step, down with a negative one"));
                        }
                        Some(Ok(Literal::Int(c))) => {
                            out.push(assign(&st, int(c)));
                            out.push(if c > 0 { up } else { down });
                        }
                        _ => {
                            // known only when the program runs: a step of 0 makes no rounds
                            out.push(assign(&st, step));
                            out.push(if_then(bin(v(&st), Token::Greater, int(0)), vec![up]));
                            out.push(if_then(bin(v(&st), Token::Less, int(0)), vec![down]));
                        }
                    },
                }
                Ok((s.into(), st, n.into()))
            }
            Iterable::Rev(inner) => {
                let (s, step, n) = self.lower_iterable(*inner, out)?;
                // start at the last value and go the other way
                out.push(assign(&s, bin(v(&s), Token::Plus, bin(bin(v(&n), Token::Minus, int(1)), Token::Star, v(&step)))));
                out.push(assign(&step, bin(int(0), Token::Minus, v(&step))));
                Ok((s, step, n))
            }
            Iterable::StepBy(inner, by, span) => {
                if let Some(Ok(Literal::Int(c))) = is_const_expr(&by).then(|| const_eval(&by))
                    && c < 1
                {
                    return Err(Diagnostic::error("`step_by()` needs a step of 1 or more").label(span, format!("this is {c}")).help("to count down, use `.rev()`"));
                }
                let (s, step, n) = self.lower_iterable(*inner, out)?;
                let k = self.hidden("by");
                out.push(IRNode::VarDecl(vec![local(&k, None)]));
                out.push(assign(&k, by));
                // every k-th value: (rounds - 1) / k + 1 of them; a step below 1 makes no rounds
                out.push(IRNode::If {
                    cond: bin(v(&k), Token::Greater, int(0)),
                    then_branch: vec![
                        if_then(bin(v(&n), Token::Greater, int(0)), vec![assign(&n, bin(bin(bin(v(&n), Token::Minus, int(1)), Token::IntDiv, v(&k)), Token::Plus, int(1)))]),
                        assign(&step, bin(v(&step), Token::Star, v(&k))),
                    ],
                    else_branch: Some(vec![assign(&n, int(0))]),
                });
                Ok((s, step, n))
            }
        }
    }

    /// `break` / `continue`, optionally with a label: `break 'outer;` or `break outer;`.
    fn parse_break(&mut self) -> PResult<IRNode> {
        let is_break = self.at_keyword("break");
        let word = if is_break { "break" } else { "continue" };
        let span = self.cur_span;
        self.advance();

        let label = match &self.cur_token {
            Token::Label(name) => Some((name.clone(), format!("'{name}"), self.cur_span)),
            // `break outer`: only if a loop around has that label (otherwise it's the next statement)
            Token::Identifier(name) if self.loops.iter().any(|l| l.as_deref() == Some(name.as_str())) => {
                Some((*name, name.to_string(), self.cur_span))
            }
            _ => None,
        };
        if label.is_some() {
            self.advance();
        }
        if self.loops.is_empty() {
            return Err(Diagnostic::error(format!("`{word}` outside of a loop")).label(span, format!("can't `{word}` here")));
        }
        let depth = match label {
            None if is_break => 0,
            // (C's `switch` is a loop of its own that `break` leaves; `continue` is the loop's around it)
            None => match self.loops.iter().rev().position(|l| l.as_deref() != Some(matching::SWITCH)) {
                Some(depth) => depth,
                None => return Err(Diagnostic::error("`continue` outside of a loop").label(span, "can't `continue` here")),
            },
            Some((name, written, label_span)) => match self.loops.iter().rev().position(|l| l.as_deref() == Some(name.as_str())) {
                Some(depth) => depth,
                None => {
                    return Err(Diagnostic::error(format!("no loop labelled `{written}` around this `{word}`"))
                        .label(label_span, "unknown label")
                        .help(format!("label the loop to {word}: `{written}: for ... {{ ... }}`")));
                }
            },
        };
        self.optional_semicolon();
        self.flows.push(Flow::Exit { next_round: !is_break });
        Ok(if is_break { IRNode::Break(depth) } else { IRNode::Continue(depth) })
    }

    // ---------------------------------------------------------------- expressions

    // Precedence, loosest first (C's order; Python's `and`/`or`/`not` and chained comparisons):
    //
    //   ?:          cond ? a : b               right to left
    //   || or
    //   && and
    //   not         Python's: `not a == b` is `not (a == b)`
    //   |  ^  &     can't be mixed with comparisons without parentheses (see `parse_bits`)
    //   == != < <= > >=                        chained like Python: `a < b < c`
    //   << >>
    //   + -
    //   * / %
    //   - ! ~ * &   prefix, and `[i]` after

    /// One statement as a body (C's `if (x) return 1;`), in a scope of its own.
    fn single_statement(&mut self) -> PResult<Vec<IRNode>> {
        self.push_scope();
        let statement = self.parse_statement();
        self.pop_scope(self.prev_end);
        statement
    }

    /// The condition of an `if` or `while`, up to its body. C's `if (cond) statement;` has the
    /// condition in parentheses and one statement after it instead of a block (`single_body` is
    /// set); otherwise the condition is the whole expression before the `{` or `:`, which may
    /// start with parentheses too (`if (a + b) % 2 == 0 { ... }`).
    fn condition_before_body(&mut self) -> PResult<Expr> {
        if !self.c_statement_follows() {
            return self.condition();
        }
        let open = self.cur_span;
        self.advance(); // `(`
        let cond = self.condition()?;
        self.expect_closing(Token::RParen, open, "`)` after the condition")?;
        self.single_body = true;
        Ok(cond)
    }

    /// At `(`: whether it holds a whole C condition followed by one statement, and not the start of
    /// a longer condition before a block. After the matching `)`, a `{` or `:` opens a block as
    /// usual; a statement's keyword starts one; otherwise a `;` (or the block's end) reached before
    /// any `{` means a statement.
    fn c_statement_follows(&mut self) -> bool {
        if self.cur_token != Token::LParen {
            return false;
        }
        let (mut depth, mut n) = (1usize, 0usize);
        loop {
            match self.peek_nth(n) {
                Token::LParen => depth += 1,
                Token::RParen => depth -= 1,
                Token::EOF => return false,
                _ => {}
            }
            n += 1;
            if depth == 0 {
                break;
            }
        }
        match self.peek_nth(n).clone() {
            Token::LBrace | Token::Colon | Token::EOF => return false,
            Token::Identifier(word) if matches!(word.as_str(), "return" | "break" | "continue" | "if" | "for" | "while" | "do" | "loop") => return true,
            _ => {}
        }
        let mut depth = 0usize;
        loop {
            match self.peek_nth(n) {
                Token::LParen | Token::LBracket => depth += 1,
                Token::RParen | Token::RBracket if depth > 0 => depth -= 1,
                Token::LBrace if depth == 0 => return false,
                Token::SemiColon | Token::RBrace | Token::EOF if depth == 0 => return true,
                Token::EOF => return false,
                _ => {}
            }
            n += 1;
        }
    }

    /// A condition (of `if`, `while`, ...): an expression that's true or false.
    fn condition(&mut self) -> PResult<Expr> {
        let start = self.cur_span.start;
        let cond = self.parse_logic()?;
        self.checks.push(Check::Truth { value: cond.clone(), span: Span::new(start, self.prev_end), op: None });
        Ok(cond)
    }

    /// A whole expression.
    fn parse_logic(&mut self) -> PResult<Expr> {
        let start = self.cur_span.start;
        let cond = self.parse_or()?;
        // Python's `a if cond else b` (on one line): `cond ? a : b`
        if self.at_keyword("if") && !self.on_new_line() && self.lookup("if").is_none() {
            let value_span = Span::new(start, self.prev_end);
            self.advance(); // `if`
            let at = self.cur_span.start;
            let test = self.parse_or()?;
            self.checks.push(Check::Truth { value: test.clone(), span: Span::new(at, self.prev_end), op: None });
            if !self.at_keyword("else") {
                return Err(self.unexpected("`else`")
                    .secondary(value_span, "this is the value when the condition is true")
                    .help("a value that depends on a condition needs both: `a if cond else b` (or `cond ? a : b`)"));
            }
            self.advance(); // `else`
            let known = self.narrowed.len();
            let said = self.narrows(&test, false);
            self.narrowed.extend(said);
            let otherwise = self.parse_logic();
            self.narrowed.truncate(known);
            // (the value was read before the condition: an optional it says isn't nothing is what it holds there)
            let mut then = cond;
            for v in self.narrows(&test, true) {
                narrow(&mut then, &v);
            }
            return Ok(Expr::Ternary { cond: Part::new(test), then: Part::new(then), otherwise: Part::new(otherwise?) });
        }
        if self.cur_token != Token::Question {
            return Ok(cond);
        }
        // `a ?? b` (JavaScript, C#, Swift), `a ?: b` (Kotlin): what `a` holds, or `b` if it's nothing
        if matches!(self.peek(), Token::Question | Token::Colon) {
            self.advance();
            self.advance();
            let otherwise = self.parse_logic()?;
            return Ok(self.kept(cond, |a| Expr::Ternary { cond: Part::new(is_some(a.clone())), then: Part::new(held(a)), otherwise: Part::new(otherwise) }));
        }
        self.checks.push(Check::Truth { value: cond.clone(), span: Span::new(start, self.prev_end), op: None });
        let question = self.cur_span;
        self.advance(); // `?`
        // (each side knows what the condition says of optionals: `x != null ? x + 1 : 0`)
        let known = self.narrowed.len();
        let said = self.narrows(&cond, true);
        self.narrowed.extend(said);
        let then = self.parse_logic();
        self.narrowed.truncate(known);
        let then = then?;
        if self.cur_token != Token::Colon {
            return Err(self.unexpected("`:`").secondary(question, "this `?` needs a `:` and a value for when the condition is false"));
        }
        self.advance(); // `:`
        let said = self.narrows(&cond, false);
        self.narrowed.extend(said);
        let otherwise = self.parse_logic();
        self.narrowed.truncate(known);
        Ok(Expr::Ternary { cond: Part::new(cond), then: Part::new(then), otherwise: Part::new(otherwise?) })
    }

    fn parse_or(&mut self) -> PResult<Expr> {
        self.logical(Token::OrOr, "or", Self::parse_and)
    }

    fn parse_and(&mut self) -> PResult<Expr> {
        self.logical(Token::AndAnd, "and", Self::parse_not)
    }

    /// Operands read by `operand` joined by `op` (or its word, Python's `and`/`or`); each must be
    /// true or false.
    fn logical(&mut self, op: Token, word: &str, operand: fn(&mut Self) -> PResult<Expr>) -> PResult<Expr> {
        let start = self.cur_span.start;
        let mut expr = operand(self)?;
        let mut span = Span::new(start, self.prev_end);
        while self.cur_token == op || self.at_keyword(word) {
            self.checks.push(Check::Truth { value: expr.clone(), span, op: None });
            self.advance();
            let at = self.cur_span.start;
            // (`x != null && x > 3`: on the right, `x` is what it holds; `x == null || ...` too)
            let known = self.narrowed.len();
            let said = self.narrows(&expr, op == Token::AndAnd);
            self.narrowed.extend(said);
            let rhs = operand(self);
            self.narrowed.truncate(known);
            let rhs = rhs?;
            span = Span::new(at, self.prev_end);
            self.checks.push(Check::Truth { value: rhs.clone(), span, op: None });
            expr = bin(expr, op.clone(), rhs);
        }
        Ok(expr)
    }

    /// Python's `not`, which covers a whole comparison (`!` binds tightly, like in C).
    fn parse_not(&mut self) -> PResult<Expr> {
        if self.at_keyword("not") {
            self.advance();
            let start = self.cur_span.start;
            let inner = self.parse_not()?;
            self.checks.push(Check::Truth { value: inner.clone(), span: Span::new(start, self.prev_end), op: Some(Token::Bang) });
            return Ok(Expr::Unary { op: Token::Bang, expr: Part::new(inner) });
        }
        Ok(self.parse_bits(0)?.expr)
    }

    /// `|` (level 0), `^` (1) and `&` (2), each binding tighter than the one before.
    ///
    /// Their operands can't be comparisons without parentheses: C reads `a & b == c` as
    /// `a & (b == c)`, Rust and Python as `(a & b) == c`, so Surf asks which one is meant.
    fn parse_bits(&mut self, level: usize) -> PResult<Operand> {
        if level == 3 {
            return self.parse_comparison();
        }
        let op = [Token::Pipe, Token::Caret, Token::Ampersand][level].clone();
        let mut left = self.parse_bits(level + 1)?;
        while self.cur_token == op {
            self.advance();
            let right = self.parse_bits(level + 1)?;
            if left.comparison.is_some() || right.comparison.is_some() {
                return Err(self.mixed_bits_and_comparison(&left, &op, &right));
            }
            let (a, b) = (Part::new(left.expr), Part::new(right.expr));
            self.checks.push(Check::Operator { op: op.clone(), left: (a.clone(), left.span), right: (b.clone(), right.span) });
            let span = Span::new(left.span.start, right.span.end);
            left = Operand { expr: bin(a, op.clone(), b), span, comparison: None };
        }
        Ok(left)
    }

    fn mixed_bits_and_comparison(&self, left: &Operand, op: &Token, right: &Operand) -> Diagnostic {
        let text = |from: usize, to: usize| -> String { self.lexer.input[from..to].iter().collect() };
        let whole = Span::new(left.span.start, right.span.end);
        let (cmp, c_reading, other_reading) = match (&left.comparison, &right.comparison) {
            // `x == y & r`: C groups `(x == y) & r`, Rust and Python `x == (y & r)`
            (Some(cmp), _) => (
                cmp,
                format!("({}){}", text(left.span.start, left.span.end), text(left.span.end, whole.end)),
                format!("{}({})", text(whole.start, cmp.last.start), text(cmp.last.start, whole.end)),
            ),
            // `l & x == y`: C groups `l & (x == y)`, Rust and Python `(l & x) == y`
            (None, Some(cmp)) => (
                cmp,
                format!("{}({})", text(whole.start, right.span.start), text(right.span.start, right.span.end)),
                format!("({}){}", text(whole.start, cmp.first.end), text(cmp.first.end, whole.end)),
            ),
            (None, None) => unreachable!("only called when an operand is a comparison"),
        };
        Diagnostic::error(format!("`{}` next to `{}` needs parentheses", op.symbol(), cmp.op.symbol()))
            .label(whole, "C and Rust/Python group this differently")
            .help(format!("write `{other_reading}` (as Rust and Python read it) or `{c_reading}` (as C does)"))
    }

    /// Comparisons. Several in a row are chained, as in Python: `a < b <= c` means `a < b` and
    /// `b <= c`, with `b` evaluated once.
    fn parse_comparison(&mut self) -> PResult<Operand> {
        let start = self.cur_span.start;
        let first = self.parse_pipe()?;
        let first_span = Span::new(start, self.prev_end);
        // Python's `x is None` and `x is not None`
        if self.at_keyword("is") && self.lookup("is").is_none() {
            let nothing_word = |t: &Token| matches!(t, Token::Identifier(w) if matches!(w.as_str(), "None" | "null" | "nil"));
            let negated = matches!(self.peek(), Token::Identifier(w) if w == "not") && nothing_word(self.peek_nth(1));
            if negated || nothing_word(self.peek()) {
                self.advance(); // `is`
                if negated {
                    self.advance();
                }
                let at = self.cur_span;
                self.advance(); // `None`
                let op = if negated { Token::BangEqual } else { Token::EqualEqual };
                let span = Span::new(start, self.prev_end);
                self.checks.push(Check::Operator { op: op.clone(), left: (Part::new(first.clone()), first_span), right: (Part::new(nothing()), at) });
                return Ok(Operand { expr: bin(first, op, nothing()), span, comparison: None });
            }
        }
        // Python's `x in s` and `x not in s`: whether string `s` has `x` in it (`s.contains(x)`)
        let not_in = self.at_keyword("not") && matches!(self.peek(), Token::Identifier(w) if w == "in");
        if (self.at_keyword("in") || not_in) && !self.in_for_header {
            if not_in {
                self.advance();
            }
            self.advance(); // `in`
            let at = self.cur_span.start;
            if self.cur_token == Token::LBrace {
                self.set_wanted = Some(false);
            }
            let whole = self.parse_pipe();
            self.set_wanted = None;
            let whole = whole?;
            let whole_span = Span::new(at, self.prev_end);
            let span = Span::new(start, self.prev_end);
            // `x in {a, b, c}` and `x in (a, b, c)`, values written out: `x == a || x == b || x ==
            // c` (`x` a name or a value written out, worked out once)
            if let Expr::Call { name, args } = &whole
                && (name == super::maps::SET_LITERAL || name == super::tuples::LITERAL)
                && !args.is_empty()
                && matches!(first, Expr::Variable(_) | Expr::Literal(_))
            {
                let mut any: Option<Expr> = None;
                for value in args {
                    self.checks.push(Check::Operator { op: Token::EqualEqual, left: (Part::new(first.clone()), first_span), right: (Part::new(value.clone()), whole_span) });
                    let one = bin(first.clone(), Token::EqualEqual, value.clone());
                    any = Some(match any {
                        Some(before) => bin(before, Token::OrOr, one),
                        None => one,
                    });
                }
                let any = any.unwrap_or_else(|| int(0));
                let expr = if not_in { Expr::Unary { op: Token::Bang, expr: Part::new(any) } } else { any };
                return Ok(Operand { expr, span, comparison: None });
            }
            self.checks.push(Check::Method { receiver: Part::new(whole.clone()), method: "contains".to_string(), args: vec![(first.clone(), first_span)], span, call: span, receiver_span: whole_span });
            let found = Expr::Method { receiver: Part::new(whole), method: ("contains").into(), args: vec![first].into() };
            let expr = if not_in { Expr::Unary { op: Token::Bang, expr: Part::new(found) } } else { found };
            return Ok(Operand { expr, span, comparison: None });
        }
        if !is_comparison(&self.cur_token) {
            return Ok(Operand { expr: first, span: first_span, comparison: None });
        }
        let op = self.cur_token.clone();
        let mut operands = vec![first];
        let mut ops = Vec::new();
        let mut last = first_span;
        let mut spans = vec![first_span];
        while is_comparison(&self.cur_token) {
            ops.push(self.cur_token.clone());
            self.advance();
            let operand_start = self.cur_span.start;
            // (values in braces compared with something: a set's, `a <= {1, 2}`)
            if self.cur_token == Token::LBrace {
                self.set_wanted = Some(false);
            }
            let operand = self.parse_pipe();
            self.set_wanted = None;
            operands.push(operand?);
            last = Span::new(operand_start, self.prev_end);
            spans.push(last);
        }
        let expr = if ops.len() == 1 {
            let right = Part::new(operands.pop().unwrap());
            let left = Part::new(operands.pop().unwrap());
            let op = ops.pop().unwrap();
            self.checks.push(Check::Operator { op: op.clone(), left: (left.clone(), first_span), right: (right.clone(), last) });
            bin(left, op, right)
        } else {
            self.checks.push(Check::Chained { operands: operands.iter().cloned().zip(spans).collect() });
            Expr::Chain { operands, ops: ops.into() }
        };
        Ok(Operand { expr, span: Span::new(start, self.prev_end), comparison: Some(Comparison { op, first: first_span, last }) })
    }

    /// Pipes: `value |> target`, read left to right, each one's result going into the next. They
    /// bind looser than arithmetic and tighter than comparisons, as in Elixir:
    /// `a + b |> f() == c` is `f(a + b) == c`.
    fn parse_pipe(&mut self) -> PResult<Expr> {
        let start = self.cur_span.start;
        let mut expr = self.parse_shift()?;
        while self.cur_token == Token::PipeForward {
            let span = Span::new(start, self.prev_end);
            let pipe = self.cur_span;
            self.advance(); // `|>`
            expr = self.pipe_into(expr, span, pipe)?;
        }
        Ok(expr)
    }

    /// What `value |>` (written at `span`, its `|>` at `pipe`) goes into; the current token is
    /// the one after `|>`.
    ///
    /// - a call: `x |> f(a)` is `f(x, a)`, and `x |> list.push()` is `list.push(x)`; with `_`
    ///   among the arguments the value goes there instead: `x |> f(a, _)`
    /// - a name alone: `x |> f` is `f(x)`, `x |> int` converts
    /// - `.name` and `.name(...)`: the value's own field or method (`x |> .abs()`)
    /// - `as T`: a conversion
    /// - `print`, in a statement of its own
    /// - any other expression with `_` in it: `x |> _ * 2 + 1`
    fn pipe_into(&mut self, value: Expr, span: Span, pipe: Span) -> PResult<Expr> {
        if self.piped_print.is_some() {
            return Err(Diagnostic::error("`print` ends a pipe").label(pipe, "nothing comes out of `print` to pipe on").help("put `print` last"));
        }
        // a lambda (`x |> |v| v * 2`), or a variable that holds a function (`x |> f`): called
        // with the value
        let alone = !matches!(self.peek(), Token::LParen | Token::Dot | Token::LBracket);
        let held = alone && matches!(&self.cur_token, Token::Identifier(id) if self.lookup(id).is_some());
        if self.at_lambda() || held {
            let start = self.cur_span.start;
            let callee = if held {
                let Token::Identifier(id) = self.cur_token.clone() else { unreachable!() };
                let name = self.variable(&id, self.cur_span);
                self.advance();
                Expr::Variable(name.into())
            } else {
                self.stage_lambda = true;
                let lambda = self.parse_factor();
                self.stage_lambda = false;
                lambda?
            };
            let callee_span = Span::new(start, self.prev_end);
            let whole = Span::new(span.start, self.prev_end);
            self.checks.push(Check::Called { callee: Part::new(callee.clone()), callee_span, args: 1, span: whole, piped: Some(span) });
            self.checks.push(Check::ValueArg { callee: Part::new(callee.clone()), index: 0, value: value.clone(), span });
            return Ok(Expr::Method { receiver: Part::new(callee), method: structs::CALL_VALUE.into(), args: vec![value].into() });
        }
        match self.cur_token.clone() {
            Token::Dot if matches!(self.peek(), Token::Identifier(_)) => {
                let own = if self.at_method() { self.parse_method(value, span.start)? } else { self.member_access(value, span)? };
                return self.postfix(own, span.start);
            }
            Token::Identifier(_) if self.at_as() => {
                self.advance(); // `as`
                let (ty, _) = self.parse_type()?;
                return Ok(self.cast(value, ty, span));
            }
            Token::Identifier(id) if id == "print" && self.lookup("print").is_none() => {
                if !self.simple_target || self.nesting > 0 {
                    let error = Diagnostic::error("`print` can only end a pipe that's a statement of its own")
                        .label(self.cur_span, "this pipe's result is used")
                        .help("`print` gives no value: print the whole expression with `print(...)`");
                    // (past the `print` and its values, so that only this is reported)
                    self.advance();
                    if self.cur_token == Token::LParen {
                        let mut depth = 0usize;
                        loop {
                            match self.cur_token {
                                Token::LParen => depth += 1,
                                Token::RParen => depth -= 1,
                                Token::EOF => break,
                                _ => {}
                            }
                            self.advance();
                            if depth == 0 {
                                break;
                            }
                        }
                    }
                    return Err(error);
                }
                let print = self.print_with(Some((value, span)))?;
                self.piped_print = Some(print);
                return Ok(Expr::Call { name: PIPED_PRINT.into(), args: Vec::new() });
            }
            Token::Identifier(id) if id != "_" => {
                let conversion = self.conversion_type_here(&id).or_else(|| builtin_conversion(&id).map(|(ty, _)| ty)).filter(|_| self.lookup(&id).is_none());
                match self.pipe_head() {
                    // (read where it stands by `parse_factor`, so that `x |> twice + 1` is
                    // `twice(x) + 1`, as `x |> add(1) + 1` is `add(x, 1) + 1`)
                    Head::Bare if self.names_function(&id) => {
                        self.pipe_bare = Some((value, span, self.cur_span.start));
                        let target = self.parse_shift();
                        self.pipe_bare = None;
                        return target;
                    }
                    // `x |> int()`
                    Head::Call { placeholder: false, .. } if conversion.is_some() && *self.peek_nth(1) == Token::RParen => {
                        self.advance(); // the name
                        self.advance(); // `(`
                        self.advance(); // `)`
                        return Ok(self.cast(value, conversion.unwrap(), span));
                    }
                    Head::Call { open, placeholder: false } => {
                        self.pipe_first = Some((value, span, open));
                        let start = self.cur_span.start;
                        let target = self.parse_shift();
                        let left = self.pipe_first.take();
                        let target = target?;
                        if left.is_some() {
                            return Err(Diagnostic::error("can't tell where the piped value goes")
                                .label(Span::new(start, self.prev_end), "not a call of a function or method")
                                .secondary(span, "the value piped")
                                .help("write `_` where it goes, such as `x |> Point(_, 2)`"));
                        }
                        return Ok(target);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        // an expression that says where the value goes: `x |> _ * 2`, `x |> f(1, _)`
        let kept = !repeatable(&value);
        let stands_in = if kept {
            self.pipe_temps += 1;
            Expr::Variable(format!("{}_.pipe{}{VAR_NAME_EXTENSION}", self.current_func.clone().unwrap_or_default(), self.pipe_temps).into())
        } else {
            value.clone()
        };
        self.pipes.push(Piped { value: stands_in.clone(), uses: 0 });
        let start = self.cur_span.start;
        let target = self.parse_shift();
        let piped = self.pipes.pop().expect("pushed above");
        let target = target?;
        if piped.uses == 0 {
            return Err(Diagnostic::error("the piped value isn't used")
                .label(Span::new(start, self.prev_end), "nothing here takes it")
                .secondary(span, "the value piped")
                .help("pipe into a function (`x |> f` or `x |> f(...)`), or write `_` where the value goes (`x |> _ + 1`)"));
        }
        if !kept {
            return Ok(target);
        }
        let Expr::Variable(name) = stands_in else { unreachable!("a kept value is a variable") };
        if piped.uses > 1 {
            self.checks.push(Check::Piped { value: value.clone(), span });
        }
        Ok(Expr::Bind { name, value: Part::new(value), body: Part::new(target) })
    }

    /// What the tokens from the current one (a name) are, for a pipe: a name alone, a call
    /// (`f(...)`, `a.b(...)`, `A::b(...)`) or something else.
    fn pipe_head(&mut self) -> Head {
        let mut k = 0;
        while matches!(self.peek_nth(k).clone(), Token::Dot | Token::ColonColon | Token::Arrow) && matches!(self.peek_nth(k + 1).clone(), Token::Identifier(_)) {
            k += 2;
        }
        if *self.peek_nth(k) != Token::LParen {
            return if k == 0 { Head::Bare } else { Head::Other };
        }
        let open = self.peeked[k].1.start;
        Head::Call { open, placeholder: self.placeholders_from(k + 1) > 0 }
    }

    /// How many `_`s are written before the `)` that closes a `(` just before the token `n`
    /// tokens ahead.
    ///
    /// (Those in what a pipe written there goes into are that pipe's: in `x |> f(y |> g(_))` the
    /// `_` is `y`.)
    fn placeholders_from(&mut self, mut n: usize) -> usize {
        let mut depth = 1usize;
        let mut found = 0;
        // inside what a pipe at this depth goes into (up to a `,` or the group's end)
        let mut inner: Option<usize> = None;
        loop {
            match self.peek_nth(n).clone() {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        return found;
                    }
                    if inner.is_some_and(|d| depth < d) {
                        inner = None;
                    }
                }
                Token::PipeForward if inner.is_none() => inner = Some(depth),
                Token::Comma if inner == Some(depth) => inner = None,
                Token::Identifier(word) if word == "_" && inner.is_none() => found += 1,
                Token::EOF => return found,
                _ => {}
            }
            n += 1;
        }
    }

    /// How many `_`s are written from the current token to the `)` closing the `(` before it
    /// (`print`'s: its values are simple enough to count token by token).
    fn placeholders_ahead(&mut self) -> usize {
        let mut depth = 1usize;
        let mut found = 0;
        let mut token = self.cur_token.clone();
        let mut n = 0;
        loop {
            match token {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        return found;
                    }
                }
                Token::Identifier(word) if word == "_" => found += 1,
                Token::EOF => return found,
                _ => {}
            }
            token = self.peek_nth(n).clone();
            n += 1;
        }
    }

    fn placeholder_ahead(&mut self) -> bool {
        self.placeholders_ahead() > 0
    }

    /// Whether `name` alone after `|>` is a function to call (`x |> double`): not a variable, a
    /// field, a struct or a keyword.
    fn names_function(&self, name: &str) -> bool {
        self.lookup(name).is_none()
            && !self.global_names.contains(name)
            && !self.names_field(name)
            && !KEYWORDS.contains(&name)
            && self.struct_here(name).is_none()
    }

    /// A call of `name` (written at `name_span`) with `args`, each with where it's written.
    fn call_with(&mut self, name: String, name_span: Span, args: Vec<(Expr, Span)>) -> Expr {
        let name = self.own_name(name, name_span);
        if super::vectors::lanewise_function(&name) && self.lookup(&name).is_none() {
            self.checks.push(Check::Lanes { func: name.clone(), args: args.clone() });
        }
        for (index, (value, span)) in args.iter().enumerate() {
            self.checks.push(Check::Arg { func: name.clone(), index, value: value.clone(), span: *span });
            self.moving(value, *span, Into::Arg(name.as_str().into(), index));
        }
        let from = self.current_func.clone().unwrap_or_default();
        self.calls.push(CallSite { name: name.as_str().into(), args: args.len(), span: name_span, used: true, from, checks: self.checks.len(), last: false });
        Expr::Call { name: name.into(), args: args.into_iter().map(|(value, _)| value).collect() }
    }

    fn parse_shift(&mut self) -> PResult<Expr> {
        self.binary_level(&[Token::Shl, Token::Shr], Self::parse_expression)
    }

    fn parse_expression(&mut self) -> PResult<Expr> {
        self.binary_level(&[Token::Plus, Token::Minus], Self::parse_term)
    }

    fn parse_term(&mut self) -> PResult<Expr> {
        // (`@`: Python's matrix product, a struct's `__matmul__`)
        self.binary_level(&[Token::Star, Token::Slash, Token::Percent, Token::IntDiv, Token::AtSign], Self::parse_cast)
    }

    /// An operand followed by any number of `as T` (Rust): `x as u8`, `n as char`. As in Rust,
    /// `as` comes after `-`, `*` and `&` (`-x as u8` is `(-x) as u8`) and before `*` and `/`.
    fn parse_cast(&mut self) -> PResult<Expr> {
        let start = self.cur_span.start;
        let mut expr = self.parse_factor()?;
        // `as const` is TypeScript's read-only declaration, handled by the declaration
        // (`x as complex`: a number made a struct by its `__coerce__`, see `operators`)
        while self.at_as() && (*self.peek() == Token::Star || matches!(self.peek().clone(), Token::Identifier(word) if self.value_type_here(&word) || self.struct_names.contains(&word))) {
            let span = Span::new(start, self.prev_end);
            self.advance(); // `as`
            self.after_as = true;
            let ty = self.parse_type();
            self.after_as = false;
            let (ty, _) = ty?;
            expr = self.cast(expr, ty, span);
        }
        Ok(expr)
    }

    /// At `(` of a C cast, `(char)x` or `(u8*)p`: a type name (one that isn't also a variable
    /// here), maybe `*`s, then `)`. (`(byte(x) & 15)` is a Go-style conversion in parentheses.)
    fn at_c_cast(&mut self) -> bool {
        let name = match self.peek().clone() {
            Token::Identifier(word) if self.value_type_here(&word) => word,
            _ => return false,
        };
        let mut n = 1;
        // (C's `(unsigned int)x`, `(long long)x`)
        if matches!(name.as_str(), "unsigned" | "signed" | "long" | "short") {
            while matches!(self.peek_nth(n).clone(), Token::Identifier(word) if C_NUMBER_WORDS.contains(&word.as_str())) {
                n += 1;
            }
        }
        while *self.peek_nth(n) == Token::Star {
            n += 1;
        }
        *self.peek_nth(n) == Token::RParen && self.lookup(&name).is_none()
    }

    /// `expr` (written at `span`) turned into `ty`; checked once types are known.
    fn cast(&mut self, expr: Expr, ty: Type, span: Span) -> Expr {
        self.checks.push(Check::Cast { value: expr.clone(), ty: ty.clone(), span });
        // `int(s)` and `float(s)` of a string stop the program if it spells no number: the value
        // keeps where it's written (anything that might be a string: not a number or a character)
        // (and a number turned into an enum's value must be one of its values' numbers)
        let number = matches!(ty, Type::Int | Type::Float | Type::F32 | Type::Enum(_));
        let plain = match &expr {
            Expr::Literal(Literal::Int(_) | Literal::Float(_) | Literal::Char(_)) | Expr::Unary { .. } | Expr::Cast { .. } | Expr::At { .. } | Expr::Chain { .. } => true,
            // (strings are joined by `+` and repeated by `*`; no other operator gives one)
            Expr::Binary { op, .. } => !matches!(op, Token::Plus | Token::Star),
            _ => false,
        };
        let expr = if number && !plain { Expr::At { expr: Part::new(expr), at: self.location(span.start).into() } } else { expr };
        Expr::Cast { expr: Part::new(expr), ty }
    }

    /// `body` of `value`, which it may read more than once: a value that calls something is
    /// worked out once and kept (see `Expr::Bind`).
    pub(crate) fn kept(&mut self, value: Expr, body: impl FnOnce(Expr) -> Expr) -> Expr {
        if repeatable(&value) {
            return body(value);
        }
        let name = self.hidden("kept");
        Expr::Bind { name: name.as_str().into(), value: Part::new(value), body: Part::new(body(Expr::Variable(name.into()))) }
    }

    /// What optional `value` holds; if it's nothing the program stops, saying where (`at`) and
    /// `why` (text, if given): `opt!`, `opt!!`, `opt.unwrap()`, `opt.expect("why")`.
    pub(crate) fn forced(&mut self, value: Expr, at: usize, why: Option<Expr>) -> Expr {
        let said = vec![why.unwrap_or(nothing()), Expr::Literal(Literal::String(self.location(at).into()))];
        // (what stops the program has no type of its own: the whole is what the optional holds)
        let stop = Expr::Cast { expr: Part::new(Expr::Call { name: ("__sf_none_used").into(), args: said }), ty: Type::Infer };
        self.kept(value, |a| Expr::Ternary { cond: Part::new(is_some(a.clone())), then: Part::new(held(a)), otherwise: Part::new(stop) })
    }

    /// A string put together from pieces, after `Token::Format` or `format!`; the current token
    /// is `(`: the template (text with `{}` placeholders), then a value for each. It's a call of
    /// `strings::FORMAT`, which `lower` turns into the pieces' calls.
    fn format_call(&mut self, start: usize) -> PResult<Expr> {
        let open = self.expect(Token::LParen, "`(`")?;
        let (template, template_span) = match self.cur_token.clone() {
            Token::StringLiteral(text) => (text, self.cur_span),
            _ => {
                return Err(self.unexpected("a string with `{}` placeholders").help("for example `format!(\"{} is {}\", name, age)`"));
            }
        };
        self.advance();
        let mut values = Vec::new();
        while self.cur_token == Token::Comma {
            self.advance();
            if self.cur_token == Token::RParen {
                break;
            }
            let at = self.cur_span.start;
            let value = self.nested(Self::parse_logic)?;
            values.push((value, Span::new(at, self.prev_end)));
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        self.format_of(template.to_string(), template_span, values, Span::new(start, self.prev_end))
    }

    /// The string `template` makes of `values` (each with where it's written).
    pub(crate) fn format_of(&mut self, template: String, template_span: Span, values: Vec<(Expr, Span)>, span: Span) -> PResult<Expr> {
        let holes = super::format::parse_braces(&template).iter().filter(|p| matches!(p, super::format::Piece::Hole(_))).count();
        if holes != values.len() {
            return Err(Diagnostic::error(format!("the string has {} but {}", count(holes, "`{}` placeholder"), given(values.len())))
                .label(template_span, format!("{}", count(holes, "placeholder")))
                .label(span, format!("{}", count(values.len(), "value")))
                .help("give a value for each `{}`; a brace itself is written twice: `{{`"));
        }
        for (value, at) in &values {
            self.checks.push(Check::InString { value: value.clone(), span: *at });
        }
        let mut args = vec![Expr::Literal(Literal::String(template.into()))];
        args.extend(values.into_iter().map(|(value, _)| value));
        Ok(Expr::Call { name: super::strings::FORMAT.into(), args })
    }

    /// Operands read by `operand`, joined left to right by any of `ops`; each pair's types are
    /// checked later.
    fn binary_level(&mut self, ops: &[Token], operand: fn(&mut Self) -> PResult<Expr>) -> PResult<Expr> {
        let start = self.cur_span.start;
        let mut expr = operand(self)?;
        while let Some(op) = self.operator_here(ops) {
            if self.star_starts_statement() {
                break;
            }
            let left_span = Span::new(start, self.prev_end);
            let op_span = self.cur_span;
            self.advance();
            let right_start = self.cur_span.start;
            // (values in braces after a set's operator: a set's)
            if self.cur_token == Token::LBrace && matches!(op, Token::Pipe | Token::Ampersand | Token::Minus | Token::Caret) {
                self.set_wanted = Some(false);
            }
            let rhs = operand(self);
            self.set_wanted = None;
            let rhs = rhs?;
            // (two texts written out are one, `"a long one " + "in two parts"`)
            if let (Expr::Literal(Literal::String(text)), Token::Plus, Expr::Literal(Literal::String(more))) = (&mut expr, &op, &rhs) {
                *text = (text.to_string() + more).into();
                continue;
            }
            let right_span = Span::new(right_start, self.prev_end);
            let (left, rhs) = (Part::new(expr), Part::new(rhs));
            self.checks.push(Check::Operator { op: op.clone(), left: (left.clone(), left_span), right: (rhs.clone(), right_span) });
            expr = self.binary(left, op, rhs, op_span);
        }
        Ok(expr)
    }

    /// Whether the braces at the current token (`{`) are followed by an operator of sets (`|`,
    /// `&`, `-`, `^`, a comparison) or a method: `{1, 3} <= a`, `{1, 2}.product(b)`.
    fn braces_then_set_operator(&mut self) -> bool {
        let mut depth = 0usize;
        let mut k = 0;
        loop {
            let token = if k == 0 { self.cur_token.clone() } else { self.peek_nth(k - 1).clone() };
            match token {
                Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
                Token::RBrace | Token::RParen | Token::RBracket => {
                    depth -= 1;
                    if depth == 0 {
                        return matches!(
                            self.peek_nth(k),
                            Token::Pipe | Token::Ampersand | Token::Minus | Token::Caret | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual | Token::Dot
                        );
                    }
                }
                Token::SemiColon | Token::Colon | Token::EOF => return false,
                _ => {}
            }
            k += 1;
            if k > 256 {
                return false;
            }
        }
    }

    /// One operand: a literal, variable, call, `(...)`, `sizeof(...)`, or `&`/`*`/`-` applied to
    /// one, followed by any `[index]`es.
    fn parse_factor(&mut self) -> PResult<Expr> {
        let factor_start = self.cur_span.start;
        let expr = match self.cur_token.clone() {
            Token::Ampersand => {
                // (what's written before the `&`: an argument's or an index's start, see below)
                let before = &self.lexer.input[..self.cur_span.start.min(self.lexer.input.len())];
                let lent = before.iter().rev().find(|c| !c.is_whitespace()).is_some_and(|c| matches!(c, '(' | ',' | '['));
                self.advance(); // `&`
                if self.at_keyword("mut") {
                    self.advance(); // Rust's `&mut x` is `&x`
                }
                let start = self.cur_span.start;
                let inner = self.tight_factor()?;
                if let Expr::Variable(name) = &inner
                    && let Some(VarInfo { source, readonly: Some((at, word)), .. }) = self.vars.get(name)
                {
                    return Err(Diagnostic::error(format!("can't take the address of `{source}`: it's read-only"))
                        .label(Span::new(start, self.prev_end), "a pointer to it could be used to change it")
                        .secondary(*at, format!("read-only because of this `{word}`"))
                        .help(format!("copy it into a variable, and point to that: `let copy = {source};`")));
                }
                // (Rust's `&5`, `&"ann"` given to a function or as an index: a value written in the
                // code, lent, is the value: `m.get(&"ann")`, `m[&"bob"]`; and so are values
                // written in brackets, `m[&vec![1, 2]]`, a list's, shared as it is; and what's worked out
                // where it's lent, `f(&(a + b))`, `f(&s[1..3])`, which has no place of its own)
                if lent && !matches!(inner, Expr::Variable(_) | Expr::Unary { op: Token::Star, .. } | Expr::Field { .. }) {
                    return Ok(inner);
                }
                if !matches!(inner, Expr::Variable(_) | Expr::Unary { op: Token::Star, .. } | Expr::Field { .. }) {
                    return Err(Diagnostic::error("can't take the address of this expression")
                        .label(Span::new(start, self.prev_end), "a value, not a place in memory")
                        .help("`&` works on variables (`&x`), elements (`&a[i]`), fields (`&p.x`) and dereferences (`&*p`)"));
                }
                Expr::Unary { op: Token::Ampersand, expr: Part::new(inner) }
            }
            Token::Star => {
                self.advance(); // `*`
                let start = self.cur_span.start;
                let inner = self.tight_factor()?;
                // Rust's `*self` and C++'s `*this`: the struct itself, which `self` already is
                if let Expr::Variable(v) = &inner
                    && self.vars.get(v).is_some_and(|info| info.source == "self" && matches!(&info.declared, Declared::Type(Type::Struct(_) | Type::Trait(_), _)))
                {
                    return Ok(inner);
                }
                self.checks.push(Check::Deref { pointer: inner.clone(), span: Span::new(start, self.prev_end), index: false });
                Expr::Unary { op: Token::Star, expr: Part::new(inner) }
            }
            // Go's `<-ch`: a value received from channel `ch` (see `channels.rs`)
            Token::ChanArrow => {
                self.advance();
                let start = self.cur_span.start;
                let channel = self.parse_factor()?;
                let span = Span::new(start, self.prev_end);
                self.channel_call(channel, span, "receive", Vec::new(), Span::new(factor_start, self.prev_end))
            }
            Token::Minus | Token::Bang | Token::Tilde => {
                // -x, !x (logical not), ~x (bitwise not)
                let op = self.cur_token.clone();
                self.advance();
                let start = self.cur_span.start;
                let inner = self.parse_factor()?;
                self.checks.push(Check::Truth { value: inner.clone(), span: Span::new(start, self.prev_end), op: Some(op.clone()) });
                Expr::Unary { op, expr: Part::new(inner) }
            }
            Token::NumberLiteral(text) => {
                let span = self.cur_span;
                self.advance();
                self.number(&text, span)?
            }
            Token::StringLiteral(text) => {
                self.advance();
                Expr::Literal(Literal::String(text))
            }
            // `match x { 1 => "one", _ => "many" }` as a value
            Token::Identifier(_) if self.at_match() => self.match_value()?,
            // `if a > b { a } else { b }` as a value
            Token::Identifier(id) if id == "if" => self.if_value()?,
            // f"{name} is {age}", `${name} is ${age}`: a string with values in it
            Token::Format => {
                self.advance();
                self.format_call(factor_start)?
            }
            // Rust's `format!("{} is {}", name, age)`
            Token::Identifier(id) if id == "format" && *self.peek() == Token::Bang && *self.peek_nth(1) == Token::LParen && self.lookup(&id).is_none() => {
                self.advance(); // `format`
                self.advance(); // `!`
                self.format_call(factor_start)?
            }
            Token::CharLiteral(c) => {
                self.advance();
                Expr::Literal(Literal::Char(c as u32))
            }
            // b'a' (Rust): a byte
            Token::ByteLiteral(b) => {
                self.advance();
                Expr::Cast { expr: Part::new(int(i64::from(b))), ty: Type::U8 }
            }
            // a map Rust's way: `HashMap::default()` (see `rust_map`)
            Token::Identifier(id)
                if matches!(id.as_str(), "HashMap" | "BTreeMap")
                    && *self.peek() == Token::ColonColon
                    && matches!(self.peek_nth(1), Token::Identifier(w) if matches!(w.as_str(), "new" | "with_capacity" | "default" | "from"))
                    && self.lookup(&id).is_none() =>
            {
                self.rust_map()?
            }
            // Python's `set()` and `set(xs)` (see `python_set`)
            Token::Identifier(id)
                if id == "set"
                    && *self.peek() == Token::LParen
                    && self.lookup("set").is_none()
                    && !self.defined("set")
                    && self.lexer.generics.as_ref().is_some_and(|g| g.is_template("Set")) =>
            {
                self.python_set()?
            }
            // Python's `dict()`, `defaultdict(int)` and `OrderedDict()` (see `python_dict`)
            Token::Identifier(id)
                if matches!(id.as_str(), "dict" | "defaultdict" | "OrderedDict")
                    && *self.peek() == Token::LParen
                    && (id != "dict" || *self.peek_nth(1) == Token::RParen)
                    && self.lookup(id.as_str()).is_none()
                    && !self.defined(id.as_str())
                    && self.lexer.generics.as_ref().is_some_and(|g| g.is_template("Map")) =>
            {
                self.python_dict()?
            }
            // C#'s `out var v`, `out int v`, `out v` given to a call (see `csharp_out`)
            Token::Identifier(id)
                if id == "out"
                    && self.lookup("out").is_none()
                    && matches!(self.peek(), Token::Identifier(_))
                    && matches!(self.peek_nth(1), Token::Identifier(_) | Token::Comma | Token::RParen) =>
            {
                self.csharp_out()?
            }
            // a set Rust's way: `HashSet::default()` (see `rust_set`)
            Token::Identifier(id)
                if matches!(id.as_str(), "HashSet" | "BTreeSet")
                    && *self.peek() == Token::ColonColon
                    && matches!(self.peek_nth(1), Token::Identifier(w) if matches!(w.as_str(), "new" | "with_capacity" | "default" | "from"))
                    && self.lookup(&id).is_none() =>
            {
                self.rust_set()?
            }
            // a generic struct's value, its types not written, Rust's way: `BinaryHeap::new()` (see `new_generic`)
            Token::Identifier(id)
                if *self.peek() == Token::ColonColon
                    && matches!(self.peek_nth(1), Token::Identifier(_))
                    && *self.peek_nth(2) == Token::LParen
                    && self.lookup(&id).is_none()
                    && self.lexer.generics.as_ref().is_some_and(|g| g.is_template(&id) && !g.is_function(&id)) =>
            {
                self.advance(); // its name
                self.advance(); // `::`
                let (function, _) = self.identifier("a function's name")?;
                self.new_generic(&id, &function)?
            }
            // and Java's: `new PriorityQueue<>()`
            Token::Identifier(id)
                if id == "new"
                    && matches!(self.peek_nth(1), Token::Less)
                    && *self.peek_nth(2) == Token::Greater
                    && *self.peek_nth(3) == Token::LParen
                    && self.generic_ahead() =>
            {
                self.advance(); // `new`
                let (name, _) = self.identifier("a class")?;
                self.advance(); // `<`
                self.advance(); // `>`
                self.new_generic(&name, "new")?
            }
            // a set JavaScript's way, `new Set(...)`, and Java's, `new HashSet<>(...)` (see `new_set`)
            Token::Identifier(id)
                if id == "new"
                    && matches!(self.peek(), Token::Identifier(w) if w == "Set")
                    && matches!(self.peek_nth(1), Token::LParen | Token::Less)
                    && self.lookup("Set").is_none()
                    && self.lexer.generics.as_ref().is_some_and(|g| g.is_template("Set")) =>
            {
                self.new_set()?
            }
            // Java's `Set.of(a, b)` (see `java_set_of`)
            Token::Identifier(id)
                if id == "Set"
                    && *self.peek() == Token::Dot
                    && matches!(self.peek_nth(1), Token::Identifier(w) if w == "of")
                    && *self.peek_nth(2) == Token::LParen
                    && self.lookup("Set").is_none()
                    && self.lexer.generics.as_ref().is_some_and(|g| g.is_template("Set")) =>
            {
                self.java_set_of()?
            }
            // a map JavaScript's way: `new Map()` (see `js_map`)
            Token::Identifier(id)
                if id == "new"
                    && matches!(self.peek(), Token::Identifier(w) if w == "Map")
                    && *self.peek_nth(1) == Token::LParen
                    && self.lookup("Map").is_none() =>
            {
                self.js_map()?
            }
            // a vector made: `i32x4(1, 2, 3, 4)`, `i32x4(7)`, `i32x4::splat(7)`, `i32x8::load(a, i)`
            Token::Identifier(id)
                if matches!(self.peek(), Token::LParen | Token::ColonColon)
                    && self.lookup(&id).is_none()
                    && matches!(self.type_named(&id), Some(Type::Vector(..))) =>
            {
                self.vector_expr(id.to_string())?
            }
            // `char(65)`, `int(c)` (Go, Python), `chr(65)`, `ord(c)` (Python)
            Token::Identifier(id)
                if *self.peek() == Token::LParen && self.lookup(&id).is_none() && (self.conversion_type_here(&id).is_some() || builtin_conversion(&id).is_some()) =>
            {
                let ty = self.conversion_type_here(&id).or_else(|| builtin_conversion(&id).map(|(ty, _)| ty)).unwrap();
                self.advance(); // the name
                let open = self.cur_span;
                self.advance(); // `(`
                let start = self.cur_span.start;
                let value = self.nested(Self::parse_logic)?;
                let span = Span::new(start, self.prev_end);
                if self.cur_token == Token::Comma {
                    return Err(Diagnostic::error(format!("`{id}(...)` takes one value"))
                        .label(self.cur_span, "a second value")
                        .help(format!("for example `{id}(x)`")));
                }
                self.expect_closing(Token::RParen, open, "`)`")?;
                self.cast(value, ty, span)
            }
            // `Color::Red`, `Color.Red`, `Shape::Circle(2.5)`: an enum's value (or a function of the enum)
            Token::Identifier(id) if matches!(self.peek(), Token::ColonColon | Token::Dot) && self.lookup(&id).is_none() && self.enum_type(&id).is_some() => {
                self.enum_path(id.to_string())?
            }
            // `Red`: the value of the one enum that has a `Red`
            Token::Identifier(id) if self.bare_variant(&id).is_some() => {
                let span = self.cur_span;
                self.advance();
                match self.bare_variant(&id).unwrap() {
                    Ok(owner) => self.variant_value(owner, id.to_string(), span.start)?,
                    Err(owners) => {
                        return Err(Diagnostic::error(format!("`{id}` is a value of {}", enums::list_names(&owners)))
                            .label(span, "which one?")
                            .help(format!("say which enum: `{}::{id}`", owners[0])));
                    }
                }
            }
            // nothing: `null` (Java, JavaScript), `nullptr` and `NULL` (C++, C), `None` (Python, Rust), `nil` (Go, Swift)
            Token::Identifier(id) if matches!(id.as_str(), "null" | "nullptr" | "NULL" | "None" | "nil" | "undefined") && self.lookup(&id).is_none() => {
                self.advance();
                nothing()
            }
            // `Some(x)`: an optional that holds `x`
            Token::Identifier(id) if id == "Some" && *self.peek() == Token::LParen && self.lookup(&id).is_none() && !self.method_names.contains(&id) => {
                self.advance();
                let open = self.cur_span;
                self.advance();
                let value = self.nested(Self::parse_logic)?;
                self.expect_closing(Token::RParen, open, "`)`")?;
                something(value)
            }
            // Java's `Optional.of(x)` and `Optional.empty()`, C++'s `std::nullopt` and `std::make_optional(x)`
            Token::Identifier(id)
                if (id == "Optional" && *self.peek() == Token::Dot && matches!(self.peek_nth(1), Token::Identifier(w) if matches!(w.as_str(), "of" | "ofNullable" | "empty")))
                    || (id == "std" && *self.peek() == Token::ColonColon && matches!(self.peek_nth(1), Token::Identifier(w) if matches!(w.as_str(), "nullopt" | "make_optional"))) =>
            {
                self.advance();
                self.advance();
                let (word, _) = self.identifier("`of` or `empty`")?;
                if matches!(word.as_str(), "nullopt") {
                    nothing()
                } else {
                    let open = self.expect(Token::LParen, "`(`")?;
                    let value = if self.cur_token == Token::RParen { None } else { Some(self.nested(Self::parse_logic)?) };
                    self.expect_closing(Token::RParen, open, "`)`")?;
                    match value {
                        Some(value) if word != "empty" => something(value),
                        _ => nothing(),
                    }
                }
            }
            // a name C's `enum { A, B };` gave to an int
            Token::Identifier(id) if self.lookup(&id).is_none() && self.enum_constants.contains_key(&id) => {
                self.advance();
                int(self.enum_constants[&id])
            }
            // `new Point(1, 2)` (TypeScript, C++)
            Token::Identifier(_) if self.at_new() => self.new_expr()?,
            // `Point { x: 1 }`, `Point(1, 2)`, `Point::new(...)`, `Point.origin()`
            Token::Identifier(id)
                if matches!(self.peek(), Token::LBrace | Token::LParen | Token::ColonColon | Token::Dot) && self.struct_here(&id).is_some() =>
            {
                let strukt = self.struct_here(&id).unwrap();
                self.struct_expr(strukt.to_string())?
            }
            // C++'s `std::thread(f, x)`: a thread running `f(x)` (see `cpp_thread_value`)
            Token::Identifier(_) if self.at_cpp_thread() && matches!(self.peek_nth(2), Token::LParen | Token::LBrace) => {
                self.advance(); // `std`
                self.advance(); // `::`
                self.advance(); // `thread`
                self.cpp_thread_value()?
            }
            // Python's `threading.Thread(target=f, args=(x,))` (see `python_thread`)
            Token::Identifier(_) if self.at_python_thread() => self.python_thread()?,
            // `__sf_cell(sizeof(T))` (in `lists.sf`): a new counted place for a `T`
            Token::Identifier(id) if id == "__sf_cell" && *self.peek() == Token::LParen => {
                self.advance();
                self.advance(); // `(`
                self.advance(); // `sizeof`
                self.advance(); // `(`
                let (ty, _) = self.parse_type()?;
                self.advance(); // `)`
                self.advance(); // `)`
                let held = match ty {
                    Type::Cell(inner) => *inner,
                    other => other,
                };
                Expr::Call { name: structs::CELL.into(), args: vec![Expr::Sizeof(held)] }
            }
            // lambdas, each language's way (see `lambdas.rs`)
            Token::Pipe | Token::OrOr => self.rust_lambda(factor_start)?,
            // Rust's `move |...| ...`: the lambda takes the shared values it uses (see `Defs::moving`)
            Token::Identifier(id) if id == "move" && matches!(self.peek(), Token::Pipe | Token::OrOr) && self.lookup("move").is_none() => {
                self.advance();
                let name = format!("__sf_lambda{}", self.lambda_count + 1);
                let lambda = self.rust_lambda(factor_start)?;
                let span = Span::new(factor_start, self.prev_end);
                if let Expr::Call { args, .. } = &lambda {
                    for captured in args.iter().skip(1) {
                        self.flows.push(Flow::Move(Box::new(Moved { value: captured.clone(), span, into: Into::Lambda })));
                    }
                }
                self.defs.moving.insert(name.into());
                lambda
            }
            Token::Identifier(id) if id == "lambda" && self.lookup("lambda").is_none() => self.python_lambda(factor_start)?,
            Token::Identifier(id) if id == "func" && *self.peek() == Token::LParen && self.lookup("func").is_none() => self.go_lambda(factor_start)?,
            Token::LBracket if self.at_cpp_lambda() => self.cpp_lambda(factor_start)?,
            Token::LParen if self.at_arrow_lambda() => self.arrow_lambda(factor_start)?,
            Token::Identifier(id) if self.at_name_lambda(&id) => self.name_lambda(factor_start)?,
            // `{1, 2}`, `{ .x = 1 }` (C), `{ x: 1 }` (TypeScript): a struct of the type expected here
            Token::LBrace => {
                // (values in braces before a set's operator: a set's)
                if self.set_wanted.is_none() && self.braces_then_set_operator() {
                    self.set_wanted = Some(false);
                }
                self.brace_literal(None, factor_start)?
            }
            // `[1, 2, 3]` (Python, Rust, JS), `[0; 10]` (Rust), `[3]int{1, 2, 3}` (Go)
            Token::LBracket => self.array_literal()?,
            // `(Point){1, 2}` (C)
            Token::LParen if self.at_compound_literal() => self.compound_literal()?,
            Token::Identifier(id) if matches!(id.as_str(), "true" | "false" | "True" | "False") => {
                self.advance();
                Expr::Cast { expr: Part::new(int(i64::from(id.eq_ignore_ascii_case("true")))), ty: Type::Bool }
            }
            Token::Identifier(id) if KEYWORDS.contains(&id.as_str()) => {
                let error = self.unexpected("an expression");
                return Err(match id.as_str() {
                    "print" => error.help("`print` is a statement; it can't be part of an expression"),
                    "not" => error.help("`not` applies to a whole condition; inside arithmetic use `!`, e.g. `1 + !x`"),
                    _ => error,
                });
            }
            // `x |> twice`, `x |> int`: the name alone is a call with the piped value
            Token::Identifier(id) if self.pipe_bare.as_ref().is_some_and(|(_, _, at)| *at == self.cur_span.start) => {
                let (value, span, _) = self.pipe_bare.take().expect("checked above");
                let name_span = self.cur_span;
                let conversion = self.conversion_type_here(&id).or_else(|| builtin_conversion(&id).map(|(ty, _)| ty));
                self.advance(); // the name
                match conversion {
                    Some(ty) => self.cast(value, ty, span),
                    None => self.call_with(id.to_string(), name_span, vec![(value, span)]),
                }
            }
            // `_`: the value piped into this expression (`x |> _ * 2`)
            Token::Identifier(id) if id == "_" && !self.pipes.is_empty() && self.lookup("_").is_none() => {
                self.advance();
                let piped = self.pipes.last_mut().expect("checked above");
                piped.uses += 1;
                piped.value.clone()
            }
            // `add(5, _)`: an argument left out, which makes the call a function of it
            Token::Identifier(id) if id == "_" && self.lookup("_").is_none() && self.holes.is_some() => {
                let span = self.cur_span;
                self.advance();
                let holes = self.holes.as_mut().expect("checked above");
                let hole = format!("#hole{}", holes.len());
                holes.push((hole.as_str().into(), span));
                Expr::Variable(hole.into())
            }
            Token::Identifier(id) if id == "_" && self.lookup("_").is_none() => {
                return Err(Diagnostic::error("`_` stands for a piped value, and nothing is piped here")
                    .label(self.cur_span, "not in what a `|>` goes into")
                    .help("what a pipe goes into ends at a comparison, `&&`, `||` or `?`: parentheses take it further, as in `x |> (_ > 0 && _ < 9)`"));
            }
            // Python's math module
            Token::Identifier(id) if id == "math" && *self.peek() == Token::Dot && self.lookup("math").is_none() => self.parse_math()?,
            // `super.area()`, `super(args)` (TypeScript, Java), `super().area()` (Python)
            Token::Identifier(id) if id == "super" && self.method.is_some() && self.lookup("super").is_none() => self.super_expr()?,
            Token::Identifier(id) => {
                let span = self.cur_span;
                if *self.peek() == Token::LParen && self.lookup(&id).is_some() {
                    // `f(1, 2)`, where `f` is a variable: the function it holds is called
                    let name = self.variable(&id, span);
                    self.advance();
                    self.call_value(Expr::Variable(name.into()), span)?
                } else if *self.peek() == Token::LParen {
                    // `area()` in a method of a struct with a method `area` is `self.area()`
                    match self.bare_method_call(&id, span)? {
                        Some(call) => call,
                        None => self.parse_call(id.to_string(), span)?,
                    }
                } else if let Some(field) = self.bare_field(&id, span) {
                    self.advance();
                    field
                } else if self.lookup(&id).is_none() && !self.global_names.contains(&id) && self.function_names.contains(&id) {
                    // a function's name alone: the function, as a value
                    self.advance();
                    Expr::Call { name: structs::FUNCTION.into(), args: vec![Expr::Literal(Literal::String(self.own_name(id.to_string(), span).into()))] }
                } else {
                    let name = self.variable(&id, span);
                    self.advance();
                    // (where a condition says an optional isn't nothing, it's what it holds)
                    if self.narrowed.contains(&Name::from(&name)) { held(Expr::Variable(name.into())) } else { Expr::Variable(name.into()) }
                }
            }
            // `(char)x` (C): a type name (not a variable) in parentheses
            Token::LParen if self.at_c_cast() => {
                let open = self.cur_span;
                self.advance(); // `(`
                let (ty, _) = self.parse_type()?;
                self.expect_closing(Token::RParen, open, "`)` after the type")?;
                let start = self.cur_span.start;
                let value = self.parse_factor()?;
                let span = Span::new(start, self.prev_end);
                self.cast(value, ty, span)
            }
            Token::LParen => {
                let open = self.cur_span;
                self.advance(); // `(`
                let inner = self.nested(Self::parse_logic)?;
                // `(a, b)`: a tuple (and Python's `(a,)`, of one value): see `tuples`
                if self.cur_token == Token::Comma {
                    let mut values = vec![inner];
                    while self.cur_token == Token::Comma {
                        self.advance();
                        if self.cur_token == Token::RParen {
                            break;
                        }
                        values.push(self.nested(Self::parse_logic)?);
                    }
                    self.expect_closing(Token::RParen, open, "`,` or `)`")?;
                    let tuple = self.tuple_of(values, Span::new(factor_start, self.prev_end))?;
                    return self.postfix(tuple, factor_start);
                }
                self.expect_closing(Token::RParen, open, "`)`")?;
                inner
            }
            Token::Sizeof => {
                self.advance(); // `sizeof`
                let open = self.expect(Token::LParen, "`(` after `sizeof`")?;
                if !self.maybe_type() {
                    return Err(self.unexpected("a type").help("for example `sizeof(int)` or `sizeof(*int)`"));
                }
                let (ty, span) = self.parse_type()?;
                if matches!(ty, Type::Infer | Type::Auto | Type::Void) {
                    return Err(Diagnostic::error(format!("`{}` has no size", ty.name()))
                        .label(span, "not a type with a size")
                        .help("for example `sizeof(int)` or `sizeof(*int)`"));
                }
                self.expect_closing(Token::RParen, open, "`)`")?;
                Expr::Sizeof(ty)
            }
            _ => return Err(self.unexpected("an expression")),
        };

        self.postfix(expr, factor_start)
    }

    /// `expr` (which starts at `factor_start`) followed by zero or more `[index]`s (a[i] is
    /// *(a + i)), Rust's float methods (x.sqrt()), fields (p.x, p->x) and methods (p.len()).
    fn postfix(&mut self, mut expr: Expr, factor_start: usize) -> PResult<Expr> {
        loop {
            if self.at_method() {
                expr = self.parse_method(expr, factor_start)?;
                continue;
            }
            // `make_adder(1)(2)`, `table[i](x)`: what the value before the `(` is, called
            if self.cur_token == Token::LParen && self.cur_span.start == self.prev_end {
                expr = self.call_value(expr, Span::new(factor_start, self.prev_end))?;
                continue;
            }
            // `opt!` (TypeScript, Swift), `opt!!` (Kotlin): what it holds, or the program stops
            if self.cur_token == Token::Bang && self.cur_span.start == self.prev_end && !matches!(self.peek(), Token::Assign) {
                let at = self.cur_span.start;
                self.advance();
                if self.cur_token == Token::Bang && self.cur_span.start == self.prev_end {
                    self.advance();
                }
                expr = self.forced(expr, at, None);
                continue;
            }
            // `p?.name`: nothing if `p` is nothing, else an optional holding `p.name`
            if self.cur_token == Token::Question && *self.peek() == Token::Dot && matches!(self.peek_nth(1), Token::Identifier(_)) && self.cur_span.start == self.prev_end {
                self.advance(); // `?`
                let base_span = Span::new(factor_start, self.prev_end);
                let name = self.hidden("kept");
                let kept = Expr::Variable(name.as_str().into());
                let reached = self.member_access(held(kept.clone()), base_span)?;
                let chained = Expr::Ternary { cond: Part::new(is_some(kept)), then: Part::new(something(reached)), otherwise: Part::new(nothing()) };
                expr = Expr::Bind { name: name.into(), value: Part::new(expr), body: Part::new(chained) };
                continue;
            }
            // Rust's `opt?`: what it holds; if it's nothing, the function returns nothing here
            if self.cur_token == Token::Question && matches!(self.peek(), Token::SemiColon | Token::RParen | Token::Comma | Token::RBracket | Token::RBrace) && self.cur_span.start == self.prev_end {
                let at = self.cur_span;
                self.advance();
                let kept = self.hidden("tried");
                let nothing_here = Expr::Field { base: Part::new(Expr::Variable(kept.as_str().into())), field: structs::variant_test(structs::NONE).into() };
                let func = self.current_func.clone().unwrap_or_default();
                self.checks.push(Check::Tried { func: func.to_string(), span: at });
                self.hoisted.push(IRNode::VarDecl(vec![local(&kept, None)]));
                self.hoisted.push(assign(&kept, expr));
                self.hoisted.push(IRNode::If { cond: nothing_here, then_branch: vec![IRNode::Return(Some(nothing()))], else_branch: None });
                expr = held(Expr::Variable(kept.into()));
                continue;
            }
            if matches!(self.cur_token, Token::Dot | Token::Arrow) && matches!(self.peek(), Token::Identifier(_)) && !(self.case_value && self.cur_token == Token::Arrow) {
                expr = self.member_access(expr, Span::new(factor_start, self.prev_end))?;
                continue;
            }
            // Rust's `t.0`, a tuple's value (see `tuples::field`; `t.0.1`, read as a float, is two)
            if self.cur_token == Token::Dot
                && let Token::NumberLiteral(n) = self.peek().clone()
                && !n.is_empty()
                && n.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            {
                self.advance(); // `.`
                let span = self.cur_span;
                self.advance(); // the number
                let base_span = Span::new(factor_start, span.start.saturating_sub(1));
                for part in n.split('.') {
                    let base = Part::new(expr);
                    self.checks.push(Check::Field { base: base.clone(), field: part.to_string(), span, base_span });
                    expr = Expr::Field { base, field: part.into() };
                }
                continue;
            }
            if self.cur_token != Token::LBracket {
                break;
            }
            let base_span = Span::new(factor_start, self.prev_end);
            let open = self.cur_span;
            // numpy's `m[i, j]`, `m[:, 1]`, `v[::2]`: see `matrices::INDEX`
            if self.numpy_brackets() {
                expr = self.numpy_index(expr, open)?;
                continue;
            }
            self.advance(); // `[`
            let index_start = self.cur_span.start;
            let range = |t: &Token| matches!(t, Token::Colon | Token::DotDot | Token::DotDotEq);
            let first = if range(&self.cur_token) { None } else { Some(self.nested(Self::parse_logic)?) };
            let first_span = Span::new(index_start, self.prev_end);
            // a part of a string: `s[1:3]` (Python), `s[1..3]`, `s[1..=3]` (Rust); either end may
            // be left out. It's `s.slice(1, 3)`.
            if range(&self.cur_token) {
                let inclusive = self.cur_token == Token::DotDotEq;
                self.advance();
                let mut args = vec![(first.unwrap_or(int(0)), first_span)];
                if self.cur_token != Token::RBracket {
                    let at = self.cur_span.start;
                    let last = self.nested(Self::parse_logic)?;
                    let last = if inclusive { bin(last, Token::Plus, int(1)) } else { last };
                    args.push((last, Span::new(at, self.prev_end)));
                } else {
                    // (to the end: as far as any end can be)
                    args.push((int(i64::from(i32::MAX)), self.cur_span));
                }
                self.expect_closing(Token::RBracket, open, "`]`")?;
                let call = Span::new(open.start, self.prev_end);
                self.checks.push(Check::Method { receiver: Part::new(expr.clone()), method: "slice".to_string(), args: args.clone(), span: call, call, receiver_span: base_span });
                expr = Expr::Method { receiver: Part::new(expr), method: ("slice").into(), args: args.into_iter().map(|(a, _)| a).collect() };
                continue;
            }
            let base = Part::new(expr);
            self.checks.push(Check::Deref { pointer: (*base).clone(), span: base_span, index: true });
            let index = first.expect("an index");
            self.checks.push(Check::Index { index: index.clone(), span: Span::new(index_start, self.prev_end), base: base.clone() });
            self.expect_closing(Token::RBracket, open, "`]`")?;
            let index = Expr::Bounds { index: Part::new(index), at: self.location(open.start).into() };
            expr = Expr::Unary { op: Token::Star, expr: Part::new(bin(base, Token::Plus, index)) };
        }
        // `base ** power` (Python, JavaScript): two `*` in a row. It binds tighter than a `-`
        // before it (`-2 ** 2` is -4) and goes right to left (`2 ** 3 ** 2` is `2 ** 9`): the
        // power is a whole operand, with its own sign and powers.
        if self.cur_token == Token::Star
            && *self.peek() == Token::Star
            && self.cur_span.end == self.peek_span().start
            && self.deref_operand != Some(self.nesting)
            && !self.star_starts_statement()
        {
            let base_span = Span::new(factor_start, self.prev_end);
            let at = self.cur_span.start;
            self.advance(); // `*`
            self.advance(); // `*`
            let power_start = self.cur_span.start;
            let power = self.parse_factor()?;
            let power_span = Span::new(power_start, self.prev_end);
            self.checks.push(Check::Operator { op: Token::Power, left: (Part::new(expr.clone()), base_span), right: (Part::new(power.clone()), power_span) });
            // (where it's written: a whole number to a negative power stops the program)
            expr = Expr::At { expr: Part::new(bin(expr, Token::Power, power)), at: self.location(at).into() };
        }
        Ok(expr)
    }

    /// Whether the brackets that start at the current `[` are numpy's: a comma between their
    /// parts (`m[i, j]`), or a slice with a step (`v[::2]`, `v[1:5:2]`).
    fn numpy_brackets(&mut self) -> bool {
        let mut depth = 0usize;
        let mut colons = 0;
        for n in 0.. {
            match self.peek_nth(n).clone() {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBrace if depth > 0 => depth -= 1,
                Token::RBracket if depth == 0 => return false,
                Token::RBracket => depth -= 1,
                Token::Comma if depth == 0 => return true,
                // (a step, `v[::2]`, `v[1::2]`; not a path, `a[Color::Red as usize]`)
                Token::ColonColon if depth == 0 => {
                    let before = if n == 0 { Token::LBracket } else { self.peek_nth(n - 1).clone() };
                    let after = self.peek_nth(n + 1).clone();
                    if matches!(before, Token::LBracket | Token::NumberLiteral(_) | Token::RParen | Token::RBracket) || matches!(after, Token::NumberLiteral(_) | Token::Minus | Token::RBracket | Token::Comma) {
                        return true;
                    }
                }
                Token::Colon if depth == 0 => {
                    colons += 1;
                    if colons == 2 {
                        return true;
                    }
                }
                Token::SemiColon | Token::EOF | Token::RParen | Token::RBrace => return false,
                _ => {}
            }
        }
        false
    }

    /// numpy's brackets after `base` (see `numpy_brackets`; the current token is the `[` at
    /// `open`): `base.#index(part, ...)`, each part an index or `#slice(start, stop, step)` (see
    /// `matrices::INDEX`).
    fn numpy_index(&mut self, base: Expr, open: Span) -> PResult<Expr> {
        super::matrices::SEEN.store(true, std::sync::atomic::Ordering::Relaxed);
        self.advance(); // `[`
        let missing = || int(super::matrices::MISSING);
        let ends = |t: &Token| matches!(t, Token::Comma | Token::RBracket);
        let mut parts = Vec::new();
        loop {
            let (start, mut stop, mut step) = (None, None, None);
            let start = if matches!(self.cur_token, Token::Colon | Token::ColonColon) { start } else { Some(self.nested(Self::parse_logic)?) };
            let mut slice = false;
            if self.cur_token == Token::ColonColon {
                // (`a::s`: no stop)
                self.advance();
                slice = true;
                if !ends(&self.cur_token) {
                    step = Some(self.nested(Self::parse_logic)?);
                }
            } else if self.cur_token == Token::Colon {
                self.advance();
                slice = true;
                if !ends(&self.cur_token) && self.cur_token != Token::Colon {
                    stop = Some(self.nested(Self::parse_logic)?);
                }
                if self.cur_token == Token::Colon {
                    self.advance();
                    if !ends(&self.cur_token) {
                        step = Some(self.nested(Self::parse_logic)?);
                    }
                }
            }
            parts.push(match (slice, start) {
                (false, Some(index)) => index,
                (_, start) => Expr::Call {
                    name: super::matrices::SLICE.into(),
                    args: vec![start.unwrap_or_else(missing), stop.take().unwrap_or_else(missing), step.take().unwrap_or_else(|| int(1))],
                },
            });
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing(Token::RBracket, open, "`]`")?;
        Ok(Expr::Method { receiver: Part::new(base), method: super::matrices::INDEX.into(), args: parts.into() })
    }

    /// The operand of a `*` or `&` written before it: a `**` after it isn't part of it.
    fn tight_factor(&mut self) -> PResult<Expr> {
        let outer = self.deref_operand.replace(self.nesting);
        let inner = self.parse_factor();
        self.deref_operand = outer;
        inner
    }

    /// `name(args)`; the current token is the name and the next one `(`. Python's `min(a, b, c)`
    /// and `max` with more than two values become `min(min(a, b), c)`.
    /// `callee(a, b, ...)`, a call of a value that's a function (written at `callee_span`); the
    /// current token is `(`.
    fn call_value(&mut self, callee: Expr, callee_span: Span) -> PResult<Expr> {
        let open = self.cur_span;
        self.advance(); // `(`
        let mut args = Vec::new();
        let mut spans = Vec::new();
        // `x |> f(a)`: the piped value comes first
        if let Some((value, span, _)) = self.pipe_first.take_if(|(_, _, at)| *at == open.start) {
            args.push(value);
            spans.push(span);
        }
        while self.cur_token != Token::RParen {
            let start = self.cur_span.start;
            args.push(self.nested(Self::parse_logic)?);
            spans.push(Span::new(start, self.prev_end));
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        let span = Span::new(callee_span.start, self.prev_end);
        self.checks.push(Check::Called { callee: Part::new(callee.clone()), callee_span, args: args.len(), span, piped: None });
        for (index, (value, at)) in args.iter().zip(spans).enumerate() {
            self.checks.push(Check::ValueArg { callee: Part::new(callee.clone()), index, value: value.clone(), span: at });
        }
        Ok(Expr::Method { receiver: Part::new(callee), method: structs::CALL_VALUE.into(), args: args.into() })
    }

    fn parse_call(&mut self, name: String, name_span: Span) -> PResult<Expr> {
        let name = self.own_name(name, name_span);
        self.advance(); // the name
        let outer = self.holes.replace(Vec::new());
        let args = self.arguments(&name);
        let holes = std::mem::replace(&mut self.holes, outer).unwrap_or_default();
        let args = args?;
        if !holes.is_empty() {
            let from = self.current_func.clone().unwrap_or_default();
            self.calls.push(CallSite { name: name.as_str().into(), args: args.len(), span: Span::new(name_span.start, self.prev_end), used: true, from, checks: self.checks.len(), last: false });
            return Ok(self.partial(Expr::Call { name: name.into(), args }, holes));
        }
        // Python's `round(x, digits)`: the method of `x` for it, a decimal's or a fraction's
        // (`__round_places__`; a float has none)
        if name == "round" && args.len() == 2 && !self.defined("round") {
            let call = Span::new(name_span.start, self.prev_end);
            // (where each argument is written: as the checks of `round`'s arguments have it)
            let at = |k: usize| {
                self.checks.iter().rev().find_map(|c| match c {
                    Check::Arg { func, index, span, .. } if func == "round" && *index == k => Some(*span),
                    _ => None,
                })
            };
            let (receiver_span, places_span) = (at(0).unwrap_or(call), at(1).unwrap_or(call));
            let mut args = args.into_iter();
            let value = args.next().unwrap();
            let places = args.next().unwrap();
            let method = "__round_places__".to_string();
            self.checks.push(Check::Method { receiver: Part::new(value.clone()), method: method.clone(), args: vec![(places.clone(), places_span)], span: name_span, call, receiver_span });
            return Ok(Expr::Method { receiver: Part::new(value), method: method.into(), args: vec![places].into() });
        }
        let from = self.current_func.clone().unwrap_or_default();
        self.calls.push(CallSite { name: name.as_str().into(), args: args.len(), span: Span::new(name_span.start, self.prev_end), used: true, from, checks: self.checks.len(), last: false });
        if (name == "min" || name == "max") && args.len() > 2 {
            let mut args = args.into_iter();
            let first = args.next().unwrap();
            return Ok(args.fold(first, |all, next| Expr::Call { name: name.as_str().into(), args: vec![all, next] }));
        }
        Ok(Expr::Call { name: name.into(), args })
    }

    /// Whether the next token names a generic struct (but for the library's lists, maps and sets, made their own ways).
    fn generic_ahead(&mut self) -> bool {
        let Token::Identifier(w) = self.peek().clone() else { return false };
        !matches!(w.as_str(), "Set" | "Map" | "List") && self.lexer.generics.as_ref().is_some_and(|g| g.is_template(&w) && !g.is_function(&w))
    }

    /// The call of `function` of generic struct `name`, its types not written, after the function's name (see
    /// `structs::NEW`).
    fn new_generic(&mut self, name: &str, function: &str) -> PResult<Expr> {
        if let Some(says) = self.lexer.generics.as_ref().and_then(|g| g.says(name))
            && !self.defs.says.contains_key(name)
        {
            self.defs.says.insert(name.into(), says);
        }
        let function = format!("{}{name}:{function}", super::structs::NEW);
        let args = self.arguments(&function)?;
        Ok(Expr::Call { name: function.into(), args })
    }

    /// `(a, b, ...)`, the arguments of a call to `func`; the current token is `(`.
    fn arguments(&mut self, func: &str) -> PResult<Vec<Expr>> {
        let open = self.cur_span;
        self.advance(); // `(`
        let mut args = Vec::new();
        // `x |> f(a)`: the piped value comes first
        if let Some((value, span, _)) = self.pipe_first.take_if(|(_, _, at)| *at == open.start) {
            self.checks.push(Check::Arg { func: func.to_string(), index: 0, value: value.clone(), span });
            self.moving(&value, span, Into::Arg(func.into(), 0));
            args.push(value);
        }
        if self.cur_token != Token::RParen {
            loop {
                let start = self.cur_span.start;
                // (values in braces given to a function that isn't the program's, `sorted({3, 1})`:
                // a set's; the program's own take what their parameters say)
                if self.cur_token == Token::LBrace && !self.defined(func) {
                    self.set_wanted = Some(false);
                }
                let arg = self.nested(Self::parse_logic);
                self.set_wanted = None;
                let arg = arg?;
                let span = Span::new(start, self.prev_end);
                self.checks.push(Check::Arg { func: func.to_string(), index: args.len(), value: arg.clone(), span });
                self.moving(&arg, span, Into::Arg(func.into(), args.len()));
                args.push(arg);
                if self.cur_token == Token::Comma {
                    self.advance();
                    continue;
                }
                break;
            }
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        Ok(args)
    }

    /// A vector made with its type's name `id` (the current token): `i32x4(1, 2, 3, 4)` from its
    /// lanes, `i32x4(7)` and `i32x4::splat(7)` from one value, `i32x8::load(a, i)` from an array or
    /// a pointer, `u32x4::from_bits(v)` from another vector's bits. A call named after the type
    /// (`i32x4`, `i32x4::splat`, ...; see `vectors`), the type's own name with each of its spellings.
    fn vector_expr(&mut self, id: String) -> PResult<Expr> {
        let Some(ty @ Type::Vector(..)) = self.type_named(&id) else { unreachable!("checked by the caller") };
        let name = ty.name();
        let start = self.cur_span.start;
        self.advance(); // the name
        let function = if self.cur_token == Token::ColonColon {
            self.advance();
            let (word, span) = self.identifier("`splat`, `load` or `from_bits`")?;
            if !matches!(word.as_str(), "splat" | "load" | "from_bits") {
                return Err(Diagnostic::error(format!("`{id}` has no function `{word}`"))
                    .label(span, "not one of its functions")
                    .help(format!("a vector is made with `{id}(1, 2, ...)`, `{id}::splat(x)`, `{id}::load(array, i)` or `{id}::from_bits(v)`")));
            }
            if self.cur_token != Token::LParen {
                return Err(self.unexpected("`(`"));
            }
            format!("{name}::{word}")
        } else {
            name
        };
        let args_start = self.cur_span.start;
        let args = self.arguments(&function)?;
        let lanes = match &ty {
            Type::Vector(_, n) => *n,
            _ => 0,
        };
        let (takes, example) = match function.rsplit_once("::").map(|(_, f)| f) {
            Some("splat") => (vec![1], format!("{id}::splat(0)")),
            Some("load") => (vec![2], format!("{id}::load(a, i)")),
            Some("from_bits") => (vec![1], format!("{id}::from_bits(v)")),
            _ => (vec![1, lanes], format!("{id}(0), or each of the {lanes} lanes: {id}({})", (1..=lanes).map(|k| k.to_string()).collect::<Vec<_>>().join(", "))),
        };
        if !takes.contains(&args.len()) {
            let wanted = takes.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" or ");
            return Err(Diagnostic::error(format!("`{function}(...)` takes {wanted} value{} but {} given", if takes == [1] { "" } else { "s" }, args.len()))
                .label(Span::new(args_start, self.prev_end), format!("{} given", args.len()))
                .help(format!("for example `{example}`")));
        }
        let call = Expr::Call { name: function.as_str().into(), args };
        // (what reads an array keeps where it's written: for the error when the lanes go past its end)
        Ok(if function.ends_with("::load") { Expr::At { expr: Part::new(call), at: self.location(start).into() } } else { call })
    }

    /// Python's `math` module: `math.sqrt(x)`, `math.floor(x)` (an int, as in Python),
    /// `math.log(x, base)`, `math.pi`, `math.inf`, ...; the current token is `math`.
    fn parse_math(&mut self) -> PResult<Expr> {
        let start = self.cur_span.start;
        self.advance(); // `math`
        self.advance(); // `.`
        let Token::Identifier(member) = self.cur_token.clone() else {
            return Err(self.unexpected("a name after `math.`"));
        };
        let constant = match member.as_str() {
            "pi" => Some(std::f64::consts::PI),
            "e" => Some(std::f64::consts::E),
            "tau" => Some(std::f64::consts::TAU),
            "inf" => Some(f64::INFINITY),
            "nan" => Some(f64::NAN),
            _ => None,
        };
        if let Some(value) = constant {
            self.advance();
            return Ok(Expr::Literal(Literal::Float(value)));
        }
        let span = Span::new(start, self.cur_span.end);
        let unknown = || {
            Diagnostic::error(format!("`math.{member}` isn't supported"))
                .label(span, "not in Surf's math")
                .help("math has sqrt, cbrt, pow, exp, exp2, expm1, log, log2, log10, log1p, sin, cos, tan, asin, acos, atan, atan2, sinh, cosh, tanh, asinh, acosh, atanh, floor, ceil, trunc, fabs, fmod, hypot, isnan, isinf, degrees, radians, pi, e, tau, inf and nan")
        };
        if *self.peek() != Token::LParen {
            return Err(unknown());
        }
        self.advance(); // the name
        let mut args = self.arguments(&member)?;
        let call_span = Span::new(start, self.prev_end);
        let call = |name: &str, args: Vec<Expr>| Expr::Call { name: name.into(), args };
        let one = |args: &mut Vec<Expr>| args.remove(0);
        let wanted = match member.as_str() {
            "log" => (1, 2),
            "floor" | "ceil" | "trunc" | "isnan" | "isinf" | "degrees" | "radians" => (1, 1),
            // (C's, not Python's)
            "rint" => return Err(unknown()),
            other => match runtime::builtin_arity(other) {
                Some(arity) => arity,
                None => return Err(unknown()),
            },
        };
        if args.len() < wanted.0 || args.len() > wanted.1 {
            return Err(Diagnostic::error(format!("`math.{member}` takes {} but {}", count(wanted.0, "value"), given(args.len())))
                .label(call_span, format!("{} given", args.len())));
        }
        Ok(match member.as_str() {
            "log" if args.len() == 2 => {
                let base = args.pop().unwrap();
                bin(call("log", args), Token::Slash, call("log", vec![base]))
            }
            // Python's floor, ceil and trunc give ints
            "floor" | "ceil" | "trunc" => Expr::Cast { expr: Part::new(call(&member, args)), ty: Type::Int },
            // (bools, as in Python)
            "isnan" => Expr::Cast { expr: Part::new(call("__sf_is_nan_float", args)), ty: Type::Bool },
            "isinf" => Expr::Cast { expr: Part::new(call("__sf_is_inf", args)), ty: Type::Bool },
            "degrees" => bin(one(&mut args), Token::Star, Expr::Literal(Literal::Float(180.0 / std::f64::consts::PI))),
            "radians" => bin(one(&mut args), Token::Star, Expr::Literal(Literal::Float(std::f64::consts::PI / 180.0))),
            _ => call(&member, args),
        })
    }

    /// At `.method(` with one of Rust's float methods (see `rust_method`).
    fn at_method(&mut self) -> bool {
        if self.cur_token != Token::Dot {
            return false;
        }
        // (a struct's method of the same name is found once types are known)
        let known = matches!(self.peek().clone(), Token::Identifier(m) if runtime::rust_method(&m).is_some() && !self.method_names.contains(&m));
        // (`xs.min()`, `xs.max()` with no value are a list's: see `lists.sf`)
        let of_list = matches!(self.peek().clone(), Token::Identifier(m) if matches!(m.as_str(), "min" | "max")) && *self.peek_nth(2) == Token::RParen;
        known && !of_list && *self.peek_nth(1) == Token::LParen
    }

    /// `receiver.method(args)`, Rust's style; the current token is `.`.
    fn parse_method(&mut self, receiver: Expr, receiver_start: usize) -> PResult<Expr> {
        self.advance(); // `.`
        let (method, start) = match &self.cur_token {
            Token::Identifier(m) => (m.clone(), self.cur_span.start),
            _ => unreachable!("at_method checked"),
        };
        let (function, extra) = runtime::rust_method(&method).unwrap();
        let receiver_span = Span::new(receiver_start, self.prev_end);
        self.advance(); // the name
        let args_start = self.cur_span.start;
        let args = self.arguments(function)?;
        if super::vectors::lanewise_function(function) {
            let mut all = vec![(receiver.clone(), receiver_span)];
            all.extend(args.iter().map(|a| (a.clone(), Span::new(args_start, self.prev_end))));
            self.checks.push(Check::Lanes { func: function.to_string(), args: all });
        }
        if args.len() != extra {
            return Err(Diagnostic::error(format!("`.{method}()` takes {} but {}", count(extra, "value"), given(args.len())))
                .label(Span::new(start, self.prev_end), format!("{} given", args.len())));
        }
        Ok(runtime::float_method(receiver, &method, args))
    }

    /// A number literal. Ints are 32-bit (`2147483648` is allowed so `-2147483648` can be written).
    /// One in another base is the 32 bits it writes, as C takes `0xFFFFFFFF` for an `int`: -1.
    fn number(&mut self, text: &str, span: Span) -> PResult<Expr> {
        // a decimal: `1.5m` (see `decimal.sf`), made as it's compiled
        if let Some((digits, negative)) = super::lexer::decimal_digits(text) {
            return super::operators::decimal_literal(digits, negative).ok_or_else(|| {
                Diagnostic::error(format!("invalid decimal `{text}`")).label(span, "not a decimal").help("write its digits, maybe a point and an exponent: `1.5m`, `2e-3m`")
            });
        }
        // a big integer: `123n`, or a number too big for 128 bits (see `bignum.sf`)
        if let Some(digits) = super::lexer::big_digits(text) {
            return Ok(Expr::Call { name: ("big_parse").into(), args: vec![Expr::Literal(Literal::String(digits.replace('_', "").into()))] });
        }
        let other_base = super::lexer::other_base(text);
        if !other_base && text.contains(['.', 'e', 'E']) {
            let value: f64 = text.parse().unwrap_or(0.0);
            // (its written text, for a decimal made of it)
            let written = text.replace('_', "");
            self.defs.float_texts.entry(value.to_bits()).and_modify(|t| if t.as_deref() != Some(written.as_str()) { *t = None }).or_insert(Some(written.into()));
            return Ok(Expr::Literal(Literal::Float(value)));
        }
        let (digits, suffix) = super::lexer::split_suffix(text);
        // 128 bits: the number's text, turned into its type (see `types::big_literal`)
        let big = |n: u128, ty: Type| Expr::Cast { expr: Part::new(Expr::Literal(Literal::String(n.to_string().into()))), ty };
        let wanted = suffix.map(suffix_type);
        if let Some(ty @ (Type::I128 | Type::U128)) = &wanted {
            return match super::lexer::big_number(digits) {
                Some(n) if *ty == Type::U128 || other_base || n <= 1 << 127 => Ok(big(n, ty.clone())),
                _ => Err(Diagnostic::error(format!("`{digits}` doesn't fit in {} `{}`", if *ty == Type::I128 { "an" } else { "a" }, ty.name()))
                    .label(span, "too big for its suffix")
                    .help("write a smaller number")),
            };
        }
        let Some(n) = super::lexer::whole_number(digits) else {
            // too big for 64 bits: an `i128`, or a `u128` if it's too big for that too
            return match super::lexer::big_number(digits) {
                Some(n) if suffix.is_none() => Ok(big(n, if n < 1 << 127 { Type::I128 } else { Type::U128 })),
                _ => Err(Diagnostic::error(format!("the number `{digits}` is too big"))
                    .label(span, if suffix.is_some() { "doesn't fit in what its suffix says" } else { "doesn't fit in 128 bits" })
                    .note("the biggest whole number is a `u128`'s 340282366920938463463374607431768211455")),
            };
        };
        let int = |n: i64| Expr::Literal(Literal::Int(n));
        // (a number of 64 bits is kept as those bits)
        let typed = |ty: Type| Expr::Cast { expr: Part::new(int(n as i64)), ty };
        if let Some(suffix) = suffix {
            let ty = suffix_type(suffix);
            // (in another base a number is its bits: `0xFFu8`, `0xFFFFFFFFi32`)
            let most: u64 = match (&ty, other_base) {
                (Type::U64, _) | (Type::I64, true) => u64::MAX,
                (Type::I64, false) => 1 << 63,
                (Type::U32, _) | (Type::Int, true) => u64::from(u32::MAX),
                (Type::Int, false) => 1 << 31,
                (Type::U16, _) | (Type::I16, true) => 65535,
                (Type::I16, false) => 32768,
                (Type::U8, _) | (Type::I8, true) => 255,
                _ => 128,
            };
            if n > most {
                return Err(Diagnostic::error(format!("`{digits}` doesn't fit in {} `{}`", if matches!(ty, Type::Int | Type::I8 | Type::I16 | Type::I64) { "an" } else { "a" }, ty.name()))
                    .label(span, "too big for its suffix")
                    .help(format!("leave `{suffix}` out, or write a smaller number")));
            }
            return Ok(match ty {
                Type::Int => int(i64::from(n as u32 as i32)),
                ty => typed(ty),
            });
        }
        Ok(match n {
            // in another base, 32 bits with the top one set are the int those bits make
            // (`0xFFFFFFFF` is -1) by themselves and with ints, and the number they spell next to
            // a `u32` or a 64-bit number (`u == 0xFFFFFFFF`, `big & 0xFFFFFFFF`): a number whose
            // type is worked out (`_`) says so
            n if other_base && n > 1 << 31 && n <= u64::from(u32::MAX) => typed(Type::Infer),
            n if other_base && n == 1 << 31 => typed(Type::Infer),
            n if other_base && n < 1 << 31 => int(n as i64),
            // (2147483648 is written to be negated)
            n if !other_base && n <= 1 << 31 => int(n as i64),
            // too big for an int: an `i64`, or a `u64` if it's too big for that too
            n if n < 1 << 63 => int(n as i64),
            _ => typed(Type::U64),
        })
    }
}

fn int(value: i64) -> Expr {
    Expr::Literal(Literal::Int(value))
}

/// Python's conversion functions: `chr(65)` is `'A'`, `ord('A')` is 65.
fn builtin_conversion(name: &str) -> Option<(Type, &'static str)> {
    match name {
        "chr" => Some((Type::Char, "built in")),
        "ord" => Some((Type::Int, "built in")),
        _ => None,
    }
}

fn bin(left: impl std::convert::Into<Part<Expr>>, op: Token, right: impl std::convert::Into<Part<Expr>>) -> Expr {
    Expr::Binary { left: left.into(), op, right: right.into() }
}

/// `e` with optional variable `var` read as what it holds, wherever it's read as itself.
fn narrow(e: &mut Expr, var: &str) {
    match e {
        Expr::Variable(v) if v == var => *e = held(Expr::Variable(var.into())),
        // (already what it holds)
        Expr::Field { base, field } if field == structs::VALUE && matches!(&**base, Expr::Variable(v) if v == var) => {}
        _ => {
            for child in super::optimize::children_mut(e) {
                narrow(child, var);
            }
        }
    }
}

/// Nothing: `null`, `None`, `nullptr`, `nil`.
fn nothing() -> Expr {
    Expr::Variant { enum_name: structs::OPTION.into(), variant: structs::NONE.into(), args: Vec::new().into() }
}

/// `Some(value)`: an optional that holds `value`.
fn something(value: Expr) -> Expr {
    Expr::Variant { enum_name: structs::OPTION.into(), variant: structs::SOME.into(), args: vec![(None, value)].into() }
}

/// Whether optional `e` holds something, and what it holds (see `structs::VALUE`).
fn is_some(e: Expr) -> Expr {
    Expr::Field { base: Part::new(e), field: structs::variant_test(structs::SOME).into() }
}

fn held(e: Expr) -> Expr {
    Expr::Field { base: Part::new(e), field: structs::VALUE.into() }
}

/// Whether working `e` out again gives the same value and does nothing else: no call in it, and
/// nothing made. A piped value like that is written wherever `_` is; any other is kept in a
/// hidden variable, so that it's worked out once.
fn repeatable(e: &Expr) -> bool {
    match e {
        Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => true,
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::At { expr, .. } | Expr::Field { base: expr, .. } | Expr::Bounds { index: expr, .. } => repeatable(expr),
        Expr::Binary { left, right, .. } => repeatable(left) && repeatable(right),
        Expr::Ternary { cond, then, otherwise } => repeatable(cond) && repeatable(then) && repeatable(otherwise),
        Expr::Chain { operands, .. } => operands.iter().all(repeatable),
        Expr::Call { .. } | Expr::Method { .. } | Expr::StructLit { .. } | Expr::ArrayLit { .. } | Expr::Bind { .. } => false,
        // (an enum's value without data is a number; one with data is made each time)
        Expr::Variant { args, .. } => args.is_empty(),
    }
}

/// A variable without a written type, set to the constant `init` (or 0).
/// `stmts` with each use of a variable in `atomic` one atomic step (see `Parser::rewrite_atomics`).
fn atomic_stmts(stmts: &mut [IRNode], atomic: &HashSet<Name>) {
    let address = |v: &str| Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(v.into())) };
    let called = |name: &str, args: Vec<Expr>| IRNode::Call { name: name.into(), args };
    for stmt in stmts.iter_mut() {
        if let IRNode::Assign { name, value } = stmt
            && atomic.contains(name)
        {
            let at = address(name);
            *stmt = match value {
                Expr::Binary { left, op, right }
                    if matches!(&**left, Expr::Variable(v) if v == name) && matches!(op, Token::Plus | Token::Minus | Token::Ampersand | Token::Pipe | Token::Caret) =>
                {
                    let mut right = (**right).clone();
                    atomic_expr(&mut right, atomic);
                    match op {
                        Token::Plus => called("__sf_atomic_add", vec![at, right]),
                        Token::Minus => called("__sf_atomic_add", vec![at, Expr::Unary { op: Token::Minus, expr: Part::new(right) }]),
                        Token::Ampersand => called("atomic_fetch_and", vec![at, right]),
                        Token::Pipe => called("atomic_fetch_or", vec![at, right]),
                        _ => called("atomic_fetch_xor", vec![at, right]),
                    }
                }
                _ => {
                    let mut value = value.clone();
                    atomic_expr(&mut value, atomic);
                    called("__sf_atomic_store", vec![at, value])
                }
            };
            continue;
        }
        match stmt {
            IRNode::If { cond, then_branch, else_branch } => {
                atomic_expr(cond, atomic);
                atomic_stmts(then_branch, atomic);
                if let Some(else_branch) = else_branch {
                    atomic_stmts(else_branch, atomic);
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    atomic_expr(cond, atomic);
                }
                atomic_stmts(body, atomic);
                atomic_stmts(step, atomic);
            }
            IRNode::Print { args, .. } => {
                for a in args.iter_mut() {
                    match a {
                        PrintArg::Variable(v) if atomic.contains(v) => *a = PrintArg::Expr(Expr::Call { name: ("__sf_atomic_load").into(), args: vec![address(v)] }),
                        PrintArg::Expr(e) => atomic_expr(e, atomic),
                        _ => {}
                    }
                }
            }
            IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => atomic_expr(value, atomic),
            IRNode::Store { dst, value } => {
                atomic_expr(dst, atomic);
                atomic_expr(value, atomic);
            }
            IRNode::Call { args, .. } => args.iter_mut().for_each(|a| atomic_expr(a, atomic)),
            _ => {}
        }
    }
}

/// `e` with each use of a variable in `atomic` one atomic step: its value read atomically (not
/// where its address is taken, nor where a lambda captures it), C++'s methods C11's functions.
fn atomic_expr(e: &mut Expr, atomic: &HashSet<Name>) {
    let address = |v: &str| Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(v.into())) };
    match e {
        Expr::Variable(v) if atomic.contains(v) => {
            *e = Expr::Call { name: ("__sf_atomic_load").into(), args: vec![address(v)] };
            return;
        }
        Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(v) if atomic.contains(v)) => return,
        Expr::Call { name, .. } if name == structs::CLOSURE => return,
        Expr::Method { receiver, method, args } if matches!(&**receiver, Expr::Variable(v) if atomic.contains(v)) => {
            let Expr::Variable(v) = &**receiver else { unreachable!("matched above") };
            let at = address(v);
            let mut args = args.clone();
            for a in args.iter_mut() {
                atomic_expr(a, atomic);
            }
            let first = args.first().cloned().unwrap_or(Expr::Literal(Literal::Int(0)));
            let call = |name: &str, args: Vec<Expr>| Expr::Call { name: name.into(), args };
            let made = match method.as_str() {
                "load" => Some(call("__sf_atomic_load", vec![at])),
                "store" => Some(call("atomic_store", vec![at, first])),
                "fetch_add" => Some(call("atomic_fetch_add", vec![at, first])),
                "fetch_sub" => Some(call("atomic_fetch_sub", vec![at, first])),
                "exchange" => Some(call("atomic_exchange", vec![at, first])),
                "fetch_and" => Some(call("atomic_fetch_and", vec![at, first])),
                "fetch_or" => Some(call("atomic_fetch_or", vec![at, first])),
                "fetch_xor" => Some(call("atomic_fetch_xor", vec![at, first])),
                "compare_exchange_strong" | "compare_exchange_weak" if args.len() >= 2 => {
                    let expected = Expr::Unary { op: Token::Ampersand, expr: Part::new(first) };
                    Some(call("atomic_compare_exchange_strong", vec![at, expected, args[1].clone()]))
                }
                _ => None,
            };
            if let Some(made) = made {
                *e = made;
                return;
            }
        }
        _ => {}
    }
    for child in crate::frontend::optimize::children_mut(e) {
        atomic_expr(child, atomic);
    }
}

/// Whether working out `e` calls something (a function or a method: not the checks of an index
/// or a pointer, which only stop the program).
fn makes_calls(e: &Expr) -> bool {
    let call = match e {
        Expr::Method { .. } => true,
        Expr::Call { name, .. } => !name.starts_with('#') && name != crate::frontend::lower::INDEX && name != crate::frontend::lower::NONNULL,
        _ => false,
    };
    call || crate::frontend::optimize::children(e).into_iter().any(makes_calls)
}

/// What `defer` puts off: `if #defer() { body }`, which `lower` runs where the block it's in ends.
fn deferred(body: Vec<IRNode>) -> IRNode {
    IRNode::If { cond: Expr::Call { name: structs::DEFER.into(), args: Vec::new() }, then_branch: body, else_branch: None }
}

fn local(name: &str, init: Option<i64>) -> Local {
    Local { name: name.into(), ty: Type::Infer, init: init.map(Literal::Int), data: None }
}

fn assign(name: &str, value: Expr) -> IRNode {
    IRNode::Assign { name: name.into(), value }
}

fn if_then(cond: Expr, then_branch: Vec<IRNode>) -> IRNode {
    IRNode::If { cond, then_branch, else_branch: None }
}

/// `print`'s format string must have a value for each placeholder (`{}`, `{:.2}`, `%d`, `%5.1f`,
/// ...; see `format`).
fn check_format(text: &str, span: Span, values: usize) -> PResult<()> {
    let placeholders = super::format::holes(text);
    if placeholders == 0 || placeholders == values {
        return Ok(()); // plain text: any values are printed after it
    }
    let kind = if text.contains("{}") || text.contains("{:") { "`{}`" } else { "`%`" };
    let error = Diagnostic::error(format!(
        "`print` has {} {kind} placeholder{} but {} {}",
        placeholders,
        if placeholders == 1 { "" } else { "s" },
        if values == 0 { "no".to_string() } else { values.to_string() },
        if values == 1 { "value" } else { "values" },
    ))
    .label(span, format!("{} placeholder{}", placeholders, if placeholders == 1 { "" } else { "s" }));
    Err(if values > placeholders {
        error.help(format!("add a {kind} for each value, or remove the extra values"))
    } else {
        error.help(format!("give a value for each {kind}"))
    })
}


/// "1 was given", "2 were given".
fn given(n: usize) -> String {
    format!("{n} {} given", if n == 1 { "was" } else { "were" })
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// The candidate closest to `name` (a likely typo), if any is close enough.
impl Parser {
    /// Those of the functions `names` that the program's own code calls.
    pub fn called_here(&self, names: Vec<Name>) -> Vec<Name> {
        names.into_iter().filter(|n| self.foreign_calls.contains_key(n)).collect()
    }

    /// The functions the program calls itself that Windows' C library lacks (see `clib::missing`): looked for in `nodes`, the
    /// program lowered, only if it calls one.
    pub fn missing_on_windows(&self, nodes: &[IRNode], functions: &super::lower::Functions) -> Vec<Name> {
        if !self.foreign_calls.keys().any(|name| super::clib::missing_on_windows(name)) {
            return Vec::new();
        }
        self.called_here(super::clib::missing(nodes, functions))
    }

    /// The errors for the functions `names` the lowered program calls that are neither its own,
    /// Surf's, nor the C library's (see `clib::unknown`), each where it's first called.
    pub fn unknown_calls(&self, names: &[Name]) -> Vec<Diagnostic> {
        let mut candidates: Vec<Name> = self.functions.keys().filter(|f| !f.starts_with("__") && !f.contains("::") && !f.contains('<')).cloned().collect();
        candidates.sort();
        names
            .iter()
            .map(|name| {
                // (one of Surf's built-ins, given values it doesn't take: `sorted(5)`)
                if super::clib::BUILT_INS.contains(&name.as_str()) || runtime::builtin_arity(name).is_some() {
                    let error = Diagnostic::error(format!("`{name}` can't be called with these values"));
                    return match self.foreign_calls.get(name) {
                        Some(span) => error.label(*span, format!("Surf's `{name}` doesn't take them")),
                        None => error,
                    };
                }
                if self.defs.windows && super::clib::missing_on_windows(name) {
                    let error = Diagnostic::error(format!("Windows has no `{name}`"));
                    let error = match self.foreign_calls.get(name) {
                        Some(span) => error.label(*span, "not in Windows' C library"),
                        None => error,
                    };
                    return error.note("the program would build and not start; the other systems have it: `#ifndef _WIN32` keeps it for them");
                }
                let error = Diagnostic::error(format!("cannot find function `{name}` in this scope"));
                let error = match self.foreign_calls.get(name) {
                    Some(span) => error.label(*span, "not found in this scope"),
                    None => error,
                };
                match closest(name, &candidates) {
                    Some(similar) => error.help(format!("a function with a similar name exists: `{similar}`")),
                    None => error.note("a program can call its own functions, Surf's, and those of C's standard library"),
                }
            })
            .collect()
    }
}

pub(crate) fn closest<'a, S: AsRef<str>>(name: &str, candidates: &'a [S]) -> Option<&'a str> {
    let limit = (name.chars().count() / 3).max(1);
    let lower: Vec<char> = name.to_lowercase().chars().collect();
    let (mut other, mut rows) = (Vec::new(), [Vec::new(), Vec::new()]);
    candidates
        .iter()
        .map(AsRef::as_ref)
        .filter(|c| *c != name)
        .filter_map(|c| {
            other.clear();
            other.extend(c.chars().flat_map(char::to_lowercase));
            edit_distance(&lower, &other, limit, &mut rows).map(|distance| (distance, c))
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, c)| c)
}

/// Levenshtein distance, if it's no more than `limit`: single-character insertions, deletions and substitutions. (`rows`: room to
/// work in. A program with a thousand names misspelled has each held against all the names there are.)
fn edit_distance(a: &[char], b: &[char], limit: usize, rows: &mut [Vec<usize>; 2]) -> Option<usize> {
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    // (what they start with both is the same whatever comes after)
    let same = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let (a, b) = (&a[same..], &b[same..]);
    let [previous, current] = rows;
    previous.clear();
    previous.extend(0..=b.len());
    for i in 1..=a.len() {
        current.clear();
        current.push(i);
        let mut least = i;
        for j in 1..=b.len() {
            let substitution = previous[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let distance = substitution.min(previous[j] + 1).min(current[j - 1] + 1);
            current.push(distance);
            least = least.min(distance);
        }
        // (it only grows from row to row)
        if least > limit {
            return None;
        }
        std::mem::swap(previous, current);
    }
    Some(previous[b.len()]).filter(|distance| *distance <= limit)
}

// ---------------------------------------------------------------- constant folding

enum ConstError {
    /// can't be computed now (e.g. it reads a variable): computed at run time instead
    NotConstant,
    DivideByZero,
    String,
}

/// `let` initialisers made only of literals are computed by the compiler. Conversions to bytes
/// are left to run time, so the variable gets the byte type.
fn is_const_expr(expr: &Expr) -> bool {
    match expr {
        // (a number too big for an int is worked out by the program: this arithmetic is an int's)
        Expr::Literal(Literal::Int(n)) => (-(1i64 << 31)..=1i64 << 31).contains(n),
        Expr::Literal(_) => true,
        Expr::At { expr, .. } => is_const_expr(expr),
        Expr::Cast { expr, ty: Type::Int | Type::Char | Type::Bool } => is_const_expr(expr),
        Expr::Unary { op: Token::Minus | Token::Bang | Token::Tilde, expr } => is_const_expr(expr),
        // (a power is worked out by the runtime)
        Expr::Binary { op: Token::Power, .. } => false,
        Expr::Binary { left, right, .. } => is_const_expr(left) && is_const_expr(right),
        Expr::Ternary { cond, then, otherwise } => is_const_expr(cond) && is_const_expr(then) && is_const_expr(otherwise),
        Expr::Chain { operands, .. } => operands.iter().all(is_const_expr),
        _ => false,
    }
}

/// Whether `expr` is a bool by how it's written: `true`, a comparison, `&&`, `||`, `!`, and
/// `&`, `|`, `^` or `? :` of two of those.
fn boolean(expr: &Expr) -> bool {
    match expr {
        Expr::Cast { ty: Type::Bool, .. } | Expr::Chain { .. } | Expr::Unary { op: Token::Bang, .. } => true,
        Expr::Binary { left, op, right } => {
            is_comparison(op) || matches!(op, Token::AndAnd | Token::OrOr) || (matches!(op, Token::Ampersand | Token::Pipe | Token::Caret) && boolean(left) && boolean(right))
        }
        Expr::Ternary { then, otherwise, .. } => boolean(then) && boolean(otherwise),
        Expr::At { expr, .. } => boolean(expr),
        _ => false,
    }
}

/// Compute a constant expression the way the generated code would: ints are 32-bit and wrap.
fn const_eval(expr: &Expr) -> Result<Literal, ConstError> {
    match expr {
        Expr::Literal(lit) => Ok(lit.clone()),
        Expr::Unary { op: Token::Minus, expr } => match const_eval(expr)? {
            Literal::Int(i) => Ok(Literal::Int((i as i32).wrapping_neg() as i64)),
            Literal::Char(c) => Ok(Literal::Int((c as i32).wrapping_neg() as i64)),
            Literal::Float(f) => Ok(Literal::Float(-f)),
            Literal::String(_) => Err(ConstError::String),
        },
        Expr::Unary { op: Token::Bang, expr } => match const_eval(expr)? {
            Literal::Int(i) => Ok(Literal::Int(i64::from(i as i32 == 0))),
            Literal::Char(c) => Ok(Literal::Int(i64::from(c == 0))),
            Literal::Float(f) => Ok(Literal::Int(i64::from(f == 0.0))),
            Literal::String(_) => Err(ConstError::String),
        },
        Expr::Unary { op: Token::Tilde, expr } => match const_eval(expr)? {
            Literal::Int(i) => Ok(Literal::Int(!(i as i32) as i64)),
            Literal::Char(c) => Ok(Literal::Int(!(c as i32) as i64)),
            Literal::Float(_) => Err(ConstError::NotConstant),
            Literal::String(_) => Err(ConstError::String),
        },
        Expr::Cast { expr, ty } => match (const_eval(expr)?, ty) {
            (Literal::Int(i), Type::Char) => Ok(Literal::Char(i as i32 as u32)),
            (Literal::Char(c), Type::Int) => Ok(Literal::Int(i64::from(c as i32))),
            (Literal::Float(f), Type::Int) => Ok(Literal::Int(f as i32 as i64)),
            (lit @ (Literal::Int(_) | Literal::Char(_)), Type::Int | Type::Char) => Ok(lit),
            (Literal::Int(i), Type::Bool) => Ok(Literal::Int(i64::from(i != 0))),
            (Literal::Char(c), Type::Bool) => Ok(Literal::Int(i64::from(c != 0))),
            _ => Err(ConstError::NotConstant),
        },
        Expr::Ternary { cond, then, otherwise } => {
            if is_true(&const_eval(cond)?)? { const_eval(then) } else { const_eval(otherwise) }
        }
        Expr::Chain { operands, ops } => {
            let mut left = const_eval(&operands[0])?;
            for (op, operand) in ops.iter().zip(&operands[1..]) {
                let right = const_eval(operand)?;
                if !is_true(&compare(&left, op, &right)?)? {
                    return Ok(Literal::Int(0));
                }
                left = right;
            }
            Ok(Literal::Int(1))
        }
        Expr::Binary { left, op, right } => compare(&const_eval(left)?, op, &const_eval(right)?),
        Expr::At { expr, .. } => const_eval(expr),
        _ => Err(ConstError::NotConstant),
    }
}

/// `left op right` for two constants. A character moved by a number is a character (`'a' + 1`
/// is `'b'`); otherwise characters take part as their numbers.
fn compare(left: &Literal, op: &Token, right: &Literal) -> Result<Literal, ConstError> {
    let number = |lit: &Literal| match lit {
        Literal::Int(i) => Some(*i as i32),
        Literal::Char(c) => Some(*c as i32),
        _ => None,
    };
    match (left, right) {
        (Literal::String(_), _) | (_, Literal::String(_)) => Err(ConstError::String),
        (Literal::Char(a), Literal::Int(b)) if matches!(op, Token::Plus | Token::Minus) => {
            int_op(*a as i32, op, *b as i32).map(|v| Literal::Char(v as u32))
        }
        (Literal::Int(a), Literal::Char(b)) if *op == Token::Plus => int_op(*a as i32, op, *b as i32).map(|v| Literal::Char(v as u32)),
        // `/` divides exactly, as in Python 3: `7 / 2` is 3.5
        (a, b) if *op == Token::Slash => float_op(as_f64(a), op, as_f64(b)),
        (a, b) if number(a).is_some() && number(b).is_some() => {
            int_op(number(a).unwrap(), op, number(b).unwrap()).map(|v| Literal::Int(v as i64))
        }
        (a, b) => float_op(as_f64(a), op, as_f64(b)),
    }
}

fn is_true(lit: &Literal) -> Result<bool, ConstError> {
    match lit {
        Literal::Int(i) => Ok(*i as i32 != 0),
        Literal::Char(c) => Ok(*c != 0),
        Literal::Float(f) => Ok(*f != 0.0),
        Literal::String(_) => Err(ConstError::String),
    }
}

fn as_f64(lit: &Literal) -> f64 {
    match lit {
        Literal::Int(i) => *i as f64,
        Literal::Char(c) => f64::from(*c),
        Literal::Float(f) => *f,
        Literal::String(_) => 0.0,
    }
}

fn int_op(a: i32, op: &Token, b: i32) -> Result<i32, ConstError> {
    Ok(match op {
        Token::Plus => a.wrapping_add(b),
        Token::Minus => a.wrapping_sub(b),
        Token::Star => a.wrapping_mul(b),
        Token::IntDiv | Token::Percent if b == 0 => return Err(ConstError::DivideByZero),
        // toward zero, as in C
        Token::IntDiv => a.wrapping_div(b),
        Token::Percent => a.wrapping_rem(b),
        Token::Ampersand => a & b,
        Token::Pipe => a | b,
        Token::Caret => a ^ b,
        // like x86, the count is taken modulo 32
        Token::Shl => a.wrapping_shl(b as u32),
        Token::Shr => a.wrapping_shr(b as u32),
        Token::AndAnd => (a != 0 && b != 0) as i32,
        Token::OrOr => (a != 0 || b != 0) as i32,
        Token::Less => (a < b) as i32,
        Token::LessEqual => (a <= b) as i32,
        Token::Greater => (a > b) as i32,
        Token::GreaterEqual => (a >= b) as i32,
        Token::EqualEqual => (a == b) as i32,
        Token::BangEqual => (a != b) as i32,
        _ => return Err(ConstError::NotConstant),
    })
}

fn float_op(a: f64, op: &Token, b: f64) -> Result<Literal, ConstError> {
    Ok(match op {
        Token::Plus => Literal::Float(a + b),
        Token::Minus => Literal::Float(a - b),
        Token::Star => Literal::Float(a * b),
        Token::Slash | Token::Percent if b == 0.0 => return Err(ConstError::DivideByZero),
        Token::Slash => Literal::Float(a / b),
        Token::Percent => Literal::Float(a % b),
        Token::Ampersand => Literal::Int((a as i64) & (b as i64)),
        Token::Pipe => Literal::Int((a as i64) | (b as i64)),
        Token::AndAnd => Literal::Int((a != 0.0 && b != 0.0) as i64),
        Token::OrOr => Literal::Int((a != 0.0 || b != 0.0) as i64),
        Token::Less => Literal::Int((a < b) as i64),
        Token::LessEqual => Literal::Int((a <= b) as i64),
        Token::Greater => Literal::Int((a > b) as i64),
        Token::GreaterEqual => Literal::Int((a >= b) as i64),
        Token::EqualEqual => Literal::Int((a == b) as i64),
        Token::BangEqual => Literal::Int((a != b) as i64),
        _ => return Err(ConstError::NotConstant),
    })
}

/// Whether two loop variables go through `items` as Rust writes a map's: `&m`, `&mut m`,
/// `m.iter()`, `m.iter_mut()`, `m.into_iter()` (each key and its value).
fn rust_pairs(items: &Expr) -> bool {
    match items {
        Expr::Unary { op: Token::Ampersand, expr } => matches!(**expr, Expr::Variable(_) | Expr::Field { .. }),
        Expr::Method { receiver, method, args } => matches!(method.as_str(), "iter" | "iter_mut" | "into_iter") && args.is_empty() && matches!(**receiver, Expr::Variable(_) | Expr::Field { .. }),
        _ => false,
    }
}

/// `body` (a C++ loop's, see `Parser::cpp_range`) with what's in `auto&` variable `var` put back
/// where it came from (`put(var)`) after each statement that changes it: one giving it a value,
/// putting something in a part of it, calling a method of it or taking its address (in its
/// blocks too).
fn cpp_write_back(body: Vec<IRNode>, var: &str, put: &dyn Fn(Expr) -> IRNode) -> Vec<IRNode> {
    let mut out = Vec::with_capacity(body.len());
    for node in body {
        let changes = match &node {
            IRNode::Assign { name, value } => name == var || changes_in(value, var),
            IRNode::Store { dst, value } => part_of(dst, var) || changes_in(dst, var) || changes_in(value, var),
            IRNode::Eval(e) => changes_in(e, var),
            _ => false,
        };
        let node = match node {
            IRNode::If { cond, then_branch, else_branch } => {
                IRNode::If { cond, then_branch: cpp_write_back(then_branch, var, put), else_branch: else_branch.map(|b| cpp_write_back(b, var, put)) }
            }
            IRNode::Loop { cond, body, step } => IRNode::Loop { cond, body: cpp_write_back(body, var, put), step: cpp_write_back(step, var, put) },
            other => other,
        };
        out.push(node);
        if changes {
            out.push(put(Expr::Variable(var.into())));
        }
    }
    out
}

/// Whether place `e` is variable `var` or a part of it (`var.x`, `var[i]`).
fn part_of(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Variable(v) => v == var,
        Expr::At { expr, .. } | Expr::Field { base: expr, .. } => part_of(expr, var),
        Expr::Unary { op: Token::Star, expr } => match &**expr {
            Expr::Binary { left, op: Token::Plus, .. } => part_of(left, var),
            other => part_of(other, var),
        },
        _ => false,
    }
}

/// Whether working `e` out may change variable `var`: a method of it called, its address taken.
fn changes_in(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Method { receiver, .. } if part_of(receiver, var) => true,
        Expr::Unary { op: Token::Ampersand, expr } if part_of(expr, var) => true,
        _ => crate::frontend::optimize::children(e).into_iter().any(|child| changes_in(child, var)),
    }
}
