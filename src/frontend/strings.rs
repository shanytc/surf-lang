//! Strings: what the language knows about them besides their operators.
//!
//! A string is counted, never changes, and is indexed by character (see `strings.sf`, the part of
//! the runtime that does the work, and `lower.rs`, which turns each operation into a call of it).
//! This is the table of their methods, by every name the languages Surf mixes give them
//! (`s.upper()`, `s.to_uppercase()`, `s.toUpperCase()`), and of a character's.

use super::types::Ty;

/// What a method takes after the string itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    /// text: a string, or a character (which becomes a string of it)
    Text,
    Number,
    /// a character, or a string (its first character): what to fill with
    Fill,
}

/// What a method gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gives {
    Str,
    Int,
    Bool,
    Char,
    Float,
    /// the string's bytes, for C: a `*u8`
    Bytes,
}

impl Gives {
    pub fn ty(self) -> Ty {
        match self {
            Gives::Str => Ty::Str,
            Gives::Int => Ty::Int,
            Gives::Bool => Ty::Bool,
            Gives::Char => Ty::Char,
            Gives::Float => Ty::Float,
            Gives::Bytes => Ty::ptr_to(Ty::U8),
        }
    }
}

/// A method of strings (or of characters): the runtime function it calls with the value, the
/// arguments written (the last `optional` of them may be left out, and are then `defaults`),
/// and then `extra`; with `at`, also where the call is written (for the error if it fails).
#[derive(Debug, Clone, Copy)]
pub struct TextMethod {
    pub function: &'static str,
    pub takes: &'static [Takes],
    pub optional: usize,
    pub defaults: &'static [i64],
    pub extra: &'static [i64],
    pub gives: Gives,
    pub at: bool,
}

const fn method(function: &'static str, takes: &'static [Takes], extra: &'static [i64], gives: Gives) -> TextMethod {
    TextMethod { function, takes, optional: 0, defaults: &[], extra, gives, at: false }
}

/// The end of a part that goes to the string's end (`s[2:]`, `s.slice(2)`).
pub const TO_THE_END: i64 = i32::MAX as i64;
/// A blank: what `ljust` and the like fill with unless told.
const BLANK: i64 = 32;

/// The function that gives a string itself, held once more (`s.to_string()`, `s.chars()`).
pub const RETAIN: &str = "__sf_str_retain";

