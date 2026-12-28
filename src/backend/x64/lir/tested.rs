//! For the shorter code: a number near the one a register was just found to hold is a step from it. (`if n == 0 { n = 1;
//! ... }`: `inc eax`, 2 bytes, where `mov eax, 1` takes 5.)

use super::*;

/// See the top of this file. A register given a number in a block that's only come to where a test found it to be another,
/// written by nothing since: what's between the two is added to it. (Nothing, where they're the same.)
pub(super) fn steps_from_tested(f: &mut Func) {
    let mut ways = vec![0u32; f.blocks.len()];
    ways[f.order[0]] += 1;
    for &b in &f.order {
        f.blocks[b].term.targets().into_iter().for_each(|to| ways[to] += 1);
    }
    for b in f.order.clone() {
        let Term::Br { cc: cc @ (Cc::E | Cc::Ne), wide: false, cmp: Cmp::Regs(x, Op::I(k)), yes, no } = f.blocks[b].term else { continue };
        let to = if cc == Cc::E { yes } else { no };
        if yes == no || ways[to] != 1 || f.wide[x] || f.float[x] {
            continue;
        }
        let ins = &mut f.blocks[to].ins;
        let Some(at) = ins.iter().position(|i| i.writes(x)) else { continue };
        let Ins::Mov { src: Op::I(c), .. } = ins[at] else { continue };
        match i64::from(c as i32) - i64::from(k as i32) {
            0 => {
                ins.remove(at);
            }
            step if (-128..=127).contains(&step) => ins[at] = Ins::Bin { op: BinOp::Add, wide: false, dst: x, a: x, b: Op::I(step) },
            _ => {}
        }
    }
}
