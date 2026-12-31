//! A list, a map or a queue that a function made itself, and that nothing else can see yet, lives in registers
//! through a loop: its count, its room and where its values are, read before the loop, written back on the ways out
//! of it. Only what a loop hardly ever calls with it, a full one's growing, sees it before: what's changed is
//! written before that call, and everything is read again after it.
//!
//! Nothing else can read or change such a field: the place's address is only in registers this function knows (it
//! was never put in memory, given to a function that may keep it, or returned, on any way to the loop), and no
//! other address leads to a new place.

use super::*;

/// The blocks of a loop, and those outside it that lead to its head.
pub(super) struct Loop {
    pub body: NumberSet,
    pub outside: Vec<B>,
}

pub(super) fn preds(f: &Func) -> ByNumber<Vec<B>> {
    let mut preds: ByNumber<Vec<B>> = Default::default();
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            preds.entry(to).or_default().push(b);
        }
    }
    preds
}

/// The loop that's entered through `head`, if it's one (see `hoist`).
pub(super) fn loop_at(f: &Func, head: B, preds: &ByNumber<Vec<B>>) -> Option<Loop> {
    if !f.order.contains(&head) {
        return None;
    }
    let mut around = NumberSet::from_iter([head]);
    let mut todo = vec![f.order[0]];
    while let Some(b) = todo.pop() {
        if around.insert(b) {
            todo.extend(f.blocks[b].term.targets());
        }
    }
    let before = preds.get(&head);
    let mut body = NumberSet::from_iter([head]);
    let mut todo: Vec<B> = before.into_iter().flatten().copied().filter(|p| !around.contains(p)).collect();
    while let Some(b) = todo.pop() {
        if body.insert(b) {
            todo.extend(preds.get(&b).into_iter().flatten().copied());
        }
    }
    let outside: Vec<B> = before.into_iter().flatten().copied().filter(|p| around.contains(p) && *p != head).collect();
    // (a block in the loop that's reached from outside it some other way: not a loop of its own)
    let entered = body.iter().any(|b| *b != head && preds.get(b).into_iter().flatten().any(|p| !body.contains(p)));
    (!outside.is_empty() && !entered && body.len() + 1 > 1 && !body.contains(&f.order[0])).then_some(Loop { body, outside })
}

/// Whether a call of Surf's function `name` gives the address of a new list, map, set or queue, which nothing else has.
pub(super) fn makes_cell(name: &str) -> bool {
    if name == "__sf_cell_new" {
        return true;
    }
    if !name.ends_with(['w', 'm', 'y', 'e', 'd', 't']) {
        return false;
    }
    crate::frontend::structs::method_parts(name)
        .is_some_and(|(owner, method)| matches!(method, "new" | "with_capacity" | "from" | "copy" | "clone" | "bounded" | "from_bounded" | "to_list") && container(owner))
}

/// Whether Surf's function `name` is a method of a list, a map, a set or a queue: it keeps the address of its own value
/// nowhere (a result that's an address aside).
pub(super) fn keeps_not(name: &str) -> bool {
    crate::frontend::structs::method_parts(name).is_some_and(|(owner, _)| container(owner))
}

fn container(owner: &str) -> bool {
    ["List<", "Map<", "Set<", "__sf_Ring<"].iter().any(|s| owner.starts_with(s)) || crate::frontend::algorithms::counted_queue(owner)
}

/// How a field is read and written: its bytes, and whether it's a float.
type How = (u8, bool);

