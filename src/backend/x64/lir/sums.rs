//! A loop whose rounds each multiply a sum by a number and add to it (`hash = hash * 31 + s[i]`, a
//! polynomial's value, digits read), done four rounds at a time. As written, each round waits for the
//! one before it: the multiplication and the addition take three or four cycles however much else the
//! processor could do. But in whole numbers that wrap around,
//!
//! ```text
//! (((h c + w) c + x) c + y) c + z  =  h c^4 + ((w c + x) c^2 + (y c + z))
//! ```
//!
//! to the last bit, and everything on the right but one multiplication and one addition can be worked
//! out before `h` is known: four rounds wait for what one did. The rest of a round is done as it was, in
//! the order it was; the last rounds, fewer than four, are left to the loop as it was.

use super::*;

/// The most operations in a round: with more, a round's own work takes longer than the wait.
const MOST: usize = 24;

/// For the shorter code, how many of a function's loops are done so: each takes some 200 bytes more. (A function with more of them
/// has none that's run much more than the rest.)
const LOOPS: usize = 4;

/// `sum = sum * by + ..` in a loop of one block.
struct Sum {
    /// the register that holds it from round to round
    v: V,
    by: i64,
    /// the same as the multiplication names it: a number too long for one is in a register
    factor: Op,
    /// where the multiplication is, the first addition to the product, and where `v` is given its
    /// new value
    product: usize,
    first: usize,
    last: usize,
}

/// The sums of the loop whose one block is `ins`, of which `latch` reads registers at its end.
fn sums(f: &Func, ins: &[Ins], latch: &[V]) -> Vec<Sum> {
    let counted = counts(f);
    let (_, given) = &*counted;
    let numbers: ByNumber<i64> = f
        .order
        .iter()
        .flat_map(|b| &f.blocks[*b].ins)
        .filter_map(|i| match i {
            Ins::Mov { dst, src: Op::I(c) } if given[*dst] == 1 => Some((*dst, *c)),
            _ => None,
        })
        .collect();
    let reads = |v: V| ins.iter().flat_map(Ins::uses).chain(latch.iter().copied()).filter(|u| *u == v).count();
    let writes = |v: V| ins.iter().flat_map(Ins::defs).filter(|d| *d == v).count();
    let mut found: Vec<Sum> = Vec::new();
    for (product, i) in ins.iter().enumerate() {
        let &Ins::Bin { op: BinOp::Mul, wide, dst, a: v, b: factor } = i else { continue };
        let by = match factor {
            Op::I(by) => by,
            Op::R(k) => match numbers.get(&k) {
                Some(by) => *by,
                None => continue,
            },
        };
        if f.wide[v] != wide || writes(v) != 1 || reads(v) != 1 {
            continue;
        }
        // from the product to the sum's new value: each step read by the next only
        let (mut at, mut on, mut first) = (product, dst, None);
        let last = loop {
            if on == v {
                break first.map(|_| at);
            }
            if writes(on) != 1 || reads(on) != 1 {
                break None;
            }
            let Some(next) = (at + 1..ins.len()).find(|k| ins[*k].reads(on)) else { break None };
            on = match ins[next] {
                Ins::Bin { op: BinOp::Add, wide: w, dst, a, b: Op::R(b) } if w == wide && a != b => {
                    first.get_or_insert(next);
                    dst
                }
                Ins::Bin { op: BinOp::Add, wide: w, dst, b: Op::I(_), .. } if w == wide && first.is_some() => dst,
                Ins::Mov { dst, src: Op::R(_) } if f.wide[dst] == wide && first.is_some() => dst,
                _ => break None,
            };
            at = next;
        };
        if let (Some(last), Some(first)) = (last, first) {
            found.push(Sum { v, by, factor, product, first, last });
        }
    }
    found
}

/// Each loop of one block with such a sum that counts up by 1 to a number, four rounds at a time.
pub(super) fn four_rounds(f: &mut Func) {
    if f.cold {
        return;
    }
    let mut done = 0;
    for head in f.heads.clone() {
        if f.order.contains(&head) && !(f.small && done == LOOPS) {
            done += usize::from(four(f, head).is_some() || f.small && turned(f, head).is_some());
        }
    }
    // (a loop entered by the same test needs it once)
    if done > 0 {
        known_tests(f);
    }
}

