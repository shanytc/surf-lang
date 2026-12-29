//! `f32`s kept as they are.
//!
//! A function is first made with every float a double: an `f32` is the double of its value, made one where it's read,
//! and after each operation rounded to an `f32` and made a double again. That's two conversions each time, for a result
//! that's the same to the last bit as the `f32`s' own operation gives (a double has more than twice an `f32`'s digits and
//! two: rounded to it first, a sum, product, quotient or root rounds to the same `f32`).
//!
//! `singles` finds the registers that hold nothing but `f32`s and makes them hold those (`Func::single`): their
//! operations are `addss`, `mulss`, ..., with a conversion only where a double is wanted.
//!
//! ```text
//! y[i] += k * x[i]        cvtss2sd, mulsd, cvtsd2ss, cvtss2sd, cvtss2sd, addsd, cvtsd2ss, cvtss2sd, cvtsd2ss, movss
//!                      -> movss, mulss, addss, movss
//! ```
use super::*;

/// The double with these bits, if it's an `f32`'s value: that one's bits.
pub(super) fn as_single(bits: u64) -> Option<u32> {
    let x = f64::from_bits(bits);
    (f64::from(x as f32).to_bits() == bits).then(|| (x as f32).to_bits())
}

/// Whether `ins` can take `f32`s as they are where it reads registers that are `ones`: all it reads, or none.
fn takes(ins: &Ins, ones: &[bool]) -> bool {
    match ins {
        Ins::FRound { .. } | Ins::FStore { single: true, .. } | Ins::FToInt { .. } | Ins::FZero { .. } => true,
        Ins::Vector(k) => k.real && k.size == 4,
        Ins::FMov { dst, .. } | Ins::FNeg { dst, .. } | Ins::FAbs { dst, .. } | Ins::FSqrt { dst, .. } => ones[*dst],
        Ins::FBin { dst, a, b, .. } => ones[*dst] && ones[*a] && ones[*b],
        Ins::FSelect { dst, a, b, yes, no, .. } => [dst, a, b, yes, no].iter().all(|v| ones[**v]),
        Ins::FSet { a, b, .. } => ones[*a] && ones[*b],
        _ => false,
    }
}

fn term_takes(term: &Term, ones: &[bool]) -> bool {
    matches!(term, Term::Br { cmp: Cmp::Float(a, b), .. } if ones[*a] && ones[*b])
}

