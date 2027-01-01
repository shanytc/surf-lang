//! A function that's often done before it has called anything, and only then makes its frame and saves the registers its caller
//! wants back:
//!
//! ```c
//! Page *fetch(Cache *c, unsigned key, int make) {
//!     Page *p = c->pages[key & c->mask];
//!     while (p && p->key != key) p = p->next;
//!     if (p || !make) return p;           // (most calls end here: nothing was saved, nothing is given back)
//!     return more(c, key, grown(c));
//! }
//! ```
//!
//! What's run before (`Early::before`) keeps its values in the registers a call may change, as it makes none. They're moved to
//! others where the rest starts, in a block of its own: `Ins::Enter`, which stands for the frame made and the registers saved,
//! and an `Ins::Over` for each value the rest reads. If there aren't enough registers for it, it's all undone (`undone`): the
//! frame is made at the start, and the moves are as good as gone, each value having one register again.

use super::*;

/// The most blocks run before: each is looked at a few times.
const MOST: usize = 48;

/// Whether `ins` needs no frame and no register but those the values in it have.
fn plain(ins: &Ins) -> bool {
    let simple = matches!(
        ins,
        Ins::Params(_)
            | Ins::Mov { .. }
            | Ins::Lea { .. }
            | Ins::Load { .. }
            | Ins::Store { .. }
            | Ins::Adc { .. }
            | Ins::Bin { .. }
            | Ins::BinMem { .. }
            | Ins::MemBin { .. }
            | Ins::Un { .. }
            | Ins::Count { .. }
            | Ins::Shift { .. }
            | Ins::ShiftZeros { .. }
            | Ins::Turn { .. }
            | Ins::Swap { .. }
            | Ins::Set { .. }
            | Ins::Cmov { .. }
            | Ins::Ext { .. }
            | Ins::Narrow { .. }
            | Ins::Range { .. }
            | Ins::Null { .. }
            | Ins::DivBy { .. }
            | Ins::FMov { .. }
            | Ins::FLoad { .. }
            | Ins::FStore { .. }
            | Ins::FBin { .. }
            | Ins::FBinMem { .. }
            | Ins::FSet { .. }
    );
    simple && ins.addrs().all(|addr| !matches!(addr.base, Base::Slot(_)))
}

/// Whether nothing in block `b` needs a frame: it may end in a call that's made a jump (if calls may be: `tails`).
fn free(f: &Func, b: B, windows: bool, tails: bool) -> bool {
    let block = &f.blocks[b];
    let named = matches!(&block.term, Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } if matches!(addr.base, Base::Slot(_)));
    let (last, rest) = match block.ins.split_last() {
        Some((last @ Ins::Call { .. }, rest)) => (Some(last), rest),
        _ => (None, &block.ins[..]),
    };
    !named && matches!(block.term, Term::Jmp(_) | Term::Br { .. } | Term::Ret(_)) && rest.iter().all(plain) && (last.is_none() || tails && tail_call(f, windows, true, b))
}

/// Whether block `b` does nothing but return.
fn returns(f: &Func, b: B) -> bool {
    f.blocks[b].ins.len() <= 1 && matches!(f.blocks[b].term, Term::Ret(_)) && f.blocks[b].ins.iter().all(plain)
}

/// Whether the function ends with block `b`.
fn ends(f: &Func, b: B) -> bool {
    matches!(f.blocks[b].term, Term::Ret(_)) || matches!(f.blocks[b].ins.last(), Some(Ins::Call { .. }))
}