/// The same for a loop as the shorter code has it, a block of nothing but its test and one that goes back to that:
/// made a loop of one block, its test after it as well, which counts in 64 bits if the counter only says where things
/// are (so it's part of their addresses: see `four`). The test before it, run once now, makes those 64 bits.
fn turned(f: &mut Func, test: B) -> Option<()> {
    let Term::Br { cc: Cc::L, wide: false, cmp: Cmp::Regs(i, n), yes: round, no } = f.blocks[test].term else { return None };
    if !f.blocks[test].ins.is_empty() || round == test || no == round || !matches!(f.blocks[round].term, Term::Jmp(to) if to == test) {
        return None;
    }
    if f.order.iter().any(|b| *b != test && f.blocks[*b].term.targets().contains(&round)) {
        return None;
    }
    let sum = sums(f, &f.blocks[round].ins, &[i]);
    if sum.is_empty() {
        return None;
    }
    let counted = counts(f);
    let (reads, writes) = &*counted;
    let ins = &f.blocks[round].ins;
    let up = ins.iter().position(|ins| matches!(ins, Ins::Bin { op: BinOp::Add, wide: false, dst, a, b: Op::I(1) } if *dst == i && *a == i))?;
    // (all else that reads the counter makes it 64 bits, before it's one more, for this round alone)
    let longer: Vec<(usize, V)> = ins.iter().enumerate().filter_map(|(at, ins)| if let Ins::Ext { dst, src } = ins && *src == i { Some((at, *dst)) } else { None }).collect();
    let here = |v: V| ins.iter().map(|ins| ins.times(v) as u32).sum::<u32>();
    if longer.is_empty() || here(i) as usize != longer.len() + 1 || ins.iter().enumerate().any(|(at, ins)| at != up && ins.writes(i)) {
        return None;
    }
    if reads[i] != here(i) + 1 || longer.iter().any(|(at, v)| *at > up || writes[*v] != 1 || reads[*v] != here(*v)) {
        return None;
    }
    if longer.iter().any(|(_, v)| ins.iter().enumerate().any(|(at, ins)| at > up && ins.reads(*v))) {
        return None;
    }
    let end = match n {
        Op::R(n) if !ins.iter().any(|ins| ins.writes(n)) => Some(n),
        Op::I(_) => None,
        _ => return None,
    };
    let before = (f.blocks[test].clone(), f.blocks[round].clone(), f.heads.clone());
    let j = f.fresh(true, false);
    f.blocks[test].ins.push(Ins::Ext { dst: j, src: i });
    let limit = match end {
        Some(n) => {
            let m = f.fresh(true, false);
            f.blocks[test].ins.push(Ins::Ext { dst: m, src: n });
            Op::R(m)
        }
        None => n,
    };
    let block = &mut f.blocks[round];
    block.ins[up] = Ins::Bin { op: BinOp::Add, wide: true, dst: j, a: j, b: Op::I(1) };
    for (at, v) in longer.iter().rev() {
        block.ins.remove(*at);
        block.ins.iter_mut().flat_map(Ins::uses_mut).filter(|u| **u == *v).for_each(|u| *u = j);
    }
    block.term = Term::Br { cc: Cc::L, wide: true, cmp: Cmp::Regs(j, limit), yes: round, no };
    f.heads.iter_mut().filter(|h| **h == test).for_each(|h| *h = round);
    let done = four(f, round);
    if done.is_none() {
        (f.blocks[test], f.blocks[round], f.heads) = before;
    }
    done
}

/// In a loop, `h = h * 31 + x` as `(h << 5) + (x - h)`, and `h = h * 33 + x` as `(h << 5) + (x + h)` (any power of two
/// less or more one): the shift and the other wait for nothing but the round before, so a round takes two steps
/// after it, where a multiplication and an addition take four and the shift, subtraction and addition three.
pub(super) fn two_steps(f: &mut Func) {
    if !some(f, |ins| matches!(ins, Ins::Bin { op: BinOp::Mul, b: Op::I(by), .. } if *by > 2 && ((by + 1).count_ones() == 1 || (by - 1).count_ones() == 1))) {
        return;
    }
    let counted = counts(f);
    let (reads, _) = &*counted;
    for b in f.order.clone() {
        if f.blocks[b].weight <= 1 {
            continue;
        }
        let mut at = 0;
        while at < f.blocks[b].ins.len() {
            if let Some((last, new)) = in_two_steps(f, &f.blocks[b].ins, at, &reads) {
                let (h, x, left, wide, dst, count) = new;
                let (shifted, rest) = (f.fresh(wide, false), f.fresh(wide, false));
                let op = if left { BinOp::Sub } else { BinOp::Add };
                let steps = [
                    Ins::Bin { op, wide, dst: rest, a: x, b: Op::R(h) },
                    Ins::Shift { left: true, wide, dst: shifted, a: h, count: Op::I(count) },
                    Ins::Bin { op: BinOp::Add, wide, dst, a: shifted, b: Op::R(rest) },
                ];
                f.blocks[b].ins.splice(last..=last, steps);
                f.blocks[b].ins.remove(at);
                continue;
            }
            at += 1;
        }
    }
}

