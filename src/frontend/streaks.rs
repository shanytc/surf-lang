//! How long something has held, counted in a loop (`-O1` and up): `if a[i] > k { s += 1 } else { s = 0 }`, for the longest run of
//! days above a limit, of ones, of numbers that go up.
//!
//! Each round's count waits for the last one's, and then for the choice: two steps, one after the other. Where the count
//! last began again is one step (it's that place or this one), and the count is how far it is from there:
//!
//! ```text
//! from = i - s;
//! while i < n { from = a[i] > k ? from : i + 1; s = i + 1 - from; .. }
//! ```
//!
//! Which of the two it is is data, which no processor can tell beforehand: chosen without a jump.
use crate::frontend::names::Name;
use super::ast::Part;
use super::list_loops::{assigned, param};
use super::optimize::children;
use super::within::{LOOP, Within};
use super::{Expr, IRNode, Literal, Local, Token, Type};
use crate::fast::{HashMap, HashSet};
use crate::shared::VAR_NAME_EXTENSION;

/// What the place a count began at has in its name.
const FROM: &str = "_.from";

/// Whether variable `name` is such a place: never further on than the round it's in.
pub fn is_start(name: &str) -> bool {
    name.contains(FROM)
}

/// The counts of the program `nodes`, lowered, kept as the places they began at.
pub fn streaks(nodes: &mut [IRNode], within: &Within) {
    // (nothing's kept but what a loop counts)
    within.each(nodes, LOOP, |part| {
        for node in part {
            if let IRNode::Function { name, params, body, .. } = &mut **node
                && !name.starts_with("__sf_")
            {
                let mut given = Given::default();
                params.iter().for_each(|(p, _)| given.other(&param(name, p)));
                given.look(body);
                if given.steps.is_empty() {
                    continue;
                }
                let mut function = Function { taken: crate::backend::common::pointed(body), given, name: name.clone(), declared: Vec::new() };
                function.nodes(body);
                if !function.declared.is_empty() {
                    body.insert(0, IRNode::VarDecl(function.declared));
                }
            }
        }
    });
}

/// What a function's variables are given: what they can be is known from that.
#[derive(Default)]
struct Given {
    /// those given `v + 1`
    steps: HashSet<Name>,
    /// the least number each is given, if it's given numbers, `v + 1` and what's greater than it only
    least: HashMap<Name, Option<i64>>,
}

impl Given {
    fn other(&mut self, name: &str) {
        self.least.insert(name.into(), None);
    }

    fn number(&mut self, name: &str, n: i64) {
        let least = self.least.entry(name.into()).or_insert(Some(n));
        *least = least.map(|l| l.min(n));
    }

    fn value(&mut self, name: &str, value: &Expr) {
        match value {
            Expr::Literal(Literal::Int(n)) => self.number(name, *n),
            Expr::Ternary { then, otherwise, .. } => {
                self.value(name, then);
                self.value(name, otherwise);
            }
            Expr::Variable(v) if v == name => {}
            Expr::At { expr, .. } => self.value(name, expr),
            e if is_next(e, name) => {
                self.steps.insert(name.into());
            }
            _ => self.other(name),
        }
    }

    fn look(&mut self, nodes: &[IRNode]) {
        for node in nodes {
            match node {
                IRNode::VarDecl(locals) => {
                    for l in locals {
                        match (&l.ty, &l.init) {
                            (Type::Int | Type::Infer, Some(Literal::Int(n))) => self.number(&l.name, *n),
                            _ => self.other(&l.name),
                        }
                    }
                }
                IRNode::Assign { name, value } => {
                    if greatest(node, name).is_none() {
                        self.value(name, value);
                    }
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    // (`if s > m { m = s }`)
                    if let [IRNode::Assign { name, .. }] = &then_branch[..]
                        && greatest(node, name).is_some()
                    {
                        continue;
                    }
                    self.look(then_branch);
                    self.look(else_branch.as_deref().unwrap_or_default());
                }
                IRNode::Loop { body, step, .. } => {
                    self.look(body);
                    self.look(step);
                }
                _ => {}
            }
        }
    }
}

/// Whether `e` is `name + 1`.
fn is_next(e: &Expr, name: &str) -> bool {
    match e {
        Expr::At { expr, .. } => is_next(expr, name),
        Expr::Binary { left, op: Token::Plus, right } => matches!(&**left, Expr::Variable(v) if v == name) && matches!(**right, Expr::Literal(Literal::Int(1))),
        _ => false,
    }
}

