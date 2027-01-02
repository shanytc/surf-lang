//! C's `goto`, and `switch`, whose cases are labels too, made loops and ifs: what the rest of the compiler knows.
//!
//! A `goto` further down goes out of a loop of one round that ends where its label is; one further up goes on with a
//! loop that starts there. A label only one `goto` goes to, with nothing falling into it, is put in that one's place.
//! One into a loop or an `if` is told where to go on by a variable, and so are the few that cross one another so
//! that no loop holds them.

use super::value::{binary, int, var};
use crate::fast::{HashMap, HashSet};
use crate::frontend::names::Name;
use crate::frontend::{Expr, IRNode, Part, Token};

/// A statement of C's.
#[derive(Debug, Clone)]
pub enum St {
    Node(IRNode),
    If(Expr, Vec<St>, Vec<St>),
    /// a loop: its number, its condition, its body, and what's done after each round
    Loop(u32, Option<Expr>, Vec<St>, Vec<St>),
    /// done once: `Break` and `Continue` of its number leave it
    Block(u32, Vec<St>),
    Break(u32),
    Continue(u32),
    Label(u32),
    Goto(u32),
}

/// Whether there's a label in `st`.
pub fn has_labels(st: &St) -> bool {
    match st {
        St::Label(_) => true,
        St::If(_, a, b) | St::Loop(_, _, a, b) => a.iter().any(has_labels) || b.iter().any(has_labels),
        St::Block(_, a) => a.iter().any(has_labels),
        _ => false,
    }
}

/// Whether what's after `st` is never come to from it. (Not so for all: a block or loop that's left by a `break` is.)
fn ends(st: &St) -> bool {
    match st {
        St::Goto(_) | St::Break(_) | St::Continue(_) | St::Node(IRNode::Return(_)) => true,
        St::If(_, a, b) => a.last().is_some_and(ends) && b.last().is_some_and(ends),
        St::Loop(id, None, a, b) => !leaves(a, *id) && !leaves(b, *id),
        St::Block(id, a) => a.last().is_some_and(ends) && !leaves(a, *id),
        _ => false,
    }
}

/// Whether something in `list` leaves loop `id`.
fn leaves(list: &[St], id: u32) -> bool {
    list.iter().any(|st| match st {
        St::Break(to) => *to == id,
        St::If(_, a, b) | St::Loop(_, _, a, b) => leaves(a, id) || leaves(b, id),
        St::Block(of, a) => leaves(a, id) || *of == id,
        // (a block's `continue` leaves it too: known by its number)
        St::Continue(to) => *to == id && false,
        _ => false,
    })
}

struct Jumps<'i> {
    ids: &'i mut u32,
    into: Name,
    state: Name,
    used_into: bool,
    used_state: bool,
    /// how many `goto`s each label has
    counts: HashMap<u32, usize>,
}

/// `list`, a function's body, with neither labels nor `goto`s. `ids`: the next free number. Returns whether the variables
/// `into` and `state` are used.
pub fn structured(list: &mut Vec<St>, ids: &mut u32, into: Name, state: Name) -> (bool, bool) {
    let mut j = Jumps { ids, into, state, used_into: false, used_state: false, counts: HashMap::default() };
    tidied(list, &[]);
    count(list, &mut j.counts);
    let mut wrong = false;
    j.reached_from_inside(list, &mut wrong);
    if wrong {
        j.into_blocks(list);
        j.counts.clear();
        count(list, &mut j.counts);
    }
    j.list(list);
    (j.used_into, j.used_state)
}

fn count(list: &[St], counts: &mut HashMap<u32, usize>) {
    for st in list {
        match st {
            St::Goto(l) => *counts.entry(*l).or_insert(0) += 1,
            St::If(_, a, b) | St::Loop(_, _, a, b) => {
                count(a, counts);
                count(b, counts);
            }
            St::Block(_, a) => count(a, counts),
            _ => {}
        }
    }
}

