//! Once every value has a register or its place in the frame, a register nothing is in for a stretch of the function takes what
//! that stretch reads from the frame again and again.
//!
//! Who gets registers is decided for a whole function: a value it uses all through its main loop is kept in memory if something
//! in that loop takes the registers, though that's hardly ever reached (a hash table made bigger, put in place of its call, in
//! a loop over words). Here each of those values is looked at with each register: the blocks where the register is free, without
//! those where it would cost more to get the value there and back than is saved. It's read at the start of that stretch, and
//! written back where it ends if it has changed and is needed.

use super::*;

/// What a block does with a value's place in the frame.
#[derive(Clone, Copy)]
struct Use {
    block: B,
    times: u64,
    /// read before it's written here
    reads: bool,
    writes: bool,
    /// named in a way a register can't stand for
    only_there: bool,
}

/// How an instruction names a place.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Read,
    Write,
    Change,
    There,
}

/// The value kept in a place: as long as it is, and whether it's a float.
#[derive(Clone, Copy)]
struct Kind {
    size: u8,
    float: bool,
    single: bool,
}

/// The place in the frame `addr` is, if it's the start of one.
fn start(addr: &Addr) -> Option<usize> {
    match addr {
        Addr { base: Base::Slot(slot), index: None, disp: 0 } => Some(*slot),
        _ => None,
    }
}

/// How comparison `cmp`, of 64 bits if `wide`, names a place in the frame.
fn compared(cmp: &Cmp, wide: bool, kind: &dyn Fn(usize) -> Option<Kind>, told: &mut dyn FnMut(usize, How)) {
    let (addr, bytes) = match cmp {
        Cmp::Left(addr, size, _) => (addr, if *size == if wide { 8 } else { 4 } { *size } else { 0 }),
        Cmp::Right(_, addr) => (addr, if wide { 8 } else { 4 }),
        _ => return,
    };
    if let Base::Slot(slot) = addr.base
        && let Some(k) = kind(slot)
    {
        told(slot, if start(addr).is_some() && !k.float && bytes != 0 && bytes <= k.size { How::Read } else { How::There });
    }
}

/// How `ins` names the places in the frame `kind` knows.
fn named(ins: &Ins, wide: &[bool], kind: &dyn Fn(usize) -> Option<Kind>, told: &mut dyn FnMut(usize, How)) {
    let whole = |addr: &Addr, fine: &dyn Fn(Kind) -> bool, how: How, told: &mut dyn FnMut(usize, How)| {
        if let Base::Slot(slot) = addr.base
            && let Some(k) = kind(slot)
        {
            told(slot, if start(addr).is_some() && fine(k) { how } else { How::There });
        }
    };
    match ins {
        Ins::Load { dst, addr, size, signed } => {
            let to = if wide[*dst] { 8 } else { 4 };
            whole(addr, &|k| !k.float && *size <= k.size && (*size == to || *size < 4 || *size == 4 && *signed), How::Read, told);
        }
        Ins::Store { addr, src, size } => {
            whole(addr, &|k| !k.float && *size == k.size && !matches!(src, Op::R(v) if *size == 8 && !wide[*v]), How::Write, told);
        }
        Ins::FLoad { addr, single, .. } => whole(addr, &|k| k.float && !single, How::Read, told),
        Ins::FStore { addr, single, .. } => whole(addr, &|k| k.float && !single, How::Write, told),
        Ins::BinMem { wide, addr, low: None, .. } => whole(addr, &|k| !k.float && k.size >= if *wide { 8 } else { 4 }, How::Read, told),
        Ins::MemBin { op, size, addr, .. } => whole(addr, &|k| !k.float && *size == k.size && *op != BinOp::Mul, How::Change, told),
        Ins::FBinMem { b: FMem::At(addr), single: false, .. } => whole(addr, &|k| k.float && !k.single, How::Read, told),
        Ins::Set { wide, cmp, .. } | Ins::Cmov { wide, cmp, .. } | Ins::Adc { wide, cmp, .. } => compared(cmp, *wide, kind, told),
        _ => {
            if let Ins::Call { kept, .. } = ins {
                kept.iter().flatten().filter(|(slot, ..)| kind(*slot).is_some()).for_each(|(slot, ..)| told(*slot, How::Read));
            }
            if let Ins::Utf8 { slot, .. } = ins
                && kind(*slot).is_some()
            {
                told(*slot, How::There);
            }
            let arrays = if let Ins::Vector(k) = ins { &k.arrays[..] } else { &[] };
            for addr in ins.addrs().chain(arrays) {
                if let Base::Slot(slot) = addr.base
                    && kind(slot).is_some()
                {
                    told(slot, How::There);
                }
            }
        }
    }
}

