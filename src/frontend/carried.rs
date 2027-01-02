//! Loops that read what the round before wrote (`-O1` and up): `c[i] = c[i - 1] + a[i]`, `f[i] = min(f[i - 1], f[i - 2]) + cost[i]`.
//!
//! A value just written comes back from memory only after some cycles, and the next round waits for it. So what each round
//! writes stays in a variable too, and the rounds after it read that:
//!
//! ```text
//! if i < n { last = c[i - 1]; }
//! while i < n { last = last + a[i]; c[i] = last; .. }
//! ```
//!
//! What's written is written as before, and nothing's read that the program may not read: the value before the loop only where
//! there's a round that reads it, or where it's known to be one of a list's or an array's.
use crate::frontend::names::Name;
use super::ast::Part;
use super::list_loops::{INDEX_OF, assigned, known, param, whole_list};
use super::lower::{COPY, INDEX, NONNULL, ZERO};
use super::optimize::{children, children_mut};
use super::within::{LOOP, Within};
use super::{Expr, IRNode, Literal, Local, Token, Type};
use crate::fast::{HashMap, HashSet};
use crate::shared::VAR_NAME_EXTENSION;
use std::collections::BTreeMap;

/// How many rounds back at most a value is kept from.
const BACK: i64 = 3;

/// What the variables made here have in their names.
const KEPT: &str = "_.carried";

/// Whether variable `name` is one that keeps what a round wrote.
pub fn is_kept(name: &str) -> bool {
    name.contains(KEPT)
}

/// The functions of the program `nodes`, lowered, with what their loops' rounds hand on kept in variables.
pub fn carried(nodes: &mut [IRNode], within: &Within) {
    within.each(nodes, LOOP, |part| {
        for node in part {
            if let IRNode::Function { name, params, body, .. } = &mut **node
                && !name.starts_with("__sf_")
                && body.iter().any(has_loop)
            {
                let mut types: HashMap<Name, Type> = params.iter().map(|(p, ty)| (param(name, p).into(), ty.clone())).collect();
                all_types(body, &mut types);
                let mut function = Function { taken: crate::backend::common::pointed(body), types, name: name.clone(), declared: Vec::new() };
                function.nodes(body);
                if !function.declared.is_empty() {
                    body.insert(0, IRNode::VarDecl(function.declared));
                }
            }
        }
    });
}

fn has_loop(node: &IRNode) -> bool {
    match node {
        IRNode::Loop { .. } => true,
        IRNode::If { then_branch, else_branch, .. } => then_branch.iter().any(has_loop) || else_branch.iter().flatten().any(has_loop),
        _ => false,
    }
}

fn all_types(nodes: &[IRNode], types: &mut HashMap<Name, Type>) {
    for node in nodes {
        match node {
            IRNode::VarDecl(locals) => types.extend(locals.iter().map(|l| (l.name.clone(), l.ty.clone()))),
            IRNode::Loop { body, .. } => all_types(body, types),
            IRNode::If { then_branch, else_branch, .. } => {
                all_types(then_branch, types);
                all_types(else_branch.as_deref().unwrap_or_default(), types);
            }
            _ => {}
        }
    }
}

struct Function {
    name: Name,
    /// the variables whose address is taken: written through it too
    taken: HashSet<Name>,
    types: HashMap<Name, Type>,
    declared: Vec<Local>,
}

/// An element's address: `base`, as it's written, and what's added to it, in elements: `by` times the counter, the others that stay
/// the same all through the loop (each how many times), and `plus`.
#[derive(PartialEq)]
struct Spot {
    base: Name,
    others: BTreeMap<Name, i64>,
    by: i64,
    plus: i64,
}

/// What a loop's rounds are like.
struct Rounds<'a> {
    counter: &'a str,
    /// what the counter goes up by: 1 or -1
    step: i64,
    /// what the body gives values to
    changed: HashSet<Name>,
    taken: &'a HashSet<Name>,
}

/// What `scan` has found on the way to a statement.
#[derive(Clone, Copy)]
struct Way {
    /// whether some rounds don't get here
    maybe: bool,
    /// whether the round has written its value
    written: bool,
}

