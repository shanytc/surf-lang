//! Room known in a queue: one that just gave a value away has room for another, so whether it's full isn't asked (`x =
//! q.popleft(); q.append(x + 1)`, a round robin), and its block stays where it is all through such a loop.

use super::*;

/// What the numbers of a queue's first value and of the one after its last are made of, looking back from a test: a
/// register and a number added to it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct State {
    front: (V, i64),
    back: (V, i64),
    mask: Option<V>,
}

/// The test whether a queue's block is full (`back - front > mask`, and then `grow_slow`: see `put_last` in `deque.sf`)
/// is gone where fewer are in it than when it was asked last whether it's empty (`back == front`): a queue never holds
/// more than there's room for, and what was added to `front` and `back` since is known on every way from there.
/// Whether any was gone.
pub(super) fn room_known(f: &mut Func) -> bool {
    // (the shorter code puts the value in there too)
    let full = |name: &str| name.contains("__sf_Ring_of_") && ["__grow_slow", "__put_last_slow", "__put_first_slow"].iter().any(|s| name.ends_with(s));
    let grows = |b: B, f: &Func| f.blocks[b].ins.iter().any(|i| matches!(i, Ins::Call { symbol, .. } if full(symbol)));
    if !f.order.iter().any(|&b| grows(b, f)) {
        return false;
    }
    let mut into: HashMap<B, Vec<B>> = HashMap::default();
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into.entry(to).or_default().push(b);
        }
    }
    let mut known: Vec<(B, B)> = Vec::new();
    for &b in &f.order {
        let Term::Br { cc: Cc::G, wide: false, cmp: Cmp::Regs(count, Op::R(mask)), yes, no } = f.blocks[b].term else { continue };
        if !grows(yes, f) {
            continue;
        }
        let ins = &f.blocks[b].ins;
        let Some(at) = ins.iter().rposition(|i| i.writes(count)) else { continue };
        let Ins::Bin { op: BinOp::Sub, wide: false, a: back, b: Op::R(front), .. } = ins[at] else { continue };
        if !ins[at..].iter().any(|i| i.writes(back) || i.writes(front) || i.writes(mask)) && fewer(f, &into, b, at, State { front: (front, 0), back: (back, 0), mask: Some(mask) }) {
            known.push((b, no));
        }
    }
    for &(b, no) in &known {
        f.blocks[b].term = Term::Jmp(no);
    }
    if !known.is_empty() {
        f.clean();
    }
    !known.is_empty()
}

/// Whether, on every way to instruction `end` of block `b`, where a queue is as `state` says, it was asked whether it's
/// empty, and holds fewer now than then.
fn fewer(f: &Func, into: &HashMap<B, Vec<B>>, b: B, end: usize, state: State) -> bool {
    let mut seen: HashSet<(B, State)> = HashSet::default();
    let mut left = vec![(b, end, state)];
    while let Some((b, end, mut s)) = left.pop() {
        for ins in f.blocks[b].ins[..end].iter().rev() {
            for of in [&mut s.front, &mut s.back] {
                if ins.writes(of.0) {
                    *of = match ins {
                        Ins::Bin { op: BinOp::Add, wide: false, a, b: Op::I(n), .. } => (*a, of.1 + *n as i32 as i64),
                        Ins::Bin { op: BinOp::Sub, wide: false, a, b: Op::I(n), .. } => (*a, of.1 - *n as i32 as i64),
                        Ins::Mov { src: Op::R(from), .. } if !f.wide[*from] && !f.float[*from] => (*from, of.1),
                        _ => return false,
                    };
                }
            }
            if let Some(mask) = s.mask
                && ins.writes(mask)
            {
                // (read from the queue just now: it's never made less)
                s.mask = match ins {
                    Ins::Mov { src: Op::R(from), .. } if !f.wide[*from] && !f.float[*from] => Some(*from),
                    Ins::Load { .. } => None,
                    _ => return false,
                };
            }
        }
        let Some(before) = into.get(&b).filter(|_| b != f.order[0]) else { return false };
        for &p in before {
            if let Term::Br { cc: Cc::E | Cc::Ne, wide: false, cmp: Cmp::Regs(x, Op::R(y)), .. } = f.blocks[p].term
                && ((x, y) == (s.back.0, s.front.0) || (y, x) == (s.back.0, s.front.0))
            {
                // (asked between two changes of it that belong together it's neither)
                if s.back.1 - s.front.1 < 0 && s.back.1 <= 0 && s.front.1 >= 0 {
                    continue;
                }
                return false;
            }
            if seen.insert((p, s)) {
                if seen.len() > 32 {
                    return false;
                }
                left.push((p, f.blocks[p].ins.len(), s));
            }
        }
    }
    true
}