/// `cmp` with register `v` for place `slot`.
fn in_register(cmp: &mut Cmp, slot: usize, v: V) {
    let new = match cmp {
        Cmp::Left(addr, _, b) if start(addr) == Some(slot) => Cmp::Regs(v, *b),
        Cmp::Right(a, addr) if start(addr) == Some(slot) => Cmp::Regs(*a, Op::R(v)),
        _ => return,
    };
    *cmp = new;
}

/// `ins` with register `v` for place `slot`, which it names as `named` allows.
fn with_register(ins: &mut Ins, slot: usize, v: V, wide: &[bool]) {
    let is = |addr: &Addr| start(addr) == Some(slot);
    let new = match ins {
        Ins::Load { dst, addr, size, signed } if is(addr) => match *size {
            1 | 2 => Ins::Narrow { signed: *signed, size: *size, dst: *dst, src: v },
            4 if wide[*dst] => Ins::Ext { dst: *dst, src: v },
            _ => Ins::Mov { dst: *dst, src: Op::R(v) },
        },
        Ins::Store { addr, src, .. } if is(addr) => Ins::Mov { dst: v, src: *src },
        Ins::FLoad { dst, addr, .. } if is(addr) => Ins::FMov { dst: *dst, src: v },
        Ins::FStore { addr, src, .. } if is(addr) => Ins::FMov { dst: v, src: *src },
        Ins::BinMem { op, wide, dst, a, addr, .. } if is(addr) => Ins::Bin { op: *op, wide: *wide, dst: *dst, a: *a, b: Op::R(v) },
        Ins::MemBin { op, size, addr, src } if is(addr) => Ins::Bin { op: *op, wide: *size == 8, dst: v, a: v, b: *src },
        Ins::FBinMem { op, dst, a, b: FMem::At(addr), single } if is(addr) => Ins::FBin { op: *op, dst: *dst, a: *a, b: v, single: *single },
        Ins::Set { cmp, .. } | Ins::Cmov { cmp, .. } | Ins::Adc { cmp, .. } => return in_register(cmp, slot, v),
        Ins::Call { args, kept, .. } => {
            for ((arg, _), kept) in args.iter_mut().zip(kept) {
                if kept.is_some_and(|(at, ..)| at == slot) {
                    *arg = Op::R(v);
                    *kept = None;
                }
            }
            return;
        }
        _ => return,
    };
    *ins = new;
}

/// What's known of each block while registers are given out.
struct Blocks {
    /// the registers something is in as it starts
    at_start: Vec<u32>,
    /// those something is in, or that change, anywhere in it
    taken: Vec<u32>,
    from: Vec<Vec<B>>,
    to: Vec<Vec<B>>,
    /// how often it runs, 4 for once, and 1 if it's hardly ever reached
    often: Vec<u64>,
}

impl Blocks {
    fn of(f: &Func, reg: &[u8], graph: &Graph, live: &[Bits]) -> Blocks {
        let n = f.blocks.len();
        let mut all = Blocks { at_start: vec![0; n], taken: vec![!0; n], from: vec![Vec::new(); n], to: vec![Vec::new(); n], often: vec![0; n] };
        let of = |v: V| if reg[v] == NONE { 0 } else { bit(reg[v]) };
        for &b in &f.order {
            let block = &f.blocks[b];
            let mut needed = live[b].clone();
            block.term.each_use(|v| put(&mut needed, v));
            let mut taken = graph.changed[b] | ones(&needed).fold(0, |m, v| m | of(v));
            for ins in block.ins.iter().rev() {
                ins.each_def(|d| {
                    taken |= of(d);
                    take(&mut needed, d);
                });
                ins.each_use(|v| {
                    taken |= of(v);
                    put(&mut needed, v);
                });
            }
            all.taken[b] = taken;
            all.at_start[b] = ones(&needed).fold(0, |m, v| m | of(v));
            all.often[b] = if rare(block) || matches!(block.term, Term::Never) { 1 } else { 4 * block.weight };
            for to in block.term.targets() {
                if all.from[to].last() != Some(&b) {
                    all.from[to].push(b);
                    all.to[b].push(to);
                }
            }
        }
        all
    }

