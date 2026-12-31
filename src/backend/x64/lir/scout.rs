//! A loop that looks a key up in a big map or set each round, its places asked for ahead of time.
//!
//! ```text
//! for i in 0..n { x ^= x << 13; x ^= x >> 7; x ^= x << 17; m[x % many] += 1; }
//! ```
//!
//! Where a key's entry is takes two reads that no processor foresees, one after the other: of the map's index, by the
//! key's hash, and of the entry the index says. Once those are bigger than the caches, each waits for memory, and only as
//! many wait at once as rounds fit in what a processor looks ahead: a few. But what the keys to come are is often worked
//! out from numbers the loop keeps in registers alone (a counter, a random number's state). So a second copy of those
//! numbers goes `AHEAD` rounds before the loop's own, the scout: each round it takes one step, asks for the index's place
//! of that round's key, and for the entry of the key half as far on, whose place in the index is there by then.
//!
//! It's nothing a program can tell but by the time it takes: the scout has registers of its own, only works out numbers
//! (nothing that can fail), asks for memory in a way that fails for no address (`prefetch`), and what it reads is a place
//! of the index, as many as the map says it has. The maps' own code says where all of that is (`Ins::Soon`, from
//! `strings.sf`'s `__sf_soon`).
//!
//! Where the caches have what's looked up, it would only cost. So there's nothing but a comparison while the map is small;
//! a loop counts its first `BEGUN` rounds of a big one; and then it's noted for `WATCHED` rounds which places of the index
//! are looked at, a bit for each of `PLACES`: if they aren't mostly new ones, but the same again and again (the few keys that most of
//! what's counted are), that loop is left as it is.

use super::*;

/// How many rounds the scout is ahead, and how many of its hashes it keeps: those of the nearer half.
const AHEAD: i64 = 32;
const KEPT: i64 = 16;
/// The index's fewest places, less 1, for which it's worth it: the nearest caches have a smaller one's.
const BIG: i64 = 0x3FFFF;
/// How many rounds a loop does on a big map before it's watched, and how many it's watched for: that and setting off take as long
/// as a few hundred, for nothing if the loop ends soon.
const BEGUN: i64 = 16384;
const WATCHED: i64 = 1024;
/// The places told apart, and how many of those looked at must be new for it to be worth it (of a million keys as likely as
/// each other, 962 are; of a thousand, 617).
const PLACES: i64 = 8 * WATCHED;
const NEW: i64 = 680;
/// The most instructions worth doing again each round.
const MOST: usize = 28;

struct Way {
    /// what a round does to the numbers it keeps, from one mark to the next, as far as the hash needs it
    step: Vec<Ins>,
    /// those numbers' registers
    kept: Vec<V>,
}

/// Makes the scouts of `f`'s loops, if `wanted`, and takes the marks out.
pub(super) fn scout(f: &mut Func, wanted: bool) {
    let mut marks: Vec<B> = f.order.iter().copied().filter(|b| f.blocks[*b].ins.iter().any(|x| matches!(x, Ins::Soon { .. }))).collect();
    if marks.is_empty() {
        return;
    }
    let mut scouted: NumberSet = Default::default();
    // (the ring and the bits seen, in the frame, the same for all of them: were one in a loop inside another's, what they'd
    // read there would be the other's, which is a hash and a bit as good as any)
    let mut places: Option<(usize, usize)> = None;
    while let Some(b) = marks.pop() {
        while let Some(at) = f.blocks[b].ins.iter().position(|x| matches!(x, Ins::Soon { .. })) {
            let mark = f.blocks[b].ins.remove(at);
            if !wanted || f.small || f.cold {
                continue;
            }
            // (the innermost loop it's in: one scout for each)
            let preds = own::preds(f);
            let inner = f.heads.clone().into_iter().rev().filter_map(|h| Some((h, own::loop_at(f, h, &preds)?))).filter(|(_, l)| l.body.contains(&b)).min_by_key(|(_, l)| l.body.len());
            let Some((head, around)) = inner else { continue };
            if scouted.contains(&head) {
                continue;
            }
            if let Some(way) = way(f, head, &around.body, b, at, &mark) {
                scouted.insert(head);
                let places = *places.get_or_insert_with(|| {
                    f.slots.extend([4 * KEPT, PLACES / 8]);
                    (f.slots.len() - 2, f.slots.len() - 1)
                });
                let rest = send(f, head, &around.outside, b, at, mark, way, places);
                // (the marks after this one are in the block that has the rest now)
                if f.blocks[rest].ins.iter().any(|x| matches!(x, Ins::Soon { .. })) {
                    marks.push(rest);
                }
            }
        }
    }
}

