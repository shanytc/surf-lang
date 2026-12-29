//! Small loops made two rounds at a time.
//!
//! A loop of a few instructions over whole numbers that isn't done in vector registers could start a round each cycle, but
//! what counts its rounds and tests for the last takes the same parts of the processor as its work does: it does so only
//! where it happens to be placed well. Two rounds written out, one count and one test for both, do wherever they are.
//!
//! ```text
//! s += a[i] * b[i]        1.2 to 1.5 cycles an element  ->  1.0 to 1.1
//! c[i] = min(a[i], k)     1.7                           ->  1.25
//! ```
use super::*;

/// The most instructions of a loop, its count one of them, and the fewest rounds worth it.
const MOST: usize = 9;
const FEWEST: i64 = 8;

/// How many rounds a loop takes, if that's known here.
struct Loop {
    counter: V,
    /// where it's counted, and by how much
    at: usize,
    by: i64,
    bound: Op,
    wide: bool,
    out: B,
    rounds: Option<i64>,
    /// the counter in 64 bits, made in each round, if it's that addresses are made with
    copies: Vec<V>,
}

/// How often `v` is part of an address in `ins`.
fn placed(ins: &Ins, v: V) -> usize {
    ins.clone().addrs_mut().map(|a| usize::from(matches!(a.base, Base::Reg(r) if r == v)) + usize::from(a.index.is_some_and(|(r, _)| r == v))).sum()
}

fn times(ins: &Ins, v: V) -> usize {
    ins.uses().iter().filter(|u| **u == v).count()
}

fn found(f: &Func, b: B, (reads, writes): (&[u32], &[u32]), left: &HashSet<V>) -> Option<Loop> {
    let block = &f.blocks[b];
    let Term::Br { cc: Cc::L, wide, cmp: Cmp::Regs(counter, bound), yes, no } = &block.term else { return None };
    let (counter, wide, out) = (*counter, *wide, *no);
    if *yes != b || out == b || left.contains(&counter) || !(3..=MOST).contains(&block.ins.len()) {
        return None;
    }
    let (at, by) = block.ins.iter().enumerate().find_map(|(at, ins)| match ins {
        Ins::Bin { op: BinOp::Add, wide: w, dst, a, b: Op::I(by @ 1..=16) } if *dst == counter && *a == counter && *w == wide => Some((at, *by)),
        _ => None,
    })?;
    let copies: Vec<V> = block
        .ins
        .iter()
        .enumerate()
        .filter_map(|(i, ins)| match ins {
            Ins::Ext { dst, src } | Ins::Mov { dst, src: Op::R(src) } | Ins::Range { dst, src, checked: false, .. } if *src == counter && i < at && !wide => Some((i, *dst)),
            _ => None,
        })
        .filter(|(i, w)| f.wide[*w] && writes[*w] == 1 && block.ins[..*i].iter().all(|ins| times(ins, *w) == 0) && block.ins.iter().all(|ins| times(ins, *w) == placed(ins, *w)) && block.ins.iter().map(|ins| times(ins, *w)).sum::<usize>() == reads[*w] as usize)
        .map(|(_, w)| w)
        .collect();
    for (i, ins) in block.ins.iter().enumerate().filter(|(i, ins)| *i != at && !ins.defs().iter().any(|d| copies.contains(d))) {
        let known = ins.pure() || matches!(ins, Ins::Load { .. } | Ins::Store { .. } | Ins::BinMem { .. } | Ins::MemBin { .. });
        // (the counter is only part of where something is)
        let placed = placed(ins, counter);
        let (uses, defs) = (ins.uses(), ins.defs());
        if !known
            || times(ins, counter) != placed
            || defs.iter().any(|d| *d == counter || *bound == Op::R(*d))
            || uses.iter().chain(defs.iter()).any(|v| f.float[*v])
            || matches!(ins, Ins::Lea { .. }) && placed > 0 && i > at
        {
            return None;
        }
    }
    // (a round that waits for the last one's product, or for more than one step from it, gains nothing)
    let mut late: HashMap<V, u32> = HashMap::default();
    let mut made: HashSet<V> = HashSet::default();
    let mut carried: Vec<V> = Vec::new();
    for ins in &block.ins {
        for v in ins.uses() {
            if !made.contains(&v) && v != counter && block.ins.iter().any(|i| i.writes(v)) && !carried.contains(&v) {
                carried.push(v);
                late.insert(v, 0);
            }
        }
        let after = ins.uses().iter().filter_map(|v| late.get(v)).max().map(|n| n + if matches!(ins, Ins::Bin { op: BinOp::Mul, .. } | Ins::BinMem { op: BinOp::Mul, .. } | Ins::MulHigh { .. } | Ins::DivBy { .. } | Ins::Load { .. }) { 3 } else { 1 });
        for d in ins.defs() {
            made.insert(d);
            match after {
                Some(n) => late.insert(d, n),
                None => late.remove(&d),
            };
        }
    }
    if carried.iter().any(|v| late.get(v).is_some_and(|n| *n > 1)) {
        return None;
    }
    // (what the counter starts from each time the loop is entered: a number it's given on the only way there)
    let before = |to: B| {
        let mut from = f.order.iter().filter(|o| **o != b && matches!(&f.blocks[**o].term, Term::Jmp(t) if *t == to) || **o != b && matches!(&f.blocks[**o].term, Term::Br { yes, no, .. } if *yes == to || *no == to));
        from.next().filter(|_| from.next().is_none()).copied()
    };
    let (mut start, mut place) = (None, b);
    for _ in 0..4 {
        let Some(p) = before(place).filter(|_| writes[counter] == 2) else { break };
        start = f.blocks[p].ins.iter().find_map(|ins| if let Ins::Mov { dst, src: Op::I(c) } = ins && *dst == counter { Some(*c) } else { None });
        if start.is_some() {
            break;
        }
        place = p;
    }
    let rounds = match (start, bound) {
        (Some(from), Op::I(to)) => Some((to - from + by - 1).div_euclid(by).max(1)),
        _ => None,
    };
    let fits = match bound {
        Op::I(to) => i32::try_from(to - by).is_ok() && i32::try_from(to + 2 * by).is_ok(),
        // (one less than what the counter is below: a number still)
        Op::R(_) => by == 1,
    };
    (fits && rounds.is_none_or(|n| n >= FEWEST)).then(|| Loop { counter, at, by, bound: bound.clone(), wide, out, rounds, copies })
}