/// What a loop does with a place's fields: each with its how, whether it's written, and in how many places of the
/// code that aren't rare.
fn fields(f: &Func, body: &NumberSet, names: &NumberSet) -> Option<Vec<(i64, How, bool, usize)>> {
    let mut found: HashMap<i64, (How, bool, usize)> = HashMap::default();
    let mine = |addr: &Addr| matches!(addr.base, Base::Reg(v) if names.contains(&v));
    for &b in body {
        let often = usize::from(!rare(&f.blocks[b]));
        for ins in &f.blocks[b].ins {
            let how = match ins {
                Ins::Params(_) => return None,
                Ins::Load { dst, addr, size, .. } if mine(addr) => ((*size == 4 && !f.wide[*dst]) || (*size == 8 && f.wide[*dst])).then_some((addr, (*size, false), false)),
                Ins::Store { addr, src, size } if mine(addr) => {
                    let whole = match src {
                        // (its own address given to one of its fields: it's no longer in registers only)
                        Op::R(v) => !names.contains(v) && ((*size == 4 && !f.wide[*v]) || (*size == 8 && f.wide[*v])),
                        Op::I(_) => *size == 4 || *size == 8,
                    };
                    whole.then_some((addr, (*size, false), true))
                }
                Ins::FLoad { addr, single: false, .. } if mine(addr) => Some((addr, (8, true), false)),
                Ins::FStore { addr, single: false, .. } if mine(addr) => Some((addr, (8, true), true)),
                Ins::Call { symbol, .. } if hardly_ever(symbol) => continue,
                // (another function, not given it, can't reach it: nothing else has its address)
                Ins::Call { args, .. } if !args.iter().any(|(arg, _)| matches!(arg, Op::R(v) if names.contains(v))) => continue,
                Ins::Call { .. } => return None,
                Ins::Null { .. } | Ins::Mov { .. } => continue,
                ins if ins.any_use(|v| names.contains(&v)) => return None,
                _ => continue,
            };
            let (addr, how, written) = how?;
            if addr.index.is_some() {
                return None;
            }
            let entry = found.entry(addr.disp).or_insert((how, false, 0));
            if entry.0 != how {
                return None;
            }
            entry.1 |= written;
            entry.2 += often;
        }
        if let Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } = &f.blocks[b].term
            && mine(addr)
        {
            return None;
        }
    }
    let mut fields: Vec<(i64, How, bool, usize)> = found.into_iter().map(|(disp, (how, written, times))| (disp, how, written, times)).collect();
    fields.sort();
    // (one that covers some of another's bytes)
    if fields.windows(2).any(|w| w[0].0 + i64::from(w[0].1.0) > w[1].0) {
        return None;
    }
    Some(fields)
}

/// Whether a loop reads and writes the place's fields often enough for its calls: what's in a register through a call
/// is in one the function saves, or is written before the call and read after it, which is what it cost where it was.
fn worth(f: &Func, body: &NumberSet, names: &NumberSet) -> bool {
    let (mut used, mut calls) = (0, 0);
    for &b in body {
        let block = &f.blocks[b];
        if rare(block) || matches!(block.term, Term::Never) {
            continue;
        }
        for ins in &block.ins {
            match ins {
                Ins::Load { addr, .. } | Ins::Store { addr, .. } | Ins::FLoad { addr, .. } | Ins::FStore { addr, .. } if matches!(addr.base, Base::Reg(v) if names.contains(&v)) => used += block.weight,
                Ins::Call { symbol, .. } if !hardly_ever(symbol) => calls += block.weight,
                _ => {}
            }
        }
    }
    // (measured: with six uses for each call the ways through a grid are 2% faster, with fewer the sets, the maps and
    // the keys of any type are only longer)
    used >= calls * 6
}