/// The method `name` of a string, if it has one.
pub fn string_method(name: &str) -> Option<TextMethod> {
    use Gives::*;
    use Takes::*;
    Some(match name {
        "len" | "length" | "size" => method("__sf_str_len", &[], &[], Int),
        "is_empty" | "isEmpty" => method("__sf_str_empty", &[], &[], Bool),
        "byte_len" | "byte_length" => method("__sf_str_size", &[], &[], Int),
        "upper" | "to_uppercase" | "toUpperCase" | "to_upper" | "to_ascii_uppercase" => method("__sf_str_case", &[], &[1], Str),
        "lower" | "to_lowercase" | "toLowerCase" | "to_lower" | "to_ascii_lowercase" => method("__sf_str_case", &[], &[2], Str),
        "capitalize" => method("__sf_str_case", &[], &[3], Str),
        "title" => method("__sf_str_case", &[], &[4], Str),
        "swapcase" => method("__sf_str_case", &[], &[5], Str),
        "trim" | "strip" => method("__sf_str_trim", &[], &[3], Str),
        "trim_start" | "trim_left" | "lstrip" | "trimStart" | "trimLeft" => method("__sf_str_trim", &[], &[1], Str),
        "trim_end" | "trim_right" | "rstrip" | "trimEnd" | "trimRight" => method("__sf_str_trim", &[], &[2], Str),
        "find" | "index" | "index_of" | "indexOf" => method("__sf_str_find", &[Text], &[], Int),
        "rfind" | "rindex" | "last_index_of" | "lastIndexOf" => method("__sf_str_rfind", &[Text], &[], Int),
        "contains" | "includes" => method("__sf_str_contains", &[Text], &[], Bool),
        "starts_with" | "startswith" | "startsWith" => method("__sf_str_starts", &[Text], &[], Bool),
        "ends_with" | "endswith" | "endsWith" => method("__sf_str_ends", &[Text], &[], Bool),
        "count" | "matches" => method("__sf_str_count", &[Text], &[], Int),
        "replace" | "replace_all" | "replaceAll" => method("__sf_str_replace", &[Text, Text], &[], Str),
        "concat" => method("__sf_str_add", &[Text], &[], Str),
        "repeat" => method("__sf_str_repeat", &[Number], &[], Str),
        "reverse" | "reversed" => method("__sf_str_reverse", &[], &[], Str),
        "slice" => TextMethod { optional: 1, defaults: &[TO_THE_END], ..method("__sf_str_slice", &[Number, Number], &[], Str) },
        "__sliced__" => method("__sf_str_sliced", &[Number, Number, Number], &[], Str),
        "substring" => TextMethod { optional: 1, defaults: &[TO_THE_END], ..method("__sf_str_substring", &[Number, Number], &[], Str) },
        "at" | "char_at" | "charAt" => TextMethod { at: true, ..method("__sf_str_at", &[Number], &[], Char) },
        "rjust" | "padStart" | "pad_start" => TextMethod { optional: 1, defaults: &[BLANK], ..method("__sf_str_pad", &[Number, Fill], &[1], Str) },
        "ljust" | "padEnd" | "pad_end" => TextMethod { optional: 1, defaults: &[BLANK], ..method("__sf_str_pad", &[Number, Fill], &[2], Str) },
        "center" => TextMethod { optional: 1, defaults: &[BLANK], ..method("__sf_str_pad", &[Number, Fill], &[3], Str) },
        "zfill" => method("__sf_str_zfill", &[Number], &[], Str),
        "isdigit" | "isdecimal" | "isnumeric" => method("__sf_str_is", &[], &[1], Bool),
        "isalpha" => method("__sf_str_is", &[], &[2], Bool),
        "isspace" => method("__sf_str_is", &[], &[3], Bool),
        "isalnum" => method("__sf_str_is", &[], &[4], Bool),
        "isupper" => method("__sf_str_is", &[], &[5], Bool),
        "islower" => method("__sf_str_is", &[], &[6], Bool),
        "equals" | "eq" => method("__sf_str_eq", &[Text], &[], Bool),
        "cmp" | "compareTo" | "compare_to" | "localeCompare" => method("__sf_str_cmp", &[Text], &[], Int),
        "to_string" | "toString" | "to_owned" | "clone" | "chars" => method(RETAIN, &[], &[], Str),
        "parse" | "parse_int" | "to_int" | "toInt" => TextMethod { at: true, ..method("__sf_str_to_int", &[], &[], Int) },
        "parse_float" | "to_float" | "toFloat" => TextMethod { at: true, ..method("__sf_str_to_float", &[], &[], Float) },
        "bytes" | "as_bytes" | "as_ptr" | "c_str" => method("__sf_str_c", &[], &[], Bytes),
        _ => return None,
    })
}

/// The method `name` of a character, if it has one.
pub fn char_method(name: &str) -> Option<TextMethod> {
    use Gives::*;
    Some(match name {
        "isdigit" | "is_digit" | "is_ascii_digit" | "is_numeric" | "isnumeric" => method("__sf_char_is", &[], &[1], Bool),
        "isalpha" | "is_alphabetic" | "is_ascii_alphabetic" => method("__sf_char_is", &[], &[2], Bool),
        "isspace" | "is_whitespace" | "is_ascii_whitespace" => method("__sf_char_is", &[], &[3], Bool),
        "isalnum" | "is_alphanumeric" | "is_ascii_alphanumeric" => method("__sf_char_is", &[], &[4], Bool),
        "isupper" | "is_uppercase" | "is_ascii_uppercase" => method("__sf_char_is", &[], &[5], Bool),
        "islower" | "is_lowercase" | "is_ascii_lowercase" => method("__sf_char_is", &[], &[6], Bool),
        "upper" | "to_uppercase" | "to_ascii_uppercase" | "toUpperCase" => method("__sf_char_upper", &[], &[], Char),
        "lower" | "to_lowercase" | "to_ascii_lowercase" | "toLowerCase" => method("__sf_char_lower", &[], &[], Char),
        "to_string" | "toString" => method("__sf_str_of_char", &[], &[], Str),
        _ => return None,
    })
}

/// What `n.to_string()` is written as for a number or a bool: not a function of the runtime, but
/// the value shown as `str(n)` shows it.
pub const TO_STRING: &str = "__sf_to_string";

/// The method `name` of a value of type `ty`, if it's a string or a character with one; any
/// number and a bool have `to_string()`.
pub fn text_method(ty: &Ty, name: &str) -> Option<TextMethod> {
    match ty {
        Ty::Str => string_method(name),
        Ty::Char => char_method(name),
        t if (t.is_number() || *t == Ty::Bool) && matches!(name, "to_string" | "toString") => Some(method(TO_STRING, &[], &[], Gives::Str)),
        _ => None,
    }
}

