//! What a rule that says which of two values goes first compares of them: `|a, b| a.price < b.price` compares prices,
//! and `|a, b| a.x != b.x ? a.x < b.x : a.y > b.y` the `x`s and then, the greatest first, the `y`s. A sort by such a
//! rule needs no comparing: each value has a whole number as great as its place in the order (see `key`), and they're
//! put in order by its digits (`__sf_sort_keyed` in `ranges.sf`), as a list of plain numbers is.

use crate::frontend::names::Name;
use super::structs::Defs;
use super::types::{Ty, Types};
use super::{Expr, IRNode, Literal, Part, Token, Type};
use crate::fast::HashMap;
use crate::shared::VAR_NAME_EXTENSION;

/// The value without where it's written.
pub fn bare(e: &Expr) -> &Expr {
    match e {
        Expr::At { expr, .. } => bare(expr),
        e => e,
    }
}

/// What's compared of value `a` (a variable's name, `b` the other's), the first first, and whether the greatest goes
/// first; `None` if the rule is some other.
type Compared = Vec<(Expr, bool)>;

/// What `body`, a function's, gives, as one expression.
fn gives(body: &[IRNode]) -> Option<Expr> {
    let marker = |n: &IRNode| matches!(n, IRNode::Eval(e) if matches!(bare(e), Expr::Literal(_)));
    let at = body.iter().position(|n| !marker(n))?;
    match &body[at] {
        IRNode::Return(Some(e)) => Some(e.clone()),
        IRNode::If { cond, then_branch, else_branch } => {
            let then = gives(then_branch)?;
            let otherwise = match else_branch {
                Some(other) => gives(other)?,
                None => gives(&body[at + 1..])?,
            };
            Some(Expr::Ternary { cond: Part::new(cond.clone()), then: Part::new(then), otherwise: Part::new(otherwise) })
        }
        _ => None,
    }
}

/// Whether `y` is what `x` is with `a` and `b` in each other's place, and is worked out from one value of the two and
/// numbers alone, without anything that may fail.
fn mirrored(x: &Expr, y: &Expr, a: &str, b: &str) -> bool {
    match (bare(x), bare(y)) {
        (Expr::Variable(v), Expr::Variable(w)) => v == a && w == b,
        (Expr::Literal(Literal::Int(n)), Expr::Literal(Literal::Int(m))) => n == m,
        (Expr::Literal(Literal::Char(n)), Expr::Literal(Literal::Char(m))) => n == m,
        (Expr::Field { base: p, field: f }, Expr::Field { base: q, field: g }) => f == g && mirrored(p, q, a, b),
        (Expr::Cast { expr: p, ty: t }, Expr::Cast { expr: q, ty: u }) => t == u && mirrored(p, q, a, b),
        (Expr::Unary { op: Token::Minus, expr: p }, Expr::Unary { op: Token::Minus, expr: q }) | (Expr::Unary { op: Token::Tilde, expr: p }, Expr::Unary { op: Token::Tilde, expr: q }) => mirrored(p, q, a, b),
        (Expr::Binary { left: p, op, right: k }, Expr::Binary { left: q, op: same, right: m }) => {
            op == same
                && mirrored(p, q, a, b)
                && mirrored(k, m, a, b)
                && match op {
                    Token::Plus | Token::Minus | Token::Star | Token::Ampersand | Token::Pipe | Token::Caret => true,
                    Token::Percent | Token::IntDiv => matches!(bare(k), Expr::Literal(Literal::Int(n)) if *n > 0),
                    Token::Shl | Token::Shr => matches!(bare(k), Expr::Literal(Literal::Int(0..=31))),
                    _ => false,
                }
        }
        _ => false,
    }
}

/// What `x op y` compares, as what it is of `a`, and whether of `a` first.
fn of_one(x: &Expr, y: &Expr, a: &str, b: &str) -> Option<(Expr, bool)> {
    let named = super::lending::mentions;
    if named(x, a) && mirrored(x, y, a, b) {
        return Some((x.clone(), true));
    }
    (named(y, a) && mirrored(y, x, a, b)).then(|| (y.clone(), false))
}

fn compared(e: &Expr, a: &str, b: &str) -> Option<Compared> {
    // whether `cond` says that `first`'s values are the same in both (`Some(false)`: that they aren't)
    let same = |cond: &Expr, first: &(Expr, bool)| match bare(cond) {
        Expr::Binary { left, op: op @ (Token::EqualEqual | Token::BangEqual), right } => {
            let (of, _) = of_one(left, right, a, b)?;
            alike(&of, &first.0).then_some(*op == Token::EqualEqual)
        }
        // (`!(b.x < a.x)`, where `a.x < b.x` didn't hold)
        Expr::Unary { op: Token::Bang, expr } => {
            let other = compared(expr, a, b)?;
            (other.len() == 1 && other[0].1 != first.1 && alike(&other[0].0, &first.0)).then_some(true)
        }
        _ => None,
    };
    let joined = |mut first: Compared, rest: Compared| {
        first.extend(rest);
        first
    };
    match bare(e) {
        Expr::Binary { left, op: op @ (Token::Less | Token::Greater), right } => {
            let (of, a_first) = of_one(left, right, a, b)?;
            Some(vec![(of, a_first != (*op == Token::Less))])
        }
        Expr::Binary { left, op: Token::OrOr, right } => {
            let first = compared(left, a, b).filter(|c| c.len() == 1)?;
            let Expr::Binary { left: cond, op: Token::AndAnd, right: rest } = bare(right) else { return None };
            (same(cond, &first[0]) == Some(true)).then_some(())?;
            Some(joined(first, compared(rest, a, b)?))
        }
        Expr::Ternary { cond, then, otherwise } => {
            let (x, y) = (compared(then, a, b)?, compared(otherwise, a, b)?);
            for (first, rest, equal) in [(&x, &y, false), (&y, &x, true)] {
                if first.len() == 1 && matches!(bare(cond), Expr::Binary { .. }) && same(cond, &first[0]) == Some(equal) {
                    return Some(joined(first.clone(), rest.clone()));
                }
            }
            None
        }
        _ => None,
    }
}