/// The blocks of the loop that each round goes through exactly once, in the order it does.
fn each_round(f: &Func, head: B, body: &NumberSet) -> Vec<B> {
    // (the blocks reached from `from`, in the loop, without going through `but` or to the next round)
    let reached = |from: B, but: B| {
        let mut seen: NumberSet = Default::default();
        let mut round = false;
        let mut todo = vec![from];
        while let Some(b) = todo.pop() {
            for to in f.blocks[b].term.targets() {
                if to == head {
                    round = true;
                } else if to != but && body.contains(&to) && seen.insert(to) {
                    todo.push(to);
                }
            }
        }
        (seen, round)
    };
    let mut found: Vec<(usize, B)> = Vec::new();
    for &b in body {
        // (every way round goes through it, and none comes back to it before the next round)
        let after = reached(b, usize::MAX).0;
        if (b == head || !reached(head, b).1) && !after.contains(&b) {
            found.push((after.len(), b));
        }
    }
    // (the more can come after one, the earlier it is)
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(_, b)| b).collect()
}

/// How the hash of the mark that was at `at` in block `b` comes from what the loop keeps in registers from round to round,
/// if it comes from nothing else.
fn way(f: &Func, head: B, body: &NumberSet, b: B, at: usize, mark: &Ins) -> Option<Way> {
    let Ins::Soon { hash, .. } = *mark else { return None };
    let blocks = each_round(f, head, body);
    let here = blocks.iter().position(|x| *x == b)?;
    // a round from the mark to the next time it's there
    let mut round: Vec<&Ins> = f.blocks[b].ins[at..].iter().collect();
    for x in blocks[here + 1..].iter().chain(&blocks[..here]) {
        round.extend(&f.blocks[*x].ins);
    }
    round.extend(&f.blocks[b].ins[..at]);
    let mut writes: ByNumber<usize> = Default::default();
    for x in body {
        for ins in &f.blocks[*x].ins {
            ins.defs().into_iter().for_each(|d| *writes.entry(d).or_default() += 1);
        }
    }
    let mut kept: Vec<V> = Vec::new();
    loop {
        let mut needed: NumberSet = kept.iter().copied().chain([hash]).collect();
        let mut step: Vec<usize> = Vec::new();
        for (i, ins) in round.iter().enumerate().rev() {
            let defs = ins.defs();
            if !defs.iter().any(|d| needed.contains(d)) {
                continue;
            }
            if defs.len() != 1 || !ins.pure() || ins.addrs().any(|a| !matches!(a.base, Base::Reg(_))) || f.float[defs[0]] || step.len() == MOST {
                return None;
            }
            // (a loop's round writes it nowhere else)
            if round.iter().filter(|x| x.writes(defs[0])).count() != writes[&defs[0]] {
                return None;
            }
            needed.remove(&defs[0]);
            ins.each_use(|u| {
                needed.insert(u);
            });
            step.push(i);
        }
        // (what's needed at the round's start, and written in it: kept from the round before)
        let from: Vec<V> = needed.into_iter().filter(|v| writes.contains_key(v)).collect();
        if from.iter().any(|v| f.float[*v] || !round.iter().any(|x| x.writes(*v))) {
            return None;
        }
        let known = kept.len();
        for v in from {
            if !kept.contains(&v) {
                kept.push(v);
            }
        }
        if kept.len() == known {
            if kept.is_empty() || kept.len() > 3 {
                return None;
            }
            kept.sort_unstable();
            step.reverse();
            return Some(Way { step: step.into_iter().map(|i| round[i].clone()).collect(), kept });
        }
    }
}