/// Every name a string's method has (for "did you mean").
pub const STRING_METHODS: &[&str] = &[
    "len", "length", "is_empty", "upper", "lower", "to_uppercase", "to_lowercase", "toUpperCase", "toLowerCase", "capitalize", "title", "swapcase", "trim", "strip",
    "trim_start", "trim_end", "lstrip", "rstrip", "trimStart", "trimEnd", "find", "index_of", "indexOf", "rfind", "lastIndexOf", "contains", "includes", "starts_with",
    "startswith", "startsWith", "ends_with", "endswith", "endsWith", "count", "replace", "replaceAll", "concat", "repeat", "reverse", "slice", "substring", "at", "charAt",
    "rjust", "ljust", "center", "padStart", "padEnd", "zfill", "isdigit", "isalpha", "isspace", "isalnum", "isupper", "islower", "equals", "compareTo", "to_string",
    "toString", "chars", "parse", "to_int", "to_float", "parse_float", "bytes", "as_bytes", "c_str",
];

/// Methods that wait for lists (roadmap): named in the error, so it says more than "no method".
pub fn waits_for_lists(name: &str) -> bool {
    matches!(name, "split" | "lines" | "splitlines" | "split_whitespace" | "join" | "partition" | "rsplit")
}

/// The functions that read a line the user types: Python's `input`, JavaScript's `prompt`, and
/// `read_line` (each with or without text to show first).
pub fn reads_a_line(name: &str) -> bool {
    matches!(name, "input" | "prompt" | "read_line" | "readline")
}

/// The function a string put together from pieces is written as by the parser: `f"..."`,
/// `format!(...)`, `"...".format(...)` and JavaScript's backtick strings are all
/// `__sf_format("template", values...)`.
pub const FORMAT: &str = "__sf_format";

/// `s = __sf_str_reset(s)`: string variable `s` made empty again, its bytes' place kept for what's
/// added next if only it holds them (see `strings.sf`).
pub const RESET: &str = "__sf_str_reset";

/// Program `nodes` with each loop through a text's words, lines or parts (`for word in text.split()`,
/// `text.split(",")`, `text.lines()`) making each as it's come to, not a list of them all first: the
/// text of the last one is where the next one's goes, and a big text's words take no memory. The
/// loop keeps the text (and the separator) it was given, whatever the program does with its own.
///
/// As the parser writes such a loop: `all = s.list_split(mark); while at < len(all) { part =
/// *(all + at); ... } at += 1`, with `all` named nowhere else.
pub fn part_loops(mut nodes: Vec<super::ir::IRNode>) -> Vec<super::ir::IRNode> {
    crate::fast::parts_mut(&mut nodes, |part| {
        for node in part {
            if let super::ir::IRNode::Function { name, body, .. } = node
                && !super::runtime::is_runtime(name)
            {
                *body = parts_in(std::mem::take(body));
            }
        }
    });
    nodes
}

fn parts_in(stmts: Vec<super::ir::IRNode>) -> Vec<super::ir::IRNode> {
    use super::ir::IRNode;
    let mut out: Vec<IRNode> = Vec::with_capacity(stmts.len());
    for stmt in stmts {
        let stmt = match stmt {
            IRNode::Loop { cond, body, step } => IRNode::Loop { cond, body: parts_in(body), step },
            IRNode::If { cond, then_branch, else_branch } => IRNode::If { cond, then_branch: parts_in(then_branch), else_branch: else_branch.map(parts_in) },
            other => other,
        };
        out.push(stmt);
        if matches!(out.last(), Some(IRNode::Loop { .. })) {
            parts_loop(&mut out);
        }
    }
    out
}

