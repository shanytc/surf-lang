//! An int that's mostly read as 64 bits, to say where something is, is kept as those 64 bits:
//!
//! ```c
//! int child = 2 * root + 1;                                    // lea eax, [rdx+rdx+1] / movsxd rax, eax
//! if (child >= end) break;                                     // cmp eax, r8d
//! if (child + 1 < end && a[child] < a[child + 1]) child++;     // cmp [rcx+rax*8], r9 / adc rax, 0
//! if (a[child] <= value) break;                                // mov r9, [rcx+rax*8]
//! a[root] = a[child]; root = child;                            // mov [rcx+rdx*8], r9 / mov rdx, rax
//! ```
//!
//! Kept as an int, `child` is made longer after every step, and the next round waits for each of those. (`walks` does this for one
//! that moves by the same in every round and that nothing else reads.)
//!
//! The number is the same one always: a step is done with 64 bits only where the int can't go past the greatest (or the least), as
//! a comparison on every way there says it's less than something; what any other instruction gives is made longer where it's made.
//! Everything that reads the int reads the lower half.

use super::*;

/// How many blocks are looked at for what's known of an int at a place.
const FAR: usize = 48;

/// What's known of ints at places in a function.
struct Bounds<'f> {
    f: &'f Func,
    preds: ByNumber<Vec<B>>,
}

/// An int's numbers: the least and the greatest it may be.
type Range = (i64, i64);

const ALL: Range = (i32::MIN as i64, i32::MAX as i64);
const NONE: Range = (i64::MAX, i64::MIN);

impl Bounds<'_> {
    /// What the way from `p` to `b` says of `v`: `p` ends in a comparison of it.
    fn on_the_way(&self, p: B, b: B, v: V) -> Range {
        let Term::Br { cc, wide: false, cmp, yes, no } = &self.f.blocks[p].term else { return ALL };
        if yes == no {
            return ALL;
        }
        let cc = if *yes == b { *cc } else { cc.negated() };
        // (`v cc other`)
        let (cc, other) = match cmp {
            Cmp::Regs(a, other) if *a == v => (cc, *other),
            Cmp::Regs(a, Op::R(other)) if *other == v => (turned(cc), Op::R(*a)),
            Cmp::Right(a, _) if *a == v => (cc, Op::R(NONE_AT_ALL)),
            Cmp::Left(_, 4, Op::R(other)) if *other == v => (turned(cc), Op::R(NONE_AT_ALL)),
            _ => return ALL,
        };
        let (low, high) = match other {
            Op::I(c) => (i64::from(c as i32), i64::from(c as i32)),
            Op::R(_) => ALL,
        };
        match cc {
            Cc::L => (ALL.0, high - 1),
            Cc::Le => (ALL.0, high),
            Cc::G => (low + 1, ALL.1),
            Cc::Ge => (low, ALL.1),
            Cc::E => (low, high),
            // (unsigned, below a number that isn't negative as an int)
            Cc::B if low == high && low >= 0 => (0, high - 1),
            Cc::Be if low == high && low >= 0 => (0, high),
            _ => ALL,
        }
    }

    /// What `v` may be before instruction `at` of block `b`: on each way there, from where it's set, what all the comparisons on that
    /// way say. `way`: the blocks after, on this one; a way that comes to one of them again says no more than the one without that
    /// round, as nothing in between changes `v`. `left`: how many more blocks may be looked at.
    fn at(&self, v: V, b: B, at: usize, way: &mut Vec<B>, left: &mut usize) -> Range {
        if let Some(ins) = self.f.blocks[b].ins[..at].iter().rev().find(|ins| ins.writes(v)) {
            return match ins {
                Ins::Mov { src: Op::I(c), .. } => (i64::from(*c as i32), i64::from(*c as i32)),
                Ins::Load { size: size @ (1 | 2), signed: false, .. } => (0, (1 << (8 * u32::from(*size))) - 1),
                Ins::Bin { op: BinOp::And, wide: false, b: Op::I(c @ 0..=0x7FFF_FFFF), .. } => (0, *c),
                Ins::Set { .. } => (0, 1),
                _ => ALL,
            };
        }
        let Some(before) = self.preds.get(&b).filter(|_| b != self.f.order[0]) else { return ALL };
        before.iter().fold(NONE, |known, &p| {
            if known == ALL {
                return ALL;
            }
            let said = self.on_the_way(p, b, v);
            let there = if way.contains(&p) {
                NONE
            } else if *left > 0 {
                *left -= 1;
                way.push(p);
                let there = self.at(v, p, self.f.blocks[p].ins.len(), way, left);
                way.pop();
                there
            } else {
                ALL
            };
            let here = (said.0.max(there.0), said.1.min(there.1));
            (known.0.min(here.0), known.1.max(here.1))
        })
    }

    /// Whether `v` and `by` more is an int before instruction `at` of block `b`.
    fn fits(&self, v: V, by: i64, b: B, at: usize) -> bool {
        let (low, high) = self.at(v, b, at, &mut Vec::new(), &mut FAR.clone());
        by == 0 || if by > 0 { high.max(low) + by <= ALL.1 } else { low.min(high) + by >= ALL.0 }
    }
}

