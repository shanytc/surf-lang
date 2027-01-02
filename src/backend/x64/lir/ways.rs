//! Tests whose result is known on the way to them, by which way that is.
//!
//! C's `goto`s come here as a number that says where to go on, set before a jump to where it's tested against one number after
//! another (see `c::jumps`); so does an `ok` or a `state` a program sets and then asks. What the number may be is worked out
//! for each way through the function, and a way to a test that's known to end one way goes on to where that leads:
//!
//! ```text
//!     next = 26; goto tests;                      goto L26;
//! tests:                                 ->
//!     if (next <= 1) { L1: ... }                  L1: ... goto L2;
//!     if (next <= 2) { L2: ... }                  L2: ...
//! ```
//!
//! (`thread` and `known_tests` do so for a few tests right after the number is set. SQLite's interpreter had 26 of them one after
//! another, run for each instruction of its programs: as long as the instructions themselves took.)
use super::tables::{Range, parted, test};
use super::*;

/// How often what a number may be at the start of a block is made wider before it's taken for anything.
const WIDER: u32 = 24;

/// The numbers from the least to the greatest of `ranges`.
fn hull(ranges: &[Range]) -> Option<Range> {
    ranges.iter().copied().reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

/// What `v` may be where `term` goes to if its test holds and if it doesn't (None: it never goes there), `range` before it.
fn after(block: &Block, v: V, range: Range) -> [Option<Range>; 2] {
    match test(block).filter(|t| t.0 == v).and_then(|(_, _, cc, k, ..)| parted(range, cc, k)) {
        Some((holds, not)) => [hull(&holds), hull(&not)],
        None => [Some(range); 2],
    }
}

/// See above. Returns whether anything changed.
pub(super) fn known_ways(f: &mut Func) -> bool {
    // (the ints that are only ever given numbers, and are tested against one)
    let mut state = vec![None; f.wide.len()];
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            match ins {
                Ins::Mov { dst, src: Op::I(_) } => _ = state[*dst].get_or_insert(true),
                _ => ins.defs().iter().for_each(|d| state[*d] = Some(false)),
            }
        }
    }
    let mut tested: Vec<V> = f.order.iter().filter(|b| f.blocks[**b].ins.is_empty()).filter_map(|b| test(&f.blocks[*b])).map(|t| t.0).collect();
    tested.sort_unstable();
    tested.dedup();
    tested.retain(|v| state[*v] == Some(true) && !f.float[*v]);
    let mut changed = false;
    for v in tested {
        changed |= ways_of(f, v);
    }
    changed
}

/// The ways to tests of `v`, which is only ever given numbers.
fn ways_of(f: &mut Func, v: V) -> bool {
    let all: Range = if f.wide[v] { (i64::MIN, i64::MAX) } else { (i64::from(i32::MIN), i64::from(i32::MAX)) };
    let given: Vec<Option<i64>> = f.blocks.iter().map(|b| b.ins.iter().rev().find_map(|ins| if let Ins::Mov { dst, src: Op::I(c) } = ins { (*dst == v).then_some(*c) } else { None })).collect();
    // what it may be as each block starts; and as it ends
    let mut into: Vec<Option<Range>> = vec![None; f.blocks.len()];
    let mut wider = vec![0u32; f.blocks.len()];
    into[f.order[0]] = Some(all);
    let ending = |into: &[Option<Range>], b: B| given[b].map(|c| (c, c)).or(into[b]);
    let mut todo = vec![f.order[0]];
    let mut waits = vec![false; f.blocks.len()];
    while let Some(b) = todo.pop() {
        waits[b] = false;
        let Some(range) = ending(&into, b) else { continue };
        let mut go = |to: B, range: Option<Range>| {
            let Some(range) = range else { return };
            let new = match into[to] {
                Some(was) => (was.0.min(range.0), was.1.max(range.1)),
                None => range,
            };
            if into[to] == Some(new) {
                return;
            }
            wider[to] += 1;
            into[to] = Some(if wider[to] > WIDER { all } else { new });
            if !std::mem::replace(&mut waits[to], true) {
                todo.push(to);
            }
        };
        match &f.blocks[b].term {
            Term::Br { yes, no, .. } => {
                let [holds, not] = after(&f.blocks[b], v, range);
                go(*yes, holds);
                go(*no, not);
            }
            term => term.targets().into_iter().for_each(|to| go(to, Some(range))),
        }
    }
    // each way to a test: on to where the tests lead
    let mut changed = false;
    for b in f.order.clone() {
        let Some(range) = ending(&into, b) else { continue };
        let ways = match &f.blocks[b].term {
            Term::Jmp(to) => [Some((*to, Some(range))), None],
            Term::Br { yes, no, .. } => {
                let [holds, not] = after(&f.blocks[b], v, range);
                [Some((*yes, holds)), Some((*no, not))]
            }
            _ => continue,
        };
        let on = ways.map(|way| {
            let (first, Some(mut range)) = way? else { return way.map(|(to, _)| to) };
            let (mut at, mut found) = (first, first);
            for _ in 0..f.blocks.len() {
                if !f.blocks[at].ins.is_empty() {
                    break;
                }
                if let Term::Jmp(to) = f.blocks[at].term {
                    at = to;
                    continue;
                }
                let Some((_, _, _, _, yes, no)) = test(&f.blocks[at]).filter(|t| t.0 == v) else { break };
                (at, range) = match after(&f.blocks[at], v, range) {
                    [Some(range), None] => (yes, range),
                    [None, Some(range)] => (no, range),
                    _ => break,
                };
                found = at;
            }
            Some(found)
        });
        match &mut f.blocks[b].term {
            Term::Jmp(to) => {
                let new = on[0].expect("a way");
                changed |= std::mem::replace(to, new) != new;
            }
            Term::Br { yes, no, .. } => {
                for (to, new) in [yes, no].into_iter().zip(on) {
                    let new = new.expect("a way");
                    changed |= std::mem::replace(to, new) != new;
                }
            }
            _ => {}
        }
    }
    changed
}