/// Whether nothing but registers `names` can have the address in them, in what `reaching` runs.
fn unseen(f: &Func, reaching: &NumberSet, names: &NumberSet) -> bool {
    reaching.iter().all(|&b| {
        let block = &f.blocks[b];
        block.ins.iter().all(|ins| match ins {
            Ins::Store { src: Op::R(v), .. } => !names.contains(v),
            Ins::Load { .. } | Ins::FLoad { .. } | Ins::FStore { .. } | Ins::Store { .. } | Ins::Null { .. } | Ins::Move16 { .. } | Ins::MemBin { .. } => true,
            // (a copy of it is one of `names`)
            Ins::Mov { dst, src: Op::R(v) } => !names.contains(v) || names.contains(dst),
            Ins::Call { symbol, args, ret, .. } => {
                // (one holding it fewer keeps it nowhere either)
                let safe = hardly_ever(symbol) || symbol.ends_with("__sf_str_release") || f.keep_not.contains(symbol.as_str()) && ret.is_none_or(|r| !f.wide[r]);
                args.iter().enumerate().all(|(i, (arg, _))| !matches!(arg, Op::R(v) if names.contains(v)) || safe && i == 0)
            }
            ins => !ins.any_use(|v| names.contains(&v)),
        }) && match &block.term {
            // (a test of whether it's null)
            Term::Br { cmp: Cmp::Regs(_, Op::I(_)) | Cmp::Test(..) | Cmp::Left(..) | Cmp::Right(..), .. } => true,
            term => !term.any_use(|v| names.contains(&v)),
        }
    })
}

/// See the top of this file.
pub(super) fn own_fields(f: &mut Func) {
    if f.makers.is_empty() || f.heads.is_empty() {
        return;
    }
    let (cells, named) = made_here(f);
    if cells.is_empty() {
        return;
    }
    if never_null(f, &named) {
        f.clean();
        tidy(f);
    }
    // (the loops around others first: what's in registers through one is so in those inside it)
    for head in f.heads.clone() {
        let head = entered(f, head);
        let mut held: NumberSet = Default::default();
        // (one place at a time, as the blocks change)
        while let Some(cell) = one_held(f, head, &cells, &named, &held) {
            held.insert(cell);
        }
    }
}

/// The tests of whether a new place's address, in registers `named`, is null answered: its maker has written there. Whether
/// there were any (`if xs != null { read its fields }` before a loop).
fn never_null(f: &mut Func, named: &[NumberSet]) -> bool {
    let counted = counts(f);
    let (_, writes) = &*counted;
    let new = |v: &V| writes[*v] == 1 && named.iter().any(|names| names.contains(v));
    let mut any = false;
    for b in f.order.clone() {
        if let Term::Br { cc: cc @ (Cc::E | Cc::Ne), cmp: Cmp::Regs(v, Op::I(0)), yes, no, .. } = f.blocks[b].term
            && new(&v)
        {
            f.blocks[b].term = Term::Jmp(if cc == Cc::Ne { yes } else { no });
            any = true;
        }
    }
    any
}

/// The registers with the address of a place this function made and nothing else can have, all through it: each with
/// which of those places it is. No other address leads to such a place, and it leads to no other.
pub(super) fn alone(f: &Func) -> ByNumber<usize> {
    if f.makers.is_empty() {
        return Default::default();
    }
    let all: NumberSet = f.order.iter().copied().collect();
    let (_, named) = made_here(f);
    named.iter().enumerate().filter(|(_, names)| unseen(f, &all, names)).flat_map(|(i, names)| names.iter().map(move |v| (*v, i))).collect()
}

/// The new places `f` makes, by the register with the address of each, and all those it's copied to.
fn made_here(f: &Func) -> (Vec<V>, Vec<NumberSet>) {
    let counted = counts(f);
    let (_, writes) = &*counted;
    // (each new place's address, with the registers it's copied to)
    let mut copies: Vec<(V, V)> = Vec::new();
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            if let Ins::Mov { dst, src: Op::R(src) } = ins
                && writes[*dst] == 1
                && f.wide[*dst]
            {
                copies.push((*dst, *src));
            }
        }
    }
    let mut cells: Vec<V> = Vec::new();
    for &b in &f.order {
        cells.extend(f.blocks[b].ins.iter().filter_map(|ins| match ins {
            Ins::Call { symbol, ret: Some(ret), .. } if f.makers.contains(symbol.as_str()) && writes[*ret] == 1 => Some(*ret),
            _ => None,
        }));
    }
    let named: Vec<NumberSet> = cells
        .iter()
        .map(|cell| {
            let mut names = NumberSet::from_iter([*cell]);
            loop {
                let had = names.len();
                names.extend(copies.iter().filter(|(_, src)| names.contains(src)).map(|(dst, _)| *dst).collect::<Vec<_>>());
                if names.len() == had {
                    return names;
                }
            }
        })
        .collect();
    (cells, named)
}

