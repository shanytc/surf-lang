//! Records gone through one after another, `orders[i].price` with an `i` that goes up by one.
//!
//! Where the record is, `i * 72`, is a number that's moved by 72 with each round, not worked out anew (`products`); `walks` then
//! makes one pointer of it and the address of them all.
//!
//! And a sum of what a test picks, `if (orders[i].status == s) total += orders[i].price * orders[i].quantity;`, needs no jump
//! (see `walks::sums_without_jumps`), though the program doesn't read a price where the test says no: in memory it's between the
//! status of the record before and that of this one, both of which are read in every round. Those are less than a page apart, so
//! what's between them is in the page of one or the other, and there's always something there to read. Only the first round has
//! none before it: that's done as it was written, before the loop (`first_round`).
use super::*;

/// The most bytes from one end to the other of what's read in two rounds: a page.
const PAGE: i64 = 4096;

/// A loop of more instructions than this has other uses for its registers.
const LARGE: usize = 200;

/// Products of a loop's counter and a number as numbers that move with it. Returns whether there were any.
pub(super) fn products(f: &mut Func) -> bool {
    // (one that an address's own scale, or a `lea`, doesn't make)
    let of_note = |ins: &Ins| matches!(ins, Ins::Bin { op: BinOp::Mul, wide: true, b: Op::I(c), .. } if *c > 9);
    let (mut any, mut looked_at) = (false, 0);
    for head in f.heads.clone().into_iter().rev() {
        if looked_at != f.blocks.since() {
            if !some(f, of_note) {
                return any;
            }
            looked_at = f.blocks.since();
        }
        if !f.order.contains(&head) || head == f.order[0] {
            continue;
        }
        let (body, outside) = walks::loop_at(f, head);
        if outside.is_empty() || body.iter().map(|b| f.blocks[*b].ins.len()).sum::<usize>() > LARGE || !body.iter().any(|b| f.blocks[*b].ins.iter().any(of_note)) {
            continue;
        }
        let counted = counts(f);
        let (_, writes) = &*counted;
        let mut defs: ByNumber<Vec<(B, usize)>> = Default::default();
        for &b in &body {
            for (k, ins) in f.blocks[b].ins.iter().enumerate() {
                ins.defs().into_iter().for_each(|d| defs.entry(d).or_default().push((b, k)));
            }
        }
        // the counter a value is, made longer or not, and by how much it's moved and where
        let counter = |mut d: V| {
            for _ in 0..2 {
                let [(b, k)] = defs.get(&d)?[..] else { return None };
                match f.blocks[b].ins[k] {
                    Ins::Ext { src, .. } | Ins::Range { src, checked: false, .. } if writes[d] == 1 => d = src,
                    Ins::Bin { op: op @ (BinOp::Add | BinOp::Sub), dst, a, b: Op::I(by), .. } if dst == a => return Some((d, (b, k), if op == BinOp::Add { by } else { -by })),
                    _ => return None,
                }
            }
            None
        };
        let mut found: Vec<((B, usize), V, V, i64, (B, usize), i64)> = Vec::new();
        for &b in &body {
            for (k, ins) in f.blocks[b].ins.iter().enumerate() {
                if let Ins::Bin { op: BinOp::Mul, wide: true, dst, a, b: Op::I(c) } = *ins
                    && of_note(ins)
                    && writes[dst] == 1
                    && let Some((v, at, by)) = counter(a)
                    && let Some(step) = by.checked_mul(c).filter(|step| fits(*step))
                {
                    found.push(((b, k), dst, v, c, at, step));
                }
            }
        }
        found.sort();
        let mut before: Vec<Ins> = Vec::new();
        // (the counter and the number: what moves with them, and where)
        let mut made: Vec<(V, i64, V, (B, usize), i64)> = Vec::new();
        for ((b, k), dst, v, c, at, step) in found {
            let moving = match made.iter().find(|m| (m.0, m.1) == (v, c)) {
                Some(m) => m.2,
                None => {
                    let moving = f.fresh(true, false);
                    before.push(if f.wide[v] { Ins::Mov { dst: moving, src: Op::R(v) } } else { Ins::Ext { dst: moving, src: v } });
                    before.push(Ins::Bin { op: BinOp::Mul, wide: true, dst: moving, a: moving, b: Op::I(c) });
                    made.push((v, c, moving, at, step));
                    moving
                }
            };
            f.blocks[b].ins[k] = Ins::Mov { dst, src: Op::R(moving) };
            // (it's read itself, if nothing reads the product once it has moved)
            let (ub, uk) = at;
            let reads = |ins: &[Ins]| ins.iter().any(|ins| ins.reads(dst));
            let last = f.blocks[ub].term.targets().iter().all(|to| *to == head || !body.contains(to));
            let outside_too = f.order.iter().any(|x| !body.contains(x) && (reads(&f.blocks[*x].ins) || f.blocks[*x].term.reads(dst)));
            if last && !outside_too && !reads(&f.blocks[ub].ins[uk..]) && !f.blocks[ub].term.reads(dst) {
                for &x in &body {
                    for ins in &mut f.blocks[x].ins {
                        ins.uses_mut().into_iter().filter(|u| **u == dst).for_each(|u| *u = moving);
                    }
                    f.blocks[x].term.uses_mut().into_iter().filter(|u| **u == dst).for_each(|u| *u = moving);
                }
            }
        }
        if made.is_empty() {
            continue;
        }
        // (each moved right after its counter; the later in a block first, so the places before it stay)
        made.sort_by_key(|m| std::cmp::Reverse(m.3));
        for (_, _, moving, (b, k), step) in made {
            f.blocks[b].ins.insert(k + 1, Ins::Bin { op: BinOp::Add, wide: true, dst: moving, a: moving, b: Op::I(step) });
        }
        ahead_of(f, head, outside, before);
        any = true;
    }
    any
}

