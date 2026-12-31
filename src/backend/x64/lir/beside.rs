//! Indexes with something beside the counter: `c[i - w]`, `d[row * width + x - 1]`.
//!
//! What's beside it stays the same all through the loop, so where the array's element `-w` would be does too: found once, before the
//! loop, and each round reads from there by the counter alone.
//!
//! ```text
//! for i in w..n { c[i] += c[i - w]; }          from = c - w;  while i < n { c[i] += from[i]; i += 1; }
//! ```
//!
//! What finds out whether a loop can be done in vector registers knows indexes the counter is added to (`Lower::counter_plus`): for
//! that, one something is taken from is written `i + (0 - w)`.
use crate::frontend::names::Name;
use super::*;
use crate::frontend::cells::exprs_mut;

/// How many such places at most a loop keeps in registers.
const PLACES: usize = 3;

/// What's beside `counter` in index `e`, which `whole` tells an int that stays the same, and the number added to both.
fn beside(e: &Expr, counter: &str, whole: &dyn Fn(&Expr) -> bool) -> Option<(Option<Expr>, i64)> {
    let made = |left: Option<Expr>, op: Token, right: &Expr| match (left, op) {
        (None, Token::Plus) => right.clone(),
        (left, op) => Expr::Binary { left: Part::new(left.unwrap_or(Expr::Literal(Literal::Int(0)))), op, right: Part::new(right.clone()) },
    };
    match e {
        Expr::Variable(v) => (v == counter).then_some((None, 0)),
        Expr::At { expr, .. } => beside(expr, counter, whole),
        Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => {
            let (Some((more, by)), other, op) = (match (beside(left, counter, whole), op) {
                (None, Token::Plus) => (beside(right, counter, whole), left, Token::Plus),
                (found, op) => (found, right, op.clone()),
            }) else {
                return None;
            };
            match CodeGen::constant(other) {
                Some(c) => by.checked_add(if op == Token::Minus { -c } else { c }).filter(|by| fits(*by)).map(|by| (more, by)),
                None => whole(other).then(|| (Some(made(more, op, other)), by)),
            }
        }
        _ => None,
    }
}

fn plus(e: Expr, by: i64) -> Expr {
    match by {
        0 => e,
        by => Expr::Binary { left: Part::new(e), op: if by > 0 { Token::Plus } else { Token::Minus }, right: Part::new(Expr::Literal(Literal::Int(by.abs()))) },
    }
}

/// `f` on every expression in `nodes`, and what it's made of then.
fn each_mut(nodes: &mut [IRNode], f: &mut dyn FnMut(&mut Expr)) {
    fn walk(e: &mut Expr, f: &mut dyn FnMut(&mut Expr)) {
        f(e);
        crate::frontend::optimize::children_mut(e).into_iter().for_each(|c| walk(c, f));
    }
    exprs_mut(nodes, &mut |e| walk(e, f));
}

