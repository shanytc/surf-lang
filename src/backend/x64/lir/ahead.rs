//! A loop that puts values in many places at once, asked for ahead of time.
//!
//! ```text
//! for i in 0..n { let x = v[i]; let d = (x >> shift) & 65535; let to = counts[d]; counts[d] = to + 1; out[to] = x; }
//! ```
//!
//! Where each value goes is read from a table, by what the value is (a radix sort's rounds, a join's), so no processor
//! foresees it: once `out` is bigger than the caches, each round's write waits for its place to be fetched, and only as many
//! wait at once as a processor has room for. But which place it'll be is as good as known many rounds before. So each round
//! asks for the place of the round `AHEAD` further on, worked out the same way (a `prefetch`, which fails for no address).
//! The table may say another place by then: a fetch for nothing, seldom.
//!
//! What's read to know it must be the program's to read. `v[i + AHEAD]` is where that round is one of the loop's, which
//! nothing else leaves; the table's place is where all it could be by its mask lies in what's been cleared (`memset`) on every
//! way here. For fewer than `MANY` values nothing is asked for: they're in the caches.

use super::*;

const AHEAD: i64 = 64;
const MANY: i64 = 65536;
/// The fewest places the table may tell apart: a processor keeps up with fewer by itself.
const PLACES: i64 = 4096;
/// The most instructions worth doing again.
const MOST: usize = 16;

/// What's asked for in a loop of one block: the instructions that make the address, and that.
struct Asked {
    ins: Vec<Ins>,
    addr: Addr,
}

pub(super) fn ahead(f: &mut Func, memset: &str) {
    if f.cold || f.small {
        return;
    }
    // (the runs of bytes cleared, each where: most functions have none)
    let mut cleared: Vec<(B, V, i64)> = Vec::new();
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            match ins {
                Ins::Call { symbol, args, .. } if symbol == memset => {
                    if let [(Op::R(to), _), _, (Op::I(bytes), _)] = args[..] {
                        cleared.push((b, to, bytes));
                    }
                }
                Ins::Fill { to, from: None, bytes, .. } => cleared.push((b, *to, *bytes)),
                _ => {}
            }
        }
    }
    if cleared.is_empty() {
        return;
    }
    let (_, writes) = counts(f);
    cleared.retain(|(_, to, bytes)| writes[*to] == 1 && *bytes >= PLACES);
    for head in f.order.clone() {
        let Term::Br { cc: Cc::L, wide, cmp: Cmp::Regs(i, end), yes, no } = f.blocks[head].term else { continue };
        if yes != head || no == head || f.wide[i] != wide {
            continue;
        }
        let whole: Vec<(V, i64)> = cleared.iter().filter(|(b, ..)| *b != head && always_through(f, *b, head)).map(|(_, to, bytes)| (*to, *bytes)).collect();
        if whole.is_empty() {
            continue;
        }
        if let Some(asked) = asked(f, head, i, end, wide, &whole) {
            ask(f, head, i, end, wide, no, asked);
        }
    }
}

/// Whether every way from the start to `to` goes through `by`.
fn always_through(f: &Func, by: B, to: B) -> bool {
    let start = f.order[0];
    if start == by {
        return true;
    }
    let mut seen = HashSet::from_iter([start]);
    let mut todo = vec![start];
    while let Some(b) = todo.pop() {
        if b == to {
            return false;
        }
        todo.extend(f.blocks[b].term.targets().into_iter().filter(|t| *t != by && seen.insert(*t)));
    }
    true
}

