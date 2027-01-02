//! Bytes put together to a number one at a time, read at once instead.
//!
//! A file or a packet has its numbers in an order of its own, and a program that reads them on any processor says so byte by
//! byte: `p[0] << 24 | p[1] << 16 | p[2] << 8 | p[3]`. That's a number read the other way round, `mov` and `bswap`, and
//! `p[0] | p[1] << 8` is one just read. For each value it's followed where each of its bytes comes from: from which byte of
//! memory, or of another value. Where those of a sum are 2, 4 or 8 next to each other, one way or the other, that's what it's
//! made of.
//!
//! ```text
//!     movzx edx, byte ptr [rcx]; shl edx, 8; movzx eax, byte ptr [rcx+1]; or eax, edx   ->   movzx eax, word ptr [rcx]; ror ax, 8
//!     x >> 24 | x >> 8 & 0xFF00 | x << 8 & 0xFF0000 | x << 24                           ->   bswap eax
//! ```
use super::*;

/// What a byte of a value is.
#[derive(Clone, Copy, PartialEq)]
enum Byte {
    Any,
    Number(u8),
    /// so many bytes on in a source
    Of(usize, i64),
}

type Bytes = [Byte; 8];

/// Where bytes come from: a register or a place in memory, as it was then (how often each register was written before, and memory).
#[derive(Clone, PartialEq)]
enum Source {
    Reg(V, u32),
    Place { base: Base, base_at: u32, index: Option<(V, i64)>, index_at: u32, memory: u32 },
}

const ZERO: Byte = Byte::Number(0);

/// The bytes of number `n`, of a value of `size` bytes.
fn number(n: i64, size: usize) -> Bytes {
    let all = n.to_le_bytes();
    std::array::from_fn(|i| if i < size { Byte::Number(all[i]) } else { ZERO })
}

/// `bytes` moved `by` bytes up (or down), `fill` where there are no others.
fn moved(bytes: &Bytes, size: usize, by: i64, fill: Byte) -> Bytes {
    std::array::from_fn(|i| {
        if i >= size {
            return ZERO;
        }
        match usize::try_from(i as i64 - by) {
            Ok(from) if from < size => bytes[from],
            Ok(_) => fill,
            Err(_) => ZERO,
        }
    })
}

/// Whether the highest bit of a value of `size` bytes is known to be 0.
fn not_below_zero(bytes: &Bytes, size: usize) -> bool {
    matches!(bytes[size - 1], Byte::Number(n) if n < 0x80)
}

/// What a value is, if it's `n` bytes next to each other: how many, whose, the first of them, and whether they're the other way
/// round.
fn whole(bytes: &Bytes, size: usize) -> Option<(usize, usize, i64, bool)> {
    let n = bytes[..size].iter().position(|b| *b == ZERO).unwrap_or(size);
    if !matches!(n, 2 | 4 | 8) || bytes[n..size].iter().any(|b| *b != ZERO) {
        return None;
    }
    let Byte::Of(source, first) = bytes[0] else { return None };
    let is = |step: i64| (0..n).all(|i| bytes[i] == Byte::Of(source, first + step * i as i64));
    if is(1) {
        Some((n, source, first, false))
    } else if is(-1) {
        Some((n, source, first - (n as i64 - 1), true))
    } else {
        None
    }
}

/// See above.
pub(super) fn swaps(f: &mut Func) {
    super::kept::unless_changed(f, found);
}

/// (whether it changed anything)
fn found(f: &mut Func) -> bool {
    let mut changed = false;
    let some = |f: &Func, what: fn(&Ins) -> bool| f.order.iter().any(|b| f.blocks[*b].ins.iter().any(what));
    if !some(f, |ins| matches!(ins, Ins::Shift { left: true, count: Op::I(c), .. } if c % 8 == 0)) || !some(f, |ins| matches!(ins, Ins::Bin { op: BinOp::Or | BinOp::Xor | BinOp::Add, b: Op::R(_), .. })) {
        return changed;
    }
    for b in f.order.clone() {
        let some = |what: fn(&Ins) -> bool| f.blocks[b].ins.iter().any(what);
        if !some(|ins| matches!(ins, Ins::Shift { left: true, count: Op::I(c), .. } if c % 8 == 0)) || !some(|ins| matches!(ins, Ins::Bin { op: BinOp::Or | BinOp::Xor | BinOp::Add, b: Op::R(_), .. })) {
            continue;
        }
        changed |= block(f, b);
    }
    changed
}

