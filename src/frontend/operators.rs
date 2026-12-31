//! Operators on structs: a struct's method that an operator calls, each language's way. Python's
//! `def __add__(self, other)`, C++'s `Complex operator+(const Complex& o) const` (read as the
//! method `__add__`), and Rust's `impl Add for Complex { fn add(self, other: Complex) -> Complex }`
//! (its method counts as `+` only in an `impl` of the operator's trait). `a + b` is then
//! `a.__add__(b)`; with a number on the left and a struct on the right, Python's `__radd__` of the
//! struct (`2.0 * z` is `z.__rmul__(2.0)`). `-a` is `__neg__` (Rust's `Neg`), `a != b` is
//! `!(a == b)` if the struct has `==` and no `!=`.
//!
//! Before the program is lowered (`expand`), each such operator becomes the call of its method.

use crate::frontend::names::Name;
use super::structs::Defs;
use super::types::{Ty, Types};
use super::{Expr, IRNode, Part, PrintArg, Token};
use crate::shared::VAR_NAME_EXTENSION;
use crate::fast::HashMap;

/// Each operator: its token, Python's method, Rust's trait and method.
const OPERATORS: [(Token, &str, &str, &str); 19] = [
    (Token::Power, "__pow__", "", ""),
    (Token::AtSign, "__matmul__", "", ""),
    (Token::Plus, "__add__", "Add", "add"),
    (Token::Minus, "__sub__", "Sub", "sub"),
    (Token::Star, "__mul__", "Mul", "mul"),
    (Token::Slash, "__truediv__", "Div", "div"),
    (Token::Percent, "__mod__", "Rem", "rem"),
    (Token::Ampersand, "__and__", "BitAnd", "bitand"),
    (Token::Pipe, "__or__", "BitOr", "bitor"),
    (Token::Caret, "__xor__", "BitXor", "bitxor"),
    (Token::Shl, "__lshift__", "Shl", "shl"),
    (Token::Shr, "__rshift__", "Shr", "shr"),
    (Token::EqualEqual, "__eq__", "PartialEq", "eq"),
    (Token::BangEqual, "__ne__", "PartialEq", "ne"),
    (Token::Less, "__lt__", "PartialOrd", "lt"),
    (Token::LessEqual, "__le__", "PartialOrd", "le"),
    (Token::Greater, "__gt__", "PartialOrd", "gt"),
    (Token::GreaterEqual, "__ge__", "PartialOrd", "ge"),
    (Token::IntDiv, "__floordiv__", "", ""),
];

/// The start of the hidden variables that keep an operand (after the function's name).
const KEPT: &str = ".operand";

/// Whether variable `name` keeps an operand worked out before what's left of it (see `expand`).
pub fn kept(name: &str) -> bool {
    name.contains(KEPT)
}

/// Whether `name` is one of Rust's traits of operators (`Add`, `Neg`, `PartialEq`, ...).
pub fn rust_trait(name: &str) -> bool {
    name == "Neg" || OPERATORS.iter().any(|(_, _, t, _)| !t.is_empty() && *t == name)
}

/// The method C++'s `operator` followed by `token` names, as Python names it; `unary` if it takes
/// nothing (`operator-()`).
pub fn cpp_method(token: &Token, unary: bool) -> Option<&'static str> {
    if unary && *token == Token::Minus {
        return Some("__neg__");
    }
    OPERATORS.iter().find(|(t, ..)| t == token).map(|(_, python, ..)| *python).filter(|p| *p != "__floordiv__")
}

/// The method of struct `strukt` that `op` calls (a binary operator, or `-` alone if `unary`):
/// Python's (C++'s), or Rust's in an `impl` of the operator's trait.
pub fn method(defs: &Defs, strukt: &str, op: &Token, unary: bool) -> Option<Name> {
    let has = |m: &str| defs.methods.contains_key(&(strukt.into(), m.into()));
    let implements = |t: &str| defs.impls.iter().any(|(s, i, _)| s == strukt && i == t);
    if unary {
        return if *op != Token::Minus {
            None
        } else if has("__neg__") {
            Some(("__neg__").into())
        } else if has("neg") && implements("Neg") {
            Some(("neg").into())
        } else {
            None
        };
    }
    let (_, python, rust_trait, rust_method) = OPERATORS.iter().find(|(t, ..)| t == op)?;
    if has(python) {
        return Some(python.into());
    }
    if !rust_trait.is_empty() && has(rust_method) && implements(rust_trait) {
        return Some(rust_method.into());
    }
    None
}