    /// How often the way from `a` to `b` is taken.
    fn way(&self, a: B, b: B) -> u64 {
        self.often[a].min(self.often[b])
    }
}

/// Give what's read from the frame (`places`, each with the value it's kept for; see `spill`) the registers that are free where
/// it's used most, `reg` being those of all the others. Returns whether any got one.
pub(super) fn refilled(f: &mut Func, reg: &mut Vec<u8>, (graph, live): (&Graph, &[Bits]), places: &ByNumber<V>, os: Os) -> bool {
    if places.is_empty() {
        return false;
    }
    // (as it was, should what's found not hold)
    let mut before = None;
    let mut blocks = Blocks::of(f, reg, graph, live);
    let mut used = reg.iter().filter(|r| **r != NONE).fold(0, |m, r| m | bit(*r));
    let mut new = Vec::new();
    // (one that got none won't in the next round either: there's only ever less room)
    let mut asked = places.clone();
    for _ in 0..3 {
        let mut all = uses(f, &asked);
        asked.clear();
        // (one named a few times, and in no loop, isn't worth looking for)
        all.retain(|(_, uses)| uses.iter().map(|u| u.times * blocks.often[u.block]).sum::<u64>() > 8);
        // (those that are used most choose first)
        all.sort_by_key(|(slot, uses)| (std::cmp::Reverse(uses.iter().map(|u| u.times * blocks.often[u.block]).sum::<u64>()), *slot));
        for (slot, uses) in all {
            let kind = kind_of(f, places[&slot]);
            let needed = needed(f, &uses, &blocks);
            if let Some((r, inside)) = best(f, &uses, &needed, &blocks, kind, used, os) {
                if before.is_none() {
                    before = Some((f.clone(), reg.clone()));
                }
                let v = f.fresh_as(places[&slot], false);
                reg.push(r);
                used |= bit(r);
                keep(f, (slot, kind), &needed, &inside, (v, r), &mut blocks);
                new.push(v);
                asked.insert(slot, places[&slot]);
            }
        }
        if asked.is_empty() {
            break;
        }
    }
    let Some(before) = before else { return false };
    let live = liveness(f);
    let graph = Graph::build(f, &live, os);
    if !fits(f, reg, &graph) {
        debug_assert!(false, "a register given twice");
        (*f, *reg) = before;
        return false;
    }
    together(f, reg, &graph, &new);
    true
}

fn kind_of(f: &Func, v: V) -> Kind {
    Kind { size: if f.wide[v] || f.float[v] { 8 } else { 4 }, float: f.float[v], single: f.single[v] }
}

/// What each block does with each of `places`, those nothing names left out.
fn uses(f: &Func, places: &ByNumber<V>) -> Vec<(usize, Vec<Use>)> {
    let mut all: Vec<Vec<Use>> = vec![Vec::new(); f.slots.len()];
    let kind = |slot: usize| places.get(&slot).map(|v| kind_of(f, *v));
    for &b in &f.order {
        let mut told = |slot: usize, how: How| {
            let uses = &mut all[slot];
            if uses.last().is_none_or(|u| u.block != b) {
                uses.push(Use { block: b, times: 0, reads: how != How::Write, writes: false, only_there: false });
            }
            let this = uses.last_mut().expect("just put there");
            this.times += 1;
            this.writes |= matches!(how, How::Write | How::Change);
            this.only_there |= how == How::There;
        };
        let block = &f.blocks[b];
        block.ins.iter().for_each(|ins| named(ins, &f.wide, &kind, &mut told));
        if let Term::Br { wide, cmp, .. } = &block.term {
            compared(cmp, *wide, &kind, &mut told);
        }
    }
    all.into_iter().enumerate().filter(|(_, uses)| !uses.is_empty()).collect()
}

/// The blocks that start with something needed in the place these `uses` are of.
fn needed(f: &Func, uses: &[Use], blocks: &Blocks) -> Vec<bool> {
    let mut needed = vec![false; f.blocks.len()];
    let mut written = vec![false; f.blocks.len()];
    uses.iter().filter(|u| u.writes && !u.only_there).for_each(|u| written[u.block] = true);
    let mut todo: Vec<B> = uses.iter().filter(|u| u.reads || u.only_there).map(|u| u.block).collect();
    todo.iter().for_each(|b| needed[*b] = true);
    while let Some(b) = todo.pop() {
        for &from in &blocks.from[b] {
            if !needed[from] && !written[from] {
                needed[from] = true;
                todo.push(from);
            }
        }
    }
    needed
}

