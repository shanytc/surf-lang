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
//!
//! A loop whose rounds wait for each other (`s += a[i]` of real numbers, one after another) is no faster for it over a long array, but
//! it is over a short one: the processor remembers how the last few dozen jumps went, and so where an array of 40 ends after 20
//! turns, but not after 40.
//!
//! ```text
//! s += a[i]; c[i] = s;    40 real numbers: 53 -> 47 ms, 3,000,000 times
//! h = (h ^ a[i]) * P      12 bytes: 19.4 -> 17.5 cycles
//! ```
//!
//! The last kind takes four rounds a turn where there are as many (16.5): its products wait in one of the processor's queues, and the
//! less there is besides them, the more of what comes after the loop is begun before it's done.
use super::*;

/// The most instructions of a loop, its count one of them, and the fewest rounds worth it.
const MOST: usize = 9;
const FEWEST: i64 = 8;
/// How many rounds are looked at for how long each waits for the one before.
const WAITING: u32 = 6;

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
    /// whether each round waits for the one before, and writes nothing
    waits: bool,
}

/// Whether nothing `block` writes to memory is where it reads, but by the way of another register.
fn apart(block: &Block) -> bool {
    let (mut read, mut written) = (Vec::new(), Vec::new());
    for ins in &block.ins {
        let place = ins.clone().addrs_mut().map(|a| (format!("{:?}", a.base), a.index.map(|(v, _)| v))).next();
        let Some(place) = place else { continue };
        match ins {
            Ins::Store { .. } | Ins::FStore { .. } => written.push(place),
            Ins::MemBin { .. } => return false,
            _ => read.push(place),
        }
    }
    !written.iter().any(|w| read.contains(w))
}

/// How often `v` is part of an address in `ins`.
fn placed(ins: &Ins, v: V) -> usize {
    ins.clone().addrs_mut().map(|a| usize::from(matches!(a.base, Base::Reg(r) if r == v)) + usize::from(a.index.is_some_and(|(r, _)| r == v))).sum()
}

fn times(ins: &Ins, v: V) -> usize {
    ins.uses().iter().filter(|u| **u == v).count()
}

fn found(f: &Func, b: B, (reads, writes): (&[u32], &[u32]), left: &NumberSet) -> Option<Loop> {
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
        let known = ins.pure() || matches!(ins, Ins::Load { .. } | Ins::Store { .. } | Ins::BinMem { .. } | Ins::MemBin { .. } | Ins::FLoad { .. } | Ins::FStore { .. } | Ins::FBinMem { .. });
        // (the counter is only part of where something is)
        let placed = placed(ins, counter);
        let defs = ins.defs();
        if !known
            || times(ins, counter) != placed
            || defs.iter().any(|d| *d == counter || *bound == Op::R(*d))
            || defs.iter().chain(ins.uses().iter()).any(|v| f.pairs.contains_key(v))
            || matches!(ins, Ins::Lea { .. }) && placed > 0 && i > at
        {
            return None;
        }
    }
    // (a round that waits for the last one's product, or for more than one step from it, gains nothing: how much later each round is
    // done than the one before, once they're all waiting. A copy is no step)
    let mut ready: ByNumber<u32> = Default::default();
    let mut done = [0; 2];
    for round in 0..2 * WAITING {
        for ins in &block.ins {
            let step = match ins {
                Ins::Mov { src: Op::R(_), .. } | Ins::FMov { .. } => 0,
                Ins::Bin { op: BinOp::Mul, .. } | Ins::BinMem { op: BinOp::Mul, .. } | Ins::MulHigh { .. } | Ins::DivBy { .. } | Ins::Load { .. } | Ins::FBin { .. } | Ins::FBinMem { .. } => 3,
                _ => 1,
            };
            let after = ins.uses().iter().filter(|v| **v != counter).filter_map(|v| ready.get(v)).max().copied();
            let written = ins.uses().iter().any(|v| *v != counter && block.ins.iter().any(|i| i.writes(*v)));
            for d in ins.defs() {
                match after {
                    Some(n) => ready.insert(d, n + step),
                    None if written => ready.insert(d, step),
                    None => ready.remove(&d),
                };
            }
        }
        done[usize::from(round >= WAITING)] = ready.values().copied().max().unwrap_or(0);
    }
    // (but one of real numbers: see above. Nor is what it wrote read a round or a few later, from memory: that would be slower)
    let reals = !f.of_runtime && block.ins.iter().any(|ins| ins.defs().iter().any(|d| f.float[*d]));
    // (and one that only reads, to work out a number from all there is, one after another: a hash)
    let reads_only = !f.of_runtime && block.ins.iter().any(|ins| matches!(ins, Ins::Load { .. })) && !block.ins.iter().any(Ins::stores);
    let waits = done[1].saturating_sub(done[0]) > WAITING;
    if waits && !(reals && apart(block) || reads_only) {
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
    (fits && rounds.is_none_or(|n| n >= FEWEST)).then(|| Loop { counter, at, by, bound: bound.clone(), wide, out, rounds, copies, waits: waits && reads_only })
}