/// The method of struct `strukt` that `op` calls with the struct on its right and something
/// else on its left: Python's `__radd__`, ...
pub fn reflected(defs: &Defs, strukt: &str, op: &Token) -> Option<Name> {
    let (_, python, ..) = OPERATORS.iter().find(|(t, ..)| t == op)?;
    let name = format!("__r{}", &python[2..]);
    defs.methods.contains_key(&(strukt.into(), name.as_str().into())).then_some(name.into())
}

/// Surf's own numbers that are structs (see `bignum.sf`, `decimal.sf`): Rust's shared reference
/// to one, `&BigInt`, is the number itself (it can't be changed through it, so it's passed as it is).
pub const NUMBER_STRUCTS: [&str; 3] = ["BigInt", "Decimal", "Fraction"];

/// The function that makes a value of struct `from` one of struct `to`, when `from` widens to
/// it (a big integer to a decimal): `to`'s `__from_<from>__`. In an operator with one of each,
/// the narrower is made the wider first (`n + d`, `n` a big integer and `d` a decimal).
pub fn widen(defs: &Defs, from: &str, to: &str) -> Option<Name> {
    if from == to {
        return None;
    }
    defs.methods.get(&(to.into(), format!("__from_{from}__").into())).filter(|m| !m.receiver).map(|m| m.function.clone())
}

/// The function that makes a value of type `from` (a string, a float) struct `to`: its
/// `__from_str__` or `__from_float__` (`Decimal("1.5")`, `Decimal(x)`).
pub fn maker(defs: &Defs, to: &str, from: &Ty) -> Option<Name> {
    let name = match from {
        Ty::Str => "__from_str__",
        t if t.is_float() => "__from_float__",
        Ty::Struct(s) => return widen(defs, s, to),
        _ => return None,
    };
    defs.methods.get(&(to.into(), name.into())).filter(|m| !m.receiver).map(|m| m.function.clone())
}

