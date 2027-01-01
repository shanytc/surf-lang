//! C's `memcpy`, `memmove` and `memset` of a number of bytes that's known once the functions around them are put in place:
//!
//! ```c
//! static void add(const char *s, size_t n) { more(n); memcpy(text + size, s, n); size += n; }
//! add(": ", 2);
//! ```
//!
//! So few that they're read and written there, two places that overlap where they aren't 1, 2, 4, 8 or 16 (7 bytes: the first 4 and
//! the last 4), and not by a call.

use super::*;

/// The most bytes made this way, and for the smallest code.
const MOST: i64 = 32;
const MOST_SMALL: i64 = 8;

fn is_one(symbol: &str) -> bool {
    matches!(symbol, "memcpy" | "memmove" | "memset") || symbol.ends_with("__surf_memcpy")
}

/// Whether `f` has any of them.
pub(super) fn any(f: &Func) -> bool {
    f.calls && f.order.iter().any(|b| f.blocks[*b].ins.iter().any(|i| matches!(i, Ins::Call { symbol, .. } if is_one(symbol))))
}

/// Where `n` bytes are read and written: each place's offset and size.
fn pieces(n: i64) -> Vec<(i64, u8)> {
    let size = match n {
        1 => 1,
        2..=3 => 2,
        4..=7 => 4,
        8..=15 => 8,
        _ => 16,
    };
    // (3 bytes as 2 and 1, 5 as 4 and 1: the rest by itself where it's one piece)
    let rest = n - i64::from(size);
    match rest {
        0 => vec![(0, size)],
        1 | 2 | 4 | 8 | 16 => vec![(0, size), (i64::from(size), rest as u8)],
        _ => vec![(0, size), (n - i64::from(size), size)],
    }
}

/// Whether any was known, and made so.
pub(super) fn known(f: &mut Func) -> bool {
    let mut changed = false;
    for at in 0..f.order.len() {
        let b = f.order[at];
        let mut i = 0;
        while i < f.blocks[b].ins.len() {
            let Ins::Call { symbol, args, ret, .. } = &f.blocks[b].ins[i] else { i += 1; continue };
            let (true, [(Op::R(to), _), (with, _), (Op::I(n), _)]) = (is_one(symbol), &args[..]) else { i += 1; continue };
            let (to, with, n, ret) = (*to, *with, *n, *ret);
            let most = if f.small { MOST_SMALL } else { MOST };
            let pieces = if (1..=most).contains(&n) { pieces(n) } else { Vec::new() };
            let (fill, moves) = (symbol == "memset", symbol == "memmove");
            // (what's moved may lie over where it goes: all of it is read before any is written)
            if pieces.is_empty() && n != 0 || moves && pieces.len() > 1 && pieces.iter().any(|p| p.1 == 16) || f.small && pieces.len() > 1 {
                i += 1;
                continue;
            }
            let mut made = Vec::new();
            if fill {
                let Op::I(byte) = with else { i += 1; continue };
                let all = (byte as u8 as u64).wrapping_mul(u64::MAX / 255);
                if all != 0 && pieces.iter().any(|p| p.1 > 4) {
                    i += 1;
                    continue;
                }
                for (off, size) in pieces {
                    let addr = Addr::at(Base::Reg(to), off);
                    made.push(match size {
                        16 => Ins::Move16 { to: addr, from: None },
                        4 => Ins::Store { addr, src: Op::I(i64::from(all as u32 as i32)), size },
                        _ => Ins::Store { addr, src: Op::I((all & ((1u64 << (8 * u32::from(size) % 64)).wrapping_sub(1))) as i64), size },
                    });
                }
            } else {
                let Op::R(from) = with else { i += 1; continue };
                let mut stores = Vec::new();
                for (off, size) in pieces {
                    let (there, here) = (Addr::at(Base::Reg(to), off), Addr::at(Base::Reg(from), off));
                    if size == 16 {
                        made.push(Ins::Move16 { to: there, from: Some(here) });
                    } else {
                        let value = f.fresh(size == 8, false);
                        made.push(Ins::Load { dst: value, addr: here, size, signed: false });
                        stores.push(Ins::Store { addr: there, src: Op::R(value), size });
                    }
                }
                made.append(&mut stores);
            }
            if let Some(ret) = ret {
                made.push(Ins::Mov { dst: ret, src: Op::R(to) });
            }
            let many = made.len();
            f.blocks[b].ins.splice(i..=i, made);
            i += many;
            changed = true;
        }
    }
    changed
}