/// No register: what's in memory.
const NONE_AT_ALL: V = V::MAX;

/// The comparison with its sides the other way round.
fn turned(cc: Cc) -> Cc {
    match cc {
        Cc::L => Cc::G,
        Cc::G => Cc::L,
        Cc::Le => Cc::Ge,
        Cc::Ge => Cc::Le,
        Cc::B => Cc::A,
        Cc::A => Cc::B,
        Cc::Be => Cc::Ae,
        Cc::Ae => Cc::Be,
        other => other,
    }
}

/// Whether `ins` reads no more of `v` than an int: its lower half.
fn reads_half(ins: &Ins, f: &Func, v: V) -> bool {
    let in_it = |cmp: &Cmp| match cmp {
        Cmp::Regs(a, b) => *a == v || matches!(b, Op::R(b) if *b == v),
        Cmp::Left(_, _, b) => matches!(b, Op::R(b) if *b == v),
        Cmp::Right(a, _) => *a == v,
        _ => true,
    };
    let half = |cmp: &Cmp, wide: bool| !in_it(cmp) || !wide && matches!(cmp, Cmp::Regs(..) | Cmp::Left(_, 4, _) | Cmp::Right(..));
    match ins {
        Ins::Mov { dst, .. } => !f.wide[*dst],
        Ins::Ext { .. } | Ins::Range { checked: false, .. } => true,
        Ins::Bin { wide, .. } | Ins::Shift { wide, .. } | Ins::ShiftZeros { wide, .. } | Ins::BinMem { wide, low: None, .. } => !wide,
        Ins::Store { size, .. } | Ins::MemBin { size, .. } => *size == 4,
        Ins::Lea { dst, .. } => !f.wide[*dst],
        Ins::Adc { dst, a, cmp, wide, .. } => (*a != v || !f.wide[*dst]) && half(cmp, *wide),
        Ins::Set { cmp, wide, .. } => half(cmp, *wide),
        Ins::Cmov { cmp, wide, long, .. } => !long && half(cmp, *wide),
        Ins::Call { .. } => true,
        _ => false,
    }
}

/// What one of the ints' definitions is once they're kept as 64 bits.
#[derive(Clone, Copy, PartialEq)]
enum Made {
    /// with 64 bits too, or a copy of another of them
    Same,
    /// an int that's never negative, as its 32 bits with 0s above are: made longer, for nothing
    Natural,
    /// made longer
    Longer,
}

