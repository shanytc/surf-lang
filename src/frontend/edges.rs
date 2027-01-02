//! Loops that ask in each round whether they're at the edge (`-O2` and up): `if i > 0 && i < n - 1`, `i == 0 ? 0 : a[i - 1]`,
//! `a[(i + 1) % n]`.
//!
//! Far from the edges every round gets the same answers. So such a loop is done as three, one after another, which
//! do the rounds the loop as written does, in the same order:
//!
//! ```text
//! while i < n && i <= 0 { .. }          the first rounds, as written: until what's asked about the start is settled for good
//! m = min(n, n - 1)
//! while i < m { .. }                    the ones between, nothing asked: a loop like any other, done in vector registers
//! while i < n { .. }                    the last ones, as written
//! ```
//!
//! None of the three takes anything for granted that the program doesn't see to: what's asked about the start is a comparison of the
//! counter, which only goes up, with something that stays as it is; `m` may be anything up to where the answers change (below the
//! start too: there are no rounds between then); and the last loop is the whole loop.
use crate::frontend::names::Name;
use super::ast::Part;
use super::list_loops::{INDEX_OF, declared, param};
use super::lower::{COPY, INDEX, NONNULL, ZERO};
use super::operators::each_expr;
use super::optimize::{children, children_mut};
use super::within::{LOOP, Within};
use super::{Expr, IRNode, Literal, Local, Token, Type};
use crate::fast::{HashMap, HashSet};

/// How big a loop (its expressions) is made three of at most.
const THRICE: usize = 240;

/// A loop known to have no more rounds than this is left as it is: it may be done with no loop at all, each answer known.
const FEW: i64 = 64;

/// The most a limit may be for `(i - 1 + n) % n`: the sum is an int then, not one that went round.
const ROUND: i64 = 1 << 30;

/// What the variable that ends the rounds between the edges has in its name.
const BETWEEN: &str = "_.edge";

/// Whether a loop up to `limit` is one of the rounds between the edges, with a loop after it that does what it leaves, all of
/// them if need be: one it isn't worth going on with needn't be written twice.
pub(super) fn is_between(limit: &Expr) -> bool {
    matches!(limit, Expr::Variable(v) if v.contains(BETWEEN))
}

/// Whether the loop after `before` is the one that does the last rounds: few, so nothing's to be gained there.
pub(super) fn are_last(before: &[IRNode]) -> bool {
    let mut between = false;
    if let Some(node @ (IRNode::Loop { .. } | IRNode::If { .. })) = before.last() {
        loops(std::slice::from_ref(node), &mut |cond| between |= matches!(cond, Some(Expr::Binary { right, .. }) if is_between(right)));
    }
    between
}

/// `f` of the condition of each loop in `nodes`.
fn loops(nodes: &[IRNode], f: &mut dyn FnMut(&Option<Expr>)) {
    for node in nodes {
        match node {
            IRNode::Loop { cond, body, .. } => {
                f(cond);
                loops(body, f);
            }
            IRNode::If { then_branch, else_branch, .. } => {
                loops(then_branch, f);
                loops(else_branch.as_deref().unwrap_or_default(), f);
            }
            _ => {}
        }
    }
}

/// The functions of the program `nodes`, lowered, with their loops' edges done by themselves.
pub fn edges(nodes: &mut [IRNode], within: &Within) {
    within.each(nodes, LOOP, |part| {
        for node in part {
            if let IRNode::Function { name, params, body, .. } = &mut **node
                && !name.starts_with("__sf_")
                && asks(body)
            {
                let mut taken = HashSet::default();
                each_expr(body, &mut |e| {
                    if let Expr::Unary { op: Token::Ampersand, expr } = e
                        && let Expr::Variable(v) = &**expr
                    {
                        taken.insert(v.clone());
                    }
                });
                let mut given: HashMap<Name, Vec<Expr>> = HashMap::default();
                all_given(body, &mut given);
                let ints = ints(name, params, body, &given, &taken);
                // (given a value as they're declared: none reads the 0 they'd have before that)
                let mut settled = crate::backend::common::assigned_at_once(body);
                with_a_number(body, &mut settled);
                let mut edges = Edges { function: name.clone(), ints, given, settled, made: 0 };
                edges.nodes(body);
            }
        }
    });
}

