//! Which blocks lead to each, and which can only be come to through which others: found once for a function as it is, and
//! asked for every loop in it. (Going through all the code for each of an interpreter's hundreds of loops took a tenth of
//! the time it's made in.)

use super::kept::now;
use super::*;

#[derive(PartialEq)]
pub(super) struct Leads {
    /// the blocks, in the order of the code, and where each goes on to: how many ways, and to which
    order: Vec<B>,
    ways: Vec<B>,
    /// the blocks that lead to each, in the order of the code, one block's after another's; and where each one's start
    from: Vec<B>,
    first: Vec<u32>,
    /// the blocks as a tree, each below the last one that every way to it goes through: when each is come to as the tree is
    /// gone through from the top, counted from 1 (0: the code never comes to it), and the last one come to below it
    come: Vec<u32>,
    last: Vec<u32>,
}

pub(super) fn leads(f: &Func) -> Rc<Leads> {
    // (most of what changes a function leaves its blocks' ways on to others as they are)
    let was = f.kept.leads.borrow().clone();
    match was {
        Some((then, leads)) if then != now(f) && leads.are_still(f) => {
            *f.kept.leads.borrow_mut() = Some((now(f), leads.clone()));
            leads
        }
        _ => kept(f, |k| &k.leads, || Leads::of(f)),
    }
}

/// Only instructions of `f` were changed since `ways` were found, not where a block goes on to: they hold for it as it is now.
pub(super) fn hold(f: &Func, ways: &Rc<Leads>) {
    debug_assert!(ways.are_still(f), "internal error: a block goes on to another than it did");
    *f.kept.leads.borrow_mut() = Some((now(f), ways.clone()));
}

/// A loop is entered through a block made for it now, `f`'s last: all that went to `head` from outside (see `outside`) go to `new`,
/// and that to `head`. `ways`, what was known of `f` before that, holds for the rest: nothing's looked for again. (An interpreter's
/// hundreds of loops get one each.)
pub(super) fn entered(f: &Func, ways: &Leads, head: B, new: B) {
    let after = ways.entered(f, head, new);
    debug_assert!(after == Leads::of(f), "internal error: a loop's new first block isn't where it should be");
    *f.kept.leads.borrow_mut() = Some((now(f), Rc::new(after)));
}

/// The blocks that lead to each (`into[b]`), in the order of the code: one block's after another's.
#[derive(PartialEq)]
pub(super) struct Into {
    from: Vec<B>,
    first: Vec<u32>,
}

impl std::ops::Index<B> for Into {
    type Output = [B];
    fn index(&self, b: B) -> &[B] {
        &self.from[self.first[b] as usize..self.first[b + 1] as usize]
    }
}

pub(super) fn ways_to(f: &Func) -> Rc<Into> {
    kept(f, |k| &k.into, || {
        let n = f.blocks.len();
        // (`first[b + 1]` is where the next of `b`'s goes, till all are there: then where they end)
        let mut first = vec![0u32; n + 2];
        for &b in &f.order {
            f.blocks[b].term.each_target(|to| first[to + 2] += 1);
        }
        (1..=n).for_each(|b| first[b + 1] += first[b]);
        let mut from = vec![0; first[n + 1] as usize];
        for &b in &f.order {
            f.blocks[b].term.each_target(|to| {
                from[first[to + 1] as usize] = b;
                first[to + 1] += 1;
            });
        }
        first.pop();
        Into { from, first }
    })
}

/// How many ways each block goes on by: how often what's known at its end may be asked for, when a pass goes through the blocks
/// and takes away one for each way into the one it's at. At none, nobody asks any more.
pub(super) fn asking(f: &Func, into: &Into) -> Vec<u32> {
    let mut asking = vec![0; f.blocks.len()];
    into.from.iter().for_each(|b| asking[*b] += 1);
    asking
}

const NEVER: u32 = u32::MAX;

impl Leads {
    /// Whether the blocks of `f` still go on to each other as they did.
    fn are_still(&self, f: &Func) -> bool {
        let mut ways = self.ways.iter();
        self.come.len() == f.blocks.len()
            && self.order == **f.order
            && f.order.iter().all(|b| match &f.blocks[*b].term {
                Term::Jmp(to) => ways.next() == Some(&1) && ways.next() == Some(to),
                Term::Br { yes, no, .. } => ways.next() == Some(&2) && ways.next() == Some(yes) && ways.next() == Some(no),
                term => {
                    let to = term.targets();
                    ways.next() == Some(&to.len()) && to.iter().all(|to| ways.next() == Some(to))
                }
            })
    }

