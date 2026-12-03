//! The type checker: values must fit the types written for them, and operators their operands.
//!
//! The parser records what to check as it reads the program, with where each value is written.
//! The checks run once the whole program is read, when every function's types are known and the
//! types of variables without a written type have been inferred (see [`Types`]). A variable
//! declared with a plain `let` takes any value; only values going into something with a written
//! type (`int x`, `let x: int`, `auto x = ...`, `p: *int`, `-> int`) are compared with it.

use std::collections::HashMap;

use super::types::{Ty, Types};
use super::{Expr, IRNode, Literal, Token, Type};
use crate::diagnostics::{Diagnostic, Span};

/// How a variable's type is given.
#[derive(Debug, Clone)]
pub(crate) enum Declared {
    /// `let x`, a parameter without a type: whatever is assigned to it
    No,
    /// `let x: int`, `int x`, `p: *int`, ...: `span` is where the type is written
    Type(Type, Span),
    /// `auto x = value`: the type of `value`, which is written at `span`
    Auto(Expr, Span),
}

#[derive(Debug, Clone)]
pub(crate) struct VarInfo {
    /// the name as written
    pub source: String,
    pub declared: Declared,
    /// read-only (`const x`, ...): where that's written, and how
    pub readonly: Option<(Span, String)>,
}

/// What the checker needs to know about a function.
#[derive(Debug, Clone)]
pub(crate) struct FuncInfo {
    /// IR names of the parameters
    pub params: Vec<String>,
    /// where the return type is written (`-> int`, or the `int` in `int add(...)`)
    pub returns_span: Option<Span>,
}

#[derive(Debug, Clone)]
pub(crate) enum Check {
    /// `value` (written at `span`) goes into variable `var` (an IR name)
    IntoVar { var: String, value: Expr, span: Span },
    /// `value` goes where `place` (`*p`, `a[i]`) points
    IntoPlace { place: Expr, value: Expr, span: Span },
    /// argument `index` of a call to `func`
    Arg { func: String, index: usize, value: Expr, span: Span },
    /// `return value` in `func`
    Return { func: String, value: Expr, span: Span },
    /// `*pointer`, or `pointer[i]` if `index`; `span` is the pointer's
    Deref { pointer: Expr, span: Span, index: bool },
    /// `left op right`, each with where it's written
    Operator { op: Token, left: (Expr, Span), right: (Expr, Span) },
    /// `value as ty` (and the other ways to write it); `span` is the value's
    Cast { value: Expr, ty: Type, span: Span },
    /// `a[index]`: the index must be an int
    Index { index: Expr, span: Span },
}

/// Run `checks` on the program `nodes`: one error for each that fails.
pub(crate) fn check(
    nodes: &[IRNode],
    checks: &[Check],
    vars: &HashMap<String, VarInfo>,
    functions: &HashMap<String, (Vec<(String, Type)>, Type)>,
    function_info: &HashMap<String, FuncInfo>,
    source: &[char],
) -> Vec<Diagnostic> {
    let autos = vars
        .iter()
        .filter_map(|(var, info)| match &info.declared {
            Declared::Auto(init, _) => Some((var.clone(), init.clone())),
            _ => None,
        })
        .collect();
    let types = Types::infer_with_autos(nodes, autos);
    let checker = Checker { types: &types, vars, functions, function_info, source };
    checks.iter().filter_map(|c| checker.check(c)).collect()
}

struct Checker<'a> {
    types: &'a Types,
    vars: &'a HashMap<String, VarInfo>,
    functions: &'a HashMap<String, (Vec<(String, Type)>, Type)>,
    function_info: &'a HashMap<String, FuncInfo>,
    source: &'a [char],
}

/// What something must hold, where that's decided, and a label saying so.
struct Expected {
    ty: Ty,
    span: Span,
    label: String,
}