/// See the top of this file.
pub(super) fn singles(f: &mut Func) {
    if !f.order.iter().any(|b| f.blocks[*b].ins.iter().any(|ins| matches!(ins, Ins::FLoad { single: true, .. } | Ins::FStore { single: true, .. } | Ins::FBin { single: true, .. } | Ins::FRound { .. }))) {
        return;
    }
    let n = f.wide.len();
    // (those read only to be rounded: what they'd be with an `f32`'s digits is all that's asked)
    let mut rounded: Vec<bool> = f.float.clone();
    let mut written = vec![false; n];
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            if !matches!(ins, Ins::FRound { .. } | Ins::FStore { single: true, .. }) {
                ins.uses().iter().for_each(|v| rounded[*v] = false);
            }
            ins.defs().iter().for_each(|v| written[*v] = true);
        }
        f.blocks[b].term.each_use(|v| rounded[v] = false);
    }
    let mut ones: Vec<bool> = (0..n).map(|v| f.float[v] && written[v] && !f.pairs.contains_key(&v)).collect();
    // (fewer each time, until every one left is made of `f32`s wherever it's written)
    loop {
        let mut any = false;
        for &b in &f.order {
            for ins in &f.blocks[b].ins {
                let fine = match ins {
                    Ins::FRound { .. } | Ins::FLoad { single: true, .. } => true,
                    Ins::Vector(k) => k.real && k.size == 4,
                    Ins::FConst { bits, .. } => as_single(*bits).is_some(),
                    Ins::FMov { src: a, .. } | Ins::FNeg { a, .. } | Ins::FAbs { a, .. } => ones[*a],
                    Ins::FSelect { a, b, yes, no, .. } => [a, b, yes, no].iter().all(|v| ones[**v]),
                    Ins::FBin { op, dst, a, b, single } => *op != FOp::Bits && (*single || rounded[*dst] && ones[*a] && ones[*b]),
                    Ins::FSqrt { dst, a } => rounded[*dst] && ones[*a],
                    Ins::FFromInt { wide: false, dst, .. } => rounded[*dst],
                    _ => false,
                };
                if !fine {
                    for d in ins.defs() {
                        if ones[d] && !(f.exact.contains(&d) && matches!(ins, Ins::Params(_) | Ins::Call { .. })) {
                            ones[d] = false;
                            any = true;
                        }
                    }
                }
            }
        }
        if any {
            continue;
        }
        // (one that's only read, copied or a number is as well a double where nothing takes it as an `f32`)
        let mut wanted = vec![false; n];
        for &b in &f.order {
            for ins in &f.blocks[b].ins {
                if takes(ins, &ones) {
                    ins.uses().iter().for_each(|v| wanted[*v] = true);
                }
                if let Ins::FBin { dst, .. } | Ins::FSqrt { dst, .. } = ins {
                    wanted[*dst] = true;
                }
            }
            if term_takes(&f.blocks[b].term, &ones) {
                f.blocks[b].term.each_use(|v| wanted[v] = true);
            }
        }
        for v in 0..n {
            if ones[v] && !wanted[v] {
                ones[v] = false;
                any = true;
            }
        }
        if !any {
            break;
        }
    }
    if !ones.contains(&true) {
        return;
    }
    // Where a double is wanted: made where the `f32` is written, or where it's read, what's run less often.
    let (mut made, mut read) = (vec![0u64; n], vec![0u64; n]);
    let mut numbers: Vec<Option<u64>> = vec![None; n];
    let mut times = vec![0u32; n];
    for &b in &f.order {
        let weight = f.blocks[b].weight;
        for ins in &f.blocks[b].ins {
            for d in ins.defs() {
                made[d] += weight;
                times[d] += 1;
                if let Ins::FConst { bits, .. } = ins {
                    numbers[d] = Some(*bits);
                }
            }
            if !takes(ins, &ones) {
                ins.uses().iter().for_each(|v| read[*v] += weight);
            }
        }
        if !term_takes(&f.blocks[b].term, &ones) {
            f.blocks[b].term.each_use(|v| read[v] += weight);
        }
    }
    let mut doubles: Vec<Option<V>> = vec![None; n];
    for v in 0..n {
        if ones[v] {
            f.single[v] = true;
            if read[v] > 0 && made[v] <= read[v] {
                doubles[v] = Some(f.fresh_float(false));
            }
        }
    }
    let widened = |dst: V, v: V| match numbers[v] {
        Some(bits) if times[v] == 1 => Ins::FConst { dst, bits },
        _ => Ins::FRound { dst, src: v },
    };
    for b in f.order.clone() {
        let mut out = Vec::new();
        // (`uses`' `f32`s as doubles)
        let as_doubles = |f: &mut Func, uses: Vec<&mut V>, out: &mut Vec<Ins>| {
            let mut here: Vec<(V, V)> = Vec::new();
            for u in uses {
                let v = *u;
                if v >= n || !ones[v] {
                    continue;
                }
                *u = match (doubles[v], here.iter().find(|(x, _)| *x == v)) {
                    (Some(d), _) => d,
                    (None, Some((_, d))) => *d,
                    (None, None) => {
                        let d = f.fresh_float(false);
                        out.push(widened(d, v));
                        here.push((v, d));
                        d
                    }
                };
            }
        };
        for mut ins in std::mem::take(&mut f.blocks[b].ins) {
            if !takes(&ins, &ones) {
                as_doubles(f, ins.uses_mut(), &mut out);
            }
            let mut after = Vec::new();
            match ins {
                // (both `f32`s, or a copy that makes a double)
                Ins::FRound { dst, src } if ones[dst] && ones.get(src) == Some(&true) => ins = Ins::FMov { dst, src },
                Ins::FBin { op, dst, a, b, single } if ones[dst] => {
                    if ones.get(a) != Some(&true) || ones.get(b) != Some(&true) {
                        let whole = f.fresh_float(false);
                        ins = Ins::FBin { op, dst: whole, a, b, single: false };
                        after.push(Ins::FRound { dst, src: whole });
                    } else if !single {
                        ins = Ins::FBin { op, dst, a, b, single: true };
                    }
                }
                Ins::Params(_) | Ins::Call { .. } => {
                    for d in ins.defs_mut() {
                        if ones[*d] {
                            let whole = f.fresh_float(false);
                            after.push(Ins::FRound { dst: *d, src: whole });
                            *d = whole;
                        }
                    }
                }
                _ => {}
            }
            let defs = ins.defs();
            out.push(ins);
            let more: Vec<V> = after.iter().flat_map(|ins| ins.defs()).collect();
            out.extend(after);
            for d in defs.iter().chain(&more) {
                if let Some(Some(double)) = doubles.get(*d) {
                    out.push(widened(*double, *d));
                }
            }
        }
        let mut term = std::mem::replace(&mut f.blocks[b].term, Term::Open);
        if !term_takes(&term, &ones) {
            as_doubles(f, term.uses_mut(), &mut out);
        }
        f.blocks[b].term = term;
        f.blocks[b].ins = out;
    }
}
