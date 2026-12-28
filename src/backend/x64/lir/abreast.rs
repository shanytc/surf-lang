//! A loop that only works numbers out, done for four rounds of the loop around it at once.
//!
//! ```text
//! for col in 0..W { let n = steps(LEFT + col * STEP, y); total += n; }
//! ```
//!
//! Each step of `steps` waits for the one before it, so a processor that could start four operations a
//! cycle starts one. But where the inner loop reads no memory and what goes into it is made of the outer
//! loop's counter and what doesn't change, the next three rounds' can be known early: four points go
//! through it side by side, two in each vector register, every operation on the same numbers as before, so
//! that each result is the same to the last bit. A point whose loop ends has its results written down, and
//! goes on unread until the last of the four ends. The rest of the outer loop's round is done as it was,
//! one round after the other in order, with the results read back.
//!
//! What's worked out early can do no harm: the inner loop counts up to a number, so it ends whatever goes
//! into it, and it stops for no errors. The last rounds, fewer than four, are left to the loop as it was.

use super::*;

/// The rounds done at once, and the most instructions in a round of the inner loop: with more, there
/// aren't the registers.
const ROUNDS: i64 = 4;
const MOST: usize = 40;

enum Part {
    Do(Ins),
    /// the loop is left if the first of these is below the second (or as `op` says: a `cmppd`)
    Left { op: &'static str, a: V, b: V, way: usize },
}

/// A way out of the inner loop: the registers it gives values on the way, and where to.
struct Way {
    moves: Vec<Ins>,
    to: B,
}

struct Inner {
    parts: Vec<Part>,
    /// the ways out: the last is the one taken when the counter has got to the end
    ways: Vec<Way>,
    counter: V,
    end: Op,
}

fn preds(f: &Func) -> HashMap<B, Vec<B>> {
    let mut preds: HashMap<B, Vec<B>> = HashMap::default();
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            preds.entry(to).or_default().push(b);
        }
    }
    preds
}

/// The blocks of the loop entered at `head`.
fn body(f: &Func, preds: &HashMap<B, Vec<B>>, head: B) -> HashSet<B> {
    let mut around = HashSet::from_iter([head]);
    let mut todo = vec![f.order[0]];
    while let Some(b) = todo.pop() {
        if around.insert(b) {
            todo.extend(f.blocks[b].term.targets());
        }
    }
    let mut body = HashSet::from_iter([head]);
    let mut todo: Vec<B> = preds.get(&head).into_iter().flatten().copied().filter(|p| !around.contains(p)).collect();
    while let Some(b) = todo.pop() {
        if body.insert(b) {
            todo.extend(preds.get(&b).into_iter().flatten().copied());
        }
    }
    body
}

