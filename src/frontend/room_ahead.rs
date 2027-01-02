//! A list filled by a loop whose rounds are known before it starts (`for i in 0..n { squares.push(i * i); }`) is
//! given room for all it will hold at once: it's never copied to a bigger place as it grows, and holds no more
//! memory than it needs. (Grown a value at a time, a list has room for twice as many as it had each time it's full.)
//!
//! Only where the loop adds in every round and does nothing else with the list: one emptied again and again as it
//! fills up needs room for a part of them.

use crate::frontend::names::Name;
use super::ast::{Expr, Literal};
use super::ir::IRNode;
use super::structs::Defs;
use super::token::Token;
use super::types::{Ty, Types};

/// The method that makes the room (see `lists.sf`).
pub const ROOM: &str = "__room__";

/// What's to be run before `s`, if it's such a loop: a call of [`ROOM`] for each list it fills.
pub fn before(s: &IRNode, types: &Types, defs: &Defs) -> Vec<IRNode> {
    let IRNode::Loop { cond: Some(cond), body, step } = s else { return Vec::new() };
    let mut lists: Vec<(&Name, i64)> = Vec::new();
    for s in body {
        if let Some(list) = added_to(s) {
            match lists.iter_mut().find(|(v, _)| *v == list) {
                Some((_, times)) => *times += 1,
                None => lists.push((list, 1)),
            }
        }
    }
    if lists.is_empty() || defs.own_collections {
        return Vec::new();
    }
    let Some(rounds) = rounds(cond, body, step, types) else { return Vec::new() };
    if leaves(body, 0) {
        return Vec::new();
    }
    lists.retain(|(list, times)| {
        let Ty::Cell(inner) = types.var(list) else { return false };
        let mut uses = 0;
        let mut given = false;
        super::optimize::visit(body, &mut |n| given |= matches!(n, IRNode::Assign { name, .. } if name == *list), &mut |e| uses += i64::from(matches!(e, Expr::Variable(v) if v == *list)));
        matches!(*inner, Ty::Struct(s) if s.starts_with("List<")) && !given && uses == *times && !super::cells::is_cell(list)
    });
    lists
        .into_iter()
        .map(|(list, times)| {
            let many = if times == 1 { rounds.clone() } else { Expr::Binary { left: rounds.clone().into(), op: Token::Star, right: Expr::Literal(Literal::Int(times)).into() } };
            IRNode::Eval(Expr::Method { receiver: Expr::Variable(list.clone()).into(), method: ROOM.into(), args: vec![many].into() })
        })
        .collect()
}

/// The list a statement adds one value to.
fn added_to(s: &IRNode) -> Option<&Name> {
    let IRNode::Eval(e) = s else { return None };
    let Expr::Method { receiver, method, args } = plain(e) else { return None };
    match plain(receiver) {
        Expr::Variable(list) if args.len() == 1 && matches!(method.as_str(), "append" | "push" | "push_back" | "add") => Some(list),
        _ => None,
    }
}

/// How many rounds `while i < end { body; i += 1; }` has from where it is.
fn rounds(cond: &Expr, body: &[IRNode], step: &[IRNode], types: &Types) -> Option<Expr> {
    let Expr::Binary { left, op: op @ (Token::Less | Token::LessEqual), right: end } = plain(cond) else { return None };
    let Expr::Variable(i) = plain(left) else { return None };
    let one_more = |s: &IRNode| {
        matches!(s, IRNode::Assign { name, value } if name == i
            && matches!(plain(value), Expr::Binary { left, op: Token::Plus, right } if matches!(plain(left), Expr::Variable(v) if v == i) && matches!(plain(right), Expr::Literal(Literal::Int(1)))))
    };
    let mut steps = step.iter().filter(|s| gives(std::slice::from_ref(*s), i));
    let up = steps.next().is_some_and(one_more) && steps.next().is_none();
    if !up || types.var(i) != Ty::Int || gives(body, i) || super::cells::is_cell(i) {
        return None;
    }
    match plain(end) {
        // (a few: a list has room for eight to begin with)
        Expr::Literal(Literal::Int(n)) if *n <= 8 || *n > i64::from(i32::MAX) => return None,
        Expr::Literal(Literal::Int(_)) => {}
        _ if types.of(end) != Ty::Int || !same(end, body, step) => return None,
        _ => {}
    }
    let less = Expr::Binary { left: end.clone(), op: Token::Minus, right: left.clone() };
    Some(if *op == Token::Less { less } else { Expr::Binary { left: less.into(), op: Token::Plus, right: Expr::Literal(Literal::Int(1)).into() } })
}

/// Whether `e` can be worked out once more, and is what it is all through the loop.
fn same(e: &Expr, body: &[IRNode], step: &[IRNode]) -> bool {
    match plain(e) {
        Expr::Literal(_) => true,
        Expr::Variable(v) => !v.starts_with(super::parser::GLOBAL_PREFIX) && !super::cells::is_cell(v) && !gives(body, v) && !gives(step, v),
        Expr::Binary { left, op: Token::Plus | Token::Minus | Token::Star, right } => same(left, body, step) && same(right, body, step),
        Expr::Call { name, args } if name == "len" => matches!(&args[..], [of] if matches!(plain(of), Expr::Variable(_)) && same(of, body, step)),
        _ => false,
    }
}

fn gives(stmts: &[IRNode], v: &str) -> bool {
    let (mut found, mut taken) = (false, false);
    super::optimize::visit(stmts, &mut |n| found |= matches!(n, IRNode::Assign { name, .. } if name == v), &mut |e| taken |= matches!(e, Expr::Unary { op: Token::Ampersand, expr } if matches!(plain(expr), Expr::Variable(name) if name == v)));
    found || taken
}

/// Whether `stmts`, `inside` loops of the body they're in, may end the loop or a round of it before its end.
fn leaves(stmts: &[IRNode], inside: usize) -> bool {
    stmts.iter().any(|s| match s {
        IRNode::Break(n) | IRNode::Continue(n) => *n >= inside,
        IRNode::Return(_) => true,
        IRNode::If { then_branch, else_branch, .. } => leaves(then_branch, inside) || else_branch.as_ref().is_some_and(|b| leaves(b, inside)),
        IRNode::Loop { body, step, .. } => leaves(body, inside + 1) || leaves(step, inside + 1),
        _ => false,
    })
}

/// `e` without the places in the source marked around it.
fn plain(mut e: &Expr) -> &Expr {
    while let Expr::At { expr, .. } = e {
        e = expr;
    }
    e
}