/// (whether it changed anything)
fn block(f: &mut Func, b: B) -> bool {
    let mut changed = false;
    let mut sources: Vec<Source> = Vec::new();
    let mut known: ByNumber<Bytes> = Default::default();
    let mut written: ByNumber<u32> = Default::default();
    let mut memory = 0;
    let mut out: Vec<Ins> = Vec::with_capacity(f.blocks[b].ins.len());
    for ins in std::mem::take(&mut f.blocks[b].ins) {
        let at = |written: &ByNumber<u32>, v: V| written.get(&v).copied().unwrap_or(0);
        let mut source = |new: Source| match sources.iter().rposition(|s| *s == new) {
            Some(i) => i,
            None => {
                sources.push(new);
                sources.len() - 1
            }
        };
        let size_of = |f: &Func, v: V| if f.wide[v] { 8 } else { 4 };
        let mut of = |v: V| match known.get(&v) {
            Some(bytes) => *bytes,
            None => {
                let s = source(Source::Reg(v, at(&written, v)));
                std::array::from_fn(|i| if i < size_of(f, v) { Byte::Of(s, i as i64) } else { ZERO })
            }
        };
        let floats = ins.defs().iter().any(|d| f.float[*d]);
        let made: Option<Bytes> = match &ins {
            _ if floats => None,
            Ins::Mov { dst, src: Op::I(n) } => Some(number(*n, size_of(f, *dst))),
            Ins::Mov { dst, src: Op::R(src) } => {
                let (to, from) = (size_of(f, *dst), size_of(f, *src));
                let bytes = of(*src);
                Some(std::array::from_fn(|i| if i >= to { ZERO } else if i < from { bytes[i] } else { Byte::Any }))
            }
            Ins::Load { dst, addr, size, signed } => {
                let to = size_of(f, *dst);
                let base_at = if let Base::Reg(v) = addr.base { at(&written, v) } else { 0 };
                let index_at = addr.index.map_or(0, |(v, _)| at(&written, v));
                let s = source(Source::Place { base: addr.base.clone(), base_at, index: addr.index, index_at, memory });
                let size = usize::from(*size);
                Some(std::array::from_fn(|i| {
                    if i < size.min(to) {
                        Byte::Of(s, addr.disp + i as i64)
                    } else if *signed && i < to {
                        Byte::Any
                    } else {
                        ZERO
                    }
                }))
            }
            Ins::Shift { left, wide, a, count: Op::I(c), .. } if c % 8 == 0 => {
                let size = if *wide { 8 } else { 4 };
                let by = (c & (size as i64 * 8 - 1)) / 8;
                let bytes = of(*a);
                Some(if *left { moved(&bytes, size, by, ZERO) } else { moved(&bytes, size, -by, if not_below_zero(&bytes, size) { ZERO } else { Byte::Any }) })
            }
            Ins::ShiftZeros { wide, a, count: Op::I(c), .. } if c % 8 == 0 => {
                let size = if *wide { 8 } else { 4 };
                Some(moved(&of(*a), size, -((c & (size as i64 * 8 - 1)) / 8), ZERO))
            }
            Ins::Turn { wide, a, by, .. } if by % 8 == 0 => {
                let size = if *wide { 8 } else { 4 };
                let bytes = of(*a);
                Some(std::array::from_fn(|i| if i < size { bytes[(i + usize::from(by / 8)) % size] } else { ZERO }))
            }
            Ins::Ext { src, .. } => {
                let bytes = of(*src);
                let fill = if not_below_zero(&bytes, 4) { ZERO } else { Byte::Any };
                Some(std::array::from_fn(|i| if i < 4 { bytes[i] } else { fill }))
            }
            Ins::Narrow { signed, size, dst, src } => {
                let (to, size) = (size_of(f, *dst), usize::from(*size));
                let bytes = of(*src);
                let fill = if *signed && !not_below_zero(&bytes, size) { Byte::Any } else { ZERO };
                Some(std::array::from_fn(|i| if i < size { bytes[i] } else if i < to { fill } else { ZERO }))
            }
            Ins::Bin { op: op @ (BinOp::And | BinOp::Or | BinOp::Xor | BinOp::Add), wide, a, b, .. } => {
                let size = if *wide { 8 } else { 4 };
                let left = of(*a);
                let right = match b {
                    Op::R(b) => of(*b),
                    Op::I(n) => number(*n, size),
                };
                let mut carried = false;
                Some(std::array::from_fn(|i| {
                    if i >= size {
                        return ZERO;
                    }
                    let both = (left[i], right[i]);
                    if *op == BinOp::And {
                        return match both {
                            (ZERO, _) | (_, ZERO) => ZERO,
                            (Byte::Number(255), x) | (x, Byte::Number(255)) => x,
                            (Byte::Number(a), Byte::Number(b)) => Byte::Number(a & b),
                            _ => Byte::Any,
                        };
                    }
                    match both {
                        _ if carried => Byte::Any,
                        (ZERO, x) | (x, ZERO) => x,
                        (Byte::Number(a), Byte::Number(b)) if *op == BinOp::Or => Byte::Number(a | b),
                        (Byte::Number(a), Byte::Number(b)) if *op == BinOp::Xor => Byte::Number(a ^ b),
                        _ => {
                            // (what's carried from here changes what's above)
                            carried = *op == BinOp::Add;
                            Byte::Any
                        }
                    }
                }))
            }
            _ => None,
        };
        // (a sum of parts, all of them next to each other)
        let mut instead: Option<Vec<Ins>> = None;
        if let Ins::Bin { op: BinOp::Or | BinOp::Xor | BinOp::Add, wide, dst, b: Op::R(_), .. } = &ins
            && let Some((n, s, first, turned)) = made.as_ref().and_then(|bytes| whole(bytes, if *wide { 8 } else { 4 }))
            && *wide == f.wide[*dst]
        {
            let size = n as u8;
            let read = match &sources[s] {
                Source::Place { base, base_at, index, index_at, memory: then } => {
                    let still = *then == memory
                        && if let Base::Reg(v) = base { at(&written, *v) == *base_at } else { true }
                        && index.is_none_or(|(v, _)| at(&written, v) == *index_at)
                        && fits(first);
                    still.then(|| (f.fresh(*wide, false), Addr { base: base.clone(), index: *index, disp: first })).map(|(part, addr)| (part, Ins::Load { dst: part, addr, size, signed: false }))
                }
                Source::Reg(v, then) if turned && first == 0 && at(&written, *v) == *then => {
                    let part = f.fresh(*wide, false);
                    match n {
                        8 => Some((part, Ins::Mov { dst: part, src: Op::R(*v) })),
                        4 if !*wide => Some((part, Ins::Mov { dst: part, src: Op::R(*v) })),
                        2 => Some((part, Ins::Narrow { signed: false, size: 2, dst: part, src: *v })),
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some((part, read)) = read {
                let last = if turned { Ins::Swap { size, dst: *dst, a: part } } else { Ins::Mov { dst: *dst, src: Op::R(part) } };
                instead = Some(vec![read, last]);
            }
        }
        let changes = !(ins.pure() || ins.reads_only());
        for d in ins.defs() {
            *written.entry(d).or_insert(0) += 1;
            known.remove(&d);
        }
        if let (Some(bytes), [d]) = (made, &ins.defs()[..]) {
            known.insert(*d, bytes);
        }
        if changes {
            memory += 1;
        }
        match instead {
            Some(new) => {
                changed = true;
                out.extend(new);
            }
            None => out.push(ins),
        }
    }
    f.blocks[b].ins = out;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_known_by_its_bytes() {
        let of = |all: &[i64]| -> Bytes { std::array::from_fn(|i| all.get(i).map_or(ZERO, |n| Byte::Of(0, *n))) };
        assert_eq!(whole(&of(&[3, 4]), 4), Some((2, 0, 3, false)));
        assert_eq!(whole(&of(&[10, 9, 8, 7]), 8), Some((4, 0, 7, true)));
        assert_eq!(whole(&of(&[7, 6, 5, 4, 3, 2, 1, 0]), 8), Some((8, 0, 0, true)));
        assert_eq!(whole(&of(&[0, 1, 2]), 4), None);
        assert_eq!(whole(&of(&[0, 2]), 4), None);
        assert_eq!(whole(&moved(&of(&[1, 0]), 4, 1, ZERO), 4), None);
        assert_eq!(whole(&moved(&of(&[0, 1, 2, 3]), 4, -2, ZERO), 4), Some((2, 0, 2, false)));
        let any = moved(&of(&[0, 1, 2, 3]), 4, -2, Byte::Any);
        assert_eq!(whole(&any, 4), None);
    }
}