/// The labels in the lists inside `st`.
fn labels_in(st: &St, found: &mut HashSet<u32>) {
    let mut list = |list: &[St]| {
        for st in list {
            if let St::Label(l) = st {
                found.insert(*l);
            }
            labels_in(st, found);
        }
    };
    match st {
        St::If(_, a, b) | St::Loop(_, _, a, b) => {
            list(a);
            list(b);
        }
        St::Block(_, a) => list(a),
        _ => {}
    }
}

/// The labels in `list`, and in the lists inside it.
fn all_labels(list: &[St]) -> HashSet<u32> {
    let mut found = HashSet::default();
    for st in list {
        if let St::Label(l) = st {
            found.insert(*l);
        }
        labels_in(st, &mut found);
    }
    found
}

/// Puts what `with` gives for each `goto` in `list` in its place.
fn replaced(list: &mut Vec<St>, loops_too: bool, with: &mut dyn FnMut(u32) -> Option<Vec<St>>) {
    let mut i = 0;
    while i < list.len() {
        match &mut list[i] {
            St::Goto(l) => {
                if let Some(new) = with(*l) {
                    let n = new.len();
                    list.splice(i..=i, new);
                    i += n;
                    continue;
                }
            }
            St::If(_, a, b) => {
                replaced(a, loops_too, with);
                replaced(b, loops_too, with);
            }
            St::Loop(_, _, a, b) if loops_too => {
                replaced(a, loops_too, with);
                replaced(b, loops_too, with);
            }
            St::Block(_, a) => replaced(a, loops_too, with),
            _ => {}
        }
        i += 1;
    }
}