impl Checker<'_> {
    fn check(&self, check: &Check) -> Option<Diagnostic> {
        match check {
            Check::IntoVar { var, value, span } => {
                let expected = self.var_type(var)?;
                self.mismatch(&expected.ty, value, *span).map(|e| e.secondary(expected.span, expected.label))
            }
            Check::IntoPlace { place, value, span } => {
                let Expr::Unary { op: Token::Star, expr: pointer } = place else { return None };
                let expected = self.written_pointer(pointer)?;
                if !matches!(expected.ty, Ty::Ptr(_)) {
                    return None;
                }
                self.mismatch(&expected.ty.pointee(), value, *span).map(|e| e.secondary(expected.span, expected.label))
            }
            Check::Arg { func, index, value, span } => {
                let param = self.function_info.get(func)?.params.get(*index)?;
                let expected = self.var_type(param)?;
                self.mismatch(&expected.ty, value, *span).map(|e| e.secondary(expected.span, expected.label))
            }
            Check::Return { func, value, span } => {
                let (_, returns) = self.functions.get(func)?;
                let at = self.function_info.get(func)?.returns_span?;
                let expected = Ty::from_declared(returns);
                let error = self.mismatch(&expected, value, *span)?;
                let error = error.secondary(at, format!("`{func}` is declared to return `{}`", returns.name()));
                let found = self.types.of(value);
                Some(if found.is_ptr() && !expected.is_ptr() {
                    error.help(format!("if `{func}` returns a pointer, declare it: `-> {}`", found.resolved().name()))
                } else {
                    error
                })
            }
            Check::Deref { pointer, span, index } => self.deref(pointer, *span, *index),
            Check::Operator { op, left, right } => self.operator(op, left, right),
            Check::Cast { value, ty, span } => self.cast(value, ty, *span),
            Check::Index { index, span } => self.index(index, *span),
        }
    }

    /// The type of variable `var`, if it's written (or `auto`).
    fn var_type(&self, var: &str) -> Option<Expected> {
        let info = self.vars.get(var)?;
        match &info.declared {
            Declared::No => None,
            Declared::Type(ty, span) => {
                Some(Expected { ty: Ty::from_declared(ty), span: *span, label: format!("`{}` is declared as `{}` here", info.source, ty.name()) })
            }
            Declared::Auto(_, span) => {
                let ty = self.types.var(var);
                (ty != Ty::Unknown).then(|| Expected {
                    label: format!("`{}` gets its type, `{}`, from this value", info.source, ty.name()),
                    ty,
                    span: *span,
                })
            }
        }
    }

    /// The written type of a pointer expression (`p`, `p + i`, `*pp`), if it comes from one.
    fn written_pointer(&self, e: &Expr) -> Option<Expected> {
        match e {
            Expr::Variable(v) => self.var_type(v),
            Expr::Binary { left, op: Token::Plus | Token::Minus, right } => {
                self.written_pointer(left).filter(|t| t.ty.is_ptr()).or_else(|| self.written_pointer(right).filter(|t| t.ty.is_ptr()))
            }
            Expr::Unary { op: Token::Star, expr } => {
                let outer = self.written_pointer(expr)?;
                matches!(outer.ty, Ty::Ptr(_)).then(|| Expected { ty: outer.ty.pointee(), ..outer })
            }
            _ => None,
        }
    }

    /// The error for `value` (at `span`) going where `expected` is needed, if it doesn't fit.
    fn mismatch(&self, expected: &Ty, value: &Expr, span: Span) -> Option<Diagnostic> {
        let found = self.types.of(value);
        let text = self.text(span);
        if expected.is_byte()
            && let Some(n) = int_constant(value)
            && !byte_holds(expected, n)
        {
            let (a, range) = if *expected == Ty::U8 { ("a", "a `u8` holds 0 to 255") } else { ("an", "an `i8` holds -128 to 127") };
            return Some(
                Diagnostic::error(format!("`{n}` doesn't fit in {a} `{}`", expected.name()))
                    .label(span, "out of range")
                    .note(range)
                    .help(format!("to keep only its lowest byte, write `{} as {}`", parenthesized(&text), expected.name())),
            );
        }
        if fits(expected, &found, value) {
            return None;
        }
        let error = Diagnostic::error("mismatched types").label(span, format!("expected `{}`, found `{}`", expected.name(), found.name()));
        Some(match (expected, &found, value) {
            // "a" where a character is needed
            (Ty::Char, Ty::Str, Expr::Literal(Literal::String(s))) if s.chars().count() == 1 => {
                error.help(format!("a character is written in single quotes: `'{s}'`"))
            }
            (Ty::Str, Ty::Char, Expr::Literal(Literal::Char(c))) => error.help(format!(
                "a string is written in double quotes: `\"{}\"`",
                char::from_u32(*c).map(String::from).unwrap_or_default()
            )),
            (Ty::Char, f, _) if f.is_integer() => {
                error.help(format!("to turn a number into a character, write `{} as char` (or `chr({text})`)", parenthesized(&text)))
            }
            (Ty::I8 | Ty::U8, Ty::Char, Expr::Literal(Literal::Char(c))) => {
                error.note(format!("a byte holds an ASCII character; this one is number {c}, which needs more than one byte"))
            }
            // `int half = n / 2`: `/` divides exactly
            (e, f, _) if e.is_integer() && f.is_float() && text.matches('/').count() == 1 && !text.contains("//") => error
                .note("`/` divides exactly, so this is a float")
                .help(format!("for an int, write `{}` (or `{}`)", text.replacen('/', "div", 1), text.replacen('/', "~/", 1))),
            (e, f, _) if e.is_integer() && f.is_float() => error.help(format!(
                "to drop the fraction, write `int({text})` (or `{} as int`)",
                parenthesized(&text)
            )),
            (Ty::I8 | Ty::U8, Ty::Char, _) => error.help(format!(
                "to keep the lowest byte of its number, write `{} as {}`",
                parenthesized(&text),
                expected.name()
            )),
            // `let x: int = &y`: the value itself was meant
            (_, Ty::Ptr(inner), Expr::Unary { op: Token::Ampersand, .. }) if fits(expected, inner, value) => {
                error.help("remove the `&` to use the value itself")
            }
            (_, Ty::Ptr(inner), _) if fits(expected, inner, value) && **inner != Ty::Unknown => {
                error.help(format!("to use the value it points to, write `*{}`", parenthesized(&text)))
            }
            (Ty::Ptr(inner), _, Expr::Variable(_) | Expr::Unary { op: Token::Star, .. }) if **inner == found => {
                error.help(format!("to point to it, write `&{text}`"))
            }
            (Ty::Ptr(_), Ty::Int, _) => error.help("a pointer is `0` (null) or an address, such as `&x` or what `malloc` returns"),
            _ => error,
        })
    }

    /// `*pointer` / `pointer[i]`: the pointer must be one.
    fn deref(&self, pointer: &Expr, span: Span, index: bool) -> Option<Diagnostic> {
        let ty = self.types.of(pointer);
        let what = if index { "index" } else { "dereference" };
        let error = match &ty {
            Ty::Int | Ty::Float | Ty::F32 | Ty::Char | Ty::I8 | Ty::U8 => {
                Diagnostic::error(format!("can't {what} a value of type `{}`", ty.name())).label(span, "not a pointer")
            }
            Ty::Ptr(inner) if **inner == Ty::Void => Diagnostic::error(format!("can't {what} a `*void`"))
                .label(span, "points to something of unknown type")
                .help("give the pointer the type of what it points to, such as `*int`"),
            _ => return None,
        };
        // point at the declaration that gave the type
        Some(match pointer {
            Expr::Variable(v) => match self.var_type(v) {
                Some(expected) => error.secondary(expected.span, expected.label),
                None => error,
            },
            Expr::Call { name, .. } => match self.function_info.get(name).and_then(|f| f.returns_span) {
                Some(at) => error.secondary(at, format!("`{name}` is declared to return `{}`", ty.name())),
                None => error,
            },
            _ => error,
        })
    }

    /// Pointers can be added to and subtracted from (`p + 1`, `q - p`), not multiplied, ...
    fn operator(&self, op: &Token, (left, left_span): &(Expr, Span), (right, right_span): &(Expr, Span)) -> Option<Diagnostic> {
        let (lt, rt) = (self.types.of(left), self.types.of(right));
        let named = |span: Span, ty: &Ty| (span, format!("`{}`", ty.name()));
        match op {
            Token::Plus if lt.is_ptr() && rt.is_ptr() => {
                let (l, r) = (named(*left_span, &lt), named(*right_span, &rt));
                Some(
                    Diagnostic::error("can't add two pointers")
                        .label(l.0, l.1)
                        .label(r.0, r.1)
                        .help("subtracting one from the other (`q - p`) counts the elements between them"),
                )
            }
            Token::Plus | Token::Minus if (lt.is_ptr() && rt == Ty::Char) || (rt.is_ptr() && lt == Ty::Char) => {
                let span = if lt == Ty::Char { *left_span } else { *right_span };
                Some(
                    Diagnostic::error("can't move a pointer by a character")
                        .label(span, "this is `char`")
                        .help("to move it by the character's number, write `c as int`"),
                )
            }
            Token::Plus | Token::Minus if (lt.is_ptr() && rt.is_float()) || (rt.is_ptr() && lt.is_float()) => {
                let span = if lt.is_float() { *left_span } else { *right_span };
                let error = Diagnostic::error("a pointer moves by an int, not a float").label(span, "this is a float");
                Some(if is_division(if lt.is_float() { left } else { right }) {
                    error.help("`/` divides exactly; for an int index, divide with `div` (or `~/`): `a[n div 2]`")
                } else {
                    error.help("to drop the fraction, write `int(x)`")
                })
            }
            Token::Plus | Token::Minus if (lt == Ty::Char && rt.is_float()) || (rt == Ty::Char && lt.is_float()) => {
                let span = if lt == Ty::Char { *left_span } else { *right_span };
                Some(
                    Diagnostic::error("can't move a character by a float")
                        .label(span, "this is `char`")
                        .help("characters move by whole numbers (`c + 1`); for a character's number as a float, write `float(c as int)`"),
                )
            }
            Token::Plus if lt == Ty::Char && rt == Ty::Char => {
                let (l, r) = (named(*left_span, &lt), named(*right_span, &rt));
                Some(
                    Diagnostic::error("can't add two characters")
                        .label(l.0, l.1)
                        .label(r.0, r.1)
                        .help("subtracting one from the other (`c - 'a'`) gives the distance between them; `c as int` gives a character's number"),
                )
            }
            Token::Minus if rt == Ty::Char && lt.is_integer() => Some(
                Diagnostic::error("can't subtract a character from a number")
                    .label(*right_span, "this is `char`")
                    .help("a number can be subtracted from a character (`c - 1`); for the character's number, write `c as int`"),
            ),
            Token::Star | Token::Slash | Token::Percent | Token::IntDiv | Token::Shl | Token::Shr | Token::Ampersand | Token::Pipe | Token::Caret
                if lt == Ty::Char || rt == Ty::Char =>
            {
                let span = if lt == Ty::Char { *left_span } else { *right_span };
                Some(
                    Diagnostic::error(format!("`{}` doesn't work on characters", op.symbol()))
                        .label(span, "this is `char`")
                        .note("characters can be compared, moved by adding or subtracting a number (`c + 1`), and subtracted from each other (`c - 'a'`)")
                        .help("for a character's number, write `c as int`"),
                )
            }
            Token::Minus if rt.is_ptr() && lt.is_number() => Some(
                Diagnostic::error("can't subtract a pointer from a number")
                    .label(*right_span, format!("`{}`", rt.name()))
                    .help("a number can be subtracted from a pointer (`p - 1`), not the other way around"),
            ),
            Token::Minus if lt.is_ptr() && rt.is_ptr() && !fits(&lt, &rt, right) => {
                let (l, r) = (named(*left_span, &lt), named(*right_span, &rt));
                Some(Diagnostic::error("can't subtract pointers to different types").label(l.0, l.1).label(r.0, r.1))
            }
            Token::Star | Token::Slash | Token::Percent | Token::IntDiv | Token::Shl | Token::Shr | Token::Ampersand | Token::Pipe | Token::Caret
                if lt.is_ptr() || rt.is_ptr() =>
            {
                let (span, ty) = if lt.is_ptr() { (*left_span, &lt) } else { (*right_span, &rt) };
                Some(
                    Diagnostic::error(format!("`{}` doesn't work on pointers", op.symbol()))
                        .label(span, format!("this is `{}`", ty.name()))
                        .note("pointers can be compared, and moved by adding or subtracting a number"),
                )
            }
            // whole numbers only: `div`, and the operators on bits
            Token::IntDiv | Token::Shl | Token::Shr | Token::Ampersand | Token::Pipe | Token::Caret if lt.is_float() || rt.is_float() => {
                let (span, side) = if lt.is_float() { (*left_span, left) } else { (*right_span, right) };
                let error = Diagnostic::error(format!("`{}` works on ints, not floats", op.symbol())).label(span, "this is a float");
                Some(match op {
                    Token::IntDiv => error.help("for a float, divide with `/`; to drop the fraction first, write `int(x)`"),
                    _ if is_division(side) => error.help("`/` divides exactly, so this is a float; for an int, divide with `div` (or `~/`)"),
                    _ => error.help("to drop the fraction, write `int(x)`"),
                })
            }
            _ => None,
        }
    }

    /// `a[index]`: an int (or a byte or character), not a float or a pointer.
    fn index(&self, index: &Expr, span: Span) -> Option<Diagnostic> {
        let ty = self.types.of(index);
        if ty.is_integer() || ty == Ty::Char {
            return None;
        }
        let error = Diagnostic::error("an index must be an int").label(span, format!("this is `{}`", ty.name()));
        let text = self.text(span);
        Some(if ty.is_float() && text.matches('/').count() == 1 {
            error
                .note("`/` divides exactly, so this is a float")
                .help(format!("for an int, write `{}` (or `{}`)", text.replacen('/', "div", 1), text.replacen('/', "~/", 1)))
        } else if ty.is_float() {
            error.help(format!("to drop the fraction, write `int({text})`"))
        } else {
            error
        })
    }

    /// `value as ty`: numbers become other numbers, pointers other pointers (or ints).
    fn cast(&self, value: &Expr, ty: &Type, span: Span) -> Option<Diagnostic> {
        let (found, to) = (self.types.of(value), Ty::from_declared(ty));
        let number = |t: &Ty| t.is_integer() || *t == Ty::Char;
        let error = |message: String| Diagnostic::error(message).label(span, format!("this is `{}`", found.name()));
        match (&found, &to) {
            (f, t) if f.is_ptr() && t.is_float() => Some(error(format!("can't turn a pointer into a `{}`", to.name()))),
            (f, t) if f.is_float() && t.is_ptr() => Some(error("can't turn a float into a pointer".to_string())),
            (f, t) if f.is_ptr() && (*t == Ty::Char || t.is_byte()) => {
                let error = error(format!("can't turn a pointer into a `{}`", to.name()));
                Some(if *f == Ty::Str { error.help("`s[i]` is a string's byte number `i`") } else { error })
            }
            (f, t) if (*f == Ty::Char || f.is_byte()) && t.is_ptr() => Some(error(format!("can't turn a `{}` into a pointer", found.name()))),
            (f, t) if (number(f) || f.is_float()) && (number(t) || t.is_float()) => None,
            _ => None,
        }
    }

    fn text(&self, span: Span) -> String {
        self.source.get(span.start..span.end).map(|chars| chars.iter().collect()).unwrap_or_default()
    }
}