/// Whether there's a loop in `nodes` with a condition or a remainder in it: nothing's looked at else.
fn asks(nodes: &[IRNode]) -> bool {
    nodes.iter().any(|n| match n {
        IRNode::Loop { body, .. } => {
            let mut found = body.iter().any(|n| matches!(n, IRNode::If { .. }));
            each_expr(body, &mut |e| found |= matches!(e, Expr::Ternary { .. } | Expr::Binary { op: Token::Percent, .. }));
            found || asks(body)
        }
        IRNode::If { then_branch, else_branch, .. } => asks(then_branch) || asks(else_branch.as_deref().unwrap_or_default()),
        _ => false,
    })
}

/// What each variable is given, wherever it is in `nodes`.
fn all_given(nodes: &[IRNode], given: &mut HashMap<Name, Vec<Expr>>) {
    for node in nodes {
        match node {
            IRNode::Assign { name, value } => given.entry(name.clone()).or_default().push(value.clone()),
            IRNode::VarDecl(locals) => {
                for l in locals {
                    if let Some(first) = &l.init {
                        given.entry(l.name.clone()).or_default().push(Expr::Literal(first.clone()));
                    }
                }
            }
            IRNode::Loop { body, step, .. } => {
                all_given(body, given);
                all_given(step, given);
            }
            IRNode::If { then_branch, else_branch, .. } => {
                all_given(then_branch, given);
                all_given(else_branch.as_deref().unwrap_or_default(), given);
            }
            _ => {}
        }
    }
}

/// The variables of `nodes` declared with a number.
fn with_a_number(nodes: &[IRNode], all: &mut HashSet<Name>) {
    for node in nodes {
        match node {
            IRNode::VarDecl(locals) => all.extend(locals.iter().filter(|l| l.init.is_some()).map(|l| l.name.clone())),
            IRNode::Loop { body, step, .. } => {
                with_a_number(body, all);
                with_a_number(step, all);
            }
            IRNode::If { then_branch, else_branch, .. } => {
                with_a_number(then_branch, all);
                with_a_number(else_branch.as_deref().unwrap_or_default(), all);
            }
            _ => {}
        }
    }
}

/// The function's own variables that are ints, whose address nothing takes: those declared as one, or without a type and only given
/// what's made of ints.
fn ints(function: &str, params: &[(Name, Type)], body: &[IRNode], given: &HashMap<Name, Vec<Expr>>, taken: &HashSet<Name>) -> HashSet<Name> {
    fn locals<'n>(nodes: &'n [IRNode], all: &mut Vec<&'n Local>) {
        for node in nodes {
            match node {
                IRNode::VarDecl(l) => all.extend(l),
                IRNode::Loop { body, step, .. } => {
                    locals(body, all);
                    locals(step, all);
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    locals(then_branch, all);
                    locals(else_branch.as_deref().unwrap_or_default(), all);
                }
                _ => {}
            }
        }
    }
    let mut all = Vec::new();
    locals(body, &mut all);
    let mut sure: HashSet<Name> = params.iter().filter(|(_, ty)| *ty == Type::Int).map(|(p, _)| param(function, p)).map(Name::from).collect();
    sure.extend(all.iter().filter(|l| l.ty == Type::Int).map(|l| l.name.clone()));
    let mut maybe: HashSet<Name> = all.iter().filter(|l| l.ty == Type::Infer && l.data.is_none() && given.contains_key(&l.name)).map(|l| l.name.clone()).collect();
    maybe.retain(|v| !sure.contains(v));
    // (declared twice, once as something else)
    for l in &all {
        if !matches!(l.ty, Type::Int | Type::Infer) {
            sure.remove(&l.name);
            maybe.remove(&l.name);
        }
    }
    loop {
        let not: Vec<Name> = maybe.iter().filter(|v| !given[*v].iter().all(|e| {
            let int = |v: &str| sure.contains(v) || maybe.contains(v);
            is_int(e, &int) || is_remainder(e, &int)
        })).cloned().collect();
        if not.is_empty() {
            break;
        }
        not.iter().for_each(|v| {
            maybe.remove(v);
        });
    }
    sure.extend(maybe);
    sure.retain(|v| !taken.contains(v));
    sure
}

