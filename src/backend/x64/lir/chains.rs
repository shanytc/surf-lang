//! Variables that each round makes out of what the round before left in them, eight rounds at a time (AVX2): the largest sum of
//! neighbours, the distance between two texts, the way through a grid that costs least.
//!
//! ```text
//! s = max(s + a[i], 0);                          // each has the same shape:
//! s = min(min(s, up[i]) + 1, d); row[i] = s;     // s = op(s + add, other)
//! s = a[i] == k ? up[i - 1] + 1 : max(up[i], s); // and starts anew where a condition says so
//! ```
//!
//! With `P` the sums of what's added up to each lane, the variable after lane `i` is `P[i]` + the greatest of what it was
//! before the round and of every `other[j] - P[j]` up to there: sums and the greatest up to each lane take three steps for eight
//! lanes, where the loop itself takes eight, one waiting for the other.
//!
//! What's added up mustn't go past an int in between: a round with a number too great for that, and all after it, are left
//! to the loop itself (`Plan::stops`). Nothing is added up where the variable is only compared: nothing's looked at then.
use crate::frontend::names::Name;
use super::lanes::valued;
use super::*;

/// What's added each round is looked at to be no further from 0 than `ADDED`, and what it's added to nearer than `KEPT`: 8 of the
/// one and one of the other are within an int.
const ADDED: i64 = 1 << 25;
const KEPT: i64 = 1 << 30;
/// The most a number that's added each round may be.
const STEP: i64 = 1 << 20;
/// In place of `other` where there's none, till it's known what for: see `Chain::least`.
const NONE_YET: i64 = i64::MIN + 77;
/// Further from 0 than what any lane has whose numbers were looked at, with what's added up by then too, and within an int.
const LEAST: i64 = (1 << 31) - (1 << 28) - (1 << 24);

/// A variable's value after some of a round, by what it was before it: `op(before + add + by, other)`, or `other` alone in the lanes
/// where `kept` isn't set.
#[derive(Clone, Copy)]
struct Chain {
    op: Option<VBin>,
    add: Option<usize>,
    by: i64,
    other: Option<usize>,
    kept: Option<usize>,
    /// whether a number was added to `other` that may have taken it past an int, where that will show
    loose: bool,
    /// whether `other` is `NONE_YET` in some lanes
    bare: bool,
}

/// What an expression is made of: none of the round before, or of it.
enum Side {
    Free(usize),
    Of(Chain),
}

/// A variable found to be one: its name, the last statement of the body that gives it a value, and its values before and after
/// the round, in each lane.
pub(super) struct Found<'e> {
    pub name: &'e str,
    pub last: usize,
    pub before: usize,
    pub after: usize,
}