impl Jumps<'_> {
    fn id(&mut self) -> u32 {
        *self.ids += 1;
        *self.ids - 1
    }

    /// How many `goto`s in `list` there are to each label; `wrong` if one of its labels has others elsewhere.
    fn reached_from_inside(&self, list: &[St], wrong: &mut bool) -> HashMap<u32, usize> {
        let mut found: HashMap<u32, usize> = HashMap::default();
        let mut both = |more: HashMap<u32, usize>| {
            if found.len() < more.len() {
                let less = std::mem::replace(&mut found, more);
                less.into_iter().for_each(|(l, n)| *found.entry(l).or_insert(0) += n);
            } else {
                more.into_iter().for_each(|(l, n)| *found.entry(l).or_insert(0) += n);
            }
        };
        for st in list {
            match st {
                St::Goto(l) => both(std::iter::once((*l, 1)).collect()),
                St::If(_, a, b) | St::Loop(_, _, a, b) => {
                    both(self.reached_from_inside(a, wrong));
                    both(self.reached_from_inside(b, wrong));
                }
                St::Block(_, a) => both(self.reached_from_inside(a, wrong)),
                _ => {}
            }
        }
        for st in list {
            if let St::Label(l) = st {
                *wrong |= found.get(l).copied().unwrap_or(0) != self.counts.get(l).copied().unwrap_or(0);
            }
        }
        found
    }

    /// Each `goto` into a loop, block or `if` of `list` goes to right before that instead, and from there on inside.
    fn into_blocks(&mut self, list: &mut Vec<St>) {
        let mut j = 0;
        while j < list.len() {
            let mut inside = HashSet::default();
            labels_in(&list[j], &mut inside);
            if inside.is_empty() {
                j += 1;
                continue;
            }
            let before = self.id();
            let into = self.into;
            let mut aimed: Vec<u32> = Vec::new();
            let mut there = St::Label(before);
            std::mem::swap(&mut there, &mut list[j]);
            replaced(list, true, &mut |l| {
                if !inside.contains(&l) {
                    return None;
                }
                if !aimed.contains(&l) {
                    aimed.push(l);
                }
                Some(vec![St::Node(IRNode::Assign { name: into, value: int(i64::from(l) + 1) }), St::Goto(before)])
            });
            // (from one side of an `if` into its other: before all of it too)
            if let St::If(_, a, b) | St::Loop(_, _, a, b) = &mut there {
                let (of_a, of_b) = (all_labels(a), all_labels(b));
                for (side, other) in [(a, of_b), (b, of_a)] {
                    replaced(side, true, &mut |l| {
                        if !other.contains(&l) {
                            return None;
                        }
                        if !aimed.contains(&l) {
                            aimed.push(l);
                        }
                        Some(vec![St::Node(IRNode::Assign { name: into, value: int(i64::from(l) + 1) }), St::Goto(before)])
                    });
                }
            }
            j = list.iter().position(|st| matches!(st, St::Label(l) if *l == before)).unwrap_or(j);
            if aimed.is_empty() {
                list[j] = there;
            } else {
                self.used_into = true;
                aimed.sort_unstable();
                let to = |which: &[u32]| {
                    let mut any: Option<Expr> = None;
                    for l in which {
                        let is = binary(var(into), Token::EqualEqual, int(i64::from(*l) + 1));
                        any = Some(match any {
                            Some(all) => binary(all, Token::OrOr, is),
                            None => is,
                        });
                    }
                    any.unwrap_or_else(|| int(0))
                };
                // (the first thing there: on to the label)
                let enter = |list: &mut Vec<St>| {
                    let has = all_labels(list);
                    let its: Vec<u32> = aimed.iter().copied().filter(|l| has.contains(l)).collect();
                    let first = its.iter().map(|l| {
                        let gone = St::Node(IRNode::Assign { name: into, value: int(0) });
                        St::If(binary(var(into), Token::EqualEqual, int(i64::from(*l) + 1)), vec![gone, St::Goto(*l)], Vec::new())
                    });
                    list.splice(0..0, first);
                    its
                };
                let or = |cond: Expr, its: &[u32]| Expr::Ternary { cond: Part::new(binary(var(into), Token::EqualEqual, int(0))), then: Part::new(cond), otherwise: Part::new(to(its)) };
                match &mut there {
                    St::If(cond, a, b) => {
                        let its = enter(a);
                        enter(b);
                        *cond = or(std::mem::replace(cond, int(0)), &its);
                    }
                    St::Loop(_, cond, a, _) => {
                        let its = enter(a);
                        if let Some(c) = cond.take() {
                            *cond = Some(or(c, &its));
                        }
                    }
                    St::Block(_, a) => {
                        enter(a);
                    }
                    _ => {}
                }
                list.insert(j + 1, there);
                j += 1;
            }
            j += 1;
        }
        for st in list {
            match st {
                St::If(_, a, b) | St::Loop(_, _, a, b) => {
                    self.into_blocks(a);
                    self.into_blocks(b);
                }
                St::Block(_, a) => self.into_blocks(a),
                _ => {}
            }
        }
    }

    /// `list` and all in it, its labels made loops and blocks.
    fn list(&mut self, list: &mut Vec<St>) {
        if list.iter().any(|st| matches!(st, St::Label(_))) {
            self.labels(list);
        }
        for st in list {
            match st {
                St::If(_, a, b) | St::Loop(_, _, a, b) => {
                    self.list(a);
                    self.list(b);
                }
                St::Block(_, a) => self.list(a),
                _ => {}
            }
        }
    }

    fn labels(&mut self, list: &mut Vec<St>) {
        // the parts between labels (those nothing goes to aren't there)
        let mut names: Vec<u32> = vec![u32::MAX];
        let mut parts: Vec<Vec<St>> = vec![Vec::new()];
        let end = self.id();
        for st in std::mem::take(list).into_iter().chain([St::Label(end)]) {
            match st {
                St::Label(l) if l == end || self.counts.contains_key(&l) => {
                    names.push(l);
                    parts.push(Vec::new());
                }
                St::Label(_) => {}
                // (never come to)
                st => {
                    if let Some(last) = parts.last_mut()
                        && !last.last().is_some_and(ends)
                    {
                        last.push(st);
                    }
                }
            }
        }
        // those only one `goto` goes to, and nothing falls into: put there (but not into a loop they aren't in)
        let mut near: HashMap<u32, usize> = HashMap::default();
        for part in &mut parts {
            replaced(part, false, &mut |l| {
                *near.entry(l).or_insert(0) += 1;
                None
            });
        }
        let mut moved: HashMap<u32, Vec<St>> = HashMap::default();
        let (all_names, all_parts) = (std::mem::take(&mut names), std::mem::take(&mut parts));
        let last = all_parts.len() - 1;
        // (whether the one before, of those that stay, ends: what's after it isn't fallen into)
        let mut ended = false;
        for (i, mut part) in all_parts.into_iter().enumerate() {
            let l = all_names[i];
            let over = part.last().is_some_and(ends);
            let alone = (1..last).contains(&i) && ended && self.counts.get(&l) == Some(&1) && near.get(&l) == Some(&1);
            if !alone {
                names.push(l);
                parts.push(part);
                ended = over;
                continue;
            }
            if !over {
                part.push(St::Goto(all_names[i + 1]));
                *self.counts.entry(all_names[i + 1]).or_insert(0) += 1;
            }
            moved.insert(l, part);
        }
        if !moved.is_empty() {
            for part in &mut parts {
                put_back(part, &mut moved);
            }
        }
        // (one that goes only to itself, or that nothing goes to any more, is gone)
        for l in moved.keys() {
            self.counts.remove(l);
        }

        // where each label is gone to from: the first part before it, and the last after
        let which: HashMap<u32, usize> = names.iter().enumerate().skip(1).map(|(i, l)| (*l, i)).collect();
        let n = parts.len();
        let (mut from, mut until) = (vec![usize::MAX; n], vec![0usize; n]);
        let mut back = vec![false; n];
        for (j, part) in parts.iter_mut().enumerate() {
            replaced(part, true, &mut |l| {
                if let Some(i) = which.get(&l) {
                    if j < *i {
                        from[*i] = from[*i].min(j);
                    } else {
                        back[*i] = true;
                        until[*i] = until[*i].max(j);
                    }
                }
                None
            });
        }
        let mut crossed = false;
        loop {
            let mut changed = false;
            for p in 0..n {
                for q in p + 1..n {
                    if back[p] && back[q] && q <= until[p] && until[p] < until[q] {
                        until[p] = until[q];
                        changed = true;
                    }
                }
            }
            for i in 0..n {
                if from[i] == usize::MAX {
                    continue;
                }
                for k in 0..n {
                    if back[k] && from[i] > k && from[i] <= until[k] && i > until[k] {
                        from[i] = k;
                        changed = true;
                    }
                    crossed |= back[k] && from[i] < k && k < i && i <= until[k];
                    // (two that go further down, and cross)
                    if from[k] != usize::MAX && from[k] < from[i] && from[i] < k && k < i {
                        from[i] = from[k];
                        changed = true;
                    }
                }
            }
            if crossed || !changed {
                break;
            }
        }
        if crossed {
            return self.by_number(list, parts, &which);
        }
        // each `goto` as what it leaves or goes on with
        let blocks: Vec<u32> = (0..n).map(|_| self.id()).collect();
        let loops: Vec<u32> = (0..n).map(|_| self.id()).collect();
        for (j, part) in parts.iter_mut().enumerate() {
            replaced(part, true, &mut |l| which.get(&l).map(|i| vec![if j < *i { St::Break(blocks[*i]) } else { St::Continue(loops[*i]) }]));
        }
        // (start, end, a loop's or not, number), those outside first
        let mut around: Vec<(usize, usize, bool, u32)> = Vec::new();
        for i in 0..n {
            if from[i] != usize::MAX {
                around.push((from[i], i, false, blocks[i]));
            }
            if back[i] {
                around.push((i, until[i] + 1, true, loops[i]));
            }
        }
        around.sort_by_key(|(start, end, is_loop, _)| (*start, usize::MAX - end, *is_loop));
        let mut parts: Vec<Option<Vec<St>>> = parts.into_iter().map(Some).collect();
        let mut next = 0;
        region(&mut parts, 0, n, &around, &mut next, list);
    }

    /// The parts of a list one after another in a loop, those before the one to go on with passed over.
    fn by_number(&mut self, list: &mut Vec<St>, parts: Vec<Vec<St>>, which: &HashMap<u32, usize>) {
        self.used_state = true;
        let (id, state) = (self.id(), self.state);
        // (what's inside may have its own: the variable is read before any of it runs, and set after)
        let set = |n: usize| St::Node(IRNode::Assign { name: state, value: int(n as i64) });
        let own = |i: usize| binary(var(state), Token::LessEqual, int(i as i64));
        let mut body = Vec::new();
        for (i, mut part) in parts.into_iter().enumerate() {
            replaced(&mut part, true, &mut |l| which.get(&l).map(|to| vec![set(*to), St::Continue(id)]));
            if part.is_empty() {
                continue;
            }
            if part.last().is_some_and(ends) {
                body.push(St::If(own(i), part, Vec::new()));
            } else {
                // (on to the next: said again, as something inside may have used the variable)
                part.push(set(i));
                body.push(St::If(own(i), part, Vec::new()));
            }
        }
        body.push(St::Break(id));
        list.push(set(0));
        list.push(St::Loop(id, None, body, Vec::new()));
    }
}