/// What's known of the values read from rounds before, and of the one written.
#[derive(Default)]
struct Found {
    /// the most rounds back one is read from
    back: i64,
    /// whether one is read only in some rounds
    maybe: bool,
    /// whether one is read after the round has written its own
    after: bool,
}

impl Function {
    fn nodes(&mut self, nodes: &mut Vec<IRNode>) {
        let mut at = 0;
        while at < nodes.len() {
            match &mut nodes[at] {
                IRNode::Loop { body, .. } if body.iter().any(has_loop) => self.nodes(body),
                IRNode::Loop { .. } => {
                    let (before, rest) = nodes.split_at_mut(at);
                    if let Some(first) = self.looped(before, &mut rest[0]) {
                        nodes.insert(at, first);
                        at += 1;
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

    /// The loop `node`, after `before`, with what its rounds read from those before kept in variables, and the statement
    /// that gives them their first values. Nothing (and `node` as it was) if it's no such loop.
    fn looped(&mut self, before: &[IRNode], node: &mut IRNode) -> Option<IRNode> {
        let IRNode::Loop { cond: Some(cond), body, step } = node else { return None };
        let [IRNode::Assign { name: counter, value: Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } }] = &step[..] else { return None };
        if !matches!(&**left, Expr::Variable(v) if v == counter) || !matches!(**right, Expr::Literal(Literal::Int(1))) || self.taken.contains(counter) || !plain(cond) {
            return None;
        }
        let mut changed = Vec::new();
        assigned(body, &mut changed);
        let changed: HashSet<Name> = changed.into_iter().collect();
        if changed.contains(counter) {
            return None;
        }
        let rounds = Rounds { counter, step: if *op == Token::Plus { 1 } else { -1 }, changed, taken: &self.taken };
        // (the one place written in each round)
        let mut places = Vec::new();
        if !stores(body, &mut places) {
            return None;
        }
        let place = (*places.first()?).clone();
        let spot = rounds.spot(&place)?;
        if spot.by.abs() != 1 || places.iter().any(|p| rounds.spot(p).as_ref() != Some(&spot)) {
            return None;
        }
        let ty = self.element(&place).filter(|ty| matches!(ty, Type::Int | Type::U32 | Type::Float | Type::F32) || **ty == wide()).cloned()?;
        let mut found = Found::default();
        let way = rounds.scan(body, &spot, Way { maybe: false, written: false }, &mut found)?;
        if found.back == 0 || !way.written {
            return None;
        }
        // where the first are read: as far as the round before the first would have written them
        let first = |back: i64| moved(&place, counter, -rounds.step * back);
        let base = base_of(&place)?;
        let mut then = Vec::new();
        if whole_list(base) {
            // (each index in the loop is a value's, those of its first round too: tested before it)
            if unchecked(&place).1.is_some() {
                return None;
            }
        } else if let Some(room) = unchecked(&place).1 {
            let start = start(before, counter)?;
            let index = |back: i64| rounds.step.checked_mul(-back).and_then(|by| spot.by.checked_mul(start.checked_add(by)?)?.checked_add(spot.plus));
            if !spot.others.is_empty() || !(1..=found.back).all(|back| index(back).is_some_and(|i| (0..room).contains(&i))) {
                return None;
            }
        } else {
            // (a pointer: only where the first round reads that value whatever else, and after what it checks)
            if found.maybe {
                return None;
            }
            let checks = |n: &IRNode| matches!(n, IRNode::Eval(Expr::Call { name, .. }) if name == NONNULL);
            let leading = body.iter().take_while(|n| checks(n) || matches!(n, IRNode::VarDecl(_))).count();
            let mut later = false;
            super::operators::each_expr(&body[leading..], &mut |e| later |= matches!(e, Expr::Call { name, args } if name == NONNULL && args.iter().any(|a| mentions(a, base))));
            if later {
                return None;
            }
            then.extend(body[..leading].iter().filter(|n| checks(n)).cloned());
        }
        // one variable for each round back, and the round's own if what it writes can't go in the first at once
        let own = found.back > 1 || found.after;
        let mut names: Vec<Name> = Vec::new();
        for _ in 0..found.back + i64::from(own) {
            let name = format!("{}{KEPT}{}{VAR_NAME_EXTENSION}", self.name, self.declared.len());
            self.declared.push(Local { name: name.as_str().into(), ty: ty.clone(), init: None, data: None });
            names.push(name.into());
        }
        let is_wide = ty == wide();
        for back in 1..=found.back {
            let name = &names[back as usize - 1];
            then.push(if is_wide {
                copy(address(name), cast(first(back)))
            } else {
                IRNode::Assign { name: name.clone(), value: Expr::Unary { op: Token::Star, expr: Part::new(first(back)) } }
            });
        }
        let given = if own { names[found.back as usize].clone() } else { names[0].clone() };
        let rewrite = Rewrite { rounds: &rounds, spot: &spot, names: &names[..found.back as usize], given: &given, wide: is_wide, of_ints: ty == Type::Int };
        rewrite.nodes(body);
        if matches!(ty, Type::Int | Type::U32) {
            rewrite.masked_after(body);
        }
        // (what's kept moves on by a round)
        if own {
            for back in (0..found.back as usize).rev() {
                let from = if back == 0 { &given } else { &names[back - 1] };
                body.push(if is_wide { copy(address(&names[back]), cast(address(from))) } else { IRNode::Assign { name: names[back].clone(), value: Expr::Variable(from.clone()) } });
            }
        }
        Some(IRNode::If { cond: cond.clone(), then_branch: then, else_branch: None })
    }

    /// What's at address `e`.
    fn element<'e>(&'e self, e: &'e Expr) -> Option<&'e Type> {
        match e {
            Expr::Cast { ty: Type::Pointer(to), .. } => Some(&**to),
            Expr::Variable(v) => match self.types.get(v) {
                Some(Type::Pointer(to)) => Some(&**to),
                _ => None,
            },
            Expr::Binary { left, .. } => self.element(left),
            Expr::At { expr, .. } => self.element(expr),
            _ => None,
        }
    }
}

/// A 64-bit number's type where it's in memory.
fn wide() -> Type {
    Type::Array(Box::new(Type::U8), 8)
}

fn address(name: &str) -> Expr {
    Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(name.into())) }
}

fn cast(e: Expr) -> Expr {
    Expr::Cast { expr: Part::new(e), ty: Type::Pointer(Box::new(Type::Float)) }
}

fn copy(to: Expr, from: Expr) -> IRNode {
    IRNode::Call { name: COPY.into(), args: vec![to, from, Expr::Literal(Literal::Int(8))] }
}

fn mentions(e: &Expr, name: &str) -> bool {
    matches!(e, Expr::Variable(v) if v == name) || children(e).into_iter().any(|c| mentions(c, name))
}

/// Whether `e` is made of numbers and variables alone.
fn plain(e: &Expr) -> bool {
    match e {
        Expr::Literal(_) | Expr::Variable(_) => true,
        Expr::Binary { left, op, right } => !matches!(op, Token::Slash | Token::IntDiv | Token::Percent) && plain(left) && plain(right),
        Expr::Unary { op: Token::Minus | Token::Bang | Token::Tilde, expr } | Expr::Cast { expr, .. } | Expr::At { expr, .. } => plain(expr),
        _ => false,
    }
}

/// The variable an element's address starts from.
fn base_of(e: &Expr) -> Option<&str> {
    match e {
        Expr::Variable(v) => Some(v),
        Expr::Cast { expr, .. } | Expr::At { expr, .. } | Expr::Unary { op: Token::Ampersand, expr } => base_of(expr),
        Expr::Binary { left, .. } => base_of(left),
        _ => None,
    }
}

/// Address `e` without the check of its index, and how many elements that one's checked against.
fn unchecked(e: &Expr) -> (&Expr, Option<i64>) {
    match e {
        Expr::Binary { right, .. } => unchecked(right),
        Expr::Call { name, args } if name == INDEX => (&args[0], if let Expr::Literal(Literal::Int(n)) = args[1] { Some(n) } else { Some(0) }),
        _ => (e, None),
    }
}

/// Address `e`, `rounds` of the counter on, its index not checked.
fn moved(e: &Expr, counter: &str, rounds: i64) -> Expr {
    match e {
        Expr::Variable(v) if v == counter => {
            let (op, by) = if rounds < 0 { (Token::Minus, -rounds) } else { (Token::Plus, rounds) };
            Expr::Binary { left: Part::new(e.clone()), op, right: Part::new(Expr::Literal(Literal::Int(by))) }
        }
        Expr::Call { name, args } if name == INDEX => moved(&args[0], counter, rounds),
        _ => {
            let mut e = e.clone();
            for c in children_mut(&mut e) {
                *c = moved(c, counter, rounds);
            }
            e
        }
    }
}

/// The number `counter` is given right before what comes after `before`.
fn start(before: &[IRNode], counter: &str) -> Option<i64> {
    let mut name = counter;
    for node in before.iter().rev() {
        match node {
            IRNode::Assign { name: to, value } if to == name => match value {
                Expr::Literal(Literal::Int(n)) => return Some(*n),
                Expr::Variable(from) => name = from,
                _ => return None,
            },
            IRNode::Assign { .. } | IRNode::VarDecl(_) => {}
            _ => return None,
        }
    }
    None
}

/// The addresses of what `nodes` write in memory, if nothing else there can (nor leaves the round but for good).
fn stores<'e>(nodes: &'e [IRNode], places: &mut Vec<&'e Expr>) -> bool {
    let own = |e: &Expr| matches!(e, Expr::Unary { op: Token::Ampersand, expr } if matches!(**expr, Expr::Variable(_)));
    nodes.iter().all(|node| match node {
        IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Return(None) => true,
        IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => quiet(value),
        IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, value } => {
            places.push(expr);
            quiet(value) && quiet(expr)
        }
        IRNode::Call { name, args } if name == COPY || name == ZERO => {
            if !own(&args[0]) {
                if name == ZERO || !matches!(args[2], Expr::Literal(Literal::Int(8))) {
                    return false;
                }
                places.push(&args[0]);
            }
            args.iter().all(quiet)
        }
        IRNode::Call { name, args } => quiet_call(name, args),
        IRNode::If { cond, then_branch, else_branch } => quiet(cond) && stores(then_branch, places) && stores(else_branch.as_deref().unwrap_or_default(), places),
        _ => false,
    })
}