/// Whether `e` is an int made of numbers and of variables that are (`int`), with nothing that could stop the program.
fn is_int(e: &Expr, int: &dyn Fn(&str) -> bool) -> bool {
    match e {
        Expr::Literal(Literal::Int(c)) => i32::try_from(*c).is_ok(),
        Expr::Variable(v) => int(v),
        Expr::Binary { left, op: Token::Plus | Token::Minus | Token::Star, right } => is_int(left, int) && is_int(right, int),
        Expr::Unary { op: Token::Minus, expr } => is_int(expr, int),
        _ => false,
    }
}

fn number(e: &Expr) -> Option<i64> {
    match e {
        Expr::Literal(Literal::Int(c)) => i32::try_from(*c).ok().map(i64::from),
        Expr::Unary { op: Token::Minus, expr } => number(expr).map(|c| -c).filter(|c| i32::try_from(*c).is_ok()),
        _ => None,
    }
}

fn int(c: i64) -> Expr {
    Expr::Literal(Literal::Int(c))
}

fn variable(name: &str) -> Expr {
    Expr::Variable(name.into())
}

fn binary(left: Expr, op: Token, right: Expr) -> Expr {
    Expr::Binary { left: Part::new(left), op, right: Part::new(right) }
}

/// Whether a call of `name` changes nothing a loop could ask about, and goes nowhere else in the program.
fn is_quiet(name: &str) -> bool {
    matches!(name, INDEX | INDEX_OF | NONNULL | COPY | ZERO | "__sf_list_at" | "__sf_fabs" | "fabs" | "sqrt" | "__sf_short")
        || ["__sf_wide_", "__sf_u32_", "__sf_keep_"].iter().any(|start| name.starts_with(start))
}

/// What a condition comes to between the edges.
enum Answer {
    Known(bool),
    Asked(Expr),
}

/// What has to hold between the edges for the answers taken there.
#[derive(Default)]
struct Between {
    /// the counter is above each of these
    above: Vec<Expr>,
    /// the counter and the number (0 or more) are below each of these
    below: Vec<(Expr, i64)>,
    /// these are no greater than `ROUND`
    small: Vec<Expr>,
}

struct Edges {
    function: Name,
    ints: HashSet<Name>,
    given: HashMap<Name, Vec<Expr>>,
    /// the variables that have what they're given from where they're declared on
    settled: HashSet<Name>,
    made: usize,
}

/// A loop looked at.
struct Asked<'a> {
    edges: &'a Edges,
    counter: &'a str,
    limit: &'a Expr,
    /// what its rounds change
    changed: HashSet<Name>,
    /// the least the counter starts from, if that's known
    start: Option<i64>,
}