    /// See above.
    fn entered(&self, f: &Func, head: B, new: B) -> Leads {
        let (at, top) = (f.order.iter().position(|b| *b == new).expect("the new block"), self.come[head]);
        let outside = |p: B| p != head && self.around(head, p);
        // (where each goes on to: those to `head` to `new` now, and that to `head`)
        let mut ways = Vec::with_capacity(self.ways.len() + 2);
        let mut k = 0;
        for (i, &b) in self.order.iter().enumerate() {
            if i == at {
                ways.extend([1, head]);
            }
            let count = self.ways[k];
            ways.push(count);
            let to = &self.ways[k + 1..][..count];
            k += 1 + count;
            if to.contains(&head) && outside(b) {
                ways.extend(to.iter().map(|t| if *t == head { new } else { *t }));
            } else {
                ways.extend_from_slice(to);
            }
        }
        if at == self.order.len() {
            ways.extend([1, head]);
        }
        // (those that lead to `head`: `new`, by its place in the order, and those round the loop)
        let (from_head, to_head) = (self.first[head] as usize, self.first[head + 1] as usize);
        let was = &self.from[from_head..to_head];
        let mut to_new: Vec<B> = Vec::with_capacity(was.len());
        let mut round: Vec<B> = Vec::with_capacity(was.len());
        was.iter().for_each(|p| if outside(*p) { to_new.push(*p) } else { round.push(*p) });
        let before = f.order[..at].iter().filter(|b| round.contains(b)).map(|b| round.iter().filter(|p| *p == b).count()).sum::<usize>();
        round.insert(before, new);
        let less = was.len() - round.len();
        let mut from = Vec::with_capacity(self.from.len() + 1);
        from.extend_from_slice(&self.from[..from_head]);
        from.extend(round);
        from.extend_from_slice(&self.from[to_head..]);
        from.extend(to_new);
        let mut first = Vec::with_capacity(self.first.len() + 1);
        first.extend_from_slice(&self.first[..=head]);
        first.extend(self.first[head + 1..].iter().map(|first| first - less as u32));
        first.push(from.len() as u32);
        // (in the tree it's where `head` was, which is right below it)
        let mut come: Vec<u32> = Vec::with_capacity(self.come.len() + 1);
        come.extend(self.come.iter().map(|come| come + u32::from(*come >= top)));
        come.push(top);
        let mut last: Vec<u32> = Vec::with_capacity(self.last.len() + 1);
        last.extend(self.last.iter().map(|last| last + u32::from(*last >= top)));
        last.push(last[head]);
        Leads { order: f.order.to_vec(), ways, from, first, come, last }
    }

    fn of(f: &Func) -> Leads {
        let n = f.blocks.len();
        let mut ways: Vec<B> = Vec::with_capacity(3 * f.order.len());
        // (where each one's are among those, and how many)
        let mut at = vec![(0u32, 0u32); n];
        let mut first = vec![0u32; n + 1];
        for &b in &f.order {
            let to = f.blocks[b].term.targets();
            ways.push(to.len());
            at[b] = (ways.len() as u32, to.len() as u32);
            ways.extend(to.iter().copied());
            to.iter().for_each(|t| first[*t + 1] += 1);
        }
        let to = |b: B| &ways[at[b].0 as usize..][..at[b].1 as usize];
        for b in 0..n {
            first[b + 1] += first[b];
        }
        let mut next = first.clone();
        let mut from = vec![0; first[n] as usize];
        for &b in &f.order {
            for &t in to(b) {
                from[next[t] as usize] = b;
                next[t] += 1;
            }
        }
        // (each block after all that lead to it, but for the ways back)
        let start = f.order[0];
        let mut order: Vec<B> = Vec::with_capacity(f.order.len());
        let mut place = vec![NEVER; n];
        let mut stack = vec![(start, 0)];
        place[start] = 0;
        while let Some((b, k)) = stack.pop() {
            match to(b).get(k) {
                Some(&t) => {
                    stack.push((b, k + 1));
                    if place[t] == NEVER {
                        place[t] = 0;
                        stack.push((t, 0));
                    }
                }
                None => order.push(b),
            }
        }
        order.reverse();
        order.iter().enumerate().for_each(|(i, b)| place[*b] = i as u32);
        // (by their places in that order: the last block every way to each goes through)
        let mut above = vec![NEVER; order.len()];
        above[0] = 0;
        let mut again = true;
        while std::mem::take(&mut again) {
            for (i, &b) in order.iter().enumerate().skip(1) {
                let mut both = NEVER;
                for &p in &from[first[b] as usize..first[b + 1] as usize] {
                    let mut p = place[p];
                    if p == NEVER || above[p as usize] == NEVER {
                        continue;
                    }
                    if both == NEVER {
                        both = p;
                    }
                    while both != p {
                        while both > p {
                            both = above[both as usize];
                        }
                        while p > both {
                            p = above[p as usize];
                        }
                    }
                }
                if above[i] != both {
                    above[i] = both;
                    again = true;
                }
            }
        }
        // (how many are below each, and with that when each is come to)
        let mut below = vec![1u32; order.len()];
        for i in (1..order.len()).rev() {
            below[above[i] as usize] += below[i];
        }
        let (mut come, mut last) = (vec![0; n], vec![0; n]);
        let mut free = vec![0u32; order.len()];
        for (i, &b) in order.iter().enumerate() {
            let at = if i == 0 { 1 } else { free[above[i] as usize] };
            if i > 0 {
                free[above[i] as usize] += below[i];
            }
            free[i] = at + 1;
            (come[b], last[b]) = (at, at + below[i] - 1);
        }
        Leads { order: f.order.to_vec(), ways, from, first, come, last }
    }

    /// The blocks that lead to `b`.
    pub fn to(&self, b: B) -> &[B] {
        &self.from[self.first[b] as usize..self.first[b + 1] as usize]
    }

    /// Whether the code comes to `b` without going through `head`; or `b` is `head`.
    pub fn around(&self, head: B, b: B) -> bool {
        b == head || self.come[b] != 0 && !(self.come[head] != 0 && (self.come[head]..=self.last[head]).contains(&self.come[b]))
    }

    /// The blocks on a way back to `head` that can only be come to through it, itself among them: a loop's.
    pub fn body(&self, head: B) -> NumberSet {
        let mut body = NumberSet::from_iter([head]);
        let mut todo: Vec<B> = self.to(head).iter().copied().filter(|p| !self.around(head, *p)).collect();
        while let Some(b) = todo.pop() {
            if body.insert(b) {
                todo.extend(self.to(b));
            }
        }
        body
    }

    /// The blocks a loop entered through `head` is come to from.
    pub fn outside(&self, head: B) -> Vec<B> {
        self.to(head).iter().copied().filter(|p| *p != head && self.around(head, *p)).collect()
    }
}