/// Whether working out `e` writes nothing but variables of the function's own (it may stop the program).
fn quiet(e: &Expr) -> bool {
    let fine = match e {
        Expr::Call { name, args } => quiet_call(name, args),
        _ => true,
    };
    fine && children(e).into_iter().all(quiet)
}

fn quiet_call(name: &str, args: &[Expr]) -> bool {
    fn own(e: &Expr) -> bool {
        match e {
            Expr::Cast { expr, .. } => own(expr),
            Expr::Unary { op: Token::Ampersand, expr } => matches!(**expr, Expr::Variable(_)),
            _ => false,
        }
    }
    if name.starts_with("__sf_wide_") && !matches!(name, "__sf_wide_cmp" | "__sf_wide_truth" | "__sf_wide_float") {
        let to = if matches!(name, "__sf_wide_set" | "__sf_wide_from_int" | "__sf_wide_from_pointer" | "__sf_wide_from_u32") { args.first() } else { args.last() };
        return to.is_some_and(own) && args.iter().all(quiet);
    }
    (matches!(name, INDEX | INDEX_OF | NONNULL) || !matches!(name, COPY | ZERO) && known(name)) && args.iter().all(quiet)
}

impl Rounds<'_> {
    fn stays(&self, e: &Expr) -> bool {
        match e {
            Expr::Variable(v) => v != self.counter && !self.changed.contains(v) && !self.taken.contains(v),
            Expr::Unary { op: Token::Ampersand, expr } => matches!(**expr, Expr::Variable(_)),
            Expr::Literal(_) => true,
            Expr::Cast { expr, .. } | Expr::At { expr, .. } => self.stays(expr),
            _ => false,
        }
    }

    /// Where address `e` is, if it's an element's at the counter and what stays the same.
    fn spot(&self, e: &Expr) -> Option<Spot> {
        match e {
            Expr::At { expr, .. } => self.spot(expr),
            Expr::Binary { left, op: Token::Plus, right } if self.stays(left) => {
                let mut spot = Spot { base: format!("{left:?}").into(), others: BTreeMap::new(), by: 0, plus: 0 };
                self.add(right, 1, &mut spot)?;
                spot.others.retain(|_, times| *times != 0);
                Some(spot)
            }
            Expr::Binary { left, op: Token::Plus, right } if matches!(**left, Expr::Binary { .. }) => {
                let mut spot = self.spot(left)?;
                self.add(right, 1, &mut spot)?;
                spot.others.retain(|_, times| *times != 0);
                Some(spot)
            }
            _ => None,
        }
    }

    /// `times` the int `e` added to `spot`.
    fn add(&self, e: &Expr, times: i64, spot: &mut Spot) -> Option<()> {
        match e {
            Expr::At { expr, .. } => self.add(expr, times, spot),
            Expr::Call { name, args } if name == INDEX => self.add(&args[0], times, spot),
            Expr::Literal(Literal::Int(n)) if n.abs() < 1 << 24 => {
                spot.plus += times * n;
                (spot.plus.abs() < 1 << 28).then_some(())
            }
            Expr::Variable(v) if v == self.counter => {
                spot.by += times;
                Some(())
            }
            Expr::Variable(v) if self.stays(e) => {
                *spot.others.entry(v.clone()).or_default() += times;
                Some(())
            }
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => {
                self.add(left, times, spot)?;
                self.add(right, if *op == Token::Plus { times } else { -times }, spot)
            }
            // (`y * w`)
            Expr::Binary { left, op: Token::Star, right } if self.same(left) && self.same(right) => {
                *spot.others.entry(format!("{e:?}").into()).or_default() += times;
                Some(())
            }
            _ => None,
        }
    }

    /// Whether the int `e` is made of what stays the same alone.
    fn same(&self, e: &Expr) -> bool {
        match e {
            Expr::Binary { left, op: Token::Plus | Token::Minus | Token::Star, right } => self.same(left) && self.same(right),
            Expr::Variable(_) | Expr::Literal(Literal::Int(_)) => self.stays(e),
            Expr::At { expr, .. } => self.same(expr),
            _ => false,
        }
    }

    /// How many rounds ago what's at address `e` was written, if it's what one of the few before wrote at `spot`.
    fn back(&self, e: &Expr, spot: &Spot) -> Option<i64> {
        let read = self.spot(e)?;
        if read.base != spot.base || read.others != spot.others || read.by != spot.by {
            return None;
        }
        Some((spot.plus - read.plus) * spot.by * self.step).filter(|back| (1..=BACK).contains(back))
    }

    fn scan(&self, nodes: &[IRNode], spot: &Spot, mut way: Way, found: &mut Found) -> Option<Way> {
        for node in nodes {
            match node {
                IRNode::VarDecl(_) => {}
                IRNode::Assign { value, .. } | IRNode::Eval(value) => self.read(value, spot, way, found),
                IRNode::Store { dst, value } => {
                    self.read(value, spot, way, found);
                    if let Expr::Unary { expr, .. } = dst {
                        self.read(expr, spot, way, found);
                    }
                    way.written = true;
                }
                IRNode::Call { name, args } => {
                    args.iter().for_each(|a| self.read(a, spot, way, found));
                    if let Some(back) = args.get(1).filter(|_| name == COPY).and_then(|from| self.back(bare(from), spot)) {
                        found.is_read(back, way);
                    }
                    way.written |= name == COPY && self.spot(&args[0]).as_ref() == Some(spot);
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    self.read(cond, spot, way, found);
                    let inside = Way { maybe: true, ..way };
                    let one = self.scan(then_branch, spot, inside, found)?;
                    let other = self.scan(else_branch.as_deref().unwrap_or_default(), spot, inside, found)?;
                    way.written = one.written && other.written;
                    // (some rounds may have ended there)
                    way.maybe |= ends(then_branch) || ends(else_branch.as_deref().unwrap_or_default());
                    // (one that's written its value on one way only: what's read after that may be either)
                    if !way.written && (one.written || other.written) {
                        found.after = true;
                    }
                }
                IRNode::Break(_) | IRNode::Return(_) => {
                    if let IRNode::Return(Some(value)) = node {
                        self.read(value, spot, way, found);
                    }
                    way.written = true;
                    return Some(way);
                }
                _ => return None,
            }
        }
        Some(way)
    }

    /// The values of rounds before that `e` reads.
    fn read(&self, e: &Expr, spot: &Spot, way: Way, found: &mut Found) {
        if let Expr::Unary { op: Token::Star, expr } = e
            && let Some(back) = self.back(expr, spot)
        {
            return found.is_read(back, way);
        }
        match e {
            Expr::Ternary { cond, then, otherwise } => {
                self.read(cond, spot, way, found);
                self.read(then, spot, Way { maybe: true, ..way }, found);
                self.read(otherwise, spot, Way { maybe: true, ..way }, found);
            }
            Expr::Binary { left, op: Token::AndAnd | Token::OrOr, right } => {
                self.read(left, spot, way, found);
                self.read(right, spot, Way { maybe: true, ..way }, found);
            }
            _ => {
                if let Expr::Call { name, args } = e
                    && name.starts_with("__sf_wide_")
                {
                    args.iter().filter_map(|a| self.back(bare(a), spot)).for_each(|back| found.is_read(back, way));
                }
                children(e).into_iter().for_each(|c| self.read(c, spot, way, found));
            }
        }
    }
}