/// The loop entered at `head`, if it's one block after the other, each left only for outside, that work
/// out floats and a counter.
fn inner(f: &Func, preds: &HashMap<B, Vec<B>>, head: B, blocks: &HashSet<B>) -> Option<Inner> {
    let (mut parts, mut ways) = (Vec::new(), Vec::new());
    let mut seen = 0;
    let mut b = head;
    let way = |from: B, to: B| {
        // (a block on the way that only gives registers values, and nothing else goes to)
        let block = &f.blocks[to];
        let gives = |i: &Ins| matches!(i, Ins::Mov { .. } | Ins::FMov { .. } | Ins::FConst { .. });
        match block.term {
            Term::Jmp(on) if preds[&to] == [from] && block.ins.iter().all(gives) => Way { moves: block.ins.clone(), to: on },
            _ => Way { moves: Vec::new(), to },
        }
    };
    loop {
        seen += 1;
        let block = &f.blocks[b];
        for ins in &block.ins {
            let fine = paired(ins) || matches!(ins, Ins::Mov { .. } | Ins::Bin { op: BinOp::Add, .. });
            if !fine || parts.len() >= MOST {
                return None;
            }
            parts.push(Part::Do(ins.clone()));
        }
        let Term::Br { cc, cmp, yes, no, .. } = &block.term else { return None };
        if let (Cc::L, Cmp::Regs(counter, end), true) = (cc, cmp, *yes == head) {
            // one more each round, up to a number that stays
            let steps: Vec<&Ins> = parts.iter().filter_map(|p| if let Part::Do(i) = p { Some(i) } else { None }).filter(|i| i.defs().contains(counter)).collect();
            let counts = matches!(steps[..], [Ins::Bin { op: BinOp::Add, dst, a, b: Op::I(1), .. }] if a == dst);
            let stays = match end {
                Op::I(_) => true,
                Op::R(end) => !parts.iter().any(|p| matches!(p, Part::Do(i) if i.defs().contains(end))),
            };
            if !counts || !stays || seen != blocks.len() || blocks.contains(no) {
                return None;
            }
            ways.push(way(b, *no));
            return Some(Inner { parts, ways, counter: *counter, end: *end });
        }
        let Cmp::Float(x, y) = cmp else { return None };
        let (leaves, on, out) = match (blocks.contains(yes), blocks.contains(no)) {
            (false, true) => (true, *no, *yes),
            (true, false) => (false, *yes, *no),
            _ => return None,
        };
        // (`ucomisd`'s answers where one is a NaN: neither above nor equal, but below)
        let op = match (cc, leaves) {
            (Cc::A, true) | (Cc::Be, false) => "cmpltpd",
            (Cc::Ae, true) | (Cc::B, false) => "cmplepd",
            (Cc::B, true) | (Cc::Ae, false) => "cmpnlepd",
            (Cc::Be, true) | (Cc::A, false) => "cmpnltpd",
            _ => return None,
        };
        if on == head || preds[&on].len() != 1 {
            return None;
        }
        parts.push(Part::Left { op, a: *y, b: *x, way: ways.len() });
        ways.push(way(b, out));
        b = on;
    }
}

/// Whether `ins` can be done for two doubles at once (see `Four::each`).
fn paired(ins: &Ins) -> bool {
    matches!(ins, Ins::FBin { op: FOp::Add | FOp::Sub | FOp::Mul | FOp::Div, single: false, .. } | Ins::FMov { .. } | Ins::FConst { .. } | Ins::FSqrt { .. } | Ins::FNeg { .. })
}

/// The registers read from block `b` on.
pub(super) fn live_in(f: &Func, live_out: &[Bits], b: B) -> Bits {
    let mut live = live_out[b].clone();
    f.blocks[b].term.uses().into_iter().for_each(|v| put(&mut live, v));
    for ins in f.blocks[b].ins.iter().rev() {
        ins.defs().into_iter().for_each(|d| take(&mut live, d));
        ins.uses().into_iter().for_each(|u| put(&mut live, u));
    }
    live
}

/// The instructions of `ins` that what's in `wanted` after them is made with.
fn made_with(ins: &[Ins], wanted: &mut HashSet<V>) -> Vec<Ins> {
    let mut kept = Vec::new();
    for i in ins.iter().rev() {
        if i.defs().iter().any(|d| wanted.contains(d)) {
            i.defs().iter().for_each(|d| {
                wanted.remove(d);
            });
            wanted.extend(i.uses());
            kept.push(i.clone());
        }
    }
    kept.reverse();
    kept
}

/// The code for four rounds, as it's written.
struct Four {
    /// the registers that differ from one of the four to the next: two pairs for each
    pairs: HashMap<V, [V; 2]>,
    /// what's the same for all four, in registers of its own
    same: HashMap<V, V>,
    /// (those given a value in the inner loop)
    changing: HashSet<V>,
    numbers: HashMap<V, u64>,
    /// a double that stays, twice in a register, made before the loop
    twice: HashMap<V, V>,
    /// whether it's the loop's code being written, no longer what goes before it
    looping: bool,
    before: Vec<Ins>,
    ins: Vec<Ins>,
}