/// The coefficient (rounded to 28 digits, half to even) and exponent of the decimal written
/// `text`: digits, maybe a point and an exponent (`0.05`, `1e-7`, `1_000.5`), as `decimal.sf`
/// keeps them. `None` if it isn't one.
pub fn decimal_parts(text: &str) -> Option<(u128, i64)> {
    let (mantissa, power) = match text.find(['e', 'E']) {
        Some(i) => (&text[..i], text[i + 1..].trim_start_matches('+').parse::<i64>().ok()?),
        None => (text, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let fraction: String = fraction.chars().filter(|c| *c != '_').collect();
    let digits: String = whole.chars().filter(|c| *c != '_').chain(fraction.chars()).collect();
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut exponent = power - fraction.len() as i64;
    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        return Some((0, exponent));
    }
    let (kept, dropped) = significant.split_at(significant.len().min(28));
    let mut c: u128 = kept.parse().ok()?;
    exponent += dropped.len() as i64;
    if let Some(first) = dropped.bytes().next() {
        let last = first - b'0';
        let sticky = dropped.bytes().skip(1).any(|d| d != b'0');
        if last > 5 || (last == 5 && (sticky || c % 2 == 1)) {
            c += 1;
            if c == 10u128.pow(28) {
                c = 10u128.pow(27);
                exponent += 1;
            }
        }
    }
    Some((c, exponent))
}

/// The decimal written `text` (see `decimal_parts`), below 0 if `negative`: made as it's
/// compiled (`decimal_make` of its parts), or by `decimal_parse` when it runs if its exponent is
/// out of the usual range.
pub fn decimal_literal(text: &str, negative: bool) -> Option<Expr> {
    use super::Literal;
    use super::Type;
    let (c, e) = decimal_parts(text)?;
    if !(-999_999..=999_972).contains(&e) {
        let sign = if negative { "-" } else { "" };
        return Some(Expr::Call { name: ("decimal_parse").into(), args: vec![Expr::Literal(Literal::String(format!("{sign}{text}").into()))] });
    }
    let part = |k: u32| Expr::Cast { expr: Part::new(Expr::Literal(Literal::Int(i64::from((c >> (32 * k)) as u32)))), ty: Type::U32 };
    let sign = Expr::Cast { expr: Part::new(Expr::Literal(Literal::Int(i64::from(negative)))), ty: Type::Bool };
    Some(Expr::Call { name: ("decimal_make").into(), args: vec![part(0), part(1), part(2), Expr::Literal(Literal::Int(e)), sign] })
}

/// `Decimal(x)` of a float written in the code, as it's compiled: what `decimal_of_float` makes
/// of it when the program runs (the shortest digits that give the float, without 0s at their end
/// after the point; a whole one of at most 28 digits with them all: `Decimal(1e20)`).
pub fn float_decimal(e: &Expr, wanted: &str) -> Option<Expr> {
    let (x, negative) = match e {
        Expr::Literal(super::Literal::Float(x)) => (*x, x.is_sign_negative()),
        Expr::Unary { op: Token::Minus, expr } => match &**expr {
            Expr::Literal(super::Literal::Float(x)) => (*x, !x.is_sign_negative()),
            _ => return None,
        },
        _ => return None,
    };
    if !matches!(wanted, "Decimal" | "Fraction") || !x.is_finite() {
        return None;
    }
    if wanted == "Fraction" {
        return Some(fraction_written(&format!("{}", x.abs()), negative));
    }
    // (Rust's `{:e}`: the shortest digits, one before the point, and the exponent)
    let shown = format!("{:e}", x.abs());
    let (mantissa, power) = shown.split_once('e')?;
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let mut exponent = power.parse::<i64>().ok()? - (digits.len() as i64 - 1);
    let mut digits = digits;
    if exponent > 0 && digits.len() as i64 + exponent <= 28 {
        digits.push_str(&"0".repeat(exponent as usize));
        exponent = 0;
    }
    decimal_literal(&format!("{digits}e{exponent}"), negative)
}

/// A float written in the code where a decimal is wanted (`price + 0.05`): the decimal its
/// digits write, exactly (`1.10` with its 0: see `Defs::float_texts`; else the shortest digits
/// that give the float).
pub fn float_as_decimal(defs: &Defs, e: &Expr, wanted: &str) -> Option<Expr> {
    if !matches!(wanted, "Decimal" | "Fraction") {
        return None;
    }
    let digits = |x: f64| -> String {
        match defs.float_texts.get(&x.abs().to_bits()) {
            Some(Some(text)) => text.to_string(),
            _ => format!("{}", x.abs()),
        }
    };
    // (a fraction: the one its digits write, `0.25` 1/4)
    let made = |text: &str, negative: bool| if wanted == "Fraction" { Some(fraction_written(text, negative)) } else { decimal_literal(text, negative) };
    match e {
        Expr::Literal(super::Literal::Float(x)) if x.is_finite() => made(&digits(*x), x.is_sign_negative()),
        Expr::Unary { op: Token::Minus, expr } => match &**expr {
            Expr::Literal(super::Literal::Float(x)) if x.is_finite() => made(&digits(*x), !x.is_sign_negative()),
            _ => None,
        },
        _ => None,
    }
}

/// The fraction the digits `text` write (`0.25`, `1e-3`), below 0 if `negative`: made by
/// `fraction_parse` (see `fraction.sf`).
fn fraction_written(text: &str, negative: bool) -> Expr {
    let sign = if negative { "-" } else { "" };
    Expr::Call { name: ("fraction_parse").into(), args: vec![Expr::Literal(super::Literal::String(format!("{sign}{text}").into()))] }
}

/// The function of struct `strukt`'s `__coerce__`, if it has one: what makes a number one of it
/// (`complex::__coerce__(2.0)`), so that a number can be the other side of its operators.
pub fn coerce(defs: &Defs, strukt: &str) -> Option<Name> {
    defs.methods.get(&(strukt.into(), ("__coerce__").into())).map(|m| m.function.clone())
}

/// The function that makes a number of type `from` struct `strukt`: its `__coerce_int__` for an
/// int, if it has one (which needs no 64-bit arithmetic, done by calls of the runtime), else its
/// `__coerce__`.
pub fn coerce_from(defs: &Defs, strukt: &str, from: &Ty) -> Option<Name> {
    if matches!(from, Ty::Int | Ty::I8 | Ty::U8 | Ty::Bool | Ty::I16 | Ty::U16)
        && let Some(m) = defs.methods.get(&(strukt.into(), ("__coerce_int__").into())).filter(|m| !m.receiver)
    {
        return Some(m.function.clone());
    }
    coerce(defs, strukt)
}

/// Struct `strukt`'s method for operator method `method` with a whole number of 32 bits on the
/// other side (`__mul__`: `__mul_int__(self, n: int)`), if it has one: used in its place, the
/// number isn't made a struct first (`n * 2`, `n == 0`).
pub fn int_method(defs: &Defs, strukt: &str, method: &str) -> Option<Name> {
    let name = format!("{}_int__", method.strip_suffix("__")?);
    defs.methods.get(&(strukt.into(), name.as_str().into())).filter(|m| m.receiver).map(|_| name).map(Name::from)
}

/// The method that makes struct `strukt` a string, if it has one: Python's `__str__` (or
/// `__repr__`), Java's and TypeScript's `toString`, Rust's `to_string`, C#'s `ToString`.
/// `print`, `str(x)` and `f"{x}"` show the struct by it.
pub fn display(defs: &Defs, strukt: &str) -> Option<Name> {
    (["__str__", "__repr__", "toString", "to_string", "ToString"]
        .into_iter()
        .find(|m| defs.methods.get(&(strukt.into(), m.into())).is_some_and(|method| method.receiver))
        .map(str::to_string)).map(Name::from)
}

/// The number functions a struct can have a method for: `abs(z)` calls its `__abs__` (or `abs`),
/// `sqrt(z)` its `sqrt` (or `__sqrt__`), ...
const FUNCTIONS: &[&str] = &["abs", "sqrt", "exp", "log", "sin", "cos", "tan", "floor", "ceil", "round", "trunc", "conj", "real", "imag"];

/// The method of struct `strukt` that number function `function` called with it calls, if any.
pub fn function_method(defs: &Defs, strukt: &str, function: &str) -> Option<Name> {
    if !FUNCTIONS.contains(&function) {
        return None;
    }
    ([format!("__{function}__"), function.to_string()].into_iter().find(|m| defs.methods.get(&(strukt.into(), m.as_str().into())).is_some_and(|method| method.receiver))).map(Name::from)
}

/// Calls `f` with every expression in `nodes`, the parts of each after it.
pub fn each_expr(nodes: &[IRNode], f: &mut impl FnMut(&Expr)) {
    fn expr(e: &Expr, f: &mut impl FnMut(&Expr)) {
        f(e);
        for c in super::optimize::children(e) {
            expr(c, f);
        }
    }
    for node in nodes {
        match node {
            IRNode::Function { body, .. } => each_expr(body, f),
            IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => expr(value, f),
            IRNode::Print { args, .. } => {
                for a in args {
                    if let PrintArg::Expr(e) = a {
                        expr(e, f);
                    }
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(c) = cond {
                    expr(c, f);
                }
                each_expr(body, f);
                each_expr(step, f);
            }
            IRNode::If { cond, then_branch, else_branch } => {
                expr(cond, f);
                each_expr(then_branch, f);
                if let Some(b) = else_branch {
                    each_expr(b, f);
                }
            }
            IRNode::Call { args, .. } => {
                for a in args {
                    expr(a, f);
                }
            }
            IRNode::Store { dst, value } => {
                expr(dst, f);
                expr(value, f);
            }
            IRNode::Return(None) | IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) => {}
        }
    }
}

/// Whether type `t` can be one side of a struct's operator as a number (see
/// `Types::free_operator`): a number, a bool, or a `complex`.
pub fn scalar(t: &Ty) -> bool {
    t.is_number() || *t == Ty::Bool || matches!(t, Ty::Struct(n) if n == "complex")
}

/// Whether any struct of `defs` has an operator.
pub fn used(defs: &Defs) -> bool {
    let operator = |m: &str| (m.starts_with("__") && m.ends_with("__") && m.len() > 4) || matches!(m, "toString" | "to_string" | "ToString" | "deref") || FUNCTIONS.contains(&m);
    defs.methods.keys().any(|(_, m)| operator(m))
        || defs.structs.iter().any(|s| defs.methods.has_unread(&s.name, operator))
        || defs.impls.iter().any(|(_, t, _)| rust_trait(t))
}

/// Python's name of the method of binary operator `op`.
pub fn python_name(op: &Token) -> Option<&'static str> {
    OPERATORS.iter().find(|(t, ..)| t == op).map(|(_, p, ..)| *p)
}