/// Has `f` make its frame where the part of it starts that needs one, if it may be done before.
pub(super) fn early(f: &mut Func, windows: bool) {
    let first = f.order[0];
    if f.cold || !f.calls || !f.pairs.is_empty() || !f.scouts.is_empty() || !free(f, first, windows, false) {
        return;
    }
    let tails = escaping_places(f).is_empty();
    // what's come to by blocks that need none, and the first of the others on each way
    let mut before = vec![first];
    let mut needs: Vec<B> = Vec::new();
    let mut i = 0;
    while i < before.len() {
        let b = before[i];
        i += 1;
        // (after a call made a jump, nothing)
        if matches!(f.blocks[b].ins.last(), Some(Ins::Call { .. })) {
            continue;
        }
        for to in f.blocks[b].term.targets() {
            if before.contains(&to) || needs.contains(&to) {
                continue;
            }
            if before.len() < MOST && free(f, to, windows, tails) { before.push(to) } else { needs.push(to) }
        }
    }
    let calls = |b: &B| f.blocks[*b].ins.iter().any(|ins| matches!(ins, Ins::Call { .. }));
    if needs.is_empty() || !before.iter().any(|b| ends(f, *b)) {
        return;
    }
    // (all that comes after those, but for returning: that's made for both)
    let mut after = vec![false; f.blocks.len()];
    let mut todo = needs;
    let mut any = false;
    let rest = loop {
        while let Some(b) = todo.pop() {
            if returns(f, b) || std::mem::replace(&mut after[b], true) {
                continue;
            }
            any |= calls(&b);
            todo.extend(f.blocks[b].term.targets());
        }
        before.retain(|b| !after[*b]);
        if before.first() != Some(&first) {
            return;
        }
        let goes = |b: &B| !matches!(f.blocks[*b].ins.last(), Some(Ins::Call { .. })) && f.blocks[*b].term.targets().iter().any(|to| after[*to]);
        let mut rest: Vec<B> = before.iter().filter(|b| goes(b)).flat_map(|b| f.blocks[*b].term.targets().iter().copied().filter(|to| after[*to]).collect::<Vec<B>>()).collect();
        rest.sort_unstable();
        rest.dedup();
        match rest[..] {
            [] => return,
            [one] => break one,
            // (the frame is made in one place: from the block all ways to them go through on)
            _ => match shared(f, &before, &goes) {
                Some(b) if b != first => todo.push(b),
                _ => return,
            },
        }
    };
    if !any || !before.iter().any(|b| ends(f, *b)) {
        return;
    }
    let weight = f.blocks[first].weight;

    // (what comes after a call made a jump is only to return what it gave)
    for &b in &before {
        if let (Some(Ins::Call { .. }), Term::Jmp(to)) = (f.blocks[b].ins.last(), &f.blocks[b].term) {
            let end = f.blocks[*to].term.clone();
            f.blocks[b].term = end;
        }
    }
    // each has its own way out
    let mut ways_out: Vec<(B, B)> = Vec::new();
    for b in before.clone() {
        let from_rest = returns(f, b) && f.order.iter().any(|from| after[*from] && f.blocks[*from].term.targets().contains(&b));
        if from_rest {
            let copy = f.blocks[b].clone();
            f.blocks.push(copy);
            ways_out.push((b, f.blocks.len() - 1));
            after[b] = true;
        }
    }
    after.resize(f.blocks.len(), false);
    before.retain(|b| !after[*b]);
    before.extend(ways_out.iter().map(|(_, new)| *new));
    // (beside the last of those before)
    let at = f.order.iter().position(|b| *b == rest).expect("it's in the function");
    f.blocks.push(Block { ins: Vec::new(), term: Term::Jmp(rest), weight });
    let enter = f.blocks.len() - 1;
    f.order.splice(at..at, ways_out.iter().map(|(_, new)| *new).chain([enter]));
    for &b in &before {
        for (old, new) in &ways_out {
            retarget(&mut f.blocks[b].term, *old, *new);
        }
        if f.blocks[b].term.targets().contains(&rest) {
            retarget(&mut f.blocks[b].term, rest, enter);
        }
    }

    // and the values that are in both have a register for each
    let mut here = vec![false; f.wide.len()];
    for b in &before {
        let block = &f.blocks[*b];
        block.ins.iter().flat_map(|ins| ins.defs().into_iter().chain(ins.uses())).chain(block.term.uses()).for_each(|v| here[v] = true);
    }
    let live = liveness(f);
    let read: Vec<V> = (0..here.len()).filter(|v| here[*v] && has(&live[enter], *v)).collect();
    let mut new: ByNumber<V> = Default::default();
    for b in f.order.clone() {
        if b == enter || before.contains(&b) {
            continue;
        }
        let block = &f.blocks[b];
        let both: Vec<V> = block.ins.iter().flat_map(|ins| ins.defs().into_iter().chain(ins.uses())).chain(block.term.uses()).filter(|v| here.get(*v) == Some(&true)).collect();
        for v in both {
            if !new.contains_key(&v) {
                let other = f.fresh_as(v, f.unspillable[v]);
                if f.low.contains(&v) {
                    f.low.insert(other);
                }
                if f.exact.contains(&v) {
                    f.exact.insert(other);
                }
                new.insert(v, other);
            }
        }
        let block = &mut f.blocks[b];
        for ins in &mut block.ins {
            for v in ins.defs_mut() {
                *v = new.get(v).copied().unwrap_or(*v);
            }
            for v in ins.uses_mut() {
                *v = new.get(v).copied().unwrap_or(*v);
            }
        }
        for v in block.term.uses_mut() {
            *v = new.get(v).copied().unwrap_or(*v);
        }
    }
    let over = read.iter().filter_map(|v| new.get(v).map(|dst| Ins::Over { dst: *dst, src: *v }));
    f.blocks[enter].ins = std::iter::once(Ins::Enter).chain(over).collect();
    f.early = true;
}