/// Puts the parts `moved` where the one `goto` to each is.
fn put_back(list: &mut Vec<St>, moved: &mut HashMap<u32, Vec<St>>) {
    let mut i = 0;
    while i < list.len() {
        match &mut list[i] {
            St::Goto(l) => {
                if let Some(mut part) = moved.remove(l) {
                    // (what's in it may be where others go)
                    put_back(&mut part, moved);
                    let n = part.len();
                    list.splice(i..=i, part);
                    i += n;
                    continue;
                }
            }
            St::If(_, a, b) => {
                put_back(a, moved);
                put_back(b, moved);
            }
            St::Block(_, a) => put_back(a, moved),
            _ => {}
        }
        i += 1;
    }
}

/// The parts from `lo` to `hi`, in the blocks and loops `around` them (`next`: the first not made yet).
fn region(parts: &mut [Option<Vec<St>>], lo: usize, hi: usize, around: &[(usize, usize, bool, u32)], next: &mut usize, out: &mut Vec<St>) {
    let mut at = lo;
    while at < hi {
        match around.get(*next) {
            Some((start, end, is_loop, id)) if *start == at => {
                *next += 1;
                let mut body = Vec::new();
                region(parts, at, *end, around, next, &mut body);
                if *is_loop {
                    if !body.last().is_some_and(ends) {
                        body.push(St::Break(*id));
                    }
                    out.push(St::Loop(*id, None, body, Vec::new()));
                } else {
                    out.push(St::Block(*id, body));
                }
                at = *end;
            }
            _ => {
                out.extend(parts[at].take().unwrap_or_default());
                at += 1;
            }
        }
    }
}

