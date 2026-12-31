//! A number's bits turned round, `(x << 7) | (x >> 25)`: one `ror`, not two shifts of two copies put together.

use super::*;

/// The turns in `f` (`Ins::Turn`): of an unsigned 32-bit number (whose shift to the right is an int's with the copies of
/// the sign taken off) or a 64-bit one, by a number known here, its two parts put together by `|`, `^` or `+`.
pub(super) fn turns(f: &mut Func) {
    let has = |f: &Func| f.order.iter().any(|&b| f.blocks[b].ins.iter().any(|i| matches!(i, Ins::Shift { left: true, count: Op::I(_), .. })));
    let other = |ins: &Ins| matches!(ins, Ins::ShiftZeros { wide: true, count: Op::I(_), .. } | Ins::Shift { left: false, wide: false, count: Op::I(_), .. });
    if !has(f) || !some(f, other) {
        return;
    }
    let counted = counts(f);
    let (reads, writes) = &*counted;
    for b in f.order.clone() {
        let mut at: ByNumber<usize> = Default::default();
        let mut gone: Vec<usize> = Vec::new();
        for i in 0..f.blocks[b].ins.len() {
            let ins = &f.blocks[b].ins;
            let found = if let Ins::Bin { op: BinOp::Or | BinOp::Xor | BinOp::Add, wide, dst, a, b: Op::R(second) } = ins[i] {
                let once = |v: V| (reads[v] == 1 && writes[v] == 1).then(|| at.get(&v).copied()).flatten();
                let turned = |left: V, right: V| {
                    let l = once(left)?;
                    let Ins::Shift { left: true, wide: w, a: x, count: Op::I(up), .. } = ins[l] else { return None };
                    let r = once(right)?;
                    let bits = if wide { 64 } else { 32 };
                    if w != wide || !(1..bits).contains(&up) {
                        return None;
                    }
                    let mut parts = vec![l, r];
                    match ins[r] {
                        Ins::ShiftZeros { wide: true, a: y, count: Op::I(down), .. } if wide && y == x && up + down == 64 => {}
                        Ins::Bin { op: BinOp::And, wide: false, a: shifted, b: Op::I(mask), .. } if !wide && mask == (1i64 << up) - 1 => {
                            let s = once(shifted)?;
                            if !matches!(ins[s], Ins::Shift { left: false, wide: false, a: y, count: Op::I(down), .. } if y == x && up + down == 32) {
                                return None;
                            }
                            parts.push(s);
                        }
                        _ => return None,
                    }
                    // (what's turned is still what it was)
                    let first = *parts.iter().min()?;
                    (!ins[first..i].iter().any(|n| n.writes(x))).then_some((x, bits - up, parts))
                };
                turned(a, second).or_else(|| turned(second, a)).map(|(x, by, parts)| (Ins::Turn { wide, dst, a: x, by: by as u8 }, parts))
            } else {
                None
            };
            if let Some((made, parts)) = found {
                f.blocks[b].ins[i] = made;
                gone.extend(parts);
            }
            for d in f.blocks[b].ins[i].defs() {
                at.insert(d, i);
            }
        }
        if !gone.is_empty() {
            let mut n = 0;
            f.blocks[b].ins.retain(|_| {
                n += 1;
                !gone.contains(&(n - 1))
            });
        }
    }
}