fn asked(f: &Func, head: B, i: V, end: Op, wide: bool, whole: &[(V, i64)]) -> Option<Asked> {
    let ins = &f.blocks[head].ins;
    // nothing in it ends the loop, or the program
    let quiet = |ins: &Ins| ins.pure() || matches!(ins, Ins::Range { checked: false, .. } | Ins::Load { .. } | Ins::Store { .. } | Ins::MemBin { .. } | Ins::BinMem { .. });
    if ins.len() > 40 || !ins.iter().all(quiet) {
        return None;
    }
    let given = |v: V| ins.iter().filter(|x| x.defs().contains(&v)).count();
    match end {
        Op::R(n) if given(n) == 0 => {}
        Op::I(n) if n >= MANY => {}
        _ => return None,
    }
    // the counter, one more each round
    let up = ins.iter().position(|x| x.defs().contains(&i))?;
    if given(i) != 1 || !matches!(ins[up], Ins::Bin { op: BinOp::Add, wide: w, dst, a, b: Op::I(1) } if w == wide && dst == i && a == i) {
        return None;
    }
    for (at, store) in ins.iter().enumerate() {
        let (Ins::Store { addr, .. } | Ins::MemBin { addr, .. }) = store else { continue };
        // what makes the address: each register's last value before it, back to the counter and what stays the same
        let mut needed: Vec<usize> = Vec::new();
        let mut todo: Vec<(V, usize)> = Vec::new();
        let mut regs = Few::new();
        addr.uses(&mut regs);
        todo.extend(regs.iter().map(|v| (*v, at)));
        let mut fine = true;
        while let Some((v, before)) = todo.pop() {
            if v == i {
                fine &= before <= up;
                continue;
            }
            match given(v) {
                0 => {}
                1 => {
                    let Some(made) = ins[..before].iter().position(|x| x.defs().contains(&v)) else {
                        fine = false;
                        break;
                    };
                    if !needed.contains(&made) {
                        fine &= ins[made].defs().len() == 1 && (ins[made].pure() || matches!(ins[made], Ins::Load { .. } | Ins::Range { checked: false, .. })) && !f.float[v];
                        needed.push(made);
                        todo.extend(ins[made].uses().into_iter().map(|u| (u, made)));
                    }
                }
                _ => fine = false,
            }
            if !fine {
                break;
            }
        }
        if !fine || needed.len() > MOST {
            continue;
        }
        needed.sort();
        // (how many reads each register's value took, one after the other, and the most it can be if that's known)
        let mut reads: HashMap<V, usize> = HashMap::default();
        let mut most: HashMap<V, i64> = HashMap::default();
        // (and the addresses made of one that stays the same and such a number: that, and the most it is)
        let mut places: HashMap<V, (V, i64)> = HashMap::default();
        // (the registers that hold the counter, as 64 bits say)
        let mut counter: HashSet<V> = HashSet::from_iter([i]);
        let mut again = Vec::new();
        for &at in &needed {
            let mut one = ins[at].clone();
            let dst = one.defs()[0];
            let depth = one.uses().iter().map(|u| reads.get(u).copied().unwrap_or(0)).max().unwrap_or(0);
            match &mut one {
                Ins::Ext { src, .. } | Ins::Range { src, .. } | Ins::Mov { src: Op::R(src), .. } if counter.contains(src) => {
                    counter.insert(dst);
                }
                Ins::Load { addr, size, signed, .. } => {
                    if depth == 0 {
                        // (of the counter and what stays the same: the loop reads it itself, that round)
                        fine &= further(addr, &counter);
                    } else {
                        let place = match *addr {
                            Addr { base: Base::Reg(table), index: Some((d, scale)), disp: 0 } => most.get(&d).map(|d| (table, d * scale)),
                            Addr { base: Base::Reg(at), index: None, disp: 0 } => places.get(&at).copied(),
                            _ => None,
                        };
                        let size = i64::from(*size);
                        fine &= place.is_some_and(|(table, last)| last >= (PLACES - 1) * size && whole.iter().any(|(to, has)| *to == table && last + size <= *has));
                    }
                    reads.insert(dst, depth + 1);
                    if !*signed && *size < 4 {
                        most.insert(dst, (1 << (8 * *size)) - 1);
                    }
                    again.push(one);
                    continue;
                }
                other if other.uses().iter().any(|u| counter.contains(u)) => fine = false,
                Ins::Bin { op: BinOp::And, b: Op::I(mask @ 0..=0x7fff_ffff), .. } => {
                    most.insert(dst, *mask);
                }
                Ins::Narrow { signed: false, size: size @ (1 | 2), .. } => {
                    most.insert(dst, (1 << (8 * *size)) - 1);
                }
                Ins::Ext { src, .. } | Ins::Range { src, .. } | Ins::Mov { src: Op::R(src), .. } => {
                    if let Some(m) = most.get(src).copied() {
                        most.insert(dst, m);
                    }
                }
                Ins::Bin { op: BinOp::Mul, a, b: Op::I(by @ 1..=64), .. } => {
                    if let Some(m) = most.get(a).copied().filter(|m| *m < 1 << 24) {
                        most.insert(dst, m * *by);
                    }
                }
                Ins::Bin { op: BinOp::Add, wide: true, a, b: Op::R(b), .. } => {
                    for (table, of) in [(*a, *b), (*b, *a)] {
                        if given(table) == 0
                            && let Some(m) = most.get(&of)
                        {
                            places.insert(dst, (table, *m));
                        }
                    }
                }
                _ => {}
            }
            if !fine {
                break;
            }
            reads.insert(dst, depth);
            again.push(one);
        }
        let deepest = regs.iter().map(|v| reads.get(v).copied().unwrap_or(0)).max().unwrap_or(0);
        if !fine || deepest != 2 || regs.iter().any(|v| counter.contains(v)) {
            continue;
        }
        return Some(Asked { ins: again, addr: addr.clone() });
    }
    None
}