/// Whether instruction `at` is the multiplication of such a step: where its addition is, and (the sum, what's added,
/// whether the number is a power of two less one, 64 bits, where the result goes, the power).
#[allow(clippy::type_complexity)]
fn in_two_steps(f: &Func, ins: &[Ins], at: usize, reads: &[u32]) -> Option<(usize, (V, V, bool, bool, V, i64))> {
    let Ins::Bin { op: BinOp::Mul, wide, dst: product, a: h, b: Op::I(by) } = ins[at] else { return None };
    let less = by > 2 && (by + 1).count_ones() == 1;
    if !less && !(by > 2 && (by - 1).count_ones() == 1) || reads[product] != 1 || product == h || f.wide[h] != wide {
        return None;
    }
    for (k, one) in ins.iter().enumerate().skip(at + 1) {
        if one.reads(product) {
            let Ins::Bin { op: BinOp::Add, wide: same, dst, a, b: Op::R(b) } = *one else { return None };
            let x = if a == product { b } else { a };
            // (the sum itself: what a round leaves for the next)
            let goes_on = dst == h || ins[k + 1..].iter().any(|i| matches!(i, Ins::Mov { dst: to, src: Op::R(from) } if *to == h && *from == dst));
            if same != wide || x == product || x == h || f.wide[x] != wide || !goes_on {
                return None;
            }
            let power = if less { by + 1 } else { by - 1 };
            return Some((k, (h, x, less, wide, dst, i64::from(power.trailing_zeros()))));
        }
        if one.writes(h) || one.writes(product) {
            return None;
        }
    }
    None
}

/// What round `round` adds to `sum`, in register `x`, put together with the others' (see the top of this
/// file): `held` are the sum as the four rounds found it, the first of two rounds' and the first two's.
fn put(f: &mut Func, ins: &mut Vec<Ins>, sum: &Sum, held: &[V], powers: &[Op; 2], round: i64, x: V) {
    let wide = f.wide[sum.v];
    let mut times = |a: V, by: Op, plus: V, dst: V| {
        let product = f.fresh(wide, false);
        ins.push(Ins::Bin { op: BinOp::Mul, wide, dst: product, a, b: by });
        ins.push(Ins::Bin { op: BinOp::Add, wide, dst, a: product, b: Op::R(plus) });
    };
    let (start, one, two) = (held[0], held[1], held[2]);
    match round {
        0 | 2 => ins.push(Ins::Mov { dst: one, src: Op::R(x) }),
        1 => times(one, sum.factor, x, two),
        _ => {
            times(one, sum.factor, x, one);
            times(two, powers[0], one, two);
            times(start, powers[1], two, sum.v);
        }
    }
}