/// Whether one of `nodes` ends the loop.
fn ends(nodes: &[IRNode]) -> bool {
    nodes.iter().any(|n| match n {
        IRNode::Break(_) | IRNode::Return(_) => true,
        IRNode::If { then_branch, else_branch, .. } => ends(then_branch) || ends(else_branch.as_deref().unwrap_or_default()),
        _ => false,
    })
}

/// Address `e` without the type it's given last.
fn bare(e: &Expr) -> &Expr {
    match e {
        Expr::Cast { expr, ty: Type::Pointer(_) } if matches!(**expr, Expr::Binary { .. }) => expr,
        _ => e,
    }
}

impl Found {
    fn is_read(&mut self, back: i64, way: Way) {
        self.back = self.back.max(back);
        self.maybe |= way.maybe;
        self.after |= way.written;
    }
}

/// A loop's body read and written anew: `names` are the variables that hold what the last round wrote, the one before it, ..,
/// and `given` the one for what's written.
struct Rewrite<'a> {
    rounds: &'a Rounds<'a>,
    spot: &'a Spot,
    names: &'a [Name],
    given: &'a str,
    wide: bool,
    of_ints: bool,
}

impl Rewrite<'_> {
    fn nodes(&self, nodes: &mut Vec<IRNode>) {
        let mut at = 0;
        while at < nodes.len() {
            let mut first = None;
            match &mut nodes[at] {
                IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => self.expr(value),
                IRNode::Store { value, .. } => {
                    self.expr(value);
                    let value = std::mem::replace(value, Expr::Variable(self.given.into()));
                    first = Some(IRNode::Assign { name: self.given.into(), value: self.sum(value) });
                }
                IRNode::Call { name, args } => {
                    let place = name == COPY && self.rounds.spot(&args[0]).as_ref() == Some(self.spot);
                    let sources = if name == COPY { 1..2 } else { 0..args.len() };
                    for a in &mut args[sources] {
                        self.wide(a);
                        self.expr(a);
                    }
                    if place {
                        let from = std::mem::replace(&mut args[1], cast(address(self.given)));
                        first = Some(copy(address(self.given), from));
                    }
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    self.expr(cond);
                    self.nodes(then_branch);
                    if let Some(other) = else_branch {
                        self.nodes(other);
                    }
                }
                _ => {}
            }
            if let Some(first) = first {
                nodes.insert(at, first);
                at += 1;
            }
            at += 1;
        }
    }

    /// Address `e` of a 64-bit number, as a variable's if that has it.
    fn wide(&self, e: &mut Expr) {
        if self.wide
            && let Some(back) = self.rounds.back(bare(e), self.spot)
        {
            let of = address(&self.names[back as usize - 1]);
            match e {
                Expr::Cast { expr, .. } if matches!(**expr, Expr::Binary { .. }) => *expr = Part::new(of),
                _ => *e = of,
            }
        }
    }

    fn expr(&self, e: &mut Expr) {
        if !self.wide
            && let Expr::Unary { op: Token::Star, expr } = e
            && let Some(back) = self.rounds.back(expr, self.spot)
        {
            *e = Expr::Variable(self.names[back as usize - 1]);
            return;
        }
        if let Expr::Call { name, args } = e
            && name.starts_with("__sf_wide_")
        {
            args.iter_mut().for_each(|a| self.wide(a));
        }
        children_mut(e).into_iter().for_each(|c| self.expr(c));
    }

    /// `last = (last + a[i]) & 255; c[i] = last;` as `last = last + a[i]; c[i] = last & 255;`, where the round makes what it writes of
    /// what rounds before wrote by nothing that carries a bit down: its low bits are the same, and the next round needn't wait for
    /// the mask.
    fn masked_after(&self, body: &mut [IRNode]) {
        let kept = |e: &Expr| self.names.iter().any(|name| mentions(e, name)) || mentions(e, self.given);
        let Some(at) = body.iter().position(|n| matches!(n, IRNode::Assign { name, .. } if name == self.given)) else { return };
        // (nothing else reads what's kept, nor what's written once it is)
        let elsewhere = body.iter().enumerate().any(|(i, node)| {
            let mut read = false;
            super::operators::each_expr(std::slice::from_ref(node), &mut |e| read |= matches!(e, Expr::Variable(v) if v == self.given || self.names.contains(v)));
            read && i != at && !(i == at + 1 && matches!(node, IRNode::Store { dst, value: Expr::Variable(v) } if v == self.given && !kept(dst)))
        });
        let [IRNode::Assign { value, .. }, IRNode::Store { value: written, .. }, ..] = &mut body[at..] else { return };
        let Expr::Binary { left, op: Token::Ampersand, right } = bare(value) else { return };
        let (sum, mask) = if matches!(**right, Expr::Literal(_)) { (left, right) } else { (right, left) };
        let low = matches!(**mask, Expr::Literal(Literal::Int(m)) if m > 0 && (m & (m + 1)) == 0);
        if elsewhere || !low || !self.by_low_bits(sum) {
            return;
        }
        let (sum, mask) = ((**sum).clone(), (**mask).clone());
        *written = Expr::Binary { left: Part::new(Expr::Variable(self.given.into())), op: Token::Ampersand, right: Part::new(mask) };
        *value = self.sum(sum);
    }

    /// Whether each of `e`'s bits comes of those of what's kept that are no higher.
    fn by_low_bits(&self, e: &Expr) -> bool {
        if !self.names.iter().any(|name| mentions(e, name)) {
            return true;
        }
        match e {
            Expr::Variable(_) => true,
            Expr::At { expr, .. } | Expr::Cast { expr, ty: Type::Int | Type::U32 } | Expr::Unary { op: Token::Minus | Token::Tilde, expr } => self.by_low_bits(expr),
            Expr::Binary { left, op: Token::Plus | Token::Minus | Token::Star | Token::Ampersand | Token::Pipe | Token::Caret, right } => self.by_low_bits(left) && self.by_low_bits(right),
            Expr::Binary { left, op: Token::Shl, right } => matches!(**right, Expr::Literal(Literal::Int(0..=31))) && self.by_low_bits(left),
            _ => false,
        }
    }

    /// The sum `e` of ints as what the last round wrote and the rest: `last + (a[i] + b[i])` for `last + a[i] + b[i]` (see
    /// `Fold::Running` in the code generator, which that's for).
    fn sum(&self, e: Expr) -> Expr {
        let last = &self.names[0];
        let is_last = |e: &Expr| matches!(e, Expr::Variable(v) if v == last);
        // (without it, if it's added once)
        fn without(e: &Expr, is_last: &dyn Fn(&Expr) -> bool) -> Option<Expr> {
            let Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } = e else { return None };
            if is_last(left) && *op == Token::Plus {
                return Some((**right).clone());
            }
            if is_last(right) && *op == Token::Plus {
                return Some((**left).clone());
            }
            if let Some(left) = without(left, is_last) {
                return Some(Expr::Binary { left: Part::new(left), op: op.clone(), right: right.clone() });
            }
            if *op == Token::Plus {
                return without(right, is_last).map(|right| Expr::Binary { left: left.clone(), op: Token::Plus, right: Part::new(right) });
            }
            None
        }
        match without(&e, &is_last) {
            Some(rest) if self.of_ints && !mentions(&rest, last) => Expr::Binary { left: Part::new(Expr::Variable(last.as_str().into())), op: Token::Plus, right: Part::new(rest) },
            _ => e,
        }
    }
}
