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
    /// (room for `Around::of`: where each block is among some)
    place: Vec<u32>,
}

/// (in `Blocks::place`)
const NOT_THERE: u32 = u32::MAX;

impl Blocks {
    fn of(f: &Func, reg: &[u8], graph: &Graph, live: &Live) -> Blocks {
        let n = f.blocks.len();
        let mut all = Blocks { at_start: vec![0; n], taken: vec![!0; n], from: vec![Vec::new(); n], to: vec![Vec::new(); n], often: vec![0; n], place: Vec::new() };
        let of = |v: V| if reg[v] == NONE { 0 } else { bit(reg[v]) };
        let mut needed = Vec::new();
        for &b in &f.order {
            let block = &f.blocks[b];
            live.put_in(b, &mut needed);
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
pub(super) fn refilled(f: &mut Func, reg: &mut Vec<u8>, (graph, live): (&Graph, &Live), places: &ByNumber<V>, os: Os) -> bool {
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
            // (most have no register free anywhere they're used: seen before anything else is worked out)
            let ways = ways(f, &uses, &blocks, kind, used, os);
            if ways.is_empty() {
                continue;
            }
            let needed = needed(f, &uses, &blocks);
            let ways = at_most(ways, &uses, &needed, &blocks);
            if ways.is_empty() {
                continue;
            }
            if let Some((r, inside)) = best(f, &uses, &needed, &mut blocks, ways) {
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

/// What naming a place in memory where `u` does costs more than a register would.
fn saved_by(u: &Use, blocks: &Blocks) -> u64 {
    2 * u.times * blocks.often[u.block]
}

/// A register a place's value may be kept in: the most that can save, where it's free, less what having the register costs; its place
/// among those to choose from; the register; what having it costs.
type Way = (u64, usize, u8, u64);

/// The registers the value of a place these `uses` are of may be kept in, those that can save most first.
fn ways(f: &Func, uses: &[Use], blocks: &Blocks, kind: Kind, used: u32, os: Os) -> Vec<Way> {
    let (registers, allowed) = if kind.float { (float_preference(os), float_allocatable(f)) } else { (preference(os), ALLOCATABLE) };
    let most = |(at, r): (usize, &u8)| {
        // (one the function has to give back as it was: written and read once each time it's called)
        let price = if callee_saved(os) & bit(*r) != 0 && used & bit(*r) == 0 { 6 * blocks.often[f.order[0]] } else { 0 };
        let most: u64 = uses.iter().filter(|u| !u.only_there && blocks.taken[u.block] & bit(*r) == 0).map(|u| saved_by(u, blocks)).sum();
        (most > price).then(|| (most - price, at, *r, price))
    };
    let mut ways: Vec<Way> = registers.iter().filter(|r| allowed & bit(**r) != 0).enumerate().filter_map(most).collect();
    ways.sort_by_key(|(most, at, ..)| (std::cmp::Reverse(*most), *at));
    ways
}

/// `ways`, each with less it can save at most: a block that starts with the value needed is come to with a read from each block the
/// register isn't free in. That's seen at the few blocks that name the place, where what's saved by each way exactly takes going
/// through all those the value is there in; most can't be the best one by this.
fn at_most(ways: Vec<Way>, uses: &[Use], needed: &[bool], blocks: &Blocks) -> Vec<Way> {
    let most = |(_, at, r, price): Way| {
        let taken = |b: B| blocks.taken[b] & bit(r) != 0;
        let saved = |u: &Use| {
            let reads = |from: &&B| **from != u.block && taken(**from);
            let mut cost: u64 = if needed[u.block] { blocks.from[u.block].iter().filter(reads).map(|from| 2 * blocks.way(*from, u.block)).sum() } else { 0 };
            // (and one that's written there is written back on each way to one that needs it, and the register isn't free in)
            if u.writes {
                let writes = |to: &&B| **to != u.block && needed[**to] && taken(**to);
                cost += blocks.to[u.block].iter().filter(writes).map(|to| 2 * blocks.way(u.block, *to)).sum::<u64>();
            }
            saved_by(u, blocks).saturating_sub(cost)
        };
        let most: u64 = uses.iter().filter(|u| !u.only_there && !taken(u.block)).map(saved).sum();
        (most > price).then(|| (most - price, at, r, price))
    };
    let mut ways: Vec<Way> = ways.into_iter().filter_map(most).collect();
    ways.sort_by_key(|(most, at, ..)| (std::cmp::Reverse(*most), *at));
    ways
}

/// The register of `ways` to keep a place's value in, and the blocks it's kept in through, where that saves most.
fn best(f: &Func, uses: &[Use], needed: &[bool], blocks: &mut Blocks, ways: Vec<Way>) -> Option<(u8, Vec<bool>)> {
    let around = Around::of(f, uses, needed, blocks);
    // (the one that can save most is looked at first: most of the others can't save what it does, and need no look. Of two that
    // save the same, it's the one that's preferred)
    let mut best: Option<(u64, usize, u8, usize)> = None;
    // (the stretches looked at: the blocks each started with, what it saves, or at most would, and those left of it, if it was
    // looked at to the end)
    let mut looked: Vec<(Vec<u8>, u64, Option<Vec<u8>>)> = Vec::new();
    for (most, at, r, price) in ways {
        let better = |saved: u64| best.is_none_or(|(than, first, ..)| saved > than || saved == than && at < first);
        if !better(most) {
            continue;
        }
        let inside: Vec<u8> = around.taken.iter().map(|taken| ((taken >> r) as u8 & 1) ^ INSIDE).collect();
        let enough = |saved: u64| saved > price && better(saved - price);
        let i = match looked.iter().rposition(|(other, ..)| *other == inside) {
            Some(i) if looked[i].2.is_some() || !enough(looked[i].1) => i,
            _ => {
                let mut state = inside.clone();
                let (saved, whole) = around.saved(&mut state, enough);
                looked.push((inside, saved, whole.then_some(state)));
                looked.len() - 1
            }
        };
        if looked[i].2.is_some() && enough(looked[i].1) {
            best = Some((looked[i].1 - price, at, r, i));
        }
    }
    best.map(|(_, _, r, i)| {
        let mut inside = vec![false; f.blocks.len()];
        let state = looked[i].2.as_ref().expect("looked at to the end");
        around.blocks.iter().zip(state).for_each(|(b, state)| inside[*b] = state & INSIDE != 0);
        (r, inside)
    })
}

/// What a block is while a stretch is looked at: in it, and one at whose end the register may hold something else than the place
/// does (which one that's gone from it was).
const INSIDE: u8 = 1;
const CHANGED: u8 = 2;

/// The blocks a place's value may be in a register in, and the ways between them: those that start with it needed or name it. Each
/// is known by its place among them, as a big function has thousands that have nothing to do with it.
struct Around {
    blocks: Vec<B>,
    /// the registers each can't have (see `Blocks`)
    taken: Vec<u32>,
    /// those that name the place, and what each saves
    saves: Vec<(u32, u64)>,
    /// what each saves, less the reads on the ways into it from blocks that aren't among these
    alone: Vec<i64>,
    /// what the writes cost on each one's ways to blocks that aren't among these, and need it
    out: Vec<i64>,
    /// those that write it
    writes: Vec<u32>,
    /// the ways between them to those that start with it needed, with what a read or a write on it costs, in the order of the blocks
    /// they're from: those of block `i` are from `to_at[i]` up to `to_at[i + 1]`
    ways: Vec<(u32, u32, i64)>,
    to_at: Vec<u32>,
    /// the same in the order of those they go to, each by its place in `ways`
    into: Vec<u32>,
    from_at: Vec<u32>,
}

impl Around {
    fn of(f: &Func, uses: &[Use], needed: &[bool], blocks: &mut Blocks) -> Around {
        let n = f.blocks.len();
        // (what each block saves, `THERE` for one that names it in a way a register can't stand for)
        const THERE: u64 = u64::MAX;
        let mut saves = vec![0u64; n];
        for u in uses {
            saves[u.block] = if u.only_there { THERE } else { saved_by(u, blocks) };
        }
        let mut place = std::mem::take(&mut blocks.place);
        place.resize(n, NOT_THERE);
        let mut all: Vec<B> = Vec::with_capacity(f.order.len());
        for &b in &f.order {
            if (needed[b] || saves[b] != 0) && saves[b] != THERE {
                place[b] = all.len() as u32;
                all.push(b);
            }
        }
        let mut around = Around {
            taken: all.iter().map(|b| blocks.taken[*b]).collect(),
            saves: Vec::with_capacity(uses.len()),
            alone: Vec::with_capacity(all.len()),
            out: Vec::with_capacity(all.len()),
            writes: uses.iter().filter(|u| u.writes && !u.only_there).map(|u| place[u.block]).collect(),
            ways: Vec::with_capacity(2 * all.len()),
            to_at: Vec::with_capacity(all.len() + 1),
            into: Vec::new(),
            from_at: vec![0; all.len() + 1],
            blocks: all,
        };
        let twice = |a: B, b: B| 2 * blocks.way(a, b) as i64;
        for (i, &b) in around.blocks.iter().enumerate() {
            let mut alone = saves[b] as i64;
            if alone != 0 {
                around.saves.push((i as u32, saves[b]));
            }
            if needed[b] {
                alone -= blocks.from[b].iter().filter(|from| **from != b && place[**from] == NOT_THERE).map(|from| twice(*from, b)).sum::<i64>();
            }
            around.alone.push(alone);
            around.to_at.push(around.ways.len() as u32);
            let mut out = 0;
            for &to in blocks.to[b].iter().filter(|to| **to != b && needed[**to]) {
                match place[to] {
                    NOT_THERE => out += twice(b, to),
                    there => {
                        around.ways.push((i as u32, there, twice(b, to)));
                        around.from_at[there as usize] += 1;
                    }
                }
            }
            around.out.push(out);
        }
        around.to_at.push(around.ways.len() as u32);
        // (each one's place in `into`: after those of the blocks before it, filled from its end)
        let mut so_far = 0;
        for at in &mut around.from_at {
            so_far += *at;
            *at = so_far;
        }
        around.into = vec![0; around.ways.len()];
        for (i, (_, to, _)) in around.ways.iter().enumerate() {
            let at = &mut around.from_at[*to as usize];
            *at -= 1;
            around.into[*at as usize] = i as u32;
        }
        around.blocks.iter().for_each(|b| place[*b] = NOT_THERE);
        blocks.place = place;
        around
    }

    /// The ways from block `i` to others, and into it.
    fn to(&self, i: u32) -> &[(u32, u32, i64)] {
        &self.ways[self.to_at[i as usize] as usize..self.to_at[i as usize + 1] as usize]
    }

    fn from(&self, i: u32) -> impl Iterator<Item = &(u32, u32, i64)> {
        self.into[self.from_at[i as usize] as usize..self.from_at[i as usize + 1] as usize].iter().map(|way| &self.ways[*way as usize])
    }

    /// What the stretch of those that are `INSIDE` in `state` saves, less what getting there and back costs, once the blocks that
    /// cost more than they save are taken out of it, from its ends inwards: what each saves, with the ways between it and the
    /// others that then need nothing, against those that do: a read on each way in, and a write on each way out on which what's in
    /// the register is needed and may have changed. (Only what the ways to one that goes come to is changed in what its neighbours
    /// save: an interpreter's loop has hundreds of ways out of one block, and back into one.) That ends, with the most it can come
    /// to and `false`, as soon as what the blocks left save in all isn't `enough`.
    fn saved(&self, state: &mut [u8], enough: impl Fn(u64) -> bool) -> (u64, bool) {
        let mut most: u64 = self.saves.iter().filter(|(i, _)| state[*i as usize] & INSIDE != 0).map(|(_, saves)| saves).sum();
        if !enough(most) {
            return (most, false);
        }
        // (those that write the value, and those come to from them. One of them that doesn't start with the value needed writes it)
        let mut todo: Vec<u32> = Vec::with_capacity(state.len());
        for i in &self.writes {
            if state[*i as usize] == INSIDE {
                state[*i as usize] = INSIDE | CHANGED;
                todo.push(*i);
            }
        }
        while let Some(i) = todo.pop() {
            for &(_, to, _) in self.to(i) {
                let to_state = &mut state[to as usize];
                if *to_state == INSIDE {
                    *to_state = INSIDE | CHANGED;
                    todo.push(to);
                }
            }
        }
        // (what a way costs, or saves, the block it goes to, by what the one it's from is; and the one it's from, by both: no jump
        // for each, that would go this way as often as that)
        const TO: [i64; 4] = [-1, 0, 0, 1];
        const FROM: [[i64; 2]; 4] = [[0, 1], [0, 1], [-1, 1], [-1, 1]];
        let mut left = self.alone.clone();
        for &(from, to, cost) in &self.ways {
            let (is, other) = (state[from as usize] & 3, state[to as usize] & INSIDE);
            left[to as usize] += TO[usize::from(is)] * cost;
            left[from as usize] += FROM[usize::from(is)][usize::from(other)] * cost;
        }
        for (i, ((left, out), is)) in left.iter_mut().zip(&self.out).zip(&*state).enumerate() {
            *left -= if is & CHANGED != 0 { *out } else { 0 };
            if *left <= 0 && is & INSIDE != 0 {
                todo.push(i as u32);
            }
        }
        for i in &todo {
            state[*i as usize] &= !INSIDE;
        }
        // (what it saves in all once those are out of it)
        let saves = |state: &[u8]| -> u64 { self.saves.iter().filter(|(i, _)| state[*i as usize] & INSIDE != 0).map(|(_, saves)| saves).sum() };
        most = saves(state);
        if !enough(most) {
            return (most, false);
        }
        // (then those beside one that went)
        let mut less = |i: u32, by: i64, state: &mut [u8], todo: &mut Vec<u32>| {
            let left = &mut left[i as usize];
            *left -= by;
            if *left <= 0 && state[i as usize] & INSIDE != 0 {
                state[i as usize] &= !INSIDE;
                todo.push(i);
            }
        };
        let mut gone = 0;
        while let Some(i) = todo.pop() {
            gone += 1;
            if gone % 64 == 0 {
                most = saves(state);
                if !enough(most) {
                    return (most, false);
                }
            }
            let twice = if state[i as usize] & CHANGED != 0 { 2 } else { 1 };
            for &(_, to, cost) in self.to(i) {
                less(to, cost * twice, state, &mut todo);
            }
            for &(from, _, cost) in self.from(i) {
                less(from, if state[from as usize] & CHANGED != 0 { 2 * cost } else { cost }, state, &mut todo);
            }
        }
        most = saves(state);
        if !enough(most) {
            return (most, false);
        }
        const WAY: [[i64; 2]; 4] = [[0, 1], [0, 0], [0, 1], [1, 0]];
        let ways: i64 = self.ways.iter().map(|&(from, to, cost)| WAY[usize::from(state[from as usize] & 3)][usize::from(state[to as usize] & INSIDE)] * cost).sum();
        let out: i64 = self.out.iter().zip(&*state).map(|(out, is)| if *is & 3 == INSIDE | CHANGED { *out } else { 0 }).sum();
        (most.saturating_sub((ways + out) as u64), true)
    }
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