/// The last block that every way from the first of `before` to one that `goes` on to the rest goes through.
fn shared(f: &Func, before: &[B], goes: &dyn Fn(&B) -> bool) -> Option<B> {
    // (bit i: always through before[i])
    let at = |b: B| before.iter().position(|o| *o == b);
    let mut through = vec![!0u64; before.len()];
    through[0] = 1;
    loop {
        let old = through.clone();
        for (i, b) in before.iter().enumerate() {
            for to in f.blocks[*b].term.targets() {
                if let Some(t) = at(to).filter(|t| *t != 0) {
                    through[t] &= through[i] | 1 << t;
                }
            }
        }
        if through == old {
            break;
        }
    }
    let all = before.iter().enumerate().filter(|(_, b)| goes(b)).fold(!0u64, |all, (i, _)| all & through[i]);
    (0..before.len()).filter(|i| all & 1 << i != 0).max_by_key(|i| through[*i].count_ones()).map(|i| before[i])
}

/// The blocks run before the frame is made (all up to an `Ins::Enter`, for the block it's in), if it isn't at the start: for each
/// block whether it starts so. None if one is come to both ways.
pub(super) fn before(f: &Func) -> Option<Vec<bool>> {
    if !f.order.iter().any(|b| enters(&f.blocks[*b])) {
        return None;
    }
    let mut state: Vec<Option<bool>> = vec![None; f.blocks.len()];
    let mut todo = vec![(f.order[0], true)];
    while let Some((b, early)) = todo.pop() {
        match state[b] {
            Some(was) if was == early => continue,
            Some(_) => return None,
            None => state[b] = Some(early),
        }
        let early = early && !enters(&f.blocks[b]);
        todo.extend(f.blocks[b].term.targets().iter().map(|to| (*to, early)));
    }
    Some(state.into_iter().map(|early| early == Some(true)).collect())
}

/// Whether the frame is made in `b`.
pub(super) fn enters(b: &Block) -> bool {
    b.ins.iter().any(|ins| matches!(ins, Ins::Enter))
}

/// The values of what's run before the frame is made.
pub(super) fn values(f: &Func) -> Vec<V> {
    let Some(early) = before(f) else { return Vec::new() };
    let mut out = Vec::new();
    for b in f.order.iter().filter(|b| early[**b]) {
        let block = &f.blocks[*b];
        let end = block.ins.iter().position(|ins| matches!(ins, Ins::Enter));
        for ins in &block.ins[..end.unwrap_or(block.ins.len())] {
            out.extend(ins.defs());
            out.extend(ins.uses());
        }
        if end.is_none() {
            out.extend(block.term.uses());
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The frame is made at the start after all.
pub(super) fn undone(f: &mut Func) {
    moved(f);
    f.early = false;
    for b in f.order.clone() {
        if enters(&f.blocks[b]) {
            f.blocks[b].ins.retain(|ins| !matches!(ins, Ins::Enter));
        }
    }
}

/// The values that go to another register as the frame is made are moved to it by what any other is.
pub(super) fn moved(f: &mut Func) {
    if !f.early {
        return;
    }
    let float = f.float.clone();
    for b in f.order.clone() {
        if !f.blocks[b].ins.iter().any(|ins| matches!(ins, Ins::Over { .. })) {
            continue;
        }
        for ins in f.blocks[b].ins.iter_mut() {
            if let Ins::Over { dst, src } = *ins {
                *ins = if float[dst] { Ins::FMov { dst, src } } else { Ins::Mov { dst, src: Op::R(src) } };
            }
        }
    }
}

/// Whether what's run before the frame is made can do without, now that its values have registers: it changes none of `saved`,
/// names no place in the frame, and calls nothing but by a jump.
pub(super) fn holds(f: &Func, early: &[bool], reg: &[u8], saved: u32, windows: bool, tails: bool) -> bool {
    f.order.iter().filter(|b| early[**b]).all(|b| {
        let block = &f.blocks[*b];
        let end = block.ins.iter().position(|ins| matches!(ins, Ins::Enter));
        let kept = |v: V| reg[v] == NONE || bit(reg[v]) & saved == 0;
        let fine = match end {
            Some(end) => block.ins[..end].iter().all(plain),
            None => free(f, *b, windows, tails),
        };
        let all = &block.ins[..end.unwrap_or(block.ins.len())];
        fine && all.iter().all(|ins| ins.defs().into_iter().chain(ins.uses()).all(kept)) && (end.is_some() || block.term.uses().into_iter().all(kept))
    })
}