/// Rust's trait of binary operator `op`.
pub fn trait_name(op: &Token) -> Option<&'static str> {
    OPERATORS.iter().find(|(t, ..)| t == op).map(|(_, _, t, _)| *t).filter(|t| !t.is_empty())
}

/// A method of an operator, as the program writes it: `__add__`, Rust's `add`.
pub fn shown(method: &str) -> String {
    method.to_string()
}

/// The program `nodes` with every operator of a struct the call of its method (see the module's
/// documentation); as it is if no struct has one.
pub fn expand(mut nodes: Vec<IRNode>, defs: &Defs) -> Vec<IRNode> {
    if !used(defs) {
        return nodes;
    }
    let mut types = Types::infer_with(&nodes, HashMap::default(), defs);
    types.share();
    super::optimize::on_threads(&mut nodes, &types, |types, part| {
        for node in part {
            if let IRNode::Function { name, body, .. } = node {
                *body = Expand { types, defs, func: name.clone(), kept: 0 }.nodes(body);
            }
        }
        true
    });
    nodes
}

struct Expand<'t> {
    types: &'t Types,
    defs: &'t Defs,
    /// the function being looked at, and the values kept so far in it
    func: Name,
    kept: usize,
}

impl Expand<'_> {
    /// A hidden variable of the function, for a value kept.
    fn hidden(&mut self) -> String {
        self.kept += 1;
        format!("{}_{KEPT}{}{VAR_NAME_EXTENSION}", self.func, self.kept)
    }

    /// Operand `value` (of type `ty`) as method `function` takes it: its address where the method
    /// takes a pointer to it (Rust's `fn eq(&self, other: &V)`), a value worked out kept first.
    fn argument(&mut self, function: &str, ty: &Ty, value: Expr) -> Expr {
        let wants_pointer = self.types.param_types(function).and_then(|p| p.get(1).cloned()).is_some_and(|p| matches!(&p, Ty::Ptr(t) if **t == *ty));
        if !wants_pointer {
            return value;
        }
        let address = |e: Expr| Expr::Unary { op: Token::Ampersand, expr: Part::new(e) };
        if matches!(value, Expr::Variable(_) | Expr::Field { .. }) {
            return address(value);
        }
        let kept = self.hidden();
        Expr::Bind { name: kept.as_str().into(), value: Part::new(value), body: Part::new(address(Expr::Variable(kept.into()))) }
    }

    fn nodes(&mut self, nodes: &[IRNode]) -> Vec<IRNode> {
        nodes.iter().map(|n| self.node(n)).collect()
    }

    fn node(&mut self, node: &IRNode) -> IRNode {
        match node {
            IRNode::Function { name, params, return_type, body } => {
                self.func = name.clone();
                IRNode::Function { name: name.clone(), params: params.clone(), return_type: return_type.clone(), body: self.nodes(body) }
            }
            IRNode::Assign { name, value } => IRNode::Assign { name: name.clone(), value: self.expr(value) },
            IRNode::Print { args, newline } => IRNode::Print {
                args: args
                    .iter()
                    .map(|a| match a {
                        PrintArg::Expr(e) => PrintArg::Expr(self.shown(e)),
                        PrintArg::Variable(v) if self.display_of(&Expr::Variable(v.clone())).is_some() => PrintArg::Expr(self.shown(&Expr::Variable(v.clone()))),
                        other => other.clone(),
                    })
                    .collect(),
                newline: *newline,
            },
            IRNode::Loop { cond, body, step } => IRNode::Loop { cond: cond.as_ref().map(|c| self.expr(c)), body: self.nodes(body), step: self.nodes(step) },
            IRNode::If { cond, then_branch, else_branch } => IRNode::If {
                cond: self.expr(cond),
                then_branch: self.nodes(then_branch),
                else_branch: else_branch.as_ref().map(|b| self.nodes(b)),
            },
            IRNode::Call { name, args } => IRNode::Call { name: name.clone(), args: args.iter().map(|a| self.expr(a)).collect() },
            IRNode::Return(value) => IRNode::Return(value.as_ref().map(|v| self.expr(v))),
            IRNode::Eval(e) => IRNode::Eval(self.expr(e)),
            IRNode::Store { dst, value } => IRNode::Store { dst: self.expr(dst), value: self.expr(value) },
            IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) => node.clone(),
        }
    }

    /// The method that makes `e` a string, if it's a struct that has one (see `display`).
    fn display_of(&self, e: &Expr) -> Option<Name> {
        match self.types.of(e) {
            Ty::Struct(s) => display(self.defs, &s),
            _ => None,
        }
    }

    /// `e` as it's shown in a string: by its struct's method for that (`__str__`), if it has one.
    fn shown(&mut self, e: &Expr) -> Expr {
        let display = self.display_of(e);
        let value = self.expr(e);
        match display {
            Some(m) => Expr::Method { receiver: Part::new(value), method: m, args: Vec::new() },
            None => value,
        }
    }

    fn expr(&mut self, e: &Expr) -> Expr {
        let method = |receiver: Expr, method: String, args: Vec<Expr>| Expr::Method { receiver: Part::new(receiver), method: method.into(), args };
        match e {
            // `str(z)`, `f"{z}"`: by the struct's `__str__`
            Expr::Cast { ty, expr } if Ty::from_declared(ty) == Ty::Str && self.display_of(expr).is_some() => return self.shown(expr),
            // `x as complex`: a struct as itself, a number made one by its `__coerce__`
            Expr::Cast { ty, expr } if matches!(Ty::from_declared(ty), Ty::Struct(_)) => {
                let to = Ty::from_declared(ty);
                let from = self.types.of(expr);
                // (a float written in the code: the decimal of its shortest digits, as when it runs)
                if let Ty::Struct(s) = &to
                    && let Some(exact) = float_decimal(expr, s)
                {
                    return exact;
                }
                let value = self.expr(expr);
                if from == to {
                    return value;
                }
                // a string, a float or a narrower struct, by the struct's function for it
                // (`Decimal("1.5")`, `Decimal(x)`, `Decimal(n)` of a big integer)
                if let Ty::Struct(s) = &to
                    && let Some(make) = maker(self.defs, s, &from)
                {
                    return Expr::Call { name: make, args: vec![value] };
                }
                if let Ty::Struct(s) = &to
                    && let Some(make) = coerce_from(self.defs, s, &from)
                {
                    let wanted = self.types.param_types(&make).and_then(|p| p.first().cloned()).unwrap_or(Ty::Float);
                    return Expr::Call { name: make, args: vec![Expr::Cast { ty: wanted.declared(), expr: Part::new(value) }] };
                }
                // (a class seen as the one it's made from, whose constructor or method is meant:
                // `C(int k) : B(k)`)
                return match &from {
                    Ty::Struct(_) => Expr::Cast { ty: ty.clone(), expr: Part::new(value) },
                    _ => value,
                };
            }
            // `float(n)`, `n as i64`: a struct as a number, by its `__float__` or `__int__`
            Expr::Cast { ty, expr } if Ty::from_declared(ty).is_number() && matches!(self.types.of(expr), Ty::Struct(_)) => {
                let Ty::Struct(s) = self.types.of(expr) else { unreachable!("checked above") };
                let to = Ty::from_declared(ty);
                let name = if to.is_float() { "__float__" } else { "__int__" };
                if self.defs.method(&s, name).is_some() {
                    let value = self.expr(expr);
                    return Expr::Cast { ty: ty.clone(), expr: Part::new(method(value, name.to_string(), Vec::new())) };
                }
            }
            // `__sf_shown(x)` (see `Lowering::call`): by the struct's `__str__`
            Expr::Call { name, args } if name == "__sf_shown" && matches!(&args[..], [Expr::Unary { op: Token::Ampersand, expr }] if self.display_of(expr).is_some()) => {
                let [Expr::Unary { expr, .. }] = &args[..] else { unreachable!("matched above") };
                return self.shown(expr);
            }
            Expr::Call { name, args } if name == super::strings::FORMAT && args.len() > 1 => {
                let mut out = vec![self.expr(&args[0])];
                out.extend(args[1..].iter().map(|a| self.shown(a)));
                return Expr::Call { name: name.clone(), args: out };
            }
            // `abs(z)`, `sqrt(z)`: the struct's method for it
            Expr::Call { name, args } if args.len() == 1 => {
                if let Ty::Struct(s) = self.types.of(&args[0])
                    && let Some(m) = function_method(self.defs, &s, name)
                {
                    let value = self.expr(&args[0]);
                    return method(value, m.to_string(), Vec::new());
                }
            }
            Expr::Binary { left, op, right } if !matches!(op, Token::AndAnd | Token::OrOr) => {
                // (Rust's `&a + &b`: the numbers themselves, see `Types::by_value`)
                let (lt, rt) = (self.types.by_value(left), self.types.by_value(right));
                let value = |e: &Expr| -> Expr {
                    match e {
                        Expr::Unary { op: Token::Ampersand, expr } if !matches!(self.types.by_value(e), Ty::Ptr(_)) => (**expr).clone(),
                        _ => e.clone(),
                    }
                };
                let (left, right) = (&Box::new(value(left)), &Box::new(value(right)));
                // a free function of the operator (see `Types::free_operator`), a number on one
                // side made the struct first; the values are worked out left to right as any
                // call's are
                if self.types.operator_method(&lt, &rt, op).is_none()
                    && let Some(free) = self.types.free_operator(&lt, &rt, op)
                {
                    let made = |x: &mut Self, value: Expr, number: &Ty, coerce: &Option<Name>| match coerce {
                        Some(f) => {
                            let wanted = x.types.param_types(f).and_then(|p| p.first().cloned()).unwrap_or_else(|| number.clone());
                            Expr::Call { name: f.clone(), args: vec![Expr::Cast { ty: wanted.declared(), expr: Part::new(value) }] }
                        }
                        None => value,
                    };
                    let (l, r) = (self.expr(left), self.expr(right));
                    let l = made(self, l, &lt, &free.coerce_left);
                    let r = made(self, r, &rt, &free.coerce_right);
                    return Expr::Call { name: free.function, args: vec![l, r] };
                }
                if let Some((name, function)) = self.types.operator_method(&lt, &rt, op) {
                    let (l, r) = (self.expr(left), self.expr(right));
                    let own = |t: &Ty| matches!(t, Ty::Struct(s) if self.defs.methods.contains_key(&(s.as_str().into(), name.clone())));
                    // a number made the struct first (`z + 1`, `2 * z`: see `coerce`)
                    // (only where the method takes the struct: `__mul__(self, k: int)` takes the number)
                    let takes_struct = self.types.param_types(&function).and_then(|p| p.get(1).cloned()).is_some_and(|p| matches!(p, Ty::Struct(_)) || matches!(&p, Ty::Ptr(t) if matches!(**t, Ty::Struct(_))));
                    let coerced = |x: &mut Self, t: &Ty, value: Expr, number: &Ty| match t {
                        // (a float written in the code, next to a decimal: the decimal its digits write)
                        Ty::Struct(s) if takes_struct && float_as_decimal(x.defs, &value, s).is_some() => float_as_decimal(x.defs, &value, s).unwrap_or(value),
                        Ty::Struct(s) if !matches!(number, Ty::Struct(_)) && takes_struct => match coerce_from(x.defs, s, number) {
                            Some(make) => {
                                let wanted = x.types.param_types(&make).and_then(|p| p.first().cloned()).unwrap_or(Ty::Float);
                                Expr::Call { name: make, args: vec![Expr::Cast { ty: wanted.declared(), expr: Part::new(value) }] }
                            }
                            None => value,
                        },
                        _ => value,
                    };
                    // (`!=` with only `==`: its opposite)
                    let wanted_ne = *op == Token::BangEqual && !matches!(name.as_str(), "__ne__" | "ne");
                    let ne = |call: Expr| if wanted_ne { Expr::Unary { op: Token::Bang, expr: Part::new(call) } } else { call };
                    // a 32-bit whole number with a struct that has a method for it (`__mul_int__`):
                    // that, with no struct made of the number (one on the left only where the
                    // order can't matter: `+`, `*`, `==` and `!=` of a number that's a name or
                    // written in the code)
                    let int_like = |t: &Ty| matches!(t, Ty::Int | Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16);
                    if let Ty::Struct(s) = &lt
                        && int_like(&rt)
                        && let Some(m) = int_method(self.defs, s, &name)
                    {
                        return ne(method(l, m.to_string(), vec![r]));
                    }
                    let plain = matches!(&**left, Expr::Literal(_) | Expr::Variable(_));
                    if let Ty::Struct(s) = &rt
                        && int_like(&lt)
                        && plain
                        && matches!(op, Token::Plus | Token::Star | Token::EqualEqual | Token::BangEqual)
                        && let Some(m) = int_method(self.defs, s, &name)
                    {
                        return ne(method(r, m.to_string(), vec![l]));
                    }
                    // a narrower struct made the wider one first (`n + d`, a big integer and a decimal)
                    if let (Ty::Struct(a), Ty::Struct(b)) = (&lt, &rt) {
                        if let Some(make) = widen(self.defs, a, b) {
                            let l = Expr::Call { name: make, args: vec![l] };
                            let r = self.argument(&function, &rt, r);
                            return ne(method(l, name.to_string(), vec![r]));
                        }
                        if let Some(make) = widen(self.defs, b, a) {
                            let r = Expr::Call { name: make, args: vec![r] };
                            let r = self.argument(&function, &lt, r);
                            return ne(method(l, name.to_string(), vec![r]));
                        }
                    }
                    let right_reflects = reflected(self.defs, match &rt { Ty::Struct(s) => s, _ => "" }, op).as_deref() == Some(name.as_str());
                    if !own(&lt) && own(&rt) && !right_reflects {
                        // a number on the left, made the struct on the right
                        let l = coerced(self, &rt, l, &lt);
                        let r = self.argument(&function, &rt, r);
                        return ne(method(l, name.to_string(), vec![r]));
                    }
                    if own(&lt) {
                        let r = coerced(self, &lt, r, &rt);
                        let r_ty = if matches!(rt, Ty::Struct(_)) { rt.clone() } else { lt.clone() };
                        let r = self.argument(&function, &r_ty, r);
                        return ne(method(l, name.to_string(), vec![r]));
                    }
                    // the right side's reflected method: the left side worked out first, and kept
                    let kept = self.hidden();
                    let l_arg = self.argument(&function, &lt, Expr::Variable(kept.as_str().into()));
                    return Expr::Bind { name: kept.into(), value: Part::new(l), body: Part::new(method(r, name.to_string(), vec![l_arg])) };
                }
            }
            // `*g` of a struct with a `deref` method (Rust's `Deref`: a `MutexGuard`): what its
            // `deref` gives the address of
            Expr::Unary { op: Token::Star, expr } if matches!(self.types.of(expr), Ty::Struct(s) if self.defs.method(&s, "deref").is_some()) => {
                let value = self.expr(expr);
                return Expr::Unary { op: Token::Star, expr: Part::new(method(value, "deref".to_string(), Vec::new())) };
            }
            // `g.push(x)` of a struct with a `deref` method and no `push`: `(*g.deref()).push(x)`
            Expr::Method { receiver, method: name, args } if self.types.auto_deref(&self.types.of(receiver), name).is_some() => {
                let value = self.expr(receiver);
                let inner = Expr::Unary { op: Token::Star, expr: Part::new(method(value, "deref".to_string(), Vec::new())) };
                let args = args.iter().map(|a| self.expr(a)).collect();
                return method(inner, name.to_string(), args);
            }
            Expr::Unary { op: Token::Minus, expr } => {
                if let Ty::Struct(s) = self.types.of(expr)
                    && let Some(name) = method_of(self.defs, &s)
                {
                    let value = self.expr(expr);
                    return method(value, name.to_string(), Vec::new());
                }
                // (a free `__neg__`, see `Types::free_negation`)
                if let Some(f) = self.types.free_negation(&self.types.of(expr)) {
                    let value = self.expr(expr);
                    return Expr::Call { name: f, args: vec![value] };
                }
            }
            _ => {}
        }
        let mut out = e.clone();
        let originals = super::optimize::children(e);
        for (slot, original) in super::optimize::children_mut(&mut out).into_iter().zip(originals) {
            *slot = self.expr(original);
        }
        out
    }
}

/// The method of `-` alone of struct `strukt`, if it has one.
fn method_of(defs: &Defs, strukt: &str) -> Option<Name> {
    method(defs, strukt, &Token::Minus, true)
}