/// `ins`, some rounds of a loop, where what's handed on from round to round (`before = last; last = next;`) isn't copied in each: the
/// next one reads it where it is, and only what the last round leaves is put in its place, at the end. None where nothing's handed on
/// like that, or where it is may be written before it's read.
fn renamed(f: &Func, ins: &[Ins], stays: &dyn Fn(V) -> bool) -> Option<Vec<Ins>> {
    let copy = |one: &Ins| match one {
        Ins::Mov { dst, src: Op::R(src) } if f.wide[*dst] == f.wide[*src] && !f.float[*dst] && !stays(*dst) => Some((*dst, *src)),
        _ => None,
    };
    let handed: NumberSet = ins.iter().filter_map(copy).map(|(dst, _)| dst).filter(|dst| ins.iter().all(|one| !one.writes(*dst) || copy(one).is_some())).collect();
    if handed.is_empty() {
        return None;
    }
    let mut at: ByNumber<V> = Default::default();
    let mut out = Vec::new();
    for one in ins {
        if let Some((dst, src)) = copy(one).filter(|(dst, _)| handed.contains(dst)) {
            at.insert(dst, at.get(&src).copied().unwrap_or(src));
            continue;
        }
        let mut one = one.clone();
        one.uses_mut().into_iter().for_each(|v| *v = at.get(v).copied().unwrap_or(*v));
        if one.defs().iter().any(|d| at.values().any(|v| v == d)) {
            return None;
        }
        out.push(one);
    }
    // (each once nothing waiting is read from it)
    let mut left: Vec<(V, V)> = handed.iter().filter_map(|dst| at.get(dst).map(|src| (*dst, *src))).filter(|(dst, src)| dst != src).collect();
    left.sort_unstable();
    while !left.is_empty() {
        let next = left.iter().position(|(dst, _)| left.iter().all(|(_, src)| src != dst))?;
        let (dst, src) = left.remove(next);
        out.push(Ins::Mov { dst, src: Op::R(src) });
    }
    Some(out)
}

/// See the top of this file.
pub(super) fn by_two(f: &mut Func) {
    // (what a loop in vector registers leaves is a few rounds)
    let mut left: NumberSet = f.order.iter().flat_map(|b| &f.blocks[*b].ins).filter_map(|ins| if let Ins::Vector(k) = ins { Some([k.counter, k.counter_out]) } else { None }).flatten().collect();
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
    let counted = counts(f);
    let (reads, writes) = &*counted;
    for b in f.order.clone() {
        if f.scouts.iter().any(|(at, all)| *at == b || all.contains(&b)) {
            continue;
        }
        let Some(Loop { counter, at, by, bound, wide, out, rounds, copies, waits }) = found(f, b, (&reads, &writes), &left) else { continue };
        let ins = f.blocks[b].ins.clone();

        // what's made in a round for that round alone has a register of its own in the second
        let mut names: ByNumber<V> = Default::default();
        let mut early: NumberSet = Default::default();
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
                .filter(|(i, one)| *i != at && !(n >= 1 && one.defs().iter().any(|d| copies.contains(d))))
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
                    if n >= 1 {
                        one.uses_mut().into_iter().for_each(|v| *v = *names.get(v).unwrap_or(v));
                        one.defs_mut().into_iter().for_each(|v| *v = *names.get(v).unwrap_or(v));
                    }
                    one
                })
                .collect()
        };
        let (first, second) = (round(0), round(1));
        // (nothing stored, and what's carried on from round to round read and written by one instruction: each beside its other)
        let beside = !ins.iter().any(Ins::stores)
            && ins.iter().enumerate().filter(|(i, _)| *i != at).flat_map(|(i, one)| one.defs().into_iter().map(move |d| (i, d))).filter(|(_, d)| !names.contains_key(d) && !copies.contains(d)).all(|(i, d)| {
                ins.iter().enumerate().all(|(k, other)| k == i || !other.writes(d) && !other.reads(d))
            });
        let mut both: Vec<Ins> = if beside {
            let (made, first): (Vec<Ins>, Vec<Ins>) = first.into_iter().partition(|one| one.defs().iter().any(|d| copies.contains(d)));
            made.into_iter().chain(first.into_iter().zip(second).flat_map(|(a, b)| [a, b])).collect()
        } else {
            let all: Vec<Ins> = first.into_iter().chain(second).collect();
            let stays = |v: V| v == counter || copies.contains(&v) || bound == Op::R(v);
            renamed(f, &all, &stays).unwrap_or(all)
        };
        both.push(Ins::Bin { op: BinOp::Add, wide, dst: counter, a: counter, b: Op::I(2 * by) });
        let mut four: Vec<Ins> = (0..4).flat_map(&round).collect();
        four.push(Ins::Bin { op: BinOp::Add, wide, dst: counter, a: counter, b: Op::I(4 * by) });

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
                let (mut enter, last) = (two + 1, two + 2);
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
                if let (true, Op::R(to)) = (waits, &bound) {
                    // (four at once first, as long as there are as many: how many are left is above 0, and a number without a
                    // sign, however far from each other the two are; the counter and 3 may be past the last int)
                    let (many, four_at_once, rest) = (last + 1, last + 2, last + 3);
                    let (rounds, limit) = (f.fresh(wide, false), f.fresh(wide, false));
                    let start = vec![
                        Ins::Bin { op: BinOp::Sub, wide, dst: rounds, a: *to, b: Op::R(counter) },
                        Ins::Bin { op: BinOp::Add, wide, dst: limit, a: *to, b: Op::I(-3 * by) },
                    ];
                    let term = Term::Br { cc: Cc::Ae, wide, cmp: Cmp::Regs(rounds, Op::I(4)), yes: four_at_once, no: enter };
                    f.blocks.push(Block { ins: start, term, weight: less });
                    f.blocks.push(Block { ins: four, term: test(Op::R(limit), four_at_once, rest), weight });
                    f.blocks.push(Block { ins: Vec::new(), term: test(bound.clone(), enter, out), weight: less });
                    f.blocks[two].weight = less;
                    new = vec![many, four_at_once, rest, enter, two, last];
                    enter = many;
                }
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