fn four(f: &mut Func, head: B) -> Option<()> {
    let block = f.blocks[head].clone();
    let Term::Br { cc, wide, cmp: Cmp::Regs(i, n), yes, no } = block.term else { return None };
    if yes != head || no == head || !matches!(cc, Cc::L | Cc::B) || f.wide[i] != wide || block.ins.len() > MOST {
        return None;
    }
    if block.ins.iter().any(|i| matches!(i, Ins::Call { .. } | Ins::Fill { .. })) {
        return None;
    }
    let written = |v: V| block.ins.iter().filter(|ins| ins.writes(v)).count();
    let end = match n {
        Op::R(n) if written(n) == 0 && n != i => Op::R(n),
        Op::I(n) => Op::I(n),
        _ => return None,
    };
    // the counter, one more each round
    let up = |ins: &Ins, from: V, to: V| matches!(ins, Ins::Bin { op: BinOp::Add, wide: w, dst, a, b: Op::I(1) } if *w == wide && *a == from && *dst == to);
    let step = block.ins.iter().find(|ins| ins.writes(i))?;
    let counts = match step {
        Ins::Mov { src: Op::R(next), .. } => written(*next) == 1 && block.ins.iter().any(|ins| up(ins, i, *next)),
        step => up(step, i, i),
    };
    if written(i) != 1 || !counts {
        return None;
    }
    let sums = sums(f, &block.ins, &[i]);
    if sums.is_empty() {
        return None;
    }

    // four rounds: in each, a sum's register is given what the round adds to it, put together two and two
    let (mut before, mut ins) = (Vec::new(), Vec::new());
    let mut held: Vec<Vec<V>> = Vec::new();
    for sum in &sums {
        let w = f.wide[sum.v];
        // (the sum as the four rounds find it, the first of two rounds, and the first two)
        let regs: Vec<V> = (0..3).map(|_| f.fresh(w, false)).collect();
        ins.push(Ins::Mov { dst: regs[0], src: Op::R(sum.v) });
        held.push(regs);
    }
    let powers: Vec<[Op; 2]> = sums
        .iter()
        .map(|sum| {
            let w = f.wide[sum.v];
            let two = sum.by.wrapping_mul(sum.by);
            [two, two.wrapping_mul(two)].map(|c| {
                let c = if w { c } else { CodeGen::int(c) };
                if fits(c) {
                    return Op::I(c);
                }
                let v = f.fresh(w, false);
                before.push(Ins::Mov { dst: v, src: Op::I(c) });
                Op::R(v)
            })
        })
        .collect();
    // (a 64-bit counter only read in addresses is part of them, one more in each round, and added to
    // once)
    let bump = block.ins.iter().position(|ins| up(ins, i, i));
    let together = wide
        && bump.is_some()
        && block.ins.iter().enumerate().all(|(at, ins)| {
            let named = ins.addrs().filter(|a| matches!(a.base, Base::Reg(v) if v == i) || matches!(a.index, Some((v, _)) if v == i)).count();
            Some(at) == bump || ins.times(i) == named
        });
    for round in 0..4 {
        for (at, ins_at) in block.ins.iter().enumerate() {
            let mut one_of = ins_at.clone();
            if sums.iter().any(|s| s.product == at) {
                continue;
            }
            if together {
                if Some(at) == bump {
                    if round == 3 {
                        ins.push(Ins::Bin { op: BinOp::Add, wide, dst: i, a: i, b: Op::I(4) });
                    }
                    continue;
                }
                // (how far the counter is from what it'd be here)
                let ahead = round + i64::from(bump < Some(at)) - if round == 3 && bump < Some(at) { 4 } else { 0 };
                for addr in one_of.addrs_mut() {
                    if matches!(addr.base, Base::Reg(v) if v == i) {
                        addr.disp += ahead;
                    }
                    if let Some((v, scale)) = addr.index
                        && v == i
                    {
                        addr.disp += ahead * scale;
                    }
                }
            }
            // (a sum with one thing added: that itself, no copy of it)
            if let Some(k) = sums.iter().position(|s| s.last == at && s.first == at) {
                let Ins::Bin { a, b: Op::R(b), .. } = one_of else { unreachable!("the first addition") };
                let x = if a == block.ins[sums[k].product].defs()[0] { b } else { a };
                put(f, &mut ins, &sums[k], &held[k], &powers[k], round, x);
                continue;
            }
            match sums.iter().find(|s| s.first == at) {
                Some(s) => {
                    let Ins::Bin { dst, a, b: Op::R(b), .. } = one_of else { unreachable!("the first addition") };
                    let product = block.ins[s.product].defs()[0];
                    ins.push(Ins::Mov { dst, src: Op::R(if a == product { b } else { a }) });
                }
                None => ins.push(one_of),
            }
            let Some(k) = sums.iter().position(|s| s.last == at) else { continue };
            put(f, &mut ins, &sums[k], &held[k], &powers[k], round, sums[k].v);
        }
    }

    // where there are at least four: until fewer are left
    let base = f.blocks.len();
    let (left, enough, fours, rest) = (base, base + 1, base + 2, base + 3);
    let weight = (block.weight / 8).max(1);
    let (top, less, last) = (f.fresh(wide, false), f.fresh(wide, false), f.fresh(wide, false));
    let test = |cc: Cc, to: Op, yes: B, no: B| Term::Br { cc, wide, cmp: Cmp::Regs(i, to), yes, no };
    let first = f.blocks.len() + 4;
    f.blocks.push(Block {
        ins: vec![Ins::Mov { dst: top, src: end }, Ins::Bin { op: BinOp::Sub, wide, dst: less, a: top, b: Op::R(i) }],
        term: Term::Br { cc: Cc::B, wide, cmp: Cmp::Regs(less, Op::I(4)), yes: head, no: enough },
        weight,
    });
    before.push(Ins::Bin { op: BinOp::Sub, wide, dst: last, a: top, b: Op::I(3) });
    f.blocks.push(Block { ins: before, term: Term::Jmp(fours), weight });
    f.blocks.push(Block { ins, term: test(cc, Op::R(last), fours, rest), weight: block.weight });
    f.blocks.push(Block { ins: Vec::new(), term: test(cc, end, head, no), weight });
    // (a loop entered with its counter past the end runs one round)
    f.blocks.push(Block { ins: Vec::new(), term: test(cc, end, left, head), weight });
    for b in f.order.clone().into_iter().filter(|b| *b != head) {
        match &mut f.blocks[b].term {
            Term::Jmp(to) if *to == head => *to = first,
            Term::Br { yes, no, .. } => {
                for to in [yes, no] {
                    if *to == head {
                        *to = first;
                    }
                }
            }
            _ => {}
        }
    }
    let at = f.order.iter().position(|b| *b == head)?;
    f.order.splice(at..at, [first, left, enough, fours, rest]);
    f.blocks[head].weight = weight;
    let at = f.heads.iter().position(|b| *b == head)?;
    f.heads.insert(at, fours);
    Some(())
}