/// A way out of a list that's the same as coming to its end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    Break(u32),
    Continue(u32),
}

/// `list` without what's never come to, nor what goes where it would go by itself (`same`); blocks nothing leaves are
/// put where they are. Returns the numbers of the loops and blocks left from inside.
fn tidied(list: &mut Vec<St>, same: &[Way]) -> HashSet<u32> {
    let mut used: HashSet<u32> = HashSet::default();
    let mut out: Vec<St> = Vec::with_capacity(list.len());
    let mut all = std::mem::take(list).into_iter().peekable();
    let mut over = false;
    while let Some(st) = all.next() {
        if over && !has_labels(&st) {
            continue;
        }
        let last = all.peek().is_none();
        let here: &[Way] = if last { same } else { &[] };
        match st {
            St::Break(id) if here.contains(&Way::Break(id)) => continue,
            St::Continue(id) if here.contains(&Way::Continue(id)) => continue,
            St::Break(id) | St::Continue(id) => {
                used.insert(id);
                out.push(st);
            }
            St::If(cond, mut a, mut b) => {
                used.extend(tidied(&mut a, here));
                used.extend(tidied(&mut b, here));
                if !a.is_empty() || !b.is_empty() || super::value::calls(&cond) {
                    out.push(St::If(cond, a, b));
                }
            }
            St::Loop(id, cond, mut a, mut b) => {
                used.extend(tidied(&mut a, &[Way::Continue(id)]));
                used.extend(tidied(&mut b, &[]));
                out.push(St::Loop(id, cond, a, b));
            }
            St::Block(id, mut a) => {
                let mut inside = vec![Way::Break(id), Way::Continue(id)];
                inside.extend_from_slice(here);
                let left = tidied(&mut a, &inside);
                let needed = left.contains(&id);
                used.extend(left);
                if needed {
                    out.push(St::Block(id, a));
                } else {
                    // (its labels are this list's now)
                    out.extend(a);
                }
            }
            st => out.push(st),
        }
        over = match out.last() {
            Some(St::Label(_)) => false,
            Some(st) => ends(st),
            None => over,
        };
    }
    *list = out;
    used
}