/// Keeps those of `f` that are worth it so. Whether there were any.
pub(super) fn longer(f: &mut Func) -> bool {
    if f.heads.is_empty() || !some(f, |ins| matches!(ins, Ins::Ext { .. })) {
        return false;
    }
    let n = f.wide.len();
    // what each int's read as 64 bits is worth, and whether it may be kept so
    let mut worth = vec![0u64; n];
    let mut fine: Vec<bool> = (0..n).map(|v| !f.wide[v] && !f.float[v]).collect();
    for &b in &f.order {
        let block = &f.blocks[b];
        for ins in &block.ins {
            if let Ins::Ext { src, .. } = ins {
                worth[*src] += block.weight;
            }
            for v in ins.uses() {
                fine[v] = fine[v] && reads_half(ins, f, v);
            }
            if matches!(ins, Ins::Vector(_) | Ins::Params(_) | Ins::DivRem { .. }) {
                ins.defs().into_iter().for_each(|v| fine[v] = false);
            }
        }
        let half = matches!(&block.term, Term::Br { wide: false, cmp: Cmp::Regs(..) | Cmp::Left(_, 4, _) | Cmp::Right(..), .. });
        if !half {
            block.term.uses().into_iter().for_each(|v| fine[v] = false);
        }
    }
    if !(0..n).any(|v| fine[v] && worth[v] >= 8) {
        return false;
    }
    // those copied from one to another, or made from one by a step, are kept the same way: together they're worth it or not
    let mut of: Vec<V> = (0..n).collect();
    fn top(of: &mut [V], mut v: V) -> V {
        while of[v] != v {
            of[v] = of[of[v]];
            v = of[v];
        }
        v
    }
    let mut defs: Vec<(B, usize, V)> = Vec::new();
    for &b in &f.order {
        for (i, ins) in f.blocks[b].ins.iter().enumerate() {
            for d in ins.defs() {
                if fine[d] {
                    defs.push((b, i, d));
                }
            }
            if let Ins::Mov { dst, src: Op::R(a) } | Ins::Bin { op: BinOp::Add | BinOp::Sub, wide: false, dst, a, b: Op::I(_) } | Ins::Adc { dst, a, .. } = ins
                && fine[*dst]
                && fine[*a]
            {
                let (x, y) = (top(&mut of, *dst), top(&mut of, *a));
                of[x] = y;
            }
        }
    }
    let mut total = vec![0u64; n];
    for v in 0..n {
        if fine[v] {
            total[top(&mut of, v)] += worth[v];
        }
    }
    let within: Vec<bool> = (0..n).map(|v| fine[v] && total[top(&mut of, v)] >= 8).collect();
    let bounds = Bounds { f, preds: own::preds(f) };
    let made: Vec<Made> = defs
        .iter()
        .map(|&(b, i, v)| {
            if !within[v] {
                return Made::Longer;
            }
            match &f.blocks[b].ins[i] {
                Ins::Mov { src: Op::I(_), .. } | Ins::Load { size: 4, .. } => Made::Same,
                Ins::Mov { src: Op::R(a), .. } if within[*a] => Made::Same,
                Ins::Bin { op: op @ (BinOp::Add | BinOp::Sub), wide: false, a, b: Op::I(c), .. } if within[*a] && bounds.fits(*a, if *op == BinOp::Add { i64::from(*c as i32) } else { -i64::from(*c as i32) }, b, i) => Made::Same,
                Ins::Adc { a, .. } if within[*a] && bounds.fits(*a, 1, b, i) => Made::Same,
                Ins::Load { .. } | Ins::Set { .. } | Ins::Bin { op: BinOp::And, b: Op::I(0..=0x7FFF_FFFF), .. } => Made::Natural,
                _ => Made::Longer,
            }
        })
        .collect();
    let mut cost = vec![0u64; n];
    for (&(b, _, v), made) in defs.iter().zip(&made) {
        if *made == Made::Longer {
            cost[top(&mut of, v)] += f.blocks[b].weight;
        }
    }
    let kept: Vec<bool> = (0..n).map(|v| within[v] && { let t = top(&mut of, v); total[t] > cost[t] }).collect();
    if !kept.contains(&true) {
        return false;
    }
    let made: HashMap<(B, usize, V), Made> = defs.into_iter().zip(made).filter(|((.., v), _)| kept[*v]).collect();
    (0..n).filter(|v| kept[*v]).for_each(|v| f.wide[v] = true);
    for at in 0..f.order.len() {
        let b = f.order[at];
        let ins = std::mem::take(&mut f.blocks[b].ins);
        let mut new = Vec::with_capacity(ins.len() + 4);
        for (i, mut ins) in ins.into_iter().enumerate() {
            if let Ins::Ext { dst, src } | Ins::Range { dst, src, checked: false, .. } = ins
                && kept[src]
            {
                ins = Ins::Mov { dst, src: Op::R(src) };
            }
            let mut after = Vec::new();
            for v in ins.defs() {
                let Some(made) = made.get(&(b, i, v)) else { continue };
                if *made != Made::Same {
                    let half = f.fresh(false, false);
                    ins.defs_mut().into_iter().filter(|d| **d == v).for_each(|d| *d = half);
                    after.push(Ins::Ext { dst: v, src: half });
                    continue;
                }
                match &mut ins {
                    Ins::Mov { src: Op::I(c), .. } => *c = i64::from(*c as i32),
                    Ins::Load { signed, .. } => *signed = true,
                    Ins::Bin { wide, b: Op::I(c), .. } => {
                        *wide = true;
                        *c = i64::from(*c as i32);
                    }
                    _ => {}
                }
            }
            new.push(ins);
            new.append(&mut after);
        }
        f.blocks[b].ins = new;
    }
    true
}