/// Where the loop noted with `head` is entered: for the shorter code a loop starts at its test, after its body, but one
/// whose first test is known to hold starts at its body, which the test goes back to.
fn entered(f: &Func, head: B) -> B {
    if !f.small {
        return head;
    }
    let before = preds(f);
    if loop_at(f, head, &before).is_none_or(|l| l.body.len() > 1) {
        return head;
    }
    f.blocks[head].term.targets().into_iter().find(|to| *to != head && loop_at(f, *to, &before).is_some_and(|l| l.body.contains(&head))).unwrap_or(head)
}

/// The fields of one of `cells` in registers through the loop of `head`, but of those in `held`: which one, if any can be.
fn one_held(f: &mut Func, head: B, cells: &[V], named: &[NumberSet], held: &NumberSet) -> Option<V> {
    let before = preds(f);
    let Loop { body, outside } = loop_at(f, head, &before)?;
    // (what may have run before the loop, or in it)
    let mut reaching = body.clone();
    let mut todo = outside.clone();
    while let Some(b) = todo.pop() {
        if reaching.insert(b) {
            todo.extend(before.get(&b).into_iter().flatten().copied());
        }
    }
    for (cell, names) in cells.iter().zip(named) {
        // (made before the loop)
        if held.contains(cell) || body.iter().any(|b| f.blocks[*b].ins.iter().any(|ins| ins.defs().iter().any(|v| v == cell))) {
            continue;
        }
        if !reaching.iter().any(|b| f.blocks[*b].ins.iter().any(|ins| ins.writes(*cell))) {
            continue;
        }
        let Some(fields) = fields(f, &body, names) else { continue };
        if fields.iter().map(|(.., times)| times).sum::<usize>() < 2 || !worth(f, &body, names) || !unseen(f, &reaching, names) {
            continue;
        }
        through(f, head, &body, &outside, *cell, names, &fields);
        return Some(*cell);
    }
    None
}

/// The register that was given the `size` bytes at `disp` of the place whose address is in `names`, on the one way there is
/// from there to a loop come to from `outside`, if nothing on it could change either.
fn read_before(f: &Func, outside: &[B], names: &NumberSet, disp: i64, size: u8) -> Option<V> {
    let [mut b] = outside[..] else { return None };
    let counted = counts(f);
    let (_, writes) = &*counted;
    let before = preds(f);
    for _ in 0..16 {
        for ins in f.blocks[b].ins.iter().rev() {
            match ins {
                Ins::Load { dst, addr: Addr { base: Base::Reg(v), index: None, disp: at }, size: bytes, .. } if names.contains(v) && *at == disp && *bytes == size => return (writes[*dst] == 1).then_some(*dst),
                Ins::Load { .. } | Ins::FLoad { .. } | Ins::Null { .. } | Ins::Range { .. } => {}
                ins if ins.pure() => {}
                _ => return None,
            }
        }
        let Some([only]) = before.get(&b).map(Vec::as_slice) else { return None };
        b = *only;
    }
    None
}