/// The variable `s` where `node` makes `m` the greater of the two: `if s > m { m = s }`, `m = max(m, s)`, `m = s > m ? s : m`.
fn greatest<'n>(node: &'n IRNode, m: &str) -> Option<&'n Name> {
    let named = |e: &'n Expr| if let Expr::Variable(v) = e { Some(v) } else { None };
    // (the greater and the other one of a comparison)
    let sides = |cond: &'n Expr| match cond {
        Expr::Binary { left, op: Token::Greater | Token::GreaterEqual, right } => Some((named(left)?, named(right)?)),
        Expr::Binary { left, op: Token::Less | Token::LessEqual, right } => Some((named(right)?, named(left)?)),
        _ => None,
    };
    match node {
        IRNode::If { cond, then_branch, else_branch: None } => {
            let [IRNode::Assign { name, value: Expr::Variable(s) }] = &then_branch[..] else { return None };
            (name == m && sides(cond) == Some((s, name)) && s != m).then_some(s)
        }
        IRNode::Assign { name, value: Expr::Ternary { cond, then, otherwise } } if name == m => {
            let (more, less) = sides(cond)?;
            let other = if more == m { less } else { more };
            (named(then)? == more && named(otherwise)? == less && (more == m || less == m) && other != m).then_some(other)
        }
        IRNode::Assign { name, value: Expr::Call { name: called, args } } if name == m && called == "max" => match &args[..] {
            [Expr::Variable(a), Expr::Variable(b)] if a == m && b != m => Some(b),
            [Expr::Variable(b), Expr::Variable(a)] if a == m && b != m => Some(b),
            _ => None,
        },
        _ => None,
    }
}

struct Function {
    name: Name,
    /// the variables whose address is taken: written through it too
    taken: HashSet<Name>,
    given: Given,
    declared: Vec<Local>,
}

/// A count in a loop's body: while `cond` holds one more each round, and `again` where it doesn't.
struct Streak {
    s: Name,
    /// whether it goes on where `cond` holds, or where it doesn't
    on: bool,
    again: i64,
}

impl Function {
    fn nodes(&mut self, nodes: &mut Vec<IRNode>) {
        let mut at = 0;
        while at < nodes.len() {
            match &mut nodes[at] {
                IRNode::Loop { .. } => {
                    if let Some((first, last)) = self.looped(&mut nodes[at]) {
                        nodes.insert(at, first);
                        at += 1;
                        if let Some(last) = last {
                            nodes.insert(at + 1, last);
                            at += 1;
                        }
                    } else if let IRNode::Loop { body, .. } = &mut nodes[at] {
                        self.nodes(body);
                    }
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    self.nodes(then_branch);
                    if let Some(other) = else_branch {
                        self.nodes(other);
                    }
                }
                _ => {}
            }
            at += 1;
        }
    }

    /// The loop `node` with a count of its kept as the place it began at, what gives that its first value, and the count its last.
    fn looped(&mut self, node: &mut IRNode) -> Option<(IRNode, Option<IRNode>)> {
        let IRNode::Loop { cond: Some(_), body, step } = node else { return None };
        let [IRNode::Assign { name: counter, value }] = &step[..] else { return None };
        if !is_next(value, counter) || self.taken.contains(counter) || body.iter().any(|n| matches!(n, IRNode::Loop { .. })) {
            return None;
        }
        let mut changed = Vec::new();
        assigned(body, &mut changed);
        if changed.contains(counter) {
            return None;
        }
        // (each round gets to it: nothing before it goes on to the next one)
        for at in 0..body.len() {
            if let Some((streak, cond, rest)) = self.streak(&body[at..], &changed) {
                let from = format!("{}{FROM}{}{VAR_NAME_EXTENSION}", self.name, self.declared.len());
                self.declared.push(Local { name: from.as_str().into(), ty: Type::Int, init: None, data: None });
                let variable = |v: &str| Expr::Variable(v.into());
                let next = || sum(variable(counter), Token::Plus, 1);
                let (stays, again) = (variable(&from), sum(variable(counter), Token::Plus, 1 - streak.again));
                let (then, otherwise) = if streak.on { (stays, again) } else { (again, stays) };
                let place = IRNode::Assign { name: from.as_str().into(), value: Expr::Ternary { cond: Part::new(cond), then: Part::new(then), otherwise: Part::new(otherwise) } };
                let count = IRNode::Assign { name: streak.s.clone(), value: Expr::Binary { left: Part::new(next()), op: Token::Minus, right: Part::new(variable(&from)) } };
                let apart = |a: &str, b: &str| Expr::Binary { left: Part::new(variable(a)), op: Token::Minus, right: Part::new(variable(b)) };
                let first = IRNode::Assign { name: from.as_str().into(), value: apart(counter, &streak.s) };
                body.truncate(at);
                // (a round's count is the round's own, where nothing reads the last one's and no round is left halfway:
                // after the loop it's how far the counter is from where it began)
                let own = !mentioned(body, &streak.s) && !leaves(body) && !leaves(&rest);
                if !own {
                    body.extend([place, count]);
                    body.extend(rest);
                    return Some((first, None));
                }
                let round = format!("{}_.round{}{VAR_NAME_EXTENSION}", self.name, self.declared.len());
                let mut after = vec![count];
                after.extend(rest);
                super::list_loops::rename(&mut after, &streak.s, &round);
                body.push(IRNode::VarDecl(vec![Local { name: round.into(), ty: Type::Int, init: None, data: None }]));
                body.push(place);
                body.extend(after);
                return Some((first, Some(IRNode::Assign { name: streak.s, value: apart(counter, &from) })));
            }
            if goes_on(&body[at]) {
                return None;
            }
        }
        None
    }