impl Four {
    fn one(&self, v: V) -> V {
        self.same.get(&v).copied().unwrap_or(v)
    }

    /// Both pairs of `v`.
    fn both(&mut self, f: &mut Func, v: V) -> [V; 2] {
        if let Some(pairs) = self.pairs.get(&v) {
            return *pairs;
        }
        if let Some(bits) = self.numbers.get(&v) {
            let dst = f.fresh_pair();
            self.ins.push(Ins::PairConst { dst, bits: *bits });
            return [dst; 2];
        }
        if let Some(own) = self.same.get(&v)
            && self.changing.contains(&v)
        {
            let dst = f.fresh_pair();
            self.ins.push(Ins::PairOf { dst, first: *own, second: *own });
            return [dst; 2];
        }
        let (before, own) = (if self.looping { &mut self.before } else { &mut self.ins }, self.same.get(&v).copied().unwrap_or(v));
        let dst = *self.twice.entry(v).or_insert_with(|| {
            let dst = f.fresh_pair();
            before.push(Ins::PairOf { dst, first: own, second: own });
            dst
        });
        [dst; 2]
    }

    fn twos(&mut self, f: &mut Func, v: V) -> [Two; 2] {
        match self.numbers.get(&v) {
            Some(bits) => [Two::Bits(*bits); 2],
            None => self.both(f, v).map(Two::Reg),
        }
    }

    /// `ins` for all four.
    fn each(&mut self, f: &mut Func, ins: &Ins) {
        let to = ins.defs()[0];
        let Some(dst) = self.pairs.get(&to).copied() else {
            let mut one = ins.clone();
            one.uses_mut().into_iter().for_each(|u| *u = self.one(*u));
            one.defs_mut().into_iter().for_each(|d| *d = self.one(*d));
            self.ins.push(one);
            return;
        };
        match *ins {
            Ins::FConst { bits, .. } => self.ins.extend(dst.map(|dst| Ins::PairConst { dst, bits })),
            Ins::FMov { src, .. } => {
                let src = self.both(f, src);
                self.ins.extend((0..2).map(|k| Ins::FMov { dst: dst[k], src: src[k] }));
            }
            Ins::FNeg { a, .. } => {
                let a = self.both(f, a);
                self.ins.extend((0..2).map(|k| Ins::Pair { op: "xorpd", dst: dst[k], a: a[k], b: Two::Bits(1 << 63) }));
            }
            Ins::FSqrt { a, .. } => {
                let a = self.both(f, a);
                self.ins.extend((0..2).map(|k| Ins::PairSqrt { dst: dst[k], a: a[k] }));
            }
            Ins::FBin { op, mut a, mut b, .. } => {
                let word = match op {
                    FOp::Add => "addpd",
                    FOp::Sub => "subpd",
                    FOp::Mul => "mulpd",
                    _ => "divpd",
                };
                if self.numbers.contains_key(&a) && matches!(op, FOp::Add | FOp::Mul) {
                    (a, b) = (b, a);
                }
                // (twice a number is the number and itself, to the last bit: nothing read)
                if op == FOp::Mul && self.numbers.get(&b) == Some(&2f64.to_bits()) {
                    let a = self.both(f, a);
                    self.ins.extend((0..2).map(|k| Ins::Pair { op: "addpd", dst: dst[k], a: a[k], b: Two::Reg(a[k]) }));
                    return;
                }
                let (a, b) = (self.both(f, a), self.twos(f, b));
                self.ins.extend((0..2).map(|k| Ins::Pair { op: word, dst: dst[k], a: a[k], b: b[k] }));
            }
            _ => unreachable!("an int that differs"),
        }
    }
}