/// The loops of a function whose ways were changed, known again: what starts each, one around others before them, and how much
/// what's in each block counts.
pub(super) fn loops_again(f: &mut Func) {
    let (heads, deep) = loops(f);
    for (b, depth) in deep {
        // (one that a call that doesn't return ends counts least: see `Lower`)
        let weight = 8u64.pow(depth.min(4));
        if !matches!(f.blocks[b].term, Term::Never) && f.blocks[b].weight != weight {
            f.blocks[b].weight = weight;
        }
    }
    f.heads = heads;
}

/// What starts each loop of `f`, one around others before them, and how many loops each block is in.
pub(super) fn loops(f: &Func) -> (Vec<B>, Vec<(B, u32)>) {
    // the blocks in an order where each comes before what it leads to, but for the ways back
    let mut after: Vec<B> = Vec::with_capacity(f.order.len());
    let mut seen = vec![false; f.blocks.len()];
    let ways_from = |b: B| f.blocks[b].term.targets().into_iter().collect::<Vec<B>>();
    let mut path = vec![(f.order[0], ways_from(f.order[0]))];
    seen[f.order[0]] = true;
    while let Some((b, ways)) = path.last_mut() {
        match ways.pop() {
            Some(to) => {
                if !std::mem::replace(&mut seen[to], true) {
                    path.push((to, ways_from(to)));
                }
            }
            None => {
                after.push(*b);
                path.pop();
            }
        }
    }
    after.reverse();
    let mut place = vec![usize::MAX; f.blocks.len()];
    after.iter().enumerate().for_each(|(i, b)| place[*b] = i);
    let mut before: Vec<Vec<usize>> = vec![Vec::new(); after.len()];
    for (i, b) in after.iter().enumerate() {
        for to in f.blocks[*b].term.targets() {
            before[place[to]].push(i);
        }
    }
    // the last block all ways to each go through (Cooper, Harvey and Kennedy)
    let mut over = vec![usize::MAX; after.len()];
    over[0] = 0;
    loop {
        let mut changed = false;
        for i in 1..after.len() {
            let mut one = usize::MAX;
            for &p in before[i].iter().filter(|p| over[**p] != usize::MAX) {
                let (mut a, mut b) = (p, one);
                if b == usize::MAX {
                    one = a;
                    continue;
                }
                while a != b {
                    if a > b { a = over[a] } else { b = over[b] }
                }
                one = a;
            }
            changed |= std::mem::replace(&mut over[i], one) != one;
        }
        if !changed {
            break;
        }
    }
    let within = |mut b: usize, a: usize| {
        while b > a {
            b = over[b];
        }
        a == b
    };
    // each loop: what's on a way back to its first block
    let mut depth = vec![0u32; after.len()];
    let mut heads = Vec::new();
    for i in 0..after.len() {
        let mut todo: Vec<usize> = before[i].iter().copied().filter(|p| within(*p, i)).collect();
        if todo.is_empty() {
            continue;
        }
        heads.push(after[i]);
        let mut inside = NumberSet::from_iter([i]);
        while let Some(b) = todo.pop() {
            if inside.insert(b) {
                todo.extend(before[b].iter().copied());
            }
        }
        inside.iter().for_each(|b| depth[*b] += 1);
    }
    (heads, after.into_iter().zip(depth).collect())
}
