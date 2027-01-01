//! Blocks put after the ones that go to them.
//!
//! A block that ends in a jump, or in a test neither of whose ways comes next (`jne a` / `jmp b`), takes a jump more each time it's
//! run than it has to. Where one of those it goes to has nothing that goes on into it, that one comes next, with all that goes on
//! from it. What a program is written as says little of the order its blocks run in: C's `goto`s, a `switch` whose cases end in
//! `break`, a function put in place of its call with several ways out.
use super::*;

/// See above. What a block goes on into stays after it, and so does the function's start where it is: no jump is taken that wasn't.
pub(super) fn in_a_row(f: &mut Func) {
    let goes_on = |f: &Func, b: B, next: B| match &f.blocks[b].term {
        Term::Jmp(to) => *to == next,
        Term::Br { yes, no, .. } => *yes == next || *no == next,
        _ => false,
    };
    // the rows there are: each a block, what it goes on into, and so on
    let mut rows: Vec<Vec<B>> = Vec::new();
    for &b in &f.order {
        match rows.last_mut() {
            Some(row) if goes_on(f, row[row.len() - 1], b) => row.push(b),
            _ => rows.push(vec![b]),
        }
    }
    if rows.len() < 3 {
        return;
    }
    // (the row a block is the first of)
    let mut first: ByNumber<usize> = Default::default();
    rows.iter().enumerate().skip(1).for_each(|(i, row)| {
        first.insert(row[0], i);
    });
    // the rows' ends, those run most first
    let mut ends: Vec<usize> = (0..rows.len()).collect();
    ends.sort_by_key(|i| (std::cmp::Reverse(f.blocks[rows[*i][rows[*i].len() - 1]].weight), *i));
    // (the row each has become a part of)
    let mut part_of: Vec<usize> = (0..rows.len()).collect();
    let whole = |part_of: &[usize], mut i: usize| {
        while part_of[i] != i {
            i = part_of[i];
        }
        i
    };
    let mut changed = false;
    for i in ends {
        // (this one's end is still an end: only what comes after a row is put there, once)
        let end = rows[whole(&part_of, i)].last().copied().unwrap();
        let weight = f.blocks[end].weight;
        let own = whole(&part_of, i);
        let next = |to: B| {
            let at = *first.get(&to)?;
            // (seldom run code isn't put in the middle of a loop, but for the shorter code)
            (part_of[at] == at && at != own && (f.small || f.blocks[to].weight >= weight)).then_some((f.blocks[to].weight, at))
        };
        let found = match &f.blocks[end].term {
            Term::Jmp(to) => next(*to),
            Term::Br { yes, no, .. } => match (next(*yes), next(*no)) {
                // (that which runs more, or else the one that was nearer)
                (Some(a), Some(b)) => Some(if a.0 > b.0 || a.0 == b.0 && (a.1 < own, a.1) < (b.1 < own, b.1) { a } else { b }),
                (a, b) => a.or(b),
            },
            _ => None,
        };
        if let Some((_, at)) = found {
            let moved = std::mem::take(&mut rows[at]);
            rows[own].extend(moved);
            part_of[at] = own;
            changed = true;
        }
    }
    if changed {
        f.order.clear();
        f.order.extend(rows.into_iter().flatten());
    }
}