/// `ins` done before the loop at `head`, which `outside` go to.
fn ahead_of(f: &mut Func, head: B, outside: Vec<B>, ins: Vec<Ins>) {
    let ways = leads(f);
    if let [from] = outside[..]
        && matches!(f.blocks[from].term, Term::Jmp(_))
    {
        f.blocks[from].ins.extend(ins);
        leads::hold(f, &ways);
        return;
    }
    let weight = outside.iter().map(|b| f.blocks[*b].weight).max().unwrap_or(1);
    f.blocks.push(Block { ins, term: Term::Jmp(head), weight });
    let new = f.blocks.len() - 1;
    for b in outside {
        retarget(&mut f.blocks[b].term, head, new);
    }
    let place = f.order.iter().position(|b| *b == head).expect("a block that's reached");
    f.order.insert(place, new);
    leads::entered(f, &ways, head, new);
}

/// Whether what's at `wanted` (`size` bytes) can be read in every round but the first of the loop at `head` (its blocks: `body`):
/// it's between what `head` reads in the round before and in this one.
pub(super) fn is_there(f: &Func, head: B, body: &NumberSet, wanted: &Addr, size: u8) -> bool {
    let changes = |v: V| {
        let mut at = Vec::new();
        for &b in body {
            at.extend(f.blocks[b].ins.iter().enumerate().filter(|(_, ins)| ins.writes(v)).map(|(k, _)| (b, k)));
        }
        at
    };
    // (the one register of the address the loop changes, and by how much)
    let Base::Reg(base) = wanted.base else { return false };
    let (moving, at) = match (wanted.index, changes(base)) {
        (None, at) => (base, at),
        (Some((i, 1)), at) if at.is_empty() => (i, changes(i)),
        _ => return false,
    };
    let [(b, k)] = at[..] else { return false };
    let Ins::Bin { op: op @ (BinOp::Add | BinOp::Sub), wide: true, dst, a, b: Op::I(by) } = f.blocks[b].ins[k] else { return false };
    if dst != moving || a != moving || by == 0 {
        return false;
    }
    let by = if op == BinOp::Add { by } else { -by };
    // (moved once a round, no more and no less: on every way round, and in no loop inside this one)
    let goes = |from: B, to: B, without: B| {
        let mut seen = NumberSet::default();
        let mut todo: Vec<B> = f.blocks[from].term.targets().into_iter().collect();
        while let Some(x) = todo.pop() {
            if x == to {
                return true;
            }
            if x != without && body.contains(&x) && x != head && seen.insert(x) {
                todo.extend(f.blocks[x].term.targets());
            }
        }
        false
    };
    // (after the test, so what's read is still this round's)
    if b == head || goes(head, head, b) || goes(b, b, head) {
        return false;
    }
    // what's read in every round
    f.blocks[head].ins.iter().any(|ins| match ins {
        Ins::Load { addr, size: read, .. } if addr.base == wanted.base && addr.index == wanted.index => {
            let (now, before) = (addr.disp, addr.disp - by);
            let (from, to) = (now.min(before), now.max(before) + i64::from(*read));
            from <= wanted.disp && wanted.disp + i64::from(size) <= to && to - from <= PAGE
        }
        _ => false,
    })
}

/// The first round of the loop at `head` (its blocks: `body`), written out before it as it is.
pub(super) fn first_round(f: &mut Func, head: B, body: &NumberSet, outside: &[B]) {
    let blocks: Vec<B> = f.order.iter().copied().filter(|b| body.contains(b)).collect();
    let mut copies: ByNumber<B> = Default::default();
    for &b in &blocks {
        let mut block = f.blocks[b].clone();
        block.weight = (block.weight / 8).max(1);
        f.blocks.push(block);
        copies.insert(b, f.blocks.len() - 1);
    }
    for &b in &blocks {
        let copy = copies[&b];
        for to in f.blocks[copy].term.targets() {
            // (round again: that's the loop's own)
            if to != head
                && let Some(new) = copies.get(&to)
            {
                let new = *new;
                retarget(&mut f.blocks[copy].term, to, new);
            }
        }
    }
    for &b in outside {
        retarget(&mut f.blocks[b].term, head, copies[&head]);
    }
    let place = f.order.iter().position(|b| *b == head).expect("a block that's reached");
    let new: Vec<B> = blocks.iter().map(|b| copies[b]).collect();
    f.order.splice(place..place, new);
}
