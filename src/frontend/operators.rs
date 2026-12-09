//! Operators on structs: a struct's method that an operator calls, each language's way. Python's
//! `def __add__(self, other)`, C++'s `Complex operator+(const Complex& o) const` (read as the
//! method `__add__`), and Rust's `impl Add for Complex { fn add(self, other: Complex) -> Complex }`
//! (its method counts as `+` only in an `impl` of the operator's trait). `a + b` is then
//! `a.__add__(b)`; with a number on the left and a struct on the right, Python's `__radd__` of the
//! struct (`2.0 * z` is `z.__rmul__(2.0)`). `-a` is `__neg__` (Rust's `Neg`), `a != b` is
//! `!(a == b)` if the struct has `==` and no `!=`.
//!
//! Before the program is lowered (`expand`), each such operator becomes the call of its method.

use super::structs::Defs;
use super::types::{Ty, Types};
use super::{Expr, IRNode, PrintArg, Token};
use crate::shared::VAR_NAME_EXTENSION;
use std::collections::HashMap;

/// Each operator: its token, Python's method, Rust's trait and method.
const OPERATORS: [(Token, &str, &str, &str); 17] = [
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
pub fn method(defs: &Defs, strukt: &str, op: &Token, unary: bool) -> Option<String> {
    let has = |m: &str| defs.methods.contains_key(&(strukt.to_string(), m.to_string()));
    let implements = |t: &str| defs.impls.iter().any(|(s, i, _)| s == strukt && i == t);
    if unary {
        return if *op != Token::Minus {
            None
        } else if has("__neg__") {
            Some("__neg__".to_string())
        } else if has("neg") && implements("Neg") {
            Some("neg".to_string())
        } else {
            None
        };
    }
    let (_, python, rust_trait, rust_method) = OPERATORS.iter().find(|(t, ..)| t == op)?;
    if has(python) {
        return Some(python.to_string());
    }
    if !rust_trait.is_empty() && has(rust_method) && implements(rust_trait) {
        return Some(rust_method.to_string());
    }
    None
}

/// The method of struct `strukt` that `op` calls with the struct on its right and something
/// else on its left: Python's `__radd__`, ...
pub fn reflected(defs: &Defs, strukt: &str, op: &Token) -> Option<String> {
    let (_, python, ..) = OPERATORS.iter().find(|(t, ..)| t == op)?;
    let name = format!("__r{}", &python[2..]);
    defs.methods.contains_key(&(strukt.to_string(), name.clone())).then_some(name)
}

/// Whether any struct of `defs` has an operator.
pub fn used(defs: &Defs) -> bool {
    defs.methods.keys().any(|(_, m)| m.starts_with("__") && m.ends_with("__") && m.len() > 4)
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
pub fn expand(nodes: Vec<IRNode>, defs: &Defs) -> Vec<IRNode> {
    if !used(defs) {
        return nodes;
    }
    let types = Types::infer_with(&nodes, HashMap::new(), defs);
    let mut x = Expand { types: &types, defs, func: String::new(), kept: 0 };
    nodes.iter().map(|n| x.node(n)).collect()
}

struct Expand<'t> {
    types: &'t Types,
    defs: &'t Defs,
    /// the function being looked at, and the values kept so far in it
    func: String,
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
        let address = |e: Expr| Expr::Unary { op: Token::Ampersand, expr: Box::new(e) };
        if matches!(value, Expr::Variable(_) | Expr::Field { .. }) {
            return address(value);
        }
        let kept = self.hidden();
        Expr::Bind { name: kept.clone(), value: Box::new(value), body: Box::new(address(Expr::Variable(kept))) }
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
                        PrintArg::Expr(e) => PrintArg::Expr(self.expr(e)),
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

    fn expr(&mut self, e: &Expr) -> Expr {
        let method = |receiver: Expr, method: String, args: Vec<Expr>| Expr::Method { receiver: Box::new(receiver), method, args };
        match e {
            Expr::Binary { left, op, right } if !matches!(op, Token::AndAnd | Token::OrOr) => {
                let (lt, rt) = (self.types.of(left), self.types.of(right));
                if let Some((name, function)) = self.types.operator_method(&lt, &rt, op) {
                    let (l, r) = (self.expr(left), self.expr(right));
                    if matches!(&lt, Ty::Struct(s) if self.defs.methods.contains_key(&(s.clone(), name.clone()))) {
                        let r = self.argument(&function, &rt, r);
                        let call = method(l, name.clone(), vec![r]);
                        // (`!=` with only `==`: its opposite)
                        let wanted_ne = *op == Token::BangEqual && !matches!(name.as_str(), "__ne__" | "ne");
                        return if wanted_ne { Expr::Unary { op: Token::Bang, expr: Box::new(call) } } else { call };
                    }
                    // the right side's reflected method: the left side worked out first, and kept
                    let kept = self.hidden();
                    let l_arg = self.argument(&function, &lt, Expr::Variable(kept.clone()));
                    return Expr::Bind { name: kept, value: Box::new(l), body: Box::new(method(r, name, vec![l_arg])) };
                }
            }
            Expr::Unary { op: Token::Minus, expr } => {
                if let Ty::Struct(s) = self.types.of(expr)
                    && let Some(name) = method_of(self.defs, &s)
                {
                    let value = self.expr(expr);
                    return method(value, name, Vec::new());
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
fn method_of(defs: &Defs, strukt: &str) -> Option<String> {
    method(defs, strukt, &Token::Minus, true)
}