/// A function's body as the rest of the compiler has it, and whether its end is come to.
pub fn nodes(mut list: Vec<St>) -> (Vec<IRNode>, bool) {
    tidied(&mut list, &[]);
    let falls = !list.last().is_some_and(ends);
    let mut around = Vec::new();
    (made(list, &mut around), falls)
}

fn made(list: Vec<St>, around: &mut Vec<(u32, bool)>) -> Vec<IRNode> {
    let out = |around: &[(u32, bool)], id: u32| around.iter().rev().position(|(of, _)| *of == id).expect("a loop around what leaves it");
    list.into_iter()
        .filter_map(|st| {
            Some(match st {
                St::Node(n) => n,
                St::If(cond, a, b) => {
                    let (a, b) = (made(a, around), made(b, around));
                    // (nothing to do if it's so: what's done if it isn't)
                    if a.is_empty() && !b.is_empty() {
                        IRNode::If { cond: not(cond), then_branch: b, else_branch: None }
                    } else {
                        IRNode::If { cond, then_branch: a, else_branch: if b.is_empty() { None } else { Some(b) } }
                    }
                }
                St::Loop(id, cond, a, b) => {
                    around.push((id, true));
                    let (body, step) = (made(a, around), made(b, around));
                    around.pop();
                    IRNode::Loop { cond, body, step }
                }
                St::Block(id, a) => {
                    around.push((id, false));
                    let mut body = made(a, around);
                    around.pop();
                    if !matches!(body.last(), Some(IRNode::Break(_) | IRNode::Return(_))) {
                        body.push(IRNode::Break(0));
                    }
                    IRNode::Loop { cond: None, body, step: Vec::new() }
                }
                St::Break(id) => IRNode::Break(out(around, id)),
                St::Continue(id) => {
                    let n = out(around, id);
                    // (a block has no next round)
                    if around[around.len() - 1 - n].1 { IRNode::Continue(n) } else { IRNode::Break(n) }
                }
                St::Label(_) => return None,
                // (never left out in silence: the program would do something else)
                St::Goto(_) => panic!("a `goto` this compiler can't follow"),
            })
        })
        .collect()
}

/// `cond`, the other way round.
pub fn not(cond: Expr) -> Expr {
    match cond {
        Expr::Binary { left, op: Token::EqualEqual, right } => Expr::Binary { left, op: Token::BangEqual, right },
        Expr::Binary { left, op: Token::BangEqual, right } => Expr::Binary { left, op: Token::EqualEqual, right },
        Expr::Unary { op: Token::Bang, expr } => expr.take(),
        other => Expr::Unary { op: Token::Bang, expr: Part::new(other) },
    }
}