/// One of two values a condition chooses from: an expression, or what the variable is already.
#[derive(Clone, Copy)]
enum Arm<'e> {
    Is(&'e Expr),
    Same(&'e Name),
}

struct Reach<'l, 'c, 'a, 'e> {
    lower: &'l Lower<'c, 'a>,
    changed: &'l HashSet<Name>,
    own: HashSet<&'e str>,
    /// the variables made of the round before so far
    of: Vec<(&'e str, Chain)>,
    /// what's added, and what it's added to: to be looked at
    added: Vec<usize>,
    checked: Vec<usize>,
}

/// The variables `nodes` give values to.
fn given<'e>(nodes: &'e [IRNode], out: &mut Vec<&'e Name>) {
    for node in nodes {
        match node {
            IRNode::Assign { name, .. } => out.push(name),
            IRNode::If { then_branch, else_branch, .. } => {
                given(then_branch, out);
                given(else_branch.as_deref().unwrap_or_default(), out);
            }
            _ => {}
        }
    }
}

fn read(e: &Expr, name: &str) -> bool {
    matches!(e, Expr::Variable(v) if v == name) || crate::frontend::optimize::children(e).into_iter().any(|c| read(c, name))
}

fn key(e: &Expr) -> String {
    without_places(&format!("{e:?}"))
}

/// `e` without what doesn't change an int.
fn bare(e: &Expr) -> &Expr {
    match e {
        Expr::At { expr, .. } | Expr::Cast { expr, ty: Type::Int } => bare(expr),
        _ => e,
    }
}

/// `value` in every lane.
fn number(plan: &mut Plan<'_>, value: i64) -> usize {
    valued(plan, LanesOf::Number(value))
}

/// The sum of each lane of `add` and all before it.
fn sums_to_each(plan: &mut Plan<'_>, add: usize) -> usize {
    let up = valued(plan, LanesOf::By("pslldq", add, 4));
    let two = valued(plan, LanesOf::Bin(VBin::Add, up, add));
    let up = valued(plan, LanesOf::By("pslldq", two, 8));
    let four = valued(plan, LanesOf::Bin(VBin::Add, up, two));
    let end = valued(plan, LanesOf::Order("pshufd", four, 255));
    let end = valued(plan, LanesOf::Joined("perm2i128", end, end, 8));
    valued(plan, LanesOf::Bin(VBin::Add, end, four))
}

/// The greatest (or the least) of each lane of `most` and all before it: each with the one before, the two before, the four. Where
/// a lane of `kept` isn't set none before it counts, from there on; and whether what's before them all counts in each.
fn most_to_each(plan: &mut Plan<'_>, op: VBin, mut most: usize, mut kept: Option<usize>) -> (usize, Option<usize>) {
    for (order, half) in [(144, false), (68, false), (255, true)] {
        let up = |plan: &mut Plan<'_>, of: usize| {
            let up = valued(plan, LanesOf::Order("pshufd", of, order));
            if half { valued(plan, LanesOf::Joined("perm2i128", of, up, 32)) } else { up }
        };
        let before = up(plan, most);
        let both = valued(plan, LanesOf::Bin(op, before, most));
        most = match kept {
            Some(on) => valued(plan, LanesOf::Chosen { mask: on, then: both, otherwise: most }),
            None => both,
        };
        if let Some(on) = kept {
            let before = up(plan, on);
            kept = Some(valued(plan, LanesOf::Bin(VBin::And, before, on)));
        }
    }
    (most, kept)
}

/// The last lane of `after` in every one.
fn last_in_each(plan: &mut Plan<'_>, after: usize) -> usize {
    let end = valued(plan, LanesOf::Order("pshufd", after, 255));
    valued(plan, LanesOf::Joined("perm2i128", end, end, 17))
}

/// The value whose last lane is `next`.
pub(super) fn left(plan: &Plan<'_>, next: usize) -> Option<usize> {
    let LanesOf::Joined(_, end, ..) = plan.values[next] else { return None };
    if let LanesOf::Order(_, after, _) = plan.values[end] { Some(after) } else { None }
}

/// What the variable of fold `n` is before each lane's round, `after` being what it is after each.
pub(super) fn before_each(plan: &mut Plan<'_>, n: usize, after: usize) -> usize {
    let held = valued(plan, LanesOf::Held(n));
    let up = valued(plan, LanesOf::Joined("perm2i128", held, after, 32));
    valued(plan, LanesOf::Joined("palignr", after, up, 12))
}

/// What fold `n` of `plan`, a sum, the greatest or the least of `value`, is after each lane, where the rounds may be left halfway:
/// the variable keeps what it was till a round is done.
pub(super) fn kept_back(plan: &mut Plan<'_>, n: usize, op: VBin, value: usize) -> usize {
    let held = valued(plan, LanesOf::Held(n));
    let lanes = if op == VBin::Add { sums_to_each(plan, value) } else { most_to_each(plan, op, value, None).0 };
    let after = valued(plan, LanesOf::Bin(op, held, lanes));
    let next = last_in_each(plan, after);
    plan.folds[n] = (plan.folds[n].0, Fold::Next, next);
    after
}

impl Lower<'_, '_> {
    /// A variable of loop body `body` that's made of what it was a round before (see the top of this file), with what the round makes
    /// of it put in `plan`.
    pub(super) fn chain<'e>(&self, body: &'e [IRNode], own: &HashSet<&'e str>, plan: &mut Plan<'e>, changed: &HashSet<Name>) -> Option<Found<'e>> {
        let mut names = Vec::new();
        given(body, &mut names);
        let mut tried: Vec<&'e Name> = Vec::new();
        for name in names {
            let fine = !tried.contains(&name) && !own.contains(name.as_str()) && name != plan.counter && matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int)));
            if !fine {
                continue;
            }
            tried.push(name);
            let before = (plan.values.len(), plan.refs.len(), plan.nulls.len(), plan.late.len(), plan.temps.clone(), plan.size);
            let start = Chain { op: None, add: None, by: 0, other: None, kept: None, loose: false, bare: false };
            let mut reach = Reach { lower: self, changed, own: own.clone(), of: vec![(name.as_str(), start)], added: Vec::new(), checked: Vec::new() };
            if let Some(found) = reach.body(body, name, plan) {
                return Some(found);
            }
            plan.values.truncate(before.0);
            plan.refs.truncate(before.1);
            plan.nulls.truncate(before.2);
            plan.late.truncate(before.3);
            plan.temps = before.4;
            plan.size = before.5;
        }
        None
    }
}

