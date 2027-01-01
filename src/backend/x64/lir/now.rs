//! What's read and written in memory each time the program says so (C's `volatile`, `_Atomic`, Surf's atomics), by one `mov`:
//!
//! ```c
//! volatile double t = s + r;   // `movsd qword ptr [rcx], xmm0`, where the call of `__sf_atomic_put_f` was
//! ```
//!
//! They're calls till here, where the code is as good as made: nothing is moved past a call, and no two are made one. One
//! whose value nothing uses (`(void)v;`) stays a call: a `mov` like that would be left out.

use super::*;

/// The function of `symbol`, if it only reads a value or only writes one.
fn what(symbol: &str) -> Option<&str> {
    let at = symbol.rfind("__sf_atomic_")?;
    let what = &symbol[at + "__sf_atomic_".len()..];
    matches!(what, "load8" | "load16" | "load" | "load_ptr" | "load_f" | "load64" | "put8" | "put16" | "put" | "put_ptr" | "put_f").then_some(what)
}

/// Whether any was there, and made so.
pub(super) fn now(f: &mut Func) -> bool {
    let mut changed = false;
    let known = counts(f);
    let read = |v: V| known.0[v] > 0;
    for at in 0..f.order.len() {
        let b = f.order[at];
        let mut i = 0;
        while i < f.blocks[b].ins.len() {
            let Ins::Call { symbol, args, ret, .. } = &f.blocks[b].ins[i] else { i += 1; continue };
            let (Some(what), Some((Op::R(place), _))) = (what(symbol), args.first()) else { i += 1; continue };
            let (addr, second, ret) = (Addr::at(Base::Reg(*place), 0), args.get(1).map(|(value, _)| *value), *ret);
            let size = match what {
                "load8" | "put8" => 1,
                "load16" | "put16" => 2,
                "load" | "put" => 4,
                _ => 8,
            };
            let made = match (what, second) {
                ("load_f", None) if ret.is_some_and(read) => vec![Ins::FLoad { dst: ret.unwrap(), addr, single: false }],
                ("load64", Some(Op::R(to))) => {
                    let dst = f.fresh(true, false);
                    vec![Ins::Load { dst, addr, size, signed: false }, Ins::Store { addr: Addr::at(Base::Reg(to), 0), src: Op::R(dst), size }]
                }
                ("load8" | "load16" | "load" | "load_ptr", None) if ret.is_some_and(read) => {
                    let dst = ret.unwrap();
                    vec![Ins::Load { dst, addr, size, signed: size == 4 && f.wide[dst] }]
                }
                ("put_f", Some(Op::R(src))) => vec![Ins::FStore { addr, src, single: false }],
                ("put8" | "put16" | "put" | "put_ptr", Some(src)) if !matches!(src, Op::R(v) if f.float[v]) => {
                    let src = match src {
                        Op::I(n) if size == 4 => Op::I(i64::from(n as i32)),
                        Op::I(n) if size < 4 => Op::I(n & ((1 << (8 * size)) - 1)),
                        src => src,
                    };
                    vec![Ins::Store { addr, src, size }]
                }
                _ => {
                    i += 1;
                    continue;
                }
            };
            let many = made.len();
            f.blocks[b].ins.splice(i..=i, made);
            i += many;
            changed = true;
        }
    }
    if changed {
        f.calls = f.order.iter().any(|b| f.blocks[*b].ins.iter().any(|ins| matches!(ins, Ins::Call { .. })));
    }
    changed
}