/// Whether `value` is a `/` division (whose result is a float).
fn is_division(value: &Expr) -> bool {
    match value {
        Expr::At { expr, .. } => is_division(expr),
        Expr::Binary { op: Token::Slash, .. } => true,
        _ => false,
    }
}

/// `text`, in parentheses unless it's a single name or number.
fn parenthesized(text: &str) -> String {
    if text.chars().all(|c| c.is_alphanumeric() || c == '_') { text.to_string() } else { format!("({text})") }
}

/// Whether a value of type `found` can go where `expected` is needed. Unknown types fit
/// anything; `0` is a null pointer; `*void` (and a pointer to something unknown) fits any pointer.
///
/// Ints and bytes go into each other (as in C; constants must fit, see `byte_holds`), and a
/// character into an int, but only a character goes into a `char` (as in Rust): a number becomes
/// one with `as char`. An ASCII character written in the code goes into a byte. A string is a
/// `*u8` (or `*i8`, C's `char*`).
fn fits(expected: &Ty, found: &Ty, value: &Expr) -> bool {
    match (expected, found) {
        // a function without a value is reported where it's called
        (Ty::Unknown, _) | (_, Ty::Unknown) | (_, Ty::Void) => true,
        (Ty::Ptr(_) | Ty::Str, Ty::Int) => matches!(value, Expr::Literal(Literal::Int(0))),
        (Ty::Ptr(a), Ty::Ptr(b)) => pointees_fit(a, b),
        (Ty::Ptr(p), Ty::Str) | (Ty::Str, Ty::Ptr(p)) => matches!(**p, Ty::Unknown | Ty::Void | Ty::I8 | Ty::U8),
        (e, f) if e.is_integer() && f.is_integer() => true,
        // an int becomes a float; floats of either size go into each other
        (e, f) if e.is_float() && f.is_number() => true,
        (Ty::Int, Ty::Char) => true,
        (Ty::I8 | Ty::U8, Ty::Char) => matches!(value, Expr::Literal(Literal::Char(c)) if *c < 0x80),
        (e, f) => e == f,
    }
}

fn pointees_fit(a: &Ty, b: &Ty) -> bool {
    match (a, b) {
        (Ty::Unknown | Ty::Void, _) | (_, Ty::Unknown | Ty::Void) => true,
        (Ty::Ptr(x), Ty::Ptr(y)) => pointees_fit(x, y),
        (Ty::Ptr(p), Ty::Str) | (Ty::Str, Ty::Ptr(p)) => matches!(**p, Ty::Unknown | Ty::Void | Ty::I8 | Ty::U8),
        (x, y) => x == y,
    }
}

/// The value of an int written in the code (`5`, `-5`).
fn int_constant(value: &Expr) -> Option<i64> {
    match value {
        Expr::Literal(Literal::Int(n)) => Some(*n),
        Expr::Unary { op: Token::Minus, expr } => int_constant(expr).map(|n| -n),
        _ => None,
    }
}

/// Whether byte type `ty` holds `n`.
fn byte_holds(ty: &Ty, n: i64) -> bool {
    if *ty == Ty::U8 { (0..=255).contains(&n) } else { (-128..=127).contains(&n) }
}