/// Puts the scout in at the mark (that was at `at` in block `b`). The block that has what comes after it.
#[allow(clippy::too_many_arguments)]
fn send(f: &mut Func, head: B, outside: &[B], b: B, at: usize, mark: Ins, way: Way, (ring, seen): (usize, usize)) -> B {
    let Ins::Soon { slots, mask, hash, items, size } = mark else { unreachable!() };
    let weight = f.blocks[b].weight;
    // (what's short of registers goes to the frame here first: a round that waits for memory doesn't notice, one in a loop
    // whose map is small does)
    let less = (weight / 16).max(1);
    let (count, new) = (f.fresh(false, false), f.fresh(false, false));
    let own: Vec<(V, V)> = way.kept.iter().map(|v| (*v, f.fresh(f.wide[*v], false))).collect();
    // one step of the scout: the instructions, and the hash's register after it
    let step = |f: &mut Func| {
        let mut names: ByNumber<V> = own.iter().copied().collect();
        let mut ins = Vec::new();
        for one in &way.step {
            let mut one = one.clone();
            one.uses_mut().into_iter().for_each(|u| *u = names.get(u).copied().unwrap_or(*u));
            for d in one.defs_mut() {
                let new = f.fresh(f.wide[*d], false);
                names.insert(*d, new);
                *d = new;
            }
            ins.push(one);
        }
        let found = names[&hash];
        ins.extend(own.iter().map(|(v, mine)| Ins::Mov { dst: *mine, src: Op::R(names[v]) }));
        (ins, found)
    };
    // the hash of a round to come kept in the ring, at the count's place there
    let place = |f: &mut Func, ins: &mut Vec<Ins>, count: V| {
        let (low, wide) = (f.fresh(false, false), f.fresh(true, false));
        ins.push(Ins::Bin { op: BinOp::And, wide: false, dst: low, a: count, b: Op::I(KEPT - 1) });
        ins.push(Ins::Ext { dst: wide, src: low });
        Addr { base: Base::Slot(ring), index: Some((wide, 4)), disp: 0 }
    };
    let first = f.blocks.len();
    let (tick, on, early, clear, watch, decide) = (first + 1, first + 2, first + 3, first + 4, first + 5, first + 6);
    let (never, begin, ahead, ask, rest) = (first + 7, first + 8, first + 9, first + 10, first + 11);
    let seldom = (weight / 64).max(1);
    let when = |cc: Cc, a: V, b: i64, yes: B, no: B| Term::Br { cc, wide: false, cmp: Cmp::Regs(a, Op::I(b)), yes, no };
    // before the loop: it hasn't begun
    let from = |n: i64| vec![Ins::Mov { dst: count, src: Op::I(n) }];
    f.blocks.push(Block { ins: from(-BEGUN), term: Term::Jmp(head), weight: (weight / 8).max(1) });
    // one round more of a big map
    let one_more = vec![Ins::Bin { op: BinOp::Add, wide: false, dst: count, a: count, b: Op::I(1) }];
    f.blocks.push(Block { ins: one_more, term: when(Cc::G, count, 0, on, rest), weight: less });
    // the rounds watched, then those the scout is ahead of
    f.blocks.push(Block { ins: vec![], term: when(Cc::G, count, WATCHED, ask, early), weight: less });
    f.blocks.push(Block { ins: vec![], term: when(Cc::E, count, 1, clear, watch), weight: seldom });
    let bits = f.fresh(true, false);
    let clean = vec![Ins::Lea { dst: bits, addr: Addr::slot(seen) }, Ins::Fill { to: bits, from: None, bytes: PLACES / 8, byte: 0 }, Ins::Mov { dst: new, src: Op::I(0) }];
    f.blocks.push(Block { ins: clean, term: Term::Jmp(watch), weight: seldom });
    // (the bit of the hash's place: new if it wasn't 1 yet)
    let [place_of, byte, bit, was, one, mask_of, now, is_new] = [(); 8].map(|()| f.fresh(false, false));
    let byte_at = f.fresh(true, false);
    let addr = Addr { base: Base::Slot(seen), index: Some((byte_at, 1)), disp: 0 };
    let note = vec![
        Ins::Bin { op: BinOp::And, wide: false, dst: place_of, a: hash, b: Op::I(PLACES - 1) },
        Ins::ShiftZeros { wide: false, dst: byte, a: place_of, count: Op::I(3) },
        Ins::Ext { dst: byte_at, src: byte },
        Ins::Bin { op: BinOp::And, wide: false, dst: bit, a: place_of, b: Op::I(7) },
        Ins::Load { dst: was, addr: addr.clone(), size: 1, signed: false },
        Ins::Mov { dst: one, src: Op::I(1) },
        Ins::Shift { left: true, wide: false, dst: mask_of, a: one, count: Op::R(bit) },
        Ins::Bin { op: BinOp::Or, wide: false, dst: now, a: was, b: Op::R(mask_of) },
        Ins::Store { addr, src: Op::R(now), size: 1 },
        Ins::Set { cc: Cc::Ne, wide: false, dst: is_new, cmp: Cmp::Regs(now, Op::R(was)) },
        Ins::Bin { op: BinOp::Add, wide: false, dst: new, a: new, b: Op::R(is_new) },
    ];
    f.blocks.push(Block { ins: note, term: when(Cc::E, count, WATCHED, decide, rest), weight: seldom });
    // the last of them: the scout sets off, from where the loop is, or never does in this one
    f.blocks.push(Block { ins: vec![], term: when(Cc::L, new, NEW, never, begin), weight: seldom });
    f.blocks.push(Block { ins: from(i64::from(i32::MIN)), term: Term::Jmp(rest), weight: seldom });
    let done = f.fresh(false, false);
    let mut start: Vec<Ins> = own.iter().map(|(v, mine)| Ins::Mov { dst: *mine, src: Op::R(*v) }).collect();
    start.push(Ins::Mov { dst: done, src: Op::I(1) });
    f.blocks.push(Block { ins: start, term: Term::Jmp(ahead), weight: seldom });
    let (mut ins, found) = step(f);
    let addr = place(f, &mut ins, done);
    ins.push(Ins::Store { addr, src: Op::R(found), size: 4 });
    ins.push(Ins::Bin { op: BinOp::Add, wide: false, dst: done, a: done, b: Op::I(1) });
    f.blocks.push(Block { ins, term: Term::Br { cc: Cc::Le, wide: false, cmp: Cmp::Regs(done, Op::I(AHEAD)), yes: ahead, no: rest }, weight: seldom });
    // each round after: a step, the index's place for it, and the entry of the hash kept half the way ago
    let (mut ins, found) = step(f);
    let slot = |f: &mut Func, ins: &mut Vec<Ins>, hash: V| {
        let (low, wide) = (f.fresh(false, false), f.fresh(true, false));
        ins.push(Ins::Bin { op: BinOp::And, wide: false, dst: low, a: hash, b: Op::R(mask) });
        ins.push(Ins::Ext { dst: wide, src: low });
        Addr { base: Base::Reg(slots), index: Some((wide, 4)), disp: 0 }
    };
    let addr = slot(f, &mut ins, found);
    ins.push(Ins::Prefetch { addr });
    let kept = place(f, &mut ins, count);
    let (nearer, entry) = (f.fresh(false, false), f.fresh(false, false));
    ins.push(Ins::Load { dst: nearer, addr: kept.clone(), size: 4, signed: true });
    ins.push(Ins::Store { addr: kept, src: Op::R(found), size: 4 });
    let addr = slot(f, &mut ins, nearer);
    ins.push(Ins::Load { dst: entry, addr, size: 4, signed: true });
    // (the entry's place is the slot's bits below the mask, above them are the hash's)
    let (low, wide) = (f.fresh(false, false), f.fresh(true, false));
    ins.push(Ins::Bin { op: BinOp::And, wide: false, dst: low, a: entry, b: Op::R(mask) });
    ins.push(Ins::Ext { dst: wide, src: low });
    let index = if matches!(size, 1 | 2 | 4 | 8) {
        (wide, size)
    } else {
        let bytes = f.fresh(true, false);
        ins.push(if size.count_ones() == 1 {
            Ins::Shift { left: true, wide: true, dst: bytes, a: wide, count: Op::I(i64::from(size.trailing_zeros())) }
        } else {
            Ins::Bin { op: BinOp::Mul, wide: true, dst: bytes, a: wide, b: Op::I(size) }
        });
        (bytes, 1)
    };
    ins.push(Ins::Prefetch { addr: Addr { base: Base::Reg(items), index: Some(index), disp: 0 } });
    f.blocks.push(Block { ins, term: Term::Jmp(rest), weight: less });
    // the block the mark was in, up to it and after it
    let after = f.blocks[b].ins.split_off(at);
    let term = std::mem::replace(&mut f.blocks[b].term, when(Cc::Ge, mask, BIG, tick, rest));
    f.blocks.push(Block { ins: after, term, weight });
    for &o in outside {
        match &mut f.blocks[o].term {
            Term::Jmp(to) if *to == head => *to = first,
            Term::Br { yes, no, .. } => [yes, no].into_iter().filter(|t| **t == head).for_each(|t| *t = first),
            _ => {}
        }
    }
    let i = f.order.iter().position(|x| *x == b).expect("a block of the function");
    f.order.splice(i + 1..i + 1, [tick, rest]);
    let i = f.order.iter().position(|x| *x == head).expect("a block of the function");
    f.order.insert(i, first);
    // (all but the count at the end, out of the way: a round of a small map's runs straight on)
    let own = [on, ask, early, clear, watch, decide, never, begin, ahead];
    f.order.extend(own);
    f.scouts.push((on, own.to_vec()));
    rest
}