/// The register to keep a place's value in, and the blocks it's kept in through, where that saves most.
fn best(f: &Func, uses: &[Use], needed: &[bool], blocks: &Blocks, kind: Kind, used: u32, os: Os) -> Option<(u8, Vec<bool>)> {
    let n = f.blocks.len();
    let mut saves = vec![0u64; n];
    let mut there = vec![false; n];
    for u in uses {
        saves[u.block] = 2 * u.times * blocks.often[u.block];
        there[u.block] = u.only_there;
    }
    let around: Vec<B> = f.order.iter().copied().filter(|b| !there[*b] && (needed[*b] || saves[*b] != 0)).collect();
    let (registers, allowed) = if kind.float { (float_preference(os), float_allocatable(f)) } else { (preference(os), ALLOCATABLE) };
    let mut best: Option<(u64, u8, Vec<bool>)> = None;
    // (the stretches looked at, by what tells them apart, each with what the register costs: another that's free in the same one
    // and costs no less is no better)
    let mut looked: Vec<(u64, u64)> = Vec::new();
    for &r in registers.iter().filter(|r| allowed & bit(**r) != 0) {
        // (one the function has to give back as it was: written and read once each time it's called)
        let price = if callee_saved(os) & bit(r) != 0 && used & bit(r) == 0 { 6 * blocks.often[f.order[0]] } else { 0 };
        let than = best.as_ref().map_or(0, |(saved, ..)| *saved);
        // (the most it can save, where it's free: most of them are ruled out by that)
        let most: u64 = uses.iter().filter(|u| !u.only_there && blocks.taken[u.block] & bit(r) == 0).map(|u| saves[u.block]).sum();
        if most <= than + price {
            continue;
        }
        let mut inside = vec![false; n];
        let mut which = 0u64;
        for &b in around.iter().filter(|b| blocks.taken[**b] & bit(r) == 0) {
            inside[b] = true;
            which = (which.rotate_left(5) ^ b as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
        if looked.iter().any(|(other, cost)| *other == which && *cost <= price) {
            continue;
        }
        looked.push((which, price));
        let changed = changed_in(uses, &inside, blocks);
        trimmed(&mut inside, (&around, &saves), (needed, &changed), blocks);
        let saved = worth(&inside, (&around, &saves), (needed, &changed), blocks);
        if saved > than + price {
            best = Some((saved - price, r, inside));
        }
    }
    best.map(|(_, r, inside)| (r, inside))
}

/// The blocks of `inside` at whose end the register may hold something else than the place does.
fn changed_in(uses: &[Use], inside: &[bool], blocks: &Blocks) -> Vec<bool> {
    let mut changed = vec![false; inside.len()];
    let mut todo: Vec<B> = uses.iter().filter(|u| u.writes && inside[u.block]).map(|u| u.block).collect();
    todo.iter().for_each(|b| changed[*b] = true);
    while let Some(b) = todo.pop() {
        for &to in &blocks.to[b] {
            if inside[to] && !changed[to] {
                changed[to] = true;
                todo.push(to);
            }
        }
    }
    changed
}

/// What the ways into block `b` of the stretch `inside` and out of it cost if it isn't in it, and if it is: a read on each way in,
/// and a write on each way out on which what's in the register is needed and may have changed.
fn ways_of(b: B, inside: &[bool], (needed, changed): (&[bool], &[bool]), blocks: &Blocks) -> (u64, u64) {
    let (mut without, mut with) = (0, 0);
    if needed[b] {
        for &from in blocks.from[b].iter().filter(|from| **from != b) {
            if !inside[from] {
                with += 2 * blocks.way(from, b);
            } else if changed[from] {
                without += 2 * blocks.way(from, b);
            }
        }
    }
    for &to in blocks.to[b].iter().filter(|to| **to != b && needed[**to]) {
        if inside[to] {
            without += 2 * blocks.way(b, to);
        } else if changed[b] {
            with += 2 * blocks.way(b, to);
        }
    }
    (without, with)
}

/// The blocks of `inside` that cost more than they save are taken out, from the ends of the stretch inwards.
fn trimmed(inside: &mut [bool], (around, saves): (&[B], &[u64]), known: (&[bool], &[bool]), blocks: &Blocks) {
    let out = |b: B, inside: &[bool]| {
        inside[b] && {
            let (without, with) = ways_of(b, inside, known, blocks);
            without + saves[b] <= with
        }
    };
    let mut todo: Vec<B> = Vec::new();
    for &b in around {
        if out(b, inside) {
            inside[b] = false;
            todo.push(b);
        }
    }
    // (then those beside one that went)
    while let Some(gone) = todo.pop() {
        for &b in blocks.from[gone].iter().chain(&blocks.to[gone]) {
            if out(b, inside) {
                inside[b] = false;
                todo.push(b);
            }
        }
    }
}

/// What the stretch `inside` saves, less what getting there and back costs.
fn worth(inside: &[bool], (around, saves): (&[B], &[u64]), known: (&[bool], &[bool]), blocks: &Blocks) -> u64 {
    let (mut saved, mut cost) = (0, 0);
    for &b in around {
        if inside[b] {
            saved += saves[b];
        }
        // (each way counted at the block it comes from)
        let (needed, changed) = known;
        for &to in &blocks.to[b] {
            if needed[to] && inside[b] != inside[to] && (inside[to] || changed[b]) {
                cost += 2 * blocks.way(b, to);
            }
        }
    }
    saved.saturating_sub(cost)
}

/// Keep what's in `slot` in `v`, whose register is `r`, all through the blocks `inside`.
fn keep(f: &mut Func, (slot, kind): (usize, Kind), needed: &[bool], inside: &[bool], (v, r): (V, u8), blocks: &mut Blocks) {
    let wide = f.wide.clone();
    let mut writes = vec![];
    for b in f.order.clone() {
        if !inside[b] {
            continue;
        }
        let known = |at: usize| (at == slot).then_some(kind);
        let mut wrote = false;
        for ins in &mut f.blocks[b].ins {
            let mut is = false;
            named(ins, &wide, &known, &mut |_, how| {
                is = true;
                wrote |= matches!(how, How::Write | How::Change);
            });
            if is {
                with_register(ins, slot, v, &wide);
            }
        }
        if let Term::Br { cmp, .. } = &mut f.blocks[b].term {
            in_register(cmp, slot, v);
        }
        if wrote {
            writes.push(Use { block: b, times: 1, reads: false, writes: true, only_there: false });
        }
        blocks.taken[b] |= bit(r);
        if needed[b] {
            blocks.at_start[b] |= bit(r);
        }
    }
    let changed = changed_in(&writes, inside, blocks);
    let addr = Addr::slot(slot);
    let read = if kind.float { Ins::FLoad { dst: v, addr: addr.clone(), single: false } } else { Ins::Load { dst: v, addr: addr.clone(), size: kind.size, signed: true } };
    let write = if kind.float { Ins::FStore { addr, src: v, single: false } } else { Ins::Store { addr, src: Op::R(v), size: kind.size } };
    for to in f.order.clone() {
        if !needed[to] {
            continue;
        }
        let over: Vec<B> = blocks.from[to].iter().copied().filter(|from| inside[*from] != inside[to] && (inside[to] || changed[*from])).collect();
        if over.is_empty() {
            continue;
        }
        let ins = if inside[to] { &read } else { &write };
        blocks.taken[to] |= bit(r);
        // (all ways there need it: done as the block starts)
        if to != f.order[0] && blocks.from[to].iter().all(|from| inside[*from] != inside[to]) {
            f.blocks[to].ins.insert(0, ins.clone());
            blocks.at_start[to] |= if inside[to] { 0 } else { bit(r) };
            continue;
        }
        let (ends, parts): (Vec<B>, Vec<B>) = over.into_iter().partition(|from| matches!(f.blocks[*from].term, Term::Jmp(_)));
        for from in ends {
            f.blocks[from].ins.push(ins.clone());
            blocks.taken[from] |= bit(r);
        }
        if parts.is_empty() {
            continue;
        }
        let weight = parts.iter().map(|from| f.blocks[*from].weight).max().unwrap_or(1).min(f.blocks[to].weight);
        f.blocks.push(Block { ins: vec![ins.clone()], term: Term::Jmp(to), weight });
        let on_the_way = f.blocks.len() - 1;
        for &from in &parts {
            retarget(&mut f.blocks[from].term, to, on_the_way);
        }
        blocks.taken.push(blocks.at_start[to] | bit(r));
        blocks.at_start.push(blocks.at_start[to] | if inside[to] { 0 } else { bit(r) });
        blocks.often.push(parts.iter().map(|from| blocks.way(*from, to)).max().unwrap_or(1));
        blocks.from[to].retain(|from| !parts.contains(from));
        blocks.from[to].push(on_the_way);
        for from in &parts {
            blocks.to[*from].iter_mut().filter(|next| **next == to).for_each(|next| *next = on_the_way);
        }
        blocks.to.push(vec![to]);
        // (before the block it goes to, if nothing falls into that one from the block before; else after one of those it comes from
        // that jumps on anyway, or last)
        let at = f.order.iter().position(|b| *b == to).expect("a block of the function");
        let falls = at > 0 && !parts.contains(&f.order[at - 1]) && f.blocks[f.order[at - 1]].term.targets().into_iter().any(|next| next == to);
        let place = if !falls {
            at
        } else {
            let after = parts.iter().filter_map(|from| {
                let i = f.order.iter().position(|b| b == from)?;
                let next = f.order.get(i + 1);
                next.is_none_or(|next| !f.blocks[*from].term.targets().into_iter().any(|t| t == *next)).then_some(i + 1)
            });
            after.min().unwrap_or(f.order.len())
        };
        f.order.insert(place, on_the_way);
        blocks.from.push(parts);
    }
}

/// Whether no two values needed at once have the same of the registers `reg`, and none has one it can't be in.
fn fits(f: &Func, reg: &[u8], graph: &Graph) -> bool {
    let floats = float_allocatable(f);
    let mut placed = Placed::new(graph.words);
    (0..f.wide.len()).filter(|v| reg[*v] != NONE).for_each(|v| placed.put(reg[v], v));
    (0..f.wide.len()).filter(|v| graph.count[*v] != 0).all(|v| {
        let allowed = if f.float[v] { floats } else { ALLOCATABLE } & !graph.forbidden[v];
        reg[v] != NONE && allowed & bit(reg[v]) != 0 && !placed.any(reg[v], graph.around(v))
    })
}

/// The values copied from and to `new` ones are in the same register with them where they can be: the copy is nothing then.
fn together(f: &Func, reg: &mut [u8], graph: &Graph, new: &[V]) {
    let n = f.wide.len();
    // (each value with those it's copied from or to, or made of in place, and how often)
    let mut pairs: Vec<Vec<(V, u64)>> = vec![Vec::new(); n];
    for &b in &f.order {
        let weight = f.blocks[b].weight;
        for ins in &f.blocks[b].ins {
            let (to, from) = match ins {
                Ins::Mov { dst, src: Op::R(src) } | Ins::FMov { dst, src } => (*dst, *src),
                Ins::Bin { dst, a, .. } | Ins::BinMem { dst, a, .. } | Ins::Shift { dst, a, .. } | Ins::ShiftZeros { dst, a, .. } | Ins::Un { dst, a, .. } | Ins::FBin { dst, a, .. } | Ins::FBinMem { dst, a, .. } => (*dst, *a),
                _ => continue,
            };
            if to != from {
                pairs[to].push((from, weight));
                pairs[from].push((to, weight));
            }
        }
    }
    let floats = float_allocatable(f);
    let mut placed = Placed::new(graph.words);
    (0..n).filter(|v| reg[*v] != NONE).for_each(|v| placed.put(reg[v], v));
    let mut todo: Vec<V> = new.iter().flat_map(|v| pairs[*v].iter().map(|(other, _)| *other)).collect();
    let mut left = 8 * todo.len();
    while let Some(v) = todo.pop() {
        if left == 0 {
            break;
        }
        left -= 1;
        if reg[v] == NONE {
            continue;
        }
        let allowed = if f.float[v] { floats } else { ALLOCATABLE } & !graph.forbidden[v];
        let with = |r: u8| pairs[v].iter().filter(|(other, _)| reg[*other] == r).map(|(_, weight)| *weight).sum::<u64>();
        let now = with(reg[v]);
        let better = pairs[v]
            .iter()
            .map(|(other, _)| reg[*other])
            .filter(|r| *r != NONE && allowed & bit(*r) != 0 && *r != reg[v] && !placed.any(*r, graph.around(v)))
            .map(|r| (with(r), std::cmp::Reverse(r)))
            .max();
        if let Some((most, std::cmp::Reverse(r))) = better
            && most > now
        {
            placed.moved(v, reg[v], r);
            reg[v] = r;
            todo.extend(pairs[v].iter().map(|(other, _)| *other).filter(|other| reg[*other] != r));
        }
    }
}