/// The inner loops of `f` that can be, done four rounds of the loop around them at once.
pub(super) fn abreast(f: &mut Func, without: &HashSet<B>) {
    if f.cold {
        return;
    }
    for head in f.heads.clone() {
        if f.order.contains(&head) && !without.contains(&head) {
            f.pairing = head;
            four(f, head);
        }
    }
}

fn four(f: &mut Func, head: B) -> Option<()> {
    let preds = preds(f);
    let blocks = body(f, &preds, head);
    let loops = inner(f, &preds, head, &blocks)?;
    let outside: Vec<B> = preds[&head].iter().copied().filter(|p| !blocks.contains(p)).collect();
    // the loop around it starts with the block that goes to it
    let &[outer] = &outside[..] else { return None };
    // (or, where the inner loop may not run at all, tests that first: each round still does)
    let enter = f.blocks[outer].term.clone();
    let skip = match &enter {
        Term::Jmp(_) => None,
        Term::Br { cmp: Cmp::Regs(..), yes, no, .. } if *yes == head && *no != head => Some(*no),
        Term::Br { cmp: Cmp::Regs(..), yes, no, .. } if *no == head && *yes != head => Some(*yes),
        _ => return None,
    };
    if !f.heads.contains(&outer) || outer == f.order[0] || skip == Some(outer) {
        return None;
    }
    let around = body(f, &preds, outer);
    let to = loops.ways[0].to;
    if !blocks.is_subset(&around) || blocks.contains(&to) || to == outer || loops.ways.iter().any(|w| w.to != to) {
        return None;
    }
    // it counts up by one to a number that stays, in its last block
    let back: Vec<B> = preds[&outer].iter().copied().filter(|p| around.contains(p)).collect();
    let &[latch] = &back[..] else { return None };
    let Term::Br { cc: Cc::L, wide, cmp: Cmp::Regs(at, end), yes, .. } = f.blocks[latch].term.clone() else { return None };
    let inside = |v: V| around.iter().flat_map(|b| &f.blocks[*b].ins).filter(|i| i.defs().contains(&v)).count();
    let up = f.blocks[latch].ins.iter().any(|i| matches!(i, Ins::Bin { op: BinOp::Add, wide: w, dst, a, b: Op::I(1) } if *w == wide && *dst == at && *a == at));
    if yes != outer || blocks.contains(&latch) || latch == outer || !up || inside(at) != 1 || matches!(end, Op::R(end) if inside(end) != 0) {
        return None;
    }
    let first = f.blocks[outer].ins.clone();
    let loads = |i: &Ins| i.clone().addrs_mut().is_empty();
    if !first.iter().all(|i| i.pure() && loads(i) && i.defs().len() == 1) {
        return None;
    }

    // what goes into the inner loop is made in the first block, or stays
    let live_out = liveness(f);
    let into = live_in(f, &live_out, head);
    let made: HashSet<V> = first.iter().flat_map(Ins::defs).collect();
    let within: HashSet<V> = loops.parts.iter().filter_map(|p| if let Part::Do(i) = p { Some(i.defs()) } else { None }).flatten().collect();
    let entered: Vec<V> = ones(&into).filter(|v| within.contains(v) || loops_read(&loops, *v)).collect();
    if entered.iter().any(|v| !made.contains(v) && (inside(*v) != 0 || *v == at)) {
        return None;
    }
    let mut wanted: HashSet<V> = entered.iter().copied().collect();
    let start = made_with(&first, &mut wanted);
    // (and that in turn of the counter and what stays, not of what the round before left)
    if wanted.iter().any(|v| *v != at && inside(*v) != 0) {
        return None;
    }

    // what differs from one round to the next
    let mut differ: HashSet<V> = HashSet::from_iter([at]);
    loop {
        let before = differ.len();
        for i in start.iter().chain(loops.parts.iter().filter_map(|p| if let Part::Do(i) = p { Some(i) } else { None })) {
            if i.uses().iter().any(|u| differ.contains(u)) {
                differ.extend(i.defs());
            }
        }
        if differ.len() == before {
            break;
        }
    }
    // (anything else in the first block is done one by one: of ints)
    if start.iter().any(|i| !paired(i) && i.uses().iter().any(|u| f.float[*u] && differ.contains(u))) {
        return None;
    }
    if within.iter().any(|v| differ.contains(v) && !f.float[*v]) || !within.iter().any(|v| differ.contains(v)) || matches!(loops.end, Op::R(end) if differ.contains(&end)) {
        return None;
    }
    let compared = |p: &Part| if let Part::Left { a, b, .. } = p { [*a, *b].iter().any(|v| differ.contains(v)) } else { true };
    if !loops.parts.iter().all(compared) {
        return None;
    }

    // what's read after it: each its place for four
    let after = live_in(f, &live_out, to);
    let given: HashSet<V> = loops.ways.iter().flat_map(|w| &w.moves).flat_map(Ins::defs).collect();
    let results: Vec<V> = ones(&after).filter(|v| *v < f.wide.len() && (within.contains(v) || given.contains(v))).collect();
    if results.is_empty() || results.len() > 4 {
        return None;
    }
    let (_, writes) = counts(f);
    let numbers: HashMap<V, u64> = f
        .order
        .iter()
        .flat_map(|b| &f.blocks[*b].ins)
        .filter_map(|i| match i {
            Ins::FConst { dst, bits } if writes[*dst] == 1 => Some((*dst, *bits)),
            _ => None,
        })
        .collect();
    // the value of each result on each way: (a register or number, on its own or in pairs)
    let mut values: Vec<Vec<Value>> = Vec::new();
    for way in &loops.ways {
        let mut held: HashMap<V, Value> = HashMap::default();
        for i in &way.moves {
            let (dst, value) = match i {
                Ins::Mov { dst, src: Op::R(v) } | Ins::FMov { dst, src: v } => (*dst, held.get(v).copied().unwrap_or(Value::Reg(*v))),
                Ins::Mov { dst, src: Op::I(c) } => (*dst, Value::Int(*c)),
                Ins::FConst { dst, bits } => (*dst, Value::Float(*bits)),
                _ => return None,
            };
            held.insert(dst, value);
        }
        values.push(results.iter().map(|r| held.get(r).copied().unwrap_or(Value::Reg(*r))).collect());
    }
    // (a register one way leaves as it was before the inner loop, and differs: made in the first block)
    for v in values.iter().flatten() {
        if let Value::Reg(v) = v
            && !within.contains(v)
            && inside(*v) != 0
            && !start.iter().any(|i| i.defs().contains(v))
        {
            return None;
        }
        if matches!(v, Value::Reg(v) if differ.contains(v) && !f.float[*v]) {
            return None;
        }
    }

    // --- the code ---
    let places: Vec<usize> = results
        .iter()
        .map(|_| {
            f.slots.push(8 * ROUNDS);
            f.slots.len() - 1
        })
        .collect();
    let mut code = Four { pairs: HashMap::default(), same: HashMap::default(), changing: within.clone(), numbers, twice: HashMap::default(), looping: false, before: Vec::new(), ins: Vec::new() };
    let base = f.fresh(wide, false);
    let mut set = vec![Ins::Mov { dst: base, src: Op::R(at) }];
    let read: HashSet<V> = values.iter().flatten().filter_map(|v| if let Value::Reg(v) = v { Some(*v) } else { None }).collect();
    let mut all: Vec<V> = within.iter().chain(&entered).chain(&read).copied().chain(start.iter().flat_map(Ins::defs)).filter(|v| within.contains(v) || made.contains(v)).collect();
    all.sort();
    all.dedup();
    for v in all {
        if !differ.contains(&v) {
            let dst = f.fresh(f.wide[v], false);
            f.float[dst] = f.float[v];
            code.same.insert(v, dst);
        } else if f.float[v] {
            code.pairs.insert(v, [f.fresh_pair(), f.fresh_pair()]);
        }
    }
    // the counter of each of the four rounds, and what's made of it: ints one by one, floats in pairs
    let mut own: Vec<HashMap<V, V>> = vec![HashMap::default(); ROUNDS as usize];
    own[0].insert(at, at);
    for (round, names) in own.iter_mut().enumerate().skip(1) {
        let next = f.fresh(wide, false);
        set.push(Ins::Bin { op: BinOp::Add, wide, dst: next, a: at, b: Op::I(round as i64) });
        names.insert(at, next);
    }
    code.ins = set;
    for i in &start {
        let to = i.defs()[0];
        if !differ.contains(&to) || paired(i) {
            code.each(f, i);
            continue;
        }
        let four: Vec<V> = own
            .iter_mut()
            .map(|names| {
                let mut i = i.clone();
                i.uses_mut().into_iter().for_each(|u| *u = names.get(u).copied().unwrap_or(code.one(*u)));
                let dst = f.fresh(f.wide[to], false);
                f.float[dst] = f.float[to];
                i.defs_mut().into_iter().for_each(|d| *d = dst);
                names.insert(to, dst);
                code.ins.push(i);
                dst
            })
            .collect();
        if let Some([one, two]) = code.pairs.get(&to) {
            code.ins.push(Ins::PairOf { dst: *one, first: four[0], second: four[1] });
            code.ins.push(Ins::PairOf { dst: *two, first: four[2], second: four[3] });
        }
    }
    let mut set = std::mem::take(&mut code.ins);
    code.looping = true;
    let on = f.fresh(false, false);
    set.push(Ins::Mov { dst: on, src: Op::I((1 << ROUNDS) - 1) });

    let weight = f.blocks[outer].weight;
    let mut new: Vec<B> = Vec::new();
    let block = |f: &mut Func, weight: u64| {
        f.blocks.push(Block { ins: Vec::new(), term: Term::Never, weight });
        f.blocks.len() - 1
    };
    let (more, begin, take_first, taken, alone) = (block(f, weight), block(f, weight), block(f, weight), block(f, weight), block(f, weight / 8 + 1));
    let first_of = block(f, f.blocks[head].weight);
    let mut aside: Vec<B> = Vec::new();
    // where results are written down for the rounds whose bits are in `which`, and then on to `then`
    let mut written = |f: &mut Func, code: &mut Four, way: usize, which: V, mut before: Vec<Ins>, then: Term| {
        let (ready, each) = (block(f, weight), block(f, weight));
        let done = block(f, weight);
        let (round, less) = (f.fresh(false, false), f.fresh(false, false));
        let place = f.fresh(true, false);
        let mut ins = vec![Ins::Count { what: Counted::Low, wide: false, dst: round, a: which }, Ins::Ext { dst: place, src: round }];
        for (value, to) in values[way].iter().zip(&places) {
            let to = Addr { base: Base::Slot(*to), index: Some((place, 8)), disp: 0 };
            match *value {
                Value::Int(c) if fits(c) => ins.push(Ins::Store { addr: to, src: Op::I(c), size: 8 }),
                Value::Int(c) => {
                    let v = f.fresh(true, false);
                    ins.push(Ins::Mov { dst: v, src: Op::I(c) });
                    ins.push(Ins::Store { addr: to, src: Op::R(v), size: 8 });
                }
                Value::Float(bits) => {
                    let v = f.fresh_float(false);
                    ins.push(Ins::FConst { dst: v, bits });
                    ins.push(Ins::FStore { addr: to, src: v, single: false });
                }
                Value::Reg(v) => match code.pairs.get(&v) {
                    Some(pairs) => {
                        f.slots.push(8 * ROUNDS);
                        let all = f.slots.len() - 1;
                        for (k, pair) in pairs.iter().enumerate() {
                            before.push(Ins::PairStore { addr: Addr::at(Base::Slot(all), 16 * k as i64), src: *pair });
                        }
                        let v = f.fresh_float(false);
                        ins.push(Ins::FLoad { dst: v, addr: Addr { base: Base::Slot(all), index: Some((place, 8)), disp: 0 }, single: false });
                        ins.push(Ins::FStore { addr: to, src: v, single: false });
                    }
                    None => {
                        let v = code.one(v);
                        ins.push(if f.float[v] { Ins::FStore { addr: to, src: v, single: false } } else { Ins::Store { addr: to, src: Op::R(v), size: if f.wide[v] { 8 } else { 4 } } });
                    }
                },
            }
        }
        ins.push(Ins::Bin { op: BinOp::Sub, wide: false, dst: less, a: which, b: Op::I(1) });
        ins.push(Ins::Bin { op: BinOp::And, wide: false, dst: which, a: which, b: Op::R(less) });
        f.blocks[ready] = Block { ins: before, term: Term::Jmp(each), weight };
        f.blocks[each] = Block { ins, term: Term::Br { cc: Cc::Ne, wide: false, cmp: Cmp::Regs(which, Op::I(0)), yes: each, no: done }, weight };
        f.blocks[done] = Block { ins: Vec::new(), term: then, weight };
        aside.extend([ready, each, done]);
        ready
    };
    let mut now = first_of;
    new.push(now);
    for part in &loops.parts {
        match part {
            Part::Do(ins) => code.each(f, ins),
            Part::Left { op, a, b, way } => {
                let (x, y) = (code.both(f, *a), code.twos(f, *b));
                let (one, two) = (f.fresh_pair(), f.fresh_pair());
                code.ins.push(Ins::Pair { op, dst: one, a: x[0], b: y[0] });
                code.ins.push(Ins::Pair { op, dst: two, a: x[1], b: y[1] });
                let (left, which) = (f.fresh(false, false), f.fresh(false, false));
                code.ins.push(Ins::PairMask { dst: left, a: one, b: two });
                code.ins.push(Ins::Bin { op: BinOp::And, wide: false, dst: which, a: left, b: Op::R(on) });
                let next = block(f, f.blocks[head].weight);
                let fewer = vec![Ins::Bin { op: BinOp::Xor, wide: false, dst: on, a: on, b: Op::R(which) }];
                let goes = Term::Br { cc: Cc::Ne, wide: false, cmp: Cmp::Regs(on, Op::I(0)), yes: next, no: take_first };
                let out = written(f, &mut code, *way, which, fewer, goes);
                f.blocks[now].ins = std::mem::take(&mut code.ins);
                f.blocks[now].term = Term::Br { cc: Cc::Ne, wide: false, cmp: Cmp::Regs(which, Op::I(0)), yes: out, no: next };
                now = next;
                new.push(now);
            }
        }
    }
    let out = written(f, &mut code, loops.ways.len() - 1, on, Vec::new(), Term::Jmp(take_first));
    f.blocks[now].ins = std::mem::take(&mut code.ins);
    let end_of = match loops.end {
        Op::R(end) => Op::R(code.one(end)),
        end => end,
    };
    let wide_counter = f.wide[loops.counter];
    f.blocks[now].term = Term::Br { cc: Cc::L, wide: wide_counter, cmp: Cmp::Regs(code.one(loops.counter), end_of), yes: first_of, no: out };

    // which way each round of the outer loop goes: its results are there, or four more are worked out, or
    // it's one of the last
    let mut still: HashSet<V> = ones(&after).filter(|v| made.contains(v) && !results.contains(v)).collect();
    if let Some(skip) = skip {
        still.extend(enter.uses());
        still.extend(ones(&live_in(f, &live_out, skip)).filter(|v| made.contains(v)));
    }
    let start_of = made_with(&first, &mut still);
    let (ahead, place) = (f.fresh(wide, false), f.fresh(true, false));
    f.blocks[outer].ins = start_of;
    let look = match skip {
        Some(_) => {
            let look = block(f, weight);
            let mut term = enter.clone();
            retarget(&mut term, head, look);
            f.blocks[outer].term = term;
            look
        }
        None => outer,
    };
    f.blocks[look].ins.push(Ins::Bin { op: BinOp::Sub, wide, dst: ahead, a: at, b: Op::R(base) });
    f.blocks[look].term = Term::Br { cc: Cc::B, wide, cmp: Cmp::Regs(ahead, Op::I(ROUNDS)), yes: taken, no: more };
    let last = match end {
        Op::I(end) => Op::I(end - (ROUNDS - 1)),
        Op::R(end) => {
            let last = f.fresh(wide, false);
            f.blocks[more].ins.push(Ins::Bin { op: BinOp::Sub, wide, dst: last, a: end, b: Op::I(ROUNDS - 1) });
            Op::R(last)
        }
    };
    f.blocks[more].term = Term::Br { cc: Cc::L, wide, cmp: Cmp::Regs(at, last), yes: begin, no: alone };
    set.append(&mut code.before);
    f.blocks[begin] = Block { ins: set, term: Term::Jmp(first_of), weight };
    f.blocks[take_first] = Block { ins: vec![Ins::Mov { dst: ahead, src: Op::I(0) }], term: Term::Jmp(taken), weight };
    let mut ins = vec![if wide { Ins::Mov { dst: place, src: Op::R(ahead) } } else { Ins::Ext { dst: place, src: ahead } }];
    for (r, from) in results.iter().zip(&places) {
        let addr = Addr { base: Base::Slot(*from), index: Some((place, 8)), disp: 0 };
        ins.push(if f.float[*r] { Ins::FLoad { dst: *r, addr, single: false } } else { Ins::Load { dst: *r, addr, size: if f.wide[*r] { 8 } else { 4 }, signed: true } });
    }
    f.blocks[taken] = Block { ins, term: Term::Jmp(to), weight };
    f.blocks[alone].ins = first;
    f.blocks[alone].term = enter;
    for b in &blocks {
        f.blocks[*b].weight = (f.blocks[*b].weight / 8).max(1);
    }
    // (none are there yet when the outer loop is entered)
    let none = block(f, f.blocks[outer].weight / 8 + 1);
    f.blocks[none] = Block { ins: vec![Ins::Bin { op: BinOp::Sub, wide, dst: base, a: at, b: Op::I(ROUNDS) }], term: Term::Jmp(outer), weight: weight / 8 + 1 };
    for b in preds[&outer].iter().copied().filter(|p| !around.contains(p)) {
        match &mut f.blocks[b].term {
            Term::Jmp(to) => *to = none,
            Term::Br { yes, no, .. } => {
                for to in [yes, no] {
                    if *to == outer {
                        *to = none;
                    }
                }
            }
            _ => {}
        }
    }
    let at = f.order.iter().position(|b| *b == outer)?;
    f.order.splice(at..=at, [none, outer].into_iter().chain((look != outer).then_some(look)).chain([more, begin]).chain(new).chain(aside).chain([take_first, taken, alone]));
    let at = f.heads.iter().position(|b| *b == head)?;
    f.heads.insert(at, first_of);
    Some(())
}

/// What a result is on a way out of the inner loop.
#[derive(Clone, Copy)]
enum Value {
    Reg(V),
    Int(i64),
    Float(u64),
}

/// Whether the inner loop, or a way out of it, reads register `v`.
fn loops_read(loops: &Inner, v: V) -> bool {
    loops.parts.iter().any(|p| match p {
        Part::Do(i) => i.uses().contains(&v),
        Part::Left { a, b, .. } => *a == v || *b == v,
    }) || loops.ways.iter().flat_map(|w| &w.moves).any(|i| i.uses().contains(&v))
        || loops.end == Op::R(v)
        || loops.counter == v
}