/// The loop `out` ends in, if it's through a text's parts (see `part_loops`), made so.
fn parts_loop(out: &mut Vec<super::ir::IRNode>) -> Option<()> {
    use super::ast::{Expr, Literal, Part, Type};
    use super::ir::{IRNode, Local};
    use super::token::Token;
    fn bare(e: &Expr) -> &Expr {
        match e {
            Expr::At { expr, .. } => bare(expr),
            e => e,
        }
    }
    let named = |stmts: &[IRNode], var: &str| {
        let (mut given, mut read) = (0, 0);
        super::optimize::visit(stmts, &mut |n| given += usize::from(matches!(n, IRNode::Assign { name, .. } if name == var)), &mut |e| read += usize::from(matches!(e, Expr::Variable(v) if v == var)));
        given + read
    };
    let var = |name: &str| Expr::Variable(name.into());
    let call = |name: &str, args: Vec<Expr>| Expr::Call { name: name.into(), args };

    // the list the loop goes through: `at < len(all)`
    let Some(IRNode::Loop { cond: Some(cond), body, step }) = out.last() else { return None };
    let Expr::Binary { left, op: Token::Less, right } = bare(cond) else { return None };
    let (Expr::Variable(at), Expr::Call { name: len, args }) = (bare(left), bare(right)) else { return None };
    let [Expr::Variable(all)] = &args[..] else { return None };
    if len != "len" || !all.contains(".items") || named(step, all) != 0 {
        return None;
    }
    let (all, at) = (all.clone(), at.clone());
    // the part each round is given: `part = *(all + at)`, the only other place that names it
    let element = |value: &Expr| {
        matches!(bare(value), Expr::Unary { op: Token::Star, expr }
            if matches!(bare(expr), Expr::Binary { left, op: Token::Plus, right } if matches!(bare(left), Expr::Variable(v) if *v == all) && matches!(bare(right), Expr::Variable(v) if *v == at)))
    };
    let given = body.iter().position(|n| matches!(n, IRNode::Assign { value, .. } if element(value)))?;
    if named(body, &all) != 1 {
        return None;
    }
    // where it's made, among the statements just before the loop
    let last = out.len() - 1;
    let made = (last.saturating_sub(4)..last).rev().find(|i| matches!(&out[*i], IRNode::Assign { name, .. } if *name == all))?;
    if !out[made + 1..last].iter().all(|n| matches!(n, IRNode::VarDecl(_))) {
        return None;
    }
    let IRNode::Assign { value, .. } = &out[made] else { return None };
    let (name, args) = match bare(value) {
        Expr::Call { name, args } => (name, args.iter().collect::<Vec<_>>()),
        Expr::Method { receiver, method, args } => (method, std::iter::once(&**receiver).chain(args).collect()),
        _ => return None,
    };
    let (text, mark) = match (name.as_str(), &args[..]) {
        ("list_split_whitespace", [text]) => ((*text).clone(), None),
        ("list_split", [text, mark]) => ((*text).clone(), Some((*mark).clone())),
        ("list_lines", [text]) => ((*text).clone(), Some(Expr::Literal(Literal::String(("\n").into())))),
        _ => return None,
    };

    let (from, to, separator) = (format!("{all}_from"), format!("{all}_to"), format!("{all}_mark"));
    let whole = Local { name: String::new().into(), ty: Type::Int, init: Some(Literal::Int(0)), data: None };
    let assign = |name: &str, value: Expr| IRNode::Assign { name: name.into(), value };
    let mut before = vec![assign(&all, text), IRNode::VarDecl(vec![Local { name: from.as_str().into(), ..whole.clone() }, Local { name: to.as_str().into(), ..whole }])];
    let many = format!("{all}_size");
    let (cond, end, taken, next) = match mark {
        Some(mark) => {
            before.push(IRNode::VarDecl(vec![Local { name: separator.as_str().into(), ty: Type::String, init: None, data: None }]));
            before.push(assign(&separator, mark));
            (Token::LessEqual, call("text_part_end", vec![var(&all), var(&separator), var(&from)]), call("text_between", vec![var(&all), var(&from), var(&to)]), call("text_part_after", vec![var(&separator), var(&to)]))
        }
        None => {
            before.push(assign(&from, call("text_word", vec![var(&all), Expr::Literal(Literal::Int(0))])));
            (
                Token::Less,
                call("text_word_stop", vec![var(&all), var(&many), var(&from)]),
                call("text_word_taken", vec![var(&all), var(&many), var(&from), var(&to)]),
                call("text_word_next", vec![var(&all), var(&many), var(&to)]),
            )
        }
    };
    before.push(IRNode::VarDecl(vec![Local { name: many.as_str().into(), ty: Type::Int, init: None, data: None }]));
    before.push(assign(&many, call("text_size", vec![var(&all)])));
    let Some(IRNode::Loop { mut body, mut step, .. }) = out.pop() else { return None };
    let IRNode::Assign { name: part, .. } = &body[given] else { return None };
    let part = assign(part, taken);
    body[given] = part;
    body.insert(given, assign(&to, end));
    step.push(assign(&from, next));
    let cond = Expr::Binary { left: Part::new(var(&from)), op: cond, right: Part::new(var(&many)) };
    out.push(IRNode::Loop { cond: Some(cond), body, step });
    out.splice(made..=made, before);
    Some(())
}