/// Those of `spilled`, values that found no register, that are the loop's and not the scout's: each is written to the
/// frame where the scout's code is entered, read from there in it, and read back where it's left, so the loop has it in a
/// register. Whether there were any (`live`: what's needed at the end of each block).
pub(super) fn put_aside(f: &mut Func, live: &[Bits], spilled: &[V]) -> bool {
    let mut any = false;
    for n in 0..f.scouts.len() {
        let (entry, mut own) = f.scouts[n].clone();
        own.retain(|b| f.order.contains(b));
        // (only entered there)
        let inside = |b: B| own.contains(&b);
        if !inside(entry) || f.order.iter().any(|b| !inside(*b) && f.blocks[*b].term.targets().iter().any(|t| *t != entry && inside(*t))) {
            continue;
        }
        let leaves: Vec<(B, B)> = own.iter().flat_map(|b| f.blocks[*b].term.targets().into_iter().filter(|t| !inside(*t)).map(|t| (*b, t))).collect();
        // (needed after it, and nothing it writes)
        let aside: Vec<V> = spilled
            .iter()
            .copied()
            .filter(|v| !f.float[*v] && !f.unspillable[*v] && leaves.iter().any(|(b, _)| has(&live[*b], *v)))
            .filter(|v| !own.iter().any(|b| f.blocks[*b].ins.iter().any(|x| x.writes(*v))))
            .collect();
        if aside.is_empty() || leaves.is_empty() {
            continue;
        }
        any = true;
        let mut places: Vec<(V, usize, u8)> = Vec::new();
        for &v in &aside {
            f.slots.push(8);
            places.push((v, f.slots.len() - 1, if f.wide[v] { 8 } else { 4 }));
        }
        for &b in &own {
            let mut ins = Vec::with_capacity(f.blocks[b].ins.len());
            for mut one in std::mem::take(&mut f.blocks[b].ins) {
                for &(v, slot, size) in &places {
                    if one.reads(v) {
                        let held = f.fresh(f.wide[v], true);
                        ins.push(Ins::Load { dst: held, addr: Addr::slot(slot), size, signed: true });
                        one.uses_mut().into_iter().filter(|u| **u == v).for_each(|u| *u = held);
                    }
                }
                ins.push(one);
            }
            for &(v, slot, size) in &places {
                if f.blocks[b].term.reads(v) {
                    let held = f.fresh(f.wide[v], true);
                    ins.push(Ins::Load { dst: held, addr: Addr::slot(slot), size, signed: true });
                    f.blocks[b].term.uses_mut().into_iter().filter(|u| **u == v).for_each(|u| *u = held);
                }
            }
            f.blocks[b].ins = ins;
        }
        let kept = places.iter().map(|(v, slot, size)| Ins::Store { addr: Addr::slot(*slot), src: Op::R(*v), size: *size });
        f.blocks[entry].ins.splice(0..0, kept);
        let mut to: Vec<B> = leaves.iter().map(|(_, t)| *t).collect();
        to.sort_unstable();
        to.dedup();
        for t in to {
            let ins: Vec<Ins> = places.iter().map(|(v, slot, size)| Ins::Load { dst: *v, addr: Addr::slot(*slot), size: *size, signed: true }).collect();
            // (the block that gives back those set aside before gives these back too)
            let from: Vec<B> = leaves.iter().filter(|(_, x)| *x == t).map(|(b, _)| *b).collect();
            if let [b] = from[..]
                && matches!(f.blocks[b].term, Term::Jmp(_))
            {
                f.blocks[b].ins.extend(ins);
                continue;
            }
            let back = f.blocks.len();
            let weight = f.blocks[entry].weight;
            f.blocks.push(Block { ins, term: Term::Jmp(t), weight });
            for b in from {
                match &mut f.blocks[b].term {
                    Term::Jmp(x) => *x = back,
                    Term::Br { yes, no, .. } => [yes, no].into_iter().filter(|x| **x == t).for_each(|x| *x = back),
                    _ => {}
                }
            }
            f.order.push(back);
            f.scouts[n].1.push(back);
        }
    }
    any
}