    /// The count at the start of `nodes`, the rest of a round's work, what it goes on by, and what comes after it.
    fn streak(&self, nodes: &[IRNode], changed: &[Name]) -> Option<(Streak, Expr, Vec<IRNode>)> {
        let counts = |s: &str| self.given.steps.contains(s) && self.given.least.get(s).is_some_and(|l| l.is_some()) && !self.taken.contains(s) && changed.iter().filter(|c| *c == s).count() <= 2;
        let made = |cond: &Expr, s: &Name, then: &Expr, otherwise: &Expr| {
            let (on, again) = match (then, otherwise) {
                (e, Expr::Literal(Literal::Int(n))) if is_next(e, s) => (true, *n),
                (Expr::Literal(Literal::Int(n)), e) if is_next(e, s) => (false, *n),
                _ => return None,
            };
            ((0..=1).contains(&again) && counts(s) && by_number(cond, s)).then(|| (Streak { s: s.clone(), on, again }, cond.clone()))
        };
        match nodes {
            [IRNode::Assign { name: s, value: Expr::Ternary { cond, then, otherwise } }, rest @ ..] if changed.iter().filter(|c| *c == s).count() == 1 => {
                let (streak, cond) = made(cond, s, then, otherwise)?;
                Some((streak, cond, rest.to_vec()))
            }
            [IRNode::If { cond, then_branch, else_branch }, rest @ ..] => {
                // (`if c { s = 0; continue; } s += 1; ..`: the same as the rest in its `else`)
                let (then, otherwise, rest) = match (&then_branch[..], else_branch) {
                    ([then @ .., IRNode::Continue(0)], None) => (then, rest, &[][..]),
                    (then, Some(other)) => (then, &other[..], rest),
                    _ => return None,
                };
                let ([IRNode::Assign { name: s, value: a }, more @ ..], [IRNode::Assign { name: other, value: b }, after @ ..]) = (then, otherwise) else { return None };
                if s != other || changed.iter().filter(|c| *c == s).count() != 2 {
                    return None;
                }
                let (streak, cond) = made(cond, s, a, b)?;
                // (what's done only where it goes on: the greatest so far, which is none less than where it begins again)
                let (more, none) = if streak.on { (more, after) } else { (after, more) };
                if !none.is_empty() {
                    return None;
                }
                let greatest = |n: &IRNode| {
                    let m = match n {
                        IRNode::Assign { name, .. } => name,
                        IRNode::If { then_branch, .. } => match &then_branch[..] {
                            [IRNode::Assign { name, .. }] => name,
                            _ => return false,
                        },
                        _ => return false,
                    };
                    greatest(n, m) == Some(s) && !self.taken.contains(m) && self.given.least.get(m).copied().flatten().is_some_and(|l| l >= streak.again)
                };
                if !more.iter().all(greatest) {
                    return None;
                }
                Some((streak, cond, more.iter().chain(rest).cloned().collect()))
            }
            _ => None,
        }
    }
}

fn sum(e: Expr, op: Token, by: i64) -> Expr {
    if by == 0 { e } else { Expr::Binary { left: Part::new(e), op, right: Part::new(Expr::Literal(Literal::Int(by))) } }
}

fn mentioned(nodes: &[IRNode], name: &str) -> bool {
    super::list_loops::mentions(nodes, name) > 0 || {
        let mut changed = Vec::new();
        assigned(nodes, &mut changed);
        changed.iter().any(|c| c == name)
    }
}

/// Whether the loop may be left from within `nodes`, or a round for the next one.
fn leaves(nodes: &[IRNode]) -> bool {
    nodes.iter().any(|node| match node {
        IRNode::If { then_branch, else_branch, .. } => leaves(then_branch) || leaves(else_branch.as_deref().unwrap_or_default()),
        IRNode::Assign { .. } | IRNode::Store { .. } | IRNode::VarDecl(_) | IRNode::Eval(_) | IRNode::Call { .. } => false,
        _ => true,
    })
}

/// Whether a round may leave `node` for the next one, or the loop.
fn goes_on(node: &IRNode) -> bool {
    match node {
        IRNode::If { then_branch, else_branch, .. } => then_branch.iter().any(goes_on) || else_branch.iter().flatten().any(goes_on),
        IRNode::Continue(_) => true,
        _ => false,
    }
}

/// Whether `cond` compares numbers, some read there, without calling anything or reading `s`.
fn by_number(cond: &Expr, s: &str) -> bool {
    fn fine(e: &Expr, s: &str, read: &mut bool) -> bool {
        match e {
            Expr::Variable(v) => v != s,
            Expr::Call { .. } | Expr::Ternary { .. } => false,
            Expr::Unary { op, .. } => {
                *read |= *op == Token::Star;
                children(e).into_iter().all(|c| fine(c, s, read))
            }
            _ => children(e).into_iter().all(|c| fine(c, s, read)),
        }
    }
    let mut read = false;
    matches!(cond, Expr::Binary { op: Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual, .. }) && fine(cond, s, &mut read) && read
}