impl Lower<'_, '_> {
    /// The counter of the loop with this condition and step, and what the loop changes.
    fn counter_of<'n>(&self, cond: &Option<Expr>, body: &[IRNode], step: &'n [IRNode]) -> Option<(&'n Name, HashSet<Name>)> {
        let [IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus | Token::Minus, right } }] = step else { return None };
        if self.f.small
            || cond.is_none()
            || !matches!(&**left, Expr::Variable(v) if v == name)
            || CodeGen::constant(right).is_none()
            || !matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int)))
            || self.fixed.contains_key(name)
            || assigns(body, name)
            || body.iter().any(|n| matches!(n, IRNode::Loop { .. }))
        {
            return None;
        }
        let mut changed = HashSet::default();
        assigned_names(body, &mut changed);
        frames_touched(body, &mut changed);
        changed.insert(name.clone());
        Some((name, changed))
    }

    fn whole(&self, e: &Expr, changed: &HashSet<Name>) -> bool {
        self.invariant(e, changed) && !self.is_ptr(e) && self.cg.types.of(e).resolved() == Ty::Int
    }

    /// The body of a loop that counts up, its indexes something is taken from as ones it's added to, if there are any.
    pub(super) fn added_to(&self, cond: &Option<Expr>, body: &[IRNode], step: &[IRNode]) -> Option<Vec<IRNode>> {
        let (counter, changed) = self.counter_of(cond, body, step)?;
        let whole = |e: &Expr| self.whole(e, &changed);
        let index = |e: &Expr| match e {
            Expr::Binary { left, op: Token::Plus, right } if self.is_ptr(left) && !self.is_ptr(right) && self.counter_plus(right, counter, &changed).is_none() => match beside(right, counter, &whole) {
                Some((Some(more), by)) => Some(plus(Expr::Binary { left: Part::new(Expr::Variable(counter.clone())), op: Token::Plus, right: Part::new(more) }, by)),
                _ => None,
            },
            _ => None,
        };
        let mut any = false;
        crate::frontend::operators::each_expr(body, &mut |e| any |= index(e).is_some());
        if !any {
            return None;
        }
        let mut body = body.to_vec();
        each_mut(&mut body, &mut |e| {
            if let Some(made) = index(e)
                && let Expr::Binary { right, .. } = e
            {
                *right = Part::new(made);
            }
        });
        Some(body)
    }

    /// The loop with the places its indexes have something beside the counter in kept in registers, and what finds them.
    fn from_places(&mut self, cond: &Option<Expr>, body: &[IRNode], step: &[IRNode]) -> Option<(Vec<IRNode>, IRNode)> {
        let (counter, changed) = self.counter_of(cond, body, step)?;
        let mut found: Vec<(String, Expr, Ty)> = Vec::new();
        let key = |pointer: &Expr, more: &Expr| without_places(&format!("{pointer:?} {more:?}"));
        let place = |lower: &Self, e: &Expr| match e {
            Expr::Binary { left, op: Token::Plus, right } if lower.is_ptr(left) && !lower.is_ptr(right) && lower.invariant(left, &changed) => match beside(right, counter, &|e| lower.whole(e, &changed)) {
                Some((Some(more), by)) => Some(((**left).clone(), more, by)),
                _ => None,
            },
            _ => None,
        };
        let mut calls = false;
        crate::frontend::operators::each_expr(body, &mut |e| {
            calls |= matches!(e, Expr::Call { name, .. } if name != NONNULL && name != COPY && !name.starts_with("__sf_wide_"));
            if let Some((pointer, more, _)) = place(self, e) {
                let key = key(&pointer, &more);
                if !found.iter().any(|(k, ..)| *k == key) {
                    let ty = self.cg.types.of(&pointer);
                    found.push((key, Expr::Binary { left: Part::new(pointer), op: Token::Plus, right: Part::new(more) }, ty));
                }
            }
        });
        if calls || found.is_empty() || found.len() > PLACES {
            return None;
        }
        let mut before = Vec::new();
        let mut names = Vec::new();
        for (key, value, ty) in found {
            let name = format!("{counter}.beside{}", self.f.wide.len());
            let register = self.variable(true);
            self.vars.insert(name.as_str().into(), (Place::Reg(register), ty.clone()));
            self.cg.types.made_var(&name, ty);
            before.push(IRNode::Assign { name: name.as_str().into(), value });
            names.push((key, name));
        }
        let mut body = body.to_vec();
        each_mut(&mut body, &mut |e| {
            if let Some((pointer, more, by)) = place(self, e) {
                let key = key(&pointer, &more);
                if let Some((_, name)) = names.iter().find(|(k, _)| *k == key) {
                    *e = Expr::Binary { left: Part::new(Expr::Variable(name.as_str().into())), op: Token::Plus, right: Part::new(plus(Expr::Variable(counter.clone()), by)) };
                }
            }
        });
        Some((before, IRNode::Loop { cond: cond.clone(), body, step: step.to_vec() }))
    }

    /// Loop `node`, done one element at a time.
    pub(super) fn one_at_a_time(&mut self, node: &IRNode) {
        if let IRNode::Loop { cond, body, step } = node
            && self.unroll.is_none()
            && let Some((before, quicker)) = self.from_places(cond, body, step)
        {
            before.iter().for_each(|statement| self.stmt(statement));
            self.stmt(&quicker);
            return;
        }
        self.stmt(node);
    }
}