/// `addr` as it is `AHEAD` rounds on, if all it reads of the counter is an index. Whether it is.
fn further(addr: &mut Addr, counter: &HashSet<V>) -> bool {
    if matches!(addr.base, Base::Reg(b) if counter.contains(&b)) {
        return false;
    }
    match addr.index {
        Some((v, scale)) if counter.contains(&v) => {
            addr.disp += AHEAD * scale;
            true
        }
        _ => false,
    }
}

/// Puts `asked` at the start of each of the loop's rounds but the last `AHEAD`, if there are many.
fn ask(f: &mut Func, head: B, i: V, end: Op, wide: bool, out: B, asked: Asked) {
    let weight = f.blocks[head].weight;
    // (the rounds before this one: fixed, or worked out before the loop)
    let (first, asking, round) = (f.blocks.len(), f.blocks.len() + 1, f.blocks.len() + 2);
    let mut before = Vec::new();
    let limit = match end {
        Op::I(n) => Op::I(n - AHEAD),
        Op::R(n) => {
            let (less, none, limit) = (f.fresh(wide, false), f.fresh(wide, false), f.fresh(wide, false));
            before.push(Ins::Bin { op: BinOp::Sub, wide, dst: less, a: n, b: Op::I(AHEAD) });
            before.push(Ins::Mov { dst: none, src: Op::I(i64::from(i32::MIN)) });
            before.push(Ins::Cmov { cc: Cc::Ge, wide, cmp: Cmp::Regs(n, Op::I(MANY)), dst: limit, yes: less, no: none, long: wide });
            Op::R(limit)
        }
    };
    let mut names: HashMap<V, V> = HashMap::default();
    let mut ins = Vec::new();
    for mut one in asked.ins {
        one.uses_mut().into_iter().for_each(|u| *u = names.get(u).copied().unwrap_or(*u));
        for d in one.defs_mut() {
            let new = f.fresh(f.wide[*d], false);
            names.insert(*d, new);
            *d = new;
        }
        ins.push(one);
    }
    let mut prefetch = Ins::Prefetch { addr: asked.addr };
    prefetch.uses_mut().into_iter().for_each(|u| *u = names.get(u).copied().unwrap_or(*u));
    ins.push(prefetch);
    for &b in &f.order.clone() {
        if b == head {
            continue;
        }
        match &mut f.blocks[b].term {
            Term::Jmp(to) if *to == head => *to = first,
            Term::Br { yes, no, .. } => [yes, no].into_iter().filter(|t| **t == head).for_each(|t| *t = first),
            _ => {}
        }
    }
    let was = std::mem::take(&mut f.blocks[head].ins);
    f.blocks[head].term = Term::Br { cc: Cc::L, wide, cmp: Cmp::Regs(i, limit), yes: asking, no: round };
    f.blocks.push(Block { ins: before, term: Term::Jmp(head), weight: (weight / 8).max(1) });
    f.blocks.push(Block { ins, term: Term::Jmp(round), weight });
    f.blocks.push(Block { ins: was, term: Term::Br { cc: Cc::L, wide, cmp: Cmp::Regs(i, end), yes: head, no: out }, weight });
    let at = f.order.iter().position(|b| *b == head).expect("a block of the function");
    f.order.splice(at..=at, [first, head, asking, round]);
}
