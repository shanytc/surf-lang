//! A place in a list of structs worked out in each round, `[items + i * 72 + 8]`, as a pointer
//! that moves with the loop (see `walks`).

use super::*;

/// The blocks of the loop entered through `head`, and those outside it that go there.
pub(super) fn loop_at(f: &Func, head: B) -> (NumberSet, Vec<B>) {
    let ways = leads(f);
    let mut outside: Vec<B> = Vec::new();
    for b in ways.outside(head) {
        if !outside.contains(&b) {
            outside.push(b);
        }
    }
    (ways.body(head), outside)
}

/// An int moved by a number in each round, and only read as 64 bits to say where something is, is
/// kept as those 64 bits: no round waits for the int to be made longer. Where all it's added to is
/// one address the loop doesn't change (a list's values), it's that address moved instead: one
/// register, not two.
///
/// (An int that went past the greatest one would have gone on from the least; as part of an address
/// that's 4 GB back, where nothing of the list is.)
pub(super) fn walks(f: &mut Func) {
    // (one that's worth it: an int that's made longer somewhere, or any moved by more than an address's scale)
    let moved = |f: &Func, ins: &Ins| match *ins {
        Ins::Bin { op: BinOp::Add | BinOp::Sub, dst, a, b: Op::I(c), .. } if dst == a => c.unsigned_abs() > 8 || !f.wide[a],
        _ => false,
    };
    let mut looked_at = 0;
    for head in f.heads.clone().into_iter().rev() {
        if looked_at != f.blocks.since() {
            if !some(f, |ins| moved(f, ins)) {
                return;
            }
            looked_at = f.blocks.since();
        }
        if !f.order.contains(&head) || head == f.order[0] {
            continue;
        }
        let (body, outside) = loop_at(f, head);
        if outside.is_empty() {
            continue;
        }
        // what's moved by a number in the loop, and the ints made longer there
        let (mut steps, mut longer): (Vec<(V, B, usize, i64)>, Vec<V>) = (Vec::new(), Vec::new());
        let mut far = false;
        for &b in &body {
            for (k, ins) in f.blocks[b].ins.iter().enumerate() {
                match *ins {
                    Ins::Bin { op: op @ (BinOp::Add | BinOp::Sub), dst, a, b: Op::I(c), .. } if dst == a => {
                        far |= c.unsigned_abs() > 8;
                        steps.push((dst, b, k, if op == BinOp::Add { c } else { -c }));
                    }
                    Ins::Ext { src, .. } => longer.push(src),
                    _ => {}
                }
            }
        }
        if !far && !steps.iter().any(|(v, ..)| !f.wide[*v] && longer.contains(v)) {
            continue;
        }
        let counted = counts(f);
        let (reads, writes) = &*counted;
        // where the loop gives each of those a value and where it reads it: one that's given one only there, and isn't read outside
        let mut which: ByNumber<usize> = Default::default();
        steps.iter().enumerate().for_each(|(i, (v, ..))| _ = which.entry(*v).or_insert(i));
        let mut given = vec![0u32; steps.len()];
        let mut read: Vec<Vec<(B, usize)>> = vec![Vec::new(); steps.len()];
        let mut times = vec![0u32; steps.len()];
        // (read by how a block ends)
        let mut last_reads = vec![false; steps.len()];
        for &b in &body {
            for (k, ins) in f.blocks[b].ins.iter().enumerate() {
                ins.each_def(|d| which.get(&d).into_iter().for_each(|i| given[*i] += 1));
                ins.each_use(|u| {
                    if let Some(&i) = which.get(&u) {
                        times[i] += 1;
                        if read[i].last() != Some(&(b, k)) {
                            read[i].push((b, k));
                        }
                    }
                });
            }
            f.blocks[b].term.each_use(|u| {
                if let Some(&i) = which.get(&u) {
                    times[i] += 1;
                    last_reads[i] = true;
                }
            });
        }
        // whether `v` is read outside the loop, and whether the loop gives it a value
        let elsewhere = |f: &Func, v: V| {
            let mut here = 0;
            for &b in &body {
                f.blocks[b].ins.iter().for_each(|ins| ins.each_use(|u| here += u32::from(u == v)));
                f.blocks[b].term.each_use(|u| here += u32::from(u == v));
            }
            reads[v] > here
        };
        let changed = |f: &Func, v: V| body.iter().any(|b| f.blocks[*b].ins.iter().any(|ins| ins.writes(v)));
        let mut found: Vec<(V, B, usize, i64)> = steps.iter().filter(|(v, ..)| given[which[v]] == 1 && reads[*v] == times[which[v]]).copied().collect();
        // what's made from `v`, the `update`-th block's `at`-th instruction moving it by `by`, where every use of it can be done
        // without it, and that's worth it
        let made_from = |f: &Func, (v, update, at, by): (V, B, usize, i64)| -> Option<Vec<(B, usize, V)>> {
            let i = which[&v];
            if last_reads[i] {
                return None;
            }
            let mut made: Vec<(B, usize, V)> = Vec::new();
            let mut longer = by.abs() > 8;
            // (64 bits already: it's read itself, not what's made from it)
            let whole = f.wide[v];
            for &(b, k) in &read[i] {
                let ins = &f.blocks[b].ins[k];
                if !ins.reads(v) || (b, k) == (update, at) {
                    continue;
                }
                match ins {
                    _ if whole => {}
                    Ins::Ext { dst, .. } | Ins::Range { dst, checked: false, .. } if writes[*dst] == 1 && f.wide[*dst] && !elsewhere(f, *dst) => {
                        longer |= matches!(ins, Ins::Ext { .. });
                        made.push((b, k, *dst));
                    }
                    _ => return None,
                }
            }
            if whole {
                made.push((update, 0, v));
            }
            (longer && !made.is_empty()).then_some(made)
        };
        // (asked first: what's live has to be found for the whole function)
        found.retain(|one| made_from(f, *one).is_some());
        // (nor needed after the loop with nothing there reading it: an outer loop that comes back here
        // with it, `at` in `for v { for k in 0..counts[v] { a[at] = v; at += 1; } }`)
        if !found.is_empty() {
            let live_out = liveness(f);
            let after: NumberSet = body.iter().flat_map(|b| f.blocks[*b].term.targets()).filter(|to| !body.contains(to)).collect();
            let after: Vec<Bits> = after.into_iter().map(|b| abreast::live_in(f, &live_out, b)).collect();
            found.retain(|(v, ..)| !after.iter().any(|live| has(live, *v)));
        }
        found.sort();
        let mut before: Vec<Ins> = Vec::new();
        for (v, update, at, by) in found {
            let whole = f.wide[v];
            // (what was done for the one before may have changed this one's)
            let Some(made) = made_from(f, (v, update, at, by)) else { continue };
            // (nothing made before the move read after it)
            let last = |b: B| f.blocks[b].term.targets().iter().all(|to| *to == head || !body.contains(to));
            let reads = |ins: &[Ins]| ins.iter().any(|ins| ins.uses().iter().any(|u| made.iter().any(|(_, _, d)| d == u)));
            if !whole && (reads(&f.blocks[update].ins[at..])
                || !f.blocks[update].term.targets().iter().all(|to| *to == head || !body.contains(to) || last(*to) && !reads(&f.blocks[*to].ins) && f.blocks[*to].term.uses().iter().all(|u| made.iter().all(|(_, _, d)| d != u)))
                || made.iter().any(|(b, k, d)| f.blocks[*b].ins[..*k].iter().any(|ins| ins.reads(*d))))
            {
                continue;
            }
            // what it's added to, if that's one address all through the loop
            let mut base: Option<V> = None;
            let mut one = true;
            // (found before anything is changed)
            let mut asked: Vec<(V, bool)> = Vec::new();
            for &b in &body {
                for a in f.blocks[b].ins.iter().flat_map(|ins| ins.addrs()) {
                    if let Some((i, 1)) = a.index
                        && made.iter().any(|(_, _, d)| *d == i)
                        && let Base::Reg(r) = a.base
                        && !asked.iter().any(|(asked, _)| *asked == r)
                    {
                        asked.push((r, changed(f, r)));
                    }
                }
            }
            for &b in &body {
                for (k, ins) in f.blocks[b].ins.iter().enumerate() {
                    if (b, k) == (update, at) {
                        continue;
                    }
                    let uses = ins.uses().iter().filter(|u| made.iter().any(|(_, _, d)| d == *u)).count();
                    if uses == 0 {
                        continue;
                    }
                    let mut seen = 0;
                    for a in ins.addrs() {
                        if let Some((i, 1)) = a.index
                            && made.iter().any(|(_, _, d)| *d == i)
                            && let Base::Reg(r) = a.base
                            && base.is_none_or(|b| b == r)
                            && asked.iter().any(|(asked, changed)| *asked == r && !changed)
                        {
                            base = Some(r);
                            seen += 1;
                        }
                    }
                    one &= seen == uses;
                }
                one &= !f.blocks[b].term.uses().iter().any(|u| made.iter().any(|(_, _, d)| d == u));
            }
            if whole && (!one || base.is_none()) {
                continue;
            }
            let moving = f.fresh(true, false);
            // (from a number, mostly 0, it's that far from the address)
            let first = if writes[v] == 2 {
                f.order.iter().filter(|b| !body.contains(b)).flat_map(|b| &f.blocks[*b].ins).find_map(|ins| match ins {
                    Ins::Mov { dst, src: Op::I(c) } if *dst == v && fits(*c) => Some(*c),
                    _ => None,
                })
            } else {
                None
            };
            let base = base.filter(|_| one);
            match (base, first) {
                (Some(base), Some(0)) => before.push(Ins::Mov { dst: moving, src: Op::R(base) }),
                (Some(base), Some(c)) => before.push(Ins::Lea { dst: moving, addr: Addr::at(Base::Reg(base), c) }),
                (Some(base), None) => {
                    before.push(if whole { Ins::Mov { dst: moving, src: Op::R(v) } } else { Ins::Ext { dst: moving, src: v } });
                    before.push(Ins::Bin { op: BinOp::Add, wide: true, dst: moving, a: moving, b: Op::R(base) });
                }
                (None, _) => before.push(Ins::Ext { dst: moving, src: v }),
            }
            match base {
                Some(_) => {
                    for &b in &body {
                        for ins in &mut f.blocks[b].ins {
                            for a in ins.addrs_mut() {
                                if a.index.is_some_and(|(i, _)| made.iter().any(|(_, _, d)| *d == i)) {
                                    *a = Addr::at(Base::Reg(moving), a.disp);
                                }
                            }
                        }
                    }
                }
                None => {
                    for (b, k, dst) in &made {
                        f.blocks[*b].ins[*k] = Ins::Mov { dst: *dst, src: Op::R(moving) };
                    }
                }
            }
            f.blocks[update].ins[at] = Ins::Bin { op: BinOp::Add, wide: true, dst: moving, a: moving, b: Op::I(by) };
        }
        if before.is_empty() {
            continue;
        }
        // before the loop: the one block that goes there, or one made for it
        if let [from] = outside[..]
            && matches!(f.blocks[from].term, Term::Jmp(_))
        {
            f.blocks[from].ins.extend(before);
            continue;
        }
        let weight = outside.iter().map(|b| f.blocks[*b].weight).max().unwrap_or(1);
        f.blocks.push(Block { ins: before, term: Term::Jmp(head), weight });
        let new = f.blocks.len() - 1;
        for b in outside {
            retarget(&mut f.blocks[b].term, head, new);
        }
        let place = f.order.iter().position(|b| *b == head).expect("a block that's reached");
        f.order.insert(place, new);
    }
}