impl Edges {
    fn nodes(&mut self, nodes: &mut Vec<IRNode>) {
        let mut i = 0;
        while i < nodes.len() {
            match &mut nodes[i] {
                IRNode::If { then_branch, else_branch, .. } => {
                    self.nodes(then_branch);
                    if let Some(b) = else_branch {
                        self.nodes(b);
                    }
                }
                IRNode::Loop { body, .. } if body.iter().any(|n| has_loop(std::slice::from_ref(n))) => self.nodes(body),
                IRNode::Loop { .. } => {
                    if let Some(three) = self.three(&nodes[..i], &nodes[i]) {
                        let many = three.len();
                        nodes.splice(i..=i, three);
                        i += many - 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    /// What `e` is, through variables given it once and nothing else.
    fn origin<'e>(&'e self, e: &'e Expr) -> &'e Expr {
        let mut e = e;
        for _ in 0..4 {
            match e {
                Expr::Variable(v) => match self.given.get(v.as_str()).map(|g| &g[..]) {
                    Some([one]) if self.ints.contains(v) && self.settled.contains(v) => e = one,
                    _ => break,
                },
                _ => break,
            }
        }
        e
    }

    /// Loop `node`, with `before` before it, as the loops that do the same, if it asks about its edges.
    fn three(&mut self, before: &[IRNode], node: &IRNode) -> Option<Vec<IRNode>> {
        let IRNode::Loop { cond: Some(cond), body, step } = node else { return None };
        let Expr::Binary { left, op, right } = cond else { return None };
        let (counter, limit) = match (&**left, op, &**right) {
            (Expr::Variable(i), Token::Less | Token::LessEqual, limit) | (limit, Token::Greater | Token::GreaterEqual, Expr::Variable(i)) => (i.as_str(), limit),
            _ => return None,
        };
        // (one on in each round, by the step or the last statement, and nowhere else)
        let last = if step.is_empty() { body.last()? } else { step.first().filter(|_| step.len() == 1)? };
        let on = matches!(last, IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } }
            if name == counter && matches!(&**left, Expr::Variable(v) if v == counter) && number(right) == Some(1));
        let mut given = HashMap::default();
        all_given(body, &mut given);
        all_given(step, &mut given);
        if !on || !self.ints.contains(counter) || given.get(counter).map(Vec::len) != Some(1) {
            return None;
        }
        let mut changed: HashSet<Name> = given.into_keys().collect();
        declared(body, &mut changed);
        if !self.ints_only(limit, &changed) || !plain(body, 0) {
            return None;
        }
        let (mut size, mut quiet) = (0, true);
        each_expr(body, &mut |e| {
            size += 1;
            quiet &= match e {
                Expr::Call { name, .. } => is_quiet(name),
                Expr::Method { .. } | Expr::StructLit { .. } | Expr::ArrayLit { .. } => false,
                _ => true,
            };
        });
        if size > THRICE || !quiet {
            return None;
        }
        // (where it starts: the last thing given to it before the loop)
        let start = before.iter().rev().find_map(|n| match n {
            IRNode::Assign { name, value } if name == counter => Some(number(self.origin(value))),
            IRNode::VarDecl(locals) if locals.iter().any(|l| l.name == counter) => {
                Some(locals.iter().find(|l| l.name == counter).and_then(|l| l.init.as_ref()).and_then(|l| number(&Expr::Literal(l.clone()))))
            }
            IRNode::Assign { .. } | IRNode::VarDecl(_) | IRNode::Eval(Expr::At { .. }) | IRNode::Store { .. } => None,
            _ => Some(None),
        });
        let start = start.flatten();
        if start.zip(number(self.origin(limit))).is_some_and(|(from, to)| to - from <= FEW) {
            return None;
        }
        let mut asked = Asked { edges: self, counter, limit, changed, start };
        let mut between = Between::default();
        let mut middle = body.clone();
        asked.answered(&mut middle, &mut between);
        if between.above.is_empty() && between.below.is_empty() || goes_on(&middle, 0) {
            return None;
        }
        let first = if step.is_empty() { Vec::new() } else { self.taken_out(counter, &mut middle) };
        let round = |cond: Expr, body: Vec<IRNode>| IRNode::Loop { cond: Some(cond), body, step: step.clone() };
        let mut all = Vec::new();
        let at = variable(counter);
        // the first rounds: until the counter is above all it has to be (numbers: above the greatest)
        let mut above: Vec<Expr> = Vec::new();
        let most = between.above.iter().filter_map(number).max();
        above.extend(most.map(int));
        for e in between.above.iter().filter(|e| number(e).is_none()) {
            if !above.iter().any(|a| a.is_same(e)) {
                above.push(e.clone());
            }
        }
        if let Some(not_yet) = above.iter().map(|e| binary(at.clone(), Token::LessEqual, e.clone())).reduce(|a, b| binary(a, Token::OrOr, b)) {
            all.push(round(binary(cond.clone(), Token::AndAnd, not_yet), body.clone()));
        }
        // those between
        let mut middle_cond = cond.clone();
        if !between.below.is_empty() {
            self.made += 1;
            let m = format!("{}{BETWEEN}{}{}", self.function, self.made, crate::shared::VAR_NAME_EXTENSION);
            let give = |value: Expr| IRNode::Assign { name: m.as_str().into(), value };
            let pick = |cond: Expr, then: Expr, otherwise: Expr| Expr::Ternary { cond: Part::new(cond), then: Part::new(then), otherwise: Part::new(otherwise) };
            all.push(IRNode::VarDecl(vec![Local { name: m.as_str().into(), ty: Type::Int, init: None, data: None }]));
            all.push(give(limit.clone()));
            let mut seen: Vec<Name> = Vec::new();
            for (e, by) in &between.below {
                let shown = format!("{e:?} {by}");
                if seen.contains(&Name::from(&shown)) {
                    continue;
                }
                seen.push(shown.into());
                let least = |to: Expr| pick(binary(to.clone(), Token::Less, variable(&m)), to, variable(&m));
                all.push(give(match (by, number(e)) {
                    (0, _) => least(e.clone()),
                    (by, Some(e)) if e - by >= i64::from(i32::MIN) => least(int(e - by)),
                    // (one no greater than the number: no rounds between, wherever the counter is)
                    (by, _) => pick(binary(e.clone(), Token::Greater, int(*by)), least(binary(e.clone(), Token::Minus, int(*by))), at.clone()),
                }));
            }
            middle_cond = binary(at.clone(), Token::Less, variable(&m));
        }
        // (a condition that's the same in all of them is asked once)
        let markers = |n: &&IRNode| !matches!(n, IRNode::Eval(Expr::At { expr, .. }) if number(expr).is_some());
        let mut real = middle.iter().filter(markers);
        let mut loops = match (real.next(), real.next()) {
            (Some(IRNode::If { cond, then_branch, else_branch }), None) if !step.is_empty() && asked_once(cond, &|e| self.ints_only(e, &given_in(body, step))) => {
                let otherwise = match else_branch {
                    Some(b) if b.iter().any(|n| markers(&n)) => round(middle_cond.clone(), b.clone()),
                    // (nothing to do: on to where they'd end)
                    _ => {
                        let Expr::Binary { right: end, op, .. } = &middle_cond else { return None };
                        if *op != Token::Less {
                            return None;
                        }
                        let on = IRNode::Assign { name: counter.into(), value: (**end).clone() };
                        IRNode::If { cond: middle_cond.clone(), then_branch: vec![on], else_branch: None }
                    }
                };
                vec![IRNode::If { cond: cond.clone(), then_branch: vec![round(middle_cond.clone(), then_branch.clone())], else_branch: Some(vec![otherwise]) }]
            }
            _ if first.is_empty() => vec![round(middle_cond, middle)],
            _ => {
                let mut all = first;
                all.push(round(middle_cond.clone(), middle));
                vec![IRNode::If { cond: middle_cond, then_branch: all, else_branch: None }]
            }
        };
        // (after the first rounds the counter is above the greatest number, or there are none left: said where it's of use, to who
        // looks for what it can be)
        let guards = most.map(|c| binary(at, Token::Greater, int(c))).into_iter().chain(between.small.iter().map(|e| binary(e.clone(), Token::LessEqual, int(ROUND))));
        if let Some(guard) = guards.reduce(|a, b| binary(a, Token::AndAnd, b)) {
            loops = vec![IRNode::If { cond: guard, then_branch: loops, else_branch: None }];
        }
        let whole = between.below.is_empty() && between.small.is_empty();
        all.extend(loops);
        // the last ones
        if !whole {
            all.push(node.clone());
        }
        Some(all)
    }

    /// What `body`, the rounds of a loop from its counter's value on, works out the same in each round, for variables of its own: taken
    /// out of it, to be done before the loop (if it has a round). And those that are the counter and a number put where they're read.
    fn taken_out(&self, counter: &str, body: &mut Vec<IRNode>) -> Vec<IRNode> {
        let mut changed = given_in(body, &[]);
        changed.insert(counter.into());
        let mut given = HashMap::default();
        all_given(body, &mut given);
        let mut own = HashSet::default();
        for node in body.iter() {
            if let IRNode::VarDecl(locals) = node {
                own.extend(locals.iter().filter(|l| l.init.is_none()).map(|l| l.name.clone()));
            }
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i < body.len() {
            let found = match &body[i] {
                IRNode::Assign { name, value } if self.ints.contains(name) && self.settled.contains(name) && own.contains(name) && given.get(name).map(Vec::len) == Some(1) => {
                    let same = |v: &str| self.ints.contains(v) && !changed.contains(v);
                    let at = Asked { edges: self, counter, limit: value, changed: HashSet::default(), start: None };
                    if is_int(value, &same) || is_remainder(value, &same) {
                        Some((name.clone(), None))
                    } else {
                        at.counter_and(value).map(|_| (name.clone(), Some(value.clone())))
                    }
                }
                _ => None,
            };
            let Some((name, value)) = found else {
                i += 1;
                continue;
            };
            let node = body.remove(i);
            for node in body.iter_mut() {
                if let IRNode::VarDecl(locals) = node {
                    if value.is_none() {
                        out.extend(locals.iter().filter(|l| l.name == name).map(|l| IRNode::VarDecl(vec![l.clone()])));
                    }
                    locals.retain(|l| l.name != name);
                }
            }
            match value {
                None => {
                    changed.remove(&name);
                    out.push(node);
                }
                Some(value) => super::cells::exprs_mut(&mut body[i..], &mut |e| put(e, &name, &value)),
            }
        }
        out
    }

    /// Whether `e` is an int that stays the same where the variables of `changed` change.
    fn ints_only(&self, e: &Expr, changed: &HashSet<Name>) -> bool {
        is_int(e, &|v| self.ints.contains(v) && !changed.contains(v))
    }
}

/// What the rounds of a loop change.
fn given_in(body: &[IRNode], step: &[IRNode]) -> HashSet<Name> {
    let mut given = HashMap::default();
    all_given(body, &mut given);
    all_given(step, &mut given);
    let mut changed: HashSet<Name> = given.into_keys().collect();
    declared(body, &mut changed);
    changed
}

/// Whether condition `e` is made of comparisons of what's the same all through the loop (`same`).
fn asked_once(e: &Expr, same: &dyn Fn(&Expr) -> bool) -> bool {
    match e {
        Expr::Binary { left, op: Token::AndAnd | Token::OrOr, right } => asked_once(left, same) && asked_once(right, same),
        Expr::Binary { left, op: Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual, right } => same(left) && same(right),
        Expr::Unary { op: Token::Bang, expr } => asked_once(expr, same),
        _ => false,
    }
}

/// Whether `e` is the remainder of a division (which may stop the program) of ints that are (`int`).
fn is_remainder(e: &Expr, int: &dyn Fn(&str) -> bool) -> bool {
    match e {
        Expr::At { expr, .. } => is_remainder(expr, int),
        Expr::Binary { left, op: Token::Percent, right } => is_int(left, int) && is_int(right, int),
        _ => false,
    }
}

/// `e` with variable `name` written out as `value`.
fn put(e: &mut Expr, name: &str, value: &Expr) {
    if matches!(e, Expr::Variable(v) if v == name) {
        *e = value.clone();
        return;
    }
    children_mut(e).into_iter().for_each(|c| put(c, name, value));
}

fn has_loop(nodes: &[IRNode]) -> bool {
    nodes.iter().any(|n| match n {
        IRNode::Loop { .. } => true,
        IRNode::If { then_branch, else_branch, .. } => has_loop(then_branch) || has_loop(else_branch.as_deref().unwrap_or_default()),
        _ => false,
    })
}

/// Whether `nodes`, the body of a loop, only work out and store: nothing printed or called, and the loop isn't left.
fn plain(nodes: &[IRNode], depth: usize) -> bool {
    depth < 8
        && nodes.iter().all(|n| match n {
            IRNode::VarDecl(_) | IRNode::Assign { .. } | IRNode::Store { .. } | IRNode::Eval(_) | IRNode::Continue(0) => true,
            IRNode::Call { name, .. } => is_quiet(name),
            IRNode::If { then_branch, else_branch, .. } => plain(then_branch, depth + 1) && plain(else_branch.as_deref().unwrap_or_default(), depth + 1),
            _ => false,
        })
}

/// Whether a round of `nodes` may go on to the next before its end.
fn goes_on(nodes: &[IRNode], depth: usize) -> bool {
    nodes.iter().any(|n| match n {
        IRNode::Continue(_) => true,
        IRNode::If { then_branch, else_branch, .. } => goes_on(then_branch, depth + 1) || goes_on(else_branch.as_deref().unwrap_or_default(), depth + 1),
        _ => false,
    })
}

impl Asked<'_> {
    /// `nodes` with the answers there are between the edges put in.
    fn answered(&mut self, nodes: &mut Vec<IRNode>, between: &mut Between) {
        let mut i = 0;
        while i < nodes.len() {
            match &mut nodes[i] {
                IRNode::Assign { name, .. } if name == self.counter => {}
                IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => self.within(value, between),
                IRNode::Store { dst, value } => {
                    self.within(dst, between);
                    self.within(value, between);
                }
                IRNode::Call { args, .. } => args.iter_mut().for_each(|a| self.within(a, between)),
                IRNode::If { cond, then_branch, else_branch } => match self.answer(cond, between) {
                    Answer::Known(yes) => {
                        let taken = if yes { std::mem::take(then_branch) } else { else_branch.take().unwrap_or_default() };
                        // (what's after one that goes on to the next round is never reached)
                        let ends = matches!(taken.last(), Some(IRNode::Continue(0)));
                        nodes.splice(i..=i, taken);
                        if ends {
                            return;
                        }
                        continue;
                    }
                    Answer::Asked(e) => {
                        *cond = e;
                        self.answered(then_branch, between);
                        if let Some(b) = else_branch {
                            self.answered(b, between);
                        }
                    }
                },
                _ => {}
            }
            i += 1;
        }
    }

    /// `e` with the choices and remainders in it that are known between the edges put in.
    fn within(&mut self, e: &mut Expr, between: &mut Between) {
        if let Expr::Ternary { cond, then, otherwise } = e {
            match self.answer(cond, between) {
                Answer::Known(yes) => {
                    *e = if yes { (**then).clone() } else { (**otherwise).clone() };
                    self.within(e, between);
                    return;
                }
                Answer::Asked(asked) => *cond = Part::new(asked),
            }
        }
        if let Some(plain) = self.around(e, between) {
            *e = plain;
            return;
        }
        children_mut(e).into_iter().for_each(|c| self.within(c, between));
    }

    fn answer(&mut self, cond: &Expr, between: &mut Between) -> Answer {
        match cond {
            Expr::Binary { left, op: op @ (Token::AndAnd | Token::OrOr), right } => {
                // (what settles it: one that's false for `&&`, true for `||`)
                let settles = *op == Token::OrOr;
                match (self.answer(left, between), self.answer(right, between)) {
                    (Answer::Known(a), _) if a == settles => Answer::Known(a),
                    // (what's asked on the left can't stop the program, or `is_quiet` things only)
                    (Answer::Asked(a), Answer::Known(b)) if b == settles => {
                        if harmless(&a) { Answer::Known(b) } else { Answer::Asked(cond.clone()) }
                    }
                    (Answer::Known(_), other) | (other, Answer::Known(_)) => other,
                    (Answer::Asked(a), Answer::Asked(b)) => Answer::Asked(binary(a, op.clone(), b)),
                }
            }
            Expr::Unary { op: Token::Bang, expr } => match self.answer(expr, between) {
                Answer::Known(yes) => Answer::Known(!yes),
                Answer::Asked(e) => Answer::Asked(Expr::Unary { op: Token::Bang, expr: Part::new(e) }),
            },
            Expr::Binary { left, op, right } => match self.compared(left, op, right, between) {
                Some(yes) => Answer::Known(yes),
                None => {
                    let mut e = cond.clone();
                    children_mut(&mut e).into_iter().for_each(|c| self.within(c, between));
                    Answer::Asked(e)
                }
            },
            _ => {
                let mut e = cond.clone();
                self.within(&mut e, between);
                Answer::Asked(e)
            }
        }
    }

    /// The counter and a number, if `e` is that.
    fn counter_and(&self, e: &Expr) -> Option<i64> {
        let is = |e: &Expr| matches!(e, Expr::Variable(v) if v == self.counter);
        match e {
            _ if is(e) => Some(0),
            Expr::Binary { left, op: Token::Plus, right } if is(left) => number(right),
            Expr::Binary { left, op: Token::Plus, right } if is(right) => number(left),
            Expr::Binary { left, op: Token::Minus, right } if is(left) => number(right).map(|c| -c),
            _ => None,
        }
        .filter(|c| c.abs() < 1 << 20)
    }

    /// Whether `e`, which stays the same, is nearer to where the loop ends than to where it starts, as far as one can tell from how it's
    /// written: made of what the limit is made of, or a number more than half of it. (Told wrong, the loop is as quick as it was.)
    fn is_late(&self, e: &Expr) -> bool {
        let names = |e: &Expr| {
            let mut all = HashSet::default();
            fn look(edges: &Edges, e: &Expr, all: &mut HashSet<Name>) {
                match edges.origin(e) {
                    Expr::Variable(v) => {
                        all.insert(v.clone());
                    }
                    e => children(e).into_iter().for_each(|c| look(edges, c, all)),
                }
            }
            look(self.edges, e, &mut all);
            all
        };
        match (number(self.edges.origin(e)), number(self.edges.origin(self.limit))) {
            (Some(e), Some(limit)) => e * 2 >= limit,
            (Some(_), None) => false,
            (None, Some(_)) => true,
            (None, None) => names(e).intersection(&names(self.limit)).next().is_some(),
        }
    }

    /// What `left op right` is between the edges, a comparison of the counter with something that stays the same.
    fn compared(&self, left: &Expr, op: &Token, right: &Expr, between: &mut Between) -> Option<bool> {
        let (by, e, op) = match (self.counter_and(left), self.counter_and(right)) {
            (Some(by), None) => (by, right, op.clone()),
            (None, Some(by)) => (
                by,
                left,
                match op {
                    Token::Less => Token::Greater,
                    Token::LessEqual => Token::GreaterEqual,
                    Token::Greater => Token::Less,
                    Token::GreaterEqual => Token::LessEqual,
                    other => other.clone(),
                },
            ),
            _ => return None,
        };
        if !matches!(op, Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual) || !self.edges.ints_only(e, &self.changed) {
            return None;
        }
        if self.is_late(e) {
            // (counter + by < e, neither having gone round)
            if by < 0 {
                return None;
            }
            between.below.push((e.clone(), by));
            return Some(matches!(op, Token::Less | Token::LessEqual | Token::BangEqual));
        }
        // counter + by > e, or no less than a number (one on at most: the counter is below its limit, an int)
        if let Some(c) = number(self.edges.origin(e)) {
            let above = c - by - i64::from(matches!(op, Token::Less | Token::GreaterEqual));
            if by > 1 || i32::try_from(above).is_err() {
                return None;
            }
            if self.start.is_none_or(|start| start <= above) {
                between.above.push(int(above));
            }
        } else if by == 0 {
            between.above.push(e.clone());
        } else {
            return None;
        }
        Some(matches!(op, Token::Greater | Token::GreaterEqual | Token::BangEqual))
    }

    /// `(i + 1) % n`, `(i - 1 + n) % n` between the edges: `i + 1`, `i - 1`.
    fn around(&self, e: &Expr, between: &mut Between) -> Option<Expr> {
        let Expr::Binary { left, op: Token::Percent, right: by } = (if let Expr::At { expr, .. } = e { &**expr } else { e }) else { return None };
        if !self.edges.ints_only(by, &self.changed) || !self.is_late(by) || !mentions(left, self.counter) {
            return None;
        }
        // the sum: the counter once, what it's divided by once at most, and a number
        fn sum(e: &Expr, less: bool, counter: &str, by: &str, found: &mut (i64, i64, i64)) -> bool {
            if let Some(c) = number(e) {
                found.2 += if less { -c } else { c };
                return true;
            }
            if matches!(e, Expr::Variable(v) if v == counter) {
                found.0 += if less { 5 } else { 1 };
                return true;
            }
            if format!("{e:?}") == by {
                found.1 += if less { 5 } else { 1 };
                return true;
            }
            match e {
                Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => sum(left, less, counter, by, found) && sum(right, less != (*op == Token::Minus), counter, by, found),
                _ => false,
            }
        }
        let mut found = (0, 0, 0);
        if !sum(left, false, self.counter, &format!("{by:?}"), &mut found) || found.0 != 1 || found.1 > 1 || found.2.abs() >= 1 << 20 {
            return None;
        }
        let (_, whole, plus) = found;
        // (counter + plus at least 0, and below what it's divided by, which is above 0 then)
        if self.start.is_none_or(|start| start <= -plus - 1) {
            between.above.push(int(-plus - 1));
        }
        between.below.push(((**by).clone(), plus.max(0)));
        if whole == 1 {
            between.small.push((**by).clone());
        }
        let at = variable(self.counter);
        Some(match plus {
            0 => at,
            1.. => binary(at, Token::Plus, int(plus)),
            _ => binary(at, Token::Minus, int(-plus)),
        })
    }
}

fn mentions(e: &Expr, name: &str) -> bool {
    matches!(e, Expr::Variable(v) if v == name) || children(e).into_iter().any(|c| mentions(c, name))
}

/// Whether working out `e` can't stop the program nor change anything.
fn harmless(e: &Expr) -> bool {
    match e {
        Expr::Literal(_) | Expr::Variable(_) => true,
        Expr::Binary { left, op, right } => !matches!(op, Token::Slash | Token::IntDiv | Token::Percent) && harmless(left) && harmless(right),
        Expr::Unary { op: Token::Minus | Token::Bang | Token::Tilde, expr } | Expr::Cast { expr, .. } => harmless(expr),
        _ => false,
    }
}