/// See the top of this file.
pub(super) fn by_two(f: &mut Func) {
    // (what a loop in vector registers leaves is a few rounds)
    let mut left: HashSet<V> = f.order.iter().flat_map(|b| &f.blocks[*b].ins).filter_map(|ins| if let Ins::Vector(k) = ins { Some([k.counter, k.counter_out]) } else { None }).flatten().collect();
    // (and it goes on from a copy of the counter)
    loop {
        let more: Vec<V> = f
            .order
            .iter()
            .flat_map(|b| &f.blocks[*b].ins)
            .filter_map(|ins| if let Ins::Mov { dst, src: Op::R(src) } | Ins::Ext { dst, src } | Ins::Narrow { dst, src, .. } = ins && left.contains(src) && !left.contains(dst) { Some(*dst) } else { None })
            .collect();
        if more.is_empty() {
            break;
        }
        left.extend(more);
    }
    let (reads, writes) = counts(f);
    for b in f.order.clone() {
        if f.scouts.iter().any(|(at, all)| *at == b || all.contains(&b)) {
            continue;
        }
        let Some(Loop { counter, at, by, bound, wide, out, rounds, copies }) = found(f, b, (&reads, &writes), &left) else { continue };
        let ins = f.blocks[b].ins.clone();

        // what's made in a round for that round alone has a register of its own in the second
        let mut names: HashMap<V, V> = HashMap::default();
        let mut early: HashSet<V> = HashSet::default();
        for (i, one) in ins.iter().enumerate() {
            early.extend(one.uses().iter().filter(|v| !ins[..i].iter().any(|before| before.writes(**v))));
        }
        for d in ins.iter().flat_map(|i| i.defs()) {
            let inside: usize = ins.iter().map(|i| i.uses().iter().filter(|v| **v == d).count()).sum();
            if !early.contains(&d) && !copies.contains(&d) && writes[d] == 1 && inside == reads[d] as usize && !names.contains_key(&d) {
                let new = f.fresh_as(d, false);
                if f.low.contains(&d) {
                    f.low.insert(new);
                }
                names.insert(d, new);
            }
        }
        let round = |n: i64| -> Vec<Ins> {
            ins.iter()
                .enumerate()
                // (the counter's copy is made once)
                .filter(|(i, one)| *i != at && !(n == 1 && one.defs().iter().any(|d| copies.contains(d))))
                .map(|(i, one)| {
                    let mut one = one.clone();
                    let on = |v: V| if v == counter { (n + i64::from(i > at)) * by } else if copies.contains(&v) { n * by } else { 0 };
                    for addr in one.addrs_mut() {
                        if let Base::Reg(v) = addr.base {
                            addr.disp += on(v);
                        }
                        if let Some((v, scale)) = addr.index {
                            addr.disp += on(v) * scale;
                        }
                    }
                    if n == 1 {
                        one.uses_mut().into_iter().for_each(|v| *v = *names.get(v).unwrap_or(v));
                        one.defs_mut().into_iter().for_each(|v| *v = *names.get(v).unwrap_or(v));
                    }
                    one
                })
                .collect()
        };
        let (first, second) = (round(0), round(1));
        // (nothing stored, and what's carried on from round to round read and written by one instruction: each beside its other)
        let beside = !ins.iter().any(|i| matches!(i, Ins::Store { .. } | Ins::MemBin { .. }))
            && ins.iter().enumerate().filter(|(i, _)| *i != at).flat_map(|(i, one)| one.defs().into_iter().map(move |d| (i, d))).filter(|(_, d)| !names.contains_key(d) && !copies.contains(d)).all(|(i, d)| {
                ins.iter().enumerate().all(|(k, other)| k == i || !other.writes(d) && !other.reads(d))
            });
        let mut both: Vec<Ins> = if beside {
            let (made, first): (Vec<Ins>, Vec<Ins>) = first.into_iter().partition(|one| one.defs().iter().any(|d| copies.contains(d)));
            made.into_iter().chain(first.into_iter().zip(second).flat_map(|(a, b)| [a, b])).collect()
        } else { first.into_iter().chain(second).collect() };
        both.push(Ins::Bin { op: BinOp::Add, wide, dst: counter, a: counter, b: Op::I(2 * by) });

        let weight = f.blocks[b].weight;
        let less = (weight / 8).max(1);
        let test = |bound: Op, yes: B, no: B| Term::Br { cc: Cc::L, wide, cmp: Cmp::Regs(counter, bound), yes, no };
        let two = f.blocks.len();
        let mut new = vec![two];
        let enter = match (rounds, &bound) {
            (Some(n), Op::I(to)) => {
                let term = if n % 2 == 0 { test(bound.clone(), two, out) } else { test(Op::I(to - by), two, b) };
                f.blocks.push(Block { ins: both, term, weight });
                two
            }
            _ => {
                let (enter, last) = (two + 1, two + 2);
                // (whether there's a second round, just as the loop would find out)
                let next = f.fresh(wide, false);
                let mut start = vec![Ins::Bin { op: BinOp::Add, wide, dst: next, a: counter, b: Op::I(by) }];
                let limit = match &bound {
                    Op::I(to) => Op::I(to - by),
                    Op::R(to) => {
                        let limit = f.fresh(wide, false);
                        start.push(Ins::Bin { op: BinOp::Add, wide, dst: limit, a: *to, b: Op::I(-by) });
                        Op::R(limit)
                    }
                };
                f.blocks.push(Block { ins: both, term: test(limit.clone(), two, last), weight });
                let term = Term::Br { cc: Cc::L, wide, cmp: Cmp::Regs(next, bound.clone()), yes: two, no: b };
                f.blocks.push(Block { ins: start, term, weight: less });
                f.blocks.push(Block { ins: Vec::new(), term: test(bound.clone(), b, out), weight: less });
                new = vec![enter, two, last];
                enter
            }
        };
        for &o in &f.order {
            if o != b {
                retarget(&mut f.blocks[o].term, b, enter);
            }
        }
        // (the one round left)
        f.blocks[b].term = Term::Jmp(out);
        f.blocks[b].weight = less;
        let place = f.order.iter().position(|o| *o == b).expect("a block that's looked at");
        f.order.splice(place..place, new);
        if rounds.is_some_and(|n| n % 2 == 0) {
            f.order.retain(|o| *o != b);
        }
        f.heads.iter_mut().filter(|h| **h == b).for_each(|h| *h = two);
    }
}