/// `fields` of the place at `cell` in registers through the loop of `head`.
fn through(f: &mut Func, head: B, body: &NumberSet, outside: &[B], cell: V, names: &NumberSet, fields: &[(i64, How, bool, usize)]) {
    let weight = (f.blocks[head].weight / 8).max(1);
    let regs: Vec<(i64, How, bool, V)> = fields.iter().map(|&(disp, how, written, _)| (disp, how, written, if how.1 { f.fresh_float(false) } else { f.fresh(how.0 == 8, false) })).collect();
    let mine = |addr: &Addr| matches!(addr.base, Base::Reg(v) if names.contains(&v));
    let held = |addr: &Addr| if mine(addr) { regs.iter().find(|r| r.0 == addr.disp).map(|r| r.3) } else { None };
    let at = |disp: i64| Addr::at(Base::Reg(cell), disp);
    let write = |&(disp, (size, float), _, r): &(i64, How, bool, V)| if float { Ins::FStore { addr: at(disp), src: r, single: false } } else { Ins::Store { addr: at(disp), src: Op::R(r), size } };
    let read = |&(disp, (size, float), _, r): &(i64, How, bool, V)| if float { Ins::FLoad { dst: r, addr: at(disp), single: false } } else { Ins::Load { dst: r, addr: at(disp), size, signed: true } };
    let writes: Vec<Ins> = regs.iter().filter(|r| r.2).map(write).collect();
    let reads: Vec<Ins> = regs.iter().map(read).collect();
    // (one the loop only reads, and a register has already as the loop is come to: that)
    let first: Vec<Ins> = regs
        .iter()
        .zip(&reads)
        .map(|(&(disp, (size, float), written, r), read)| match (float || written).then_some(None).unwrap_or_else(|| read_before(f, outside, names, disp, size)) {
            Some(v) => Ins::Mov { dst: r, src: Op::R(v) },
            None => read.clone(),
        })
        .collect();
    for &b in body {
        let old = std::mem::take(&mut f.blocks[b].ins);
        let mut new = Vec::with_capacity(old.len());
        for ins in old {
            match &ins {
                Ins::Load { dst, addr, .. } if mine(addr) => new.push(Ins::Mov { dst: *dst, src: Op::R(held(addr).unwrap()) }),
                Ins::Store { addr, src, .. } if mine(addr) => new.push(Ins::Mov { dst: held(addr).unwrap(), src: *src }),
                Ins::FLoad { dst, addr, .. } if mine(addr) => new.push(Ins::FMov { dst: *dst, src: held(addr).unwrap() }),
                Ins::FStore { addr, src, .. } if mine(addr) => new.push(Ins::FMov { dst: held(addr).unwrap(), src: *src }),
                Ins::Call { args, .. } if args.iter().any(|(arg, _)| matches!(arg, Op::R(v) if names.contains(v))) => {
                    new.extend(writes.iter().cloned());
                    new.push(ins);
                    new.extend(reads.iter().cloned());
                }
                _ => new.push(ins),
            }
        }
        f.blocks[b].ins = new;
    }
    // the ways out: what's changed written back, but where the program ends
    let mut exits: Vec<B> = Vec::new();
    for &b in &f.order {
        if body.contains(&b) {
            for to in f.blocks[b].term.targets() {
                let ends = matches!(f.blocks[to].term, Term::Never) && !f.blocks[to].ins.iter().any(|ins| ins.any_use(|v| names.contains(&v)));
                if !body.contains(&to) && !exits.contains(&to) && !ends {
                    exits.push(to);
                }
            }
        }
    }
    for to in exits.into_iter().filter(|_| !writes.is_empty()) {
        let weight = f.blocks[to].weight;
        f.blocks.push(Block { ins: writes.clone(), term: Term::Jmp(to), weight });
        let out = f.blocks.len() - 1;
        for &b in body {
            retarget(&mut f.blocks[b].term, to, out);
        }
        let place = f.order.iter().position(|b| *b == to).unwrap();
        f.order.insert(place, out);
    }
    // the way in: each read first
    f.blocks.push(Block { ins: first, term: Term::Jmp(head), weight });
    let pre = f.blocks.len() - 1;
    let after = match outside[..] {
        [only] if matches!(f.blocks[only].term, Term::Jmp(_)) => Some(only),
        _ => None,
    };
    for &p in outside {
        retarget(&mut f.blocks[p].term, head, pre);
    }
    let place = match after {
        Some(p) => f.order.iter().position(|b| *b == p).unwrap() + 1,
        None => f.order.iter().position(|b| *b == head).unwrap(),
    };
    f.order.insert(place, pre);
}