/// Program `nodes` with each string variable declared in a loop's body as an empty string, to be
/// added to (`let word = ""; ... word += part;`), kept from round to round: declared before the
/// loop, and made empty where it was declared (`RESET`), so the place its bytes took is used
/// again, not freed and made anew each round. Not in a function with lambdas (a lambda made in
/// the loop may keep the round's variable), nor for a variable whose address is taken.
pub fn reused(nodes: Vec<super::ir::IRNode>, defs: &super::structs::Defs) -> Vec<super::ir::IRNode> {
    use super::ast::{Expr, Literal};
    use super::ir::IRNode;
    // (whether a body has an empty string at all: most have none, and the types aren't needed)
    fn empties(body: &[IRNode]) -> bool {
        let empty = |l: &Literal| matches!(l, Literal::String(text) if text.is_empty());
        let mut found = false;
        super::optimize::visit(
            body,
            &mut |n| {
                found |= match n {
                    IRNode::VarDecl(locals) => locals.iter().any(|l| l.init.as_ref().is_some_and(empty)),
                    IRNode::Assign { value: Expr::Literal(l), .. } => empty(l),
                    _ => false,
                }
            },
            &mut |_| {},
        );
        found
    }
    let wanted = |name: &str, body: &[IRNode]| !super::runtime::is_runtime(name) && empties(body) && !closures(body);
    if !crate::fast::any(&nodes, |n| matches!(n, IRNode::Function { name, body, .. } if wanted(name, body))) {
        return nodes;
    }
    let types = super::types::Types::infer_with(&nodes, crate::fast::HashMap::default(), defs);
    fn closures(body: &[IRNode]) -> bool {
        let mut found = false;
        super::optimize::visit(body, &mut |_| {}, &mut |e| found |= matches!(e, Expr::Call { name, .. } if name == super::structs::CLOSURE));
        found
    }
    fn addressed(body: &[IRNode], var: &str) -> bool {
        let mut found = false;
        super::optimize::visit(body, &mut |_| {}, &mut |e| {
            found |= matches!(e, Expr::Unary { op: super::token::Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(v) if v == var));
        });
        found
    }
    fn through(stmts: Vec<IRNode>, types: &super::types::Types, whole: &[IRNode]) -> Vec<IRNode> {
        let mut out = Vec::with_capacity(stmts.len());
        for stmt in stmts {
            match stmt {
                IRNode::Loop { cond, body, step } => {
                    let mut body = through(body, types, whole);
                    let mut hoisted = Vec::new();
                    let mut i = 0;
                    while i < body.len() {
                        // `let s = ""` (its value written with it, or given right after)
                        let empty = |e: &Option<Literal>| matches!(e, Some(Literal::String(text)) if text.is_empty());
                        let fits = match (&body[i], body.get(i + 1)) {
                            (IRNode::VarDecl(locals), _) if locals.len() == 1 && empty(&locals[0].init) => Some(false),
                            (IRNode::VarDecl(locals), Some(IRNode::Assign { name, value: Expr::Literal(Literal::String(text)) })) if locals.len() == 1 && locals[0].name == *name && locals[0].init.is_none() && text.is_empty() => Some(true),
                            _ => None,
                        };
                        let name = match &body[i] {
                            IRNode::VarDecl(locals) => locals[0].name.clone(),
                            _ => String::new().into(),
                        };
                        if let Some(assigned) = fits
                            && types.var(&name) == Ty::Str
                            && !addressed(whole, &name)
                        {
                            let IRNode::VarDecl(mut locals) = body.remove(i) else { unreachable!() };
                            // (a string, as its first value said, given it each round)
                            locals[0].ty = super::ast::Type::String;
                            locals[0].init = None;
                            let reset = IRNode::Assign { name: name.clone(), value: Expr::Call { name: RESET.into(), args: vec![Expr::Variable(name)] } };
                            if assigned {
                                body[i] = reset;
                            } else {
                                body.insert(i, reset);
                            }
                            hoisted.push(IRNode::VarDecl(locals));
                        }
                        i += 1;
                    }
                    out.extend(hoisted);
                    out.push(IRNode::Loop { cond, body, step: through(step, types, whole) });
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    out.push(IRNode::If { cond, then_branch: through(then_branch, types, whole), else_branch: else_branch.map(|b| through(b, types, whole)) });
                }
                other => out.push(other),
            }
        }
        out
    }
    nodes
        .into_iter()
        .map(|node| match node {
            IRNode::Function { name, params, return_type, body } if wanted(&name, &body) => {
                let whole = body.clone();
                IRNode::Function { name, params, return_type, body: through(body, &types, &whole) }
            }
            other => other,
        })
        .collect()
}
