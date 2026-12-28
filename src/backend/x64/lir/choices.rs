//! One of two numbers, whichever way a comparison goes, worked out without a jump: `x = c ? -2 : -1` is `setcc` and
//! `sub`, `c ? 10 : 20` `setcc`, `neg`, `and` and `add`. A jump there takes the processor some 15 cycles each time it
//! guesses wrong, and these a cycle or two, always.

use super::*;

/// The number that's all block `b` does, given to a register, before it goes on to another block.
fn number_only(f: &Func, b: B) -> Option<(V, i64, B)> {
    match (&f.blocks[b].ins[..], &f.blocks[b].term) {
        ([Ins::Mov { dst, src: Op::I(n) }], Term::Jmp(to)) => Some((*dst, *n, *to)),
        _ => None,
    }
}

/// See the top of this file. Whether any choice was found.
pub(super) fn two_numbers(f: &mut Func) -> bool {
    let mut changed = false;
    let mut ways: HashMap<B, usize> = HashMap::default();
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            *ways.entry(to).or_default() += 1;
        }
    }
    for b in f.order.clone() {
        let Term::Br { cc, wide, cmp, yes, no } = f.blocks[b].term.clone() else { continue };
        let mut read = Few::new();
        match &cmp {
            Cmp::Regs(..) | Cmp::Test(..) | Cmp::Byte(..) => cmp.uses(&mut read),
            _ => continue,
        }
        let alone = |to: B| ways.get(&to) == Some(&1);
        // where each way gives the register its number, or one does and the block gave it the other before
        let (dst, one, other, to, before) = match (number_only(f, yes).filter(|_| alone(yes)), number_only(f, no).filter(|_| alone(no))) {
            (Some((x, one, to)), Some((y, other, to2))) if x == y && to == to2 => (x, one, other, to, None),
            (Some((x, one, to)), _) if to == no => match given(f, b, x, &read) {
                Some((at, other)) => (x, one, other, to, Some(at)),
                None => continue,
            },
            (_, Some((x, other, to))) if to == yes => match given(f, b, x, &read) {
                Some((at, one)) => (x, one, other, to, Some(at)),
                None => continue,
            },
            _ => continue,
        };
        let (one, other) = (i64::from(one as i32), i64::from(other as i32));
        if f.wide[dst] || f.float[dst] || one == other || read.iter().any(|v| f.float[*v]) || matches!(cc, Cc::P) {
            continue;
        }
        let (cc, least, by) = if one > other { (cc, other, one - other) } else { (cc.negated(), one, other - one) };
        // (for the shorter code, where that's shorter than two moves and a jump)
        let quick = by & (by - 1) == 0;
        if !fits(by) || f.small && !(by == 1 || quick && least == 0) {
            continue;
        }
        if let Some(at) = before {
            f.blocks[b].ins.remove(at);
        }
        let mut new = Vec::new();
        let flag = f.fresh(false, false);
        new.push(Ins::Set { cc, wide, dst: flag, cmp });
        let mut last = flag;
        let mut step = |f: &mut Func, new: &mut Vec<Ins>, made: &dyn Fn(V, V) -> Ins| {
            let to = f.fresh(false, false);
            new.push(made(to, last));
            last = to;
        };
        if by != 1 && quick {
            let k = i64::from(by.trailing_zeros());
            step(f, &mut new, &|dst, a| Ins::Shift { left: true, wide: false, dst, a, count: Op::I(k) });
        } else if by != 1 {
            step(f, &mut new, &|dst, a| Ins::Un { neg: true, dst, a });
            step(f, &mut new, &|dst, a| Ins::Bin { op: BinOp::And, wide: false, dst, a, b: Op::I(by) });
        }
        if least != 0 {
            step(f, &mut new, &|dst, a| Ins::Bin { op: BinOp::Add, wide: false, dst, a, b: Op::I(least) });
        }
        new.push(Ins::Mov { dst, src: Op::R(last) });
        f.blocks[b].ins.extend(new);
        f.blocks[b].term = Term::Jmp(to);
        changed = true;
    }
    if changed {
        f.clean();
    }
    changed
}

/// The number block `b` gives register `v`, and where, if nothing after that in the block reads or changes it, and
/// its last comparison (of registers `read`) doesn't either.
fn given(f: &Func, b: B, v: V, read: &[V]) -> Option<(usize, i64)> {
    let ins = &f.blocks[b].ins;
    let at = ins.iter().rposition(|i| i.defs().contains(&v) || i.uses().contains(&v))?;
    match ins[at] {
        Ins::Mov { dst, src: Op::I(n) } if dst == v && !read.contains(&v) => Some((at, n)),
        _ => None,
    }
}