impl<'e> Reach<'_, '_, '_, 'e> {
    fn body(&mut self, body: &'e [IRNode], name: &'e Name, plan: &mut Plan<'e>) -> Option<Found<'e>> {
        let gives = |node: &'e IRNode| {
            let mut names = Vec::new();
            given(std::slice::from_ref(node), &mut names);
            names
        };
        let last = body.iter().rposition(|node| gives(node).contains(&name))?;
        let mut stores = 0;
        for node in body[..=last].iter().filter(|n| !marker(n)) {
            let from = plan.late.len();
            match node {
                IRNode::VarDecl(_) | IRNode::Eval(_) => {}
                IRNode::Store { .. } => stores += 1,
                IRNode::Assign { name: to, value } if to == name || self.own.contains(to.as_str()) => {
                    let side = self.side(value, plan)?;
                    self.give(to, side, name, plan)?;
                }
                IRNode::Assign { .. } => {}
                IRNode::If { cond, then_branch, else_branch } => {
                    let ways = (&then_branch[..], else_branch.as_deref().unwrap_or_default());
                    let to = gives(node);
                    let ours = to.iter().filter(|to| **to == name || self.own.contains(to.as_str())).count();
                    if ours == 0 {
                        continue;
                    }
                    let chained = |v: &Name| self.of.iter().any(|(of, _)| of == v);
                    if ours == to.len() && !to.iter().any(|v| chained(v)) && !self.mentions(cond) && !ways.0.iter().chain(ways.1).any(|n| matches!(n, IRNode::Assign { value, .. } if self.mentions(value))) {
                        self.lower.branch_lanes(cond, ways, &self.own, plan, self.changed)?;
                    } else {
                        let of = *to.first()?;
                        if to.iter().any(|v| *v != of) {
                            return None;
                        }
                        // (one value a way, or none: what it is already)
                        let arm = |way: &'e [IRNode]| {
                            let mut nodes = way.iter().filter(|n| !marker(n));
                            match (nodes.next(), nodes.next()) {
                                (None, _) => Some(Arm::Same(of)),
                                (Some(IRNode::Assign { value, .. }), None) => Some(Arm::Is(value)),
                                _ => None,
                            }
                        };
                        let side = self.choice(cond, arm(ways.0)?, arm(ways.1)?, plan)?;
                        self.give(of, side, name, plan)?;
                    }
                }
                _ => return None,
            }
            // (read after what the round has written by then)
            plan.late[from..].iter_mut().for_each(|(_, after)| *after = stores.max(*after));
        }
        let (_, chain) = *self.of.iter().find(|(of, _)| of == name)?;
        self.found(chain, name, last, plan)
    }

    /// Variable `to` given `side`.
    fn give(&mut self, to: &'e Name, side: Side, name: &Name, plan: &mut Plan<'e>) -> Option<()> {
        self.of.retain(|(of, _)| of != to);
        plan.temps.retain(|(of, _)| of != to);
        match side {
            // (nothing's left of what it was: no chain)
            Side::Free(_) if to == name => return None,
            Side::Free(value) => plan.temps.push((to, value)),
            Side::Of(chain) => self.of.push((to, chain)),
        }
        Some(())
    }

    fn mentions(&self, e: &Expr) -> bool {
        self.of.iter().any(|(name, _)| read(e, name))
    }

    fn free(&self, e: &'e Expr, plan: &mut Plan<'e>) -> Option<usize> {
        (self.lower.cg.types.of(e).resolved() == Ty::Int).then(|| self.lower.lanes(e, plan, self.changed)).flatten()
    }

    fn side(&mut self, e: &'e Expr, plan: &mut Plan<'e>) -> Option<Side> {
        if !self.mentions(e) {
            return self.free(e, plan).map(Side::Free);
        }
        if self.lower.cg.types.of(e).resolved() != Ty::Int {
            return None;
        }
        match e {
            Expr::At { expr, .. } | Expr::Cast { expr, ty: Type::Int } => self.side(expr, plan),
            Expr::Variable(v) => self.of.iter().find(|(of, _)| of == v).map(|(_, chain)| Side::Of(*chain)),
            Expr::Binary { left, op: Token::Plus, right } => {
                let (of, more) = if self.mentions(left) { (left, right) } else { (right, left) };
                let (Side::Of(chain), false) = (self.side(of, plan)?, self.mentions(more)) else { return None };
                self.plus(chain, more, false, plan).map(Side::Of)
            }
            Expr::Binary { left, op: Token::Minus, right } if self.mentions(left) && !self.mentions(right) => {
                let Side::Of(chain) = self.side(left, plan)? else { return None };
                self.plus(chain, right, true, plan).map(Side::Of)
            }
            Expr::Ternary { cond, then, otherwise } => self.choice(cond, Arm::Is(then), Arm::Is(otherwise), plan),
            Expr::Call { name, args } if args.len() == 2 => {
                let op = match callee(self.lower.cg, name) {
                    "max" | "__sf_max_int" => VBin::Max,
                    "min" | "__sf_min_int" => VBin::Min,
                    _ => return None,
                };
                let (a, b) = (self.side(&args[0], plan)?, self.side(&args[1], plan)?);
                self.most(op, a, b, plan).map(Side::Of)
            }
            _ => None,
        }
    }

    /// `chain` + `more` (or, `less`, without it).
    fn plus(&mut self, mut chain: Chain, more: &'e Expr, less: bool, plan: &mut Plan<'e>) -> Option<Chain> {
        let number = CodeGen::constant(more).map(|c| if less { -c } else { c });
        if number.is_some_and(|c| c.abs() > STEP) {
            return None;
        }
        // (to `other` too: past an int it isn't what it would be. It shows where the greater of them is taken all the same, if a
        // number is added that takes the greatest int to the least)
        if let Some(other) = chain.other {
            let shows = !chain.loose && !chain.bare && matches!((chain.op, number), (Some(VBin::Min), Some(0..)) | (Some(VBin::Max), Some(..=0)));
            if !shows {
                if chain.bare {
                    return None;
                }
                self.checked.push(other);
            }
            chain.loose = shows;
        }
        match number {
            Some(c) => {
                chain.by += c;
                if let Some(other) = chain.other {
                    let c = valued(plan, LanesOf::Number(c));
                    chain.other = Some(valued(plan, LanesOf::Bin(VBin::Add, other, c)));
                }
            }
            None => {
                let op = if less { VBin::Sub } else { VBin::Add };
                let value = self.free(more, plan)?;
                self.added.push(value);
                if chain.add.is_some() {
                    return None;
                }
                chain.add = Some(if less {
                    let zero = valued(plan, LanesOf::Number(0));
                    valued(plan, LanesOf::Bin(VBin::Sub, zero, value))
                } else {
                    value
                });
                if let Some(other) = chain.other {
                    chain.other = Some(valued(plan, LanesOf::Bin(op, other, value)));
                }
            }
        }
        Some(chain)
    }

    /// The greater (or the less) of the two.
    fn most(&mut self, op: VBin, a: Side, b: Side, plan: &mut Plan<'e>) -> Option<Chain> {
        let (mut chain, value) = match (a, b) {
            (Side::Of(chain), Side::Free(value)) | (Side::Free(value), Side::Of(chain)) => (chain, value),
            _ => return None,
        };
        if chain.op.is_some_and(|of| of != op) || chain.bare {
            return None;
        }
        chain.op = Some(op);
        chain.other = Some(match chain.other {
            Some(other) => valued(plan, LanesOf::Bin(op, other, value)),
            None => value,
        });
        Some(chain)
    }

    fn arm(&mut self, arm: Arm<'e>, plan: &mut Plan<'e>) -> Option<Side> {
        match arm {
            Arm::Is(e) => self.side(e, plan),
            Arm::Same(v) => match self.of.iter().find(|(of, _)| of == v) {
                Some((_, chain)) => Some(Side::Of(*chain)),
                None => plan.temps.iter().find(|(of, _)| of == v).map(|(_, value)| Side::Free(*value)),
            },
        }
    }

    /// `cond ? then : otherwise`.
    fn choice(&mut self, cond: &'e Expr, then: Arm<'e>, otherwise: Arm<'e>, plan: &mut Plan<'e>) -> Option<Side> {
        let written = |arm: Arm<'e>| match arm {
            Arm::Is(e) => e.clone(),
            Arm::Same(v) => Expr::Variable(v.clone()),
        };
        let (yes, no) = (written(then), written(otherwise));
        if self.mentions(cond) {
            let Expr::Binary { left, op, right } = bare(cond) else { return None };
            let greater = match op {
                Token::Greater | Token::GreaterEqual => true,
                Token::Less | Token::LessEqual => false,
                _ => return None,
            };
            if [&**left, &**right].iter().any(|e| self.lower.cg.types.of(e).resolved() != Ty::Int) {
                return None;
            }
            // the greater of the two compared, or the less
            if self.lower.min_max(&yes, bare(cond), &yes, &no) {
                let op = if greater == (key(&yes) == key(left)) { VBin::Max } else { VBin::Min };
                let (a, b) = (self.arm(then, plan)?, self.arm(otherwise, plan)?);
                return self.most(op, a, b, plan).map(Side::Of);
            }
            // `s < up ? s + x : up + x`: the less of the two, and x more; `s > 0 ? s + x : x`: of s and 0
            let sums = |e: &'e Expr| match bare(e) {
                Expr::Binary { left: a, op: Token::Plus, right: b } => vec![(Some(&**a), &**b), (Some(&**b), &**a), (None, e)],
                _ => vec![(None, e)],
            };
            let (Arm::Is(a), Arm::Is(b)) = (then, otherwise) else { return None };
            let shown = |e: Option<&Expr>| e.map_or_else(|| key(&ZERO_EXPR), key);
            for (one, more) in sums(a) {
                for (other, same) in sums(b) {
                    let of_left = shown(one) == key(left) && shown(other) == key(right);
                    let of_right = shown(one) == key(right) && shown(other) == key(left);
                    if key(more) != key(same) || !(of_left || of_right) || self.mentions(more) {
                        continue;
                    }
                    let op = if greater == of_left { VBin::Max } else { VBin::Min };
                    let mut side = |e: Option<&'e Expr>, plan: &mut Plan<'e>| match e {
                        Some(e) => self.side(e, plan),
                        None => Some(Side::Free(valued(plan, LanesOf::Number(0)))),
                    };
                    let (x, y) = (side(one, plan)?, side(other, plan)?);
                    let chain = self.most(op, x, y, plan)?;
                    return self.plus(chain, more, false, plan).map(Side::Of);
                }
            }
            return None;
        }
        // one of the round's own where the condition says so: started anew there
        let lower = self.lower;
        let mask = lower.mask(cond, plan, self.changed)?;
        let (from, nulls) = (plan.values.len(), plan.nulls.len());
        let (a, b) = (self.arm(then, plan)?, self.arm(otherwise, plan)?);
        if !Lower::harmless(plan, from) || plan.nulls.len() != nulls || plan.size != 4 {
            return None;
        }
        let (mut chain, value, on) = match (a, b) {
            (Side::Of(chain), Side::Free(value)) => (chain, value, true),
            (Side::Free(value), Side::Of(chain)) => (chain, value, false),
            _ => return None,
        };
        if chain.other.is_some() && chain.loose {
            self.checked.extend(chain.other);
            chain.loose = false;
        }
        let kept = if on { mask } else { valued(plan, LanesOf::Not(mask)) };
        let other = match chain.other {
            Some(other) => other,
            None => {
                chain.bare = true;
                number(plan, NONE_YET)
            }
        };
        if chain.bare {
            self.checked.push(value);
        }
        let (a, b) = if on { (other, value) } else { (value, other) };
        chain.other = Some(lower.picked(plan, mask, a, b));
        chain.kept = Some(match chain.kept {
            Some(was) => valued(plan, LanesOf::Bin(VBin::And, was, kept)),
            None => kept,
        });
        Some(Side::Of(chain))
    }

    /// The variable's values before and after each lane's round, from `chain`, what one round makes of it.
    fn found(&mut self, chain: Chain, name: &'e str, last: usize, plan: &mut Plan<'e>) -> Option<Found<'e>> {
        let adds = chain.add.is_some() || chain.by != 0;
        if chain.op.is_none() && chain.kept.is_none() || plan.size != 4 || plan.held != 0 || plan.lane != 0 || plan.real || plan.float || chain.by.abs() > STEP {
            return None;
        }
        let (op, other) = (chain.op.unwrap_or(VBin::Max), chain.other?);
        let lowest = |of: i64| if op == VBin::Max { -of } else { of - 1 };
        let least = if adds { lowest(LEAST) } else { lowest(1 << 31) };
        plan.values.iter_mut().filter(|v| matches!(v, LanesOf::Number(NONE_YET))).for_each(|v| *v = LanesOf::Number(least));
        // the variable's as the round before left it, in every lane
        let fold = plan.folds.len();
        let held = valued(plan, LanesOf::Held(fold));
        if adds {
            // (looked at together, by the first bit of each: below 0, with as much added as may be, or taken from it)
            if !chain.bare {
                self.checked.push(other);
            }
            self.checked.push(held);
            let mut all = None;
            let looked = |plan: &mut Plan<'e>, all: &mut Option<usize>, value: usize| {
                *all = Some(match *all {
                    Some(all) => valued(plan, LanesOf::Bin(VBin::Or, all, value)),
                    None => value,
                });
            };
            let known = |plan: &Plan<'e>, value: usize| match plan.values[value] {
                LanesOf::Number(c) => Some(c),
                LanesOf::Splat(e) => CodeGen::constant(e),
                _ => None,
            };
            for (values, most) in [(std::mem::take(&mut self.added), ADDED), (std::mem::take(&mut self.checked), KEPT)] {
                let mut seen = Vec::new();
                for value in values {
                    if seen.contains(&value) {
                        continue;
                    }
                    seen.push(value);
                    if let Some(c) = known(plan, value) {
                        if c.abs() >= most {
                            return None;
                        }
                        continue;
                    }
                    let limit = number(plan, most);
                    let up = valued(plan, LanesOf::Bin(VBin::Add, value, limit));
                    looked(plan, &mut all, up);
                    if most == ADDED {
                        let down = valued(plan, LanesOf::Bin(VBin::Sub, limit, value));
                        looked(plan, &mut all, down);
                    }
                }
            }
            plan.stops.push(all?);
        }
        // the sums of what's added, up to each lane
        let sums = match chain.add {
            None => adds.then(|| valued(plan, LanesOf::Ramp(chain.by))),
            Some(add) => {
                let add = if chain.by != 0 {
                    let by = number(plan, chain.by);
                    valued(plan, LanesOf::Bin(VBin::Add, add, by))
                } else {
                    add
                };
                if lane_rounds(&plan.values)[add] {
                    Some(sums_to_each(plan, add))
                } else {
                    let ramp = valued(plan, LanesOf::Ramp(1));
                    Some(valued(plan, LanesOf::Bin(VBin::Mul, add, ramp)))
                }
            }
        };
        // the greatest of `other`, less those sums, up to each lane
        let least = match sums {
            Some(sums) => valued(plan, LanesOf::Bin(VBin::Sub, other, sums)),
            None => other,
        };
        let (most, kept) = most_to_each(plan, op, least, chain.kept);
        let both = valued(plan, LanesOf::Bin(op, held, most));
        let mut after = match kept {
            Some(on) => valued(plan, LanesOf::Chosen { mask: on, then: both, otherwise: most }),
            None => both,
        };
        if let Some(sums) = sums {
            after = valued(plan, LanesOf::Bin(VBin::Add, after, sums));
        }
        // (where a number is added each round, and nothing starts it anew: the greatest of all lanes and it, and eight times
        // that number: the next round waits for two short steps, not for lanes to be moved)
        let next = if chain.add.is_none() && chain.kept.is_none() && adds {
            let all = last_in_each(plan, most);
            let all = valued(plan, LanesOf::Bin(op, held, all));
            let eight = number(plan, chain.by * 8);
            valued(plan, LanesOf::Bin(VBin::Add, all, eight))
        } else {
            last_in_each(plan, after)
        };
        plan.folds.push((name, Fold::Next, next));
        let before = before_each(plan, fold, after);
        Some(Found { name, last, before, after })
    }
}