/// The most operations worth doing for nothing where the test says no.
const FEW: usize = 4;

/// `if status == wanted { sum += price * count; }` in a loop: what's added worked out in every
/// round, and 0 added where the test says no. What's in a list is as good as random to the
/// processor, and a jump guessed wrong costs some fifteen cycles; this costs one or two, always.
pub(super) fn sums_without_jumps(f: &mut Func) {
    // (a block that ends with a sum and goes on where the test before it goes too)
    let adds = |then: B, on: B| {
        let block = &f.blocks[then];
        matches!(block.term, Term::Jmp(to) if to == on) && block.ins.len() <= FEW + 1 && matches!(block.ins.last(), Some(Ins::Bin { op: BinOp::Add | BinOp::Sub | BinOp::Or | BinOp::Xor, dst, a, b: Op::R(_), .. }) if dst == a)
    };
    if !f.order.iter().any(|b| matches!(f.blocks[*b].term, Term::Br { cmp: Cmp::Regs(..), yes, no, .. } if yes != no && (adds(yes, no) || adds(no, yes)))) {
        return;
    }
    let counted = counts(f);
    let (reads, writes) = &*counted;
    let mut inside: NumberSet = Default::default();
    // (the loop each is the head of)
    let mut loops: ByNumber<(NumberSet, Vec<B>)> = Default::default();
    for head in f.heads.clone() {
        if f.order.contains(&head) && head != f.order[0] {
            let (body, outside) = loop_at(f, head);
            if !outside.is_empty() && body.iter().any(|b| f.blocks[*b].term.targets().contains(&head)) {
                inside.extend(body.iter().copied());
                loops.insert(head, (body, outside));
            }
        }
    }
    let mut into: ByNumber<usize> = Default::default();
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            *into.entry(to).or_default() += 1;
        }
    }
    let mut changed = false;
    // (the blocks of loops whose first round was written out: nothing that's known of one of those is so any more)
    let mut first_rounds: NumberSet = Default::default();
    for b in f.order.clone() {
        let Term::Br { cc, wide, cmp: Cmp::Regs(l, r), yes, no } = f.blocks[b].term.clone() else { continue };
        if !inside.contains(&b) || yes == no {
            continue;
        }
        // (the way that adds, and whether that's where the test holds)
        let Some((then, on, holds)) = [(yes, no, true), (no, yes, false)].into_iter().find(|(then, on, _)| *then != b && into[then] == 1 && matches!(f.blocks[*then].term, Term::Jmp(to) if to == *on)) else { continue };
        let ins = &f.blocks[then].ins;
        let Some((Ins::Bin { op: op @ (BinOp::Add | BinOp::Sub | BinOp::Or | BinOp::Xor), wide: long, dst: sum, a, b: Op::R(x) }, first)) = ins.split_last() else { continue };
        let (op, long, sum, x) = (*op, *long, *sum, *x);
        let of_its_own = |v: V| writes[v] == 1 && first.iter().any(|ins| ins.writes(v)) && reads[v] as usize == ins.iter().map(|ins| ins.times(v)).sum::<usize>();
        // (what's read from memory where the test says yes, if it's there in any case: see `strides`)
        let mut reads_ahead = false;
        let mut there = |ins: &Ins| match ins {
            Ins::Load { addr, size, .. } if !f.small => {
                let fine = loops.get(&b).is_some_and(|(body, _)| body.iter().all(|x| !first_rounds.contains(x)) && strides::is_there(f, b, body, addr, *size));
                reads_ahead |= fine;
                fine
            }
            _ => false,
        };
        let fine = *a == sum
            && x != sum
            && f.wide[x] == long
            && first.len() <= FEW
            && first.iter().all(|ins| (matches!(ins, Ins::Mov { .. } | Ins::Bin { .. } | Ins::Shift { .. } | Ins::Ext { .. } | Ins::Lea { .. } | Ins::Range { checked: false, .. }) && ins.pure() || there(ins)) && ins.defs().iter().all(|d| of_its_own(*d) && !f.float[*d]) && !ins.reads(sum));
        if !fine {
            continue;
        }
        let mut moved = first.to_vec();
        if reads_ahead {
            let (body, outside) = &loops[&b];
            strides::first_round(f, b, body, outside);
            first_rounds.extend(body.iter().copied());
        }
        let (none, added) = (f.fresh(long, false), f.fresh(long, false));
        moved.push(Ins::Mov { dst: none, src: Op::I(0) });
        let (yes, no) = if holds { (x, none) } else { (none, x) };
        moved.push(Ins::Cmov { cc, wide, cmp: Cmp::Regs(l, r), dst: added, yes, no, long });
        moved.push(Ins::Bin { op, wide: long, dst: sum, a: sum, b: Op::R(added) });
        f.blocks[b].ins.extend(moved);
        f.blocks[b].term = Term::Jmp(on);
        f.blocks[then].ins.clear();
        *into.get_mut(&on).expect("a block gone to") -= 1;
        changed = true;
    }
    if changed {
        f.clean();
    }
}