/// Whether two values are written the same.
fn alike(x: &Expr, y: &Expr) -> bool {
    match (bare(x), bare(y)) {
        (Expr::Variable(v), Expr::Variable(w)) => v == w,
        (Expr::Literal(Literal::Int(n)), Expr::Literal(Literal::Int(m))) => n == m,
        (Expr::Literal(Literal::Char(n)), Expr::Literal(Literal::Char(m))) => n == m,
        (Expr::Field { base: p, field: f }, Expr::Field { base: q, field: g }) => f == g && alike(p, q),
        (Expr::Cast { expr: p, ty: t }, Expr::Cast { expr: q, ty: u }) => t == u && alike(p, q),
        (Expr::Unary { op, expr: p }, Expr::Unary { op: same, expr: q }) => op == same && alike(p, q),
        (Expr::Binary { left: p, op, right: k }, Expr::Binary { left: q, op: same, right: m }) => op == same && alike(p, q) && alike(k, m),
        _ => false,
    }
}

/// The function that gives a value's key, for the rule of function `rule` (its parameters and its body) between two
/// values of type `held`: a `u64`, less for a value that goes before another, the same for two that are as good. With
/// the functions it calls; the key's comes last. `None` if what's compared isn't whole numbers of 64 bits in all.
pub fn key(rule: &str, params: &[(Name, Type)], body: &[IRNode], held: &Type, defs: &Defs) -> Option<Vec<IRNode>> {
    let [.., (a, _), (b, _)] = params else { return None };
    // (what a pointer points to: there may be nothing there)
    if matches!(held, Type::Pointer(_) | Type::Infer | Type::Auto) {
        return None;
    }
    let var = |function: &str, param: &str| format!("{function}_{param}{VAR_NAME_EXTENSION}");
    let (a, b) = (var(rule, a), var(rule, b));
    let parts = compared(&gives(body)?, &a, &b)?;
    let mut made = Vec::new();
    let one = "x".to_string();
    for (i, (of, _)) in parts.iter().enumerate() {
        let name = format!("__sf_key{i}{rule}");
        let own = var(&name, &one);
        let mut body = vec![IRNode::Return(Some(of.clone()))];
        super::by_cpu::renamed(&mut body, false, &|v| ((v == a).then(|| own.clone())).map(Name::from));
        made.push(IRNode::Function { name: name.into(), params: vec![(one.as_str().into(), held.clone())], return_type: Type::Infer, body });
    }
    let types = Types::infer_with(&made, HashMap::default(), defs);
    let wide = |e: Expr| Expr::Cast { expr: Part::new(e), ty: Type::I64 };
    let whole = |e: Expr| Expr::Cast { expr: Part::new(e), ty: Type::U64 };
    let number = |n: i64| Expr::Literal(Literal::Int(n));
    let bin = |x: Expr, op: Token, y: Expr| Expr::Binary { left: Part::new(x), op, right: Part::new(y) };
    let name = format!("__sf_key{rule}");
    let mut all: Option<Expr> = None;
    let mut taken = 0;
    for (node, (_, down)) in made.iter_mut().zip(&parts) {
        let IRNode::Function { name: part, return_type, .. } = node else { unreachable!() };
        let gives = types.returns(part).resolved();
        // (how many bits, and what's least)
        let (bits, least) = match gives {
            Ty::Int => (32, i64::from(i32::MIN)),
            Ty::U32 => (32, 0),
            Ty::I16 => (16, i64::from(i16::MIN)),
            Ty::U16 => (16, 0),
            Ty::I8 => (8, i64::from(i8::MIN)),
            Ty::U8 | Ty::Bool => (8, 0),
            Ty::Char => (32, 0),
            Ty::I64 => (64, i64::MIN),
            Ty::U64 => (64, 0),
            _ => return None,
        };
        taken += bits;
        if taken > 64 {
            return None;
        }
        *return_type = gives.declared();
        let value = wide(Expr::Call { name: part.clone(), args: vec![Expr::Variable(var(&name, &one).into())] });
        // (how far it's above the least, or below the greatest: they wrap around alike)
        let greatest = if bits == 64 { least.wrapping_sub(1) } else { least + (1i64 << bits) - 1 };
        let value = match (*down, least) {
            (true, _) => bin(wide(number(greatest)), Token::Minus, value),
            (false, 0) => value,
            (false, _) => bin(value, Token::Minus, wide(number(least))),
        };
        all = Some(match all {
            None => whole(value),
            Some(before) => bin(bin(before, Token::Shl, number(bits)), Token::Pipe, whole(value)),
        });
    }
    made.push(IRNode::Function { name: name.into(), params: vec![(one.into(), held.clone())], return_type: Type::U64, body: vec![IRNode::Return(all)] });
    Some(made)
}
