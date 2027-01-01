//! A value read from memory that's in a register already on some ways to a place, but not on all of them: there it's read at
//! the end of the way, and what comes after reads no memory.
//!
//! ```c
//! Block *a = list; if (a) list = a->next; else a = more();   // the usual way knows what's in `list` now, the other doesn't
//! ...
//! Block *b = list;                                           // (read again, and waited for: it was written just before)
//! ```
//!
//! A way without it reads it once, as it did before, only sooner; the others not at all. That's so where it's read whatever
//! happens after the ways have met. Where a test comes first it's read sooner only if it can be read at any time (a variable of
//! the program's, or in the frame) and that way is hardly ever taken.

use super::*;

/// Register `value` holds what's read from `addr`.
#[derive(Clone)]
struct Held {
    addr: Addr,
    size: u8,
    signed: bool,
    value: V,
}

/// How many are known at a time, the latest.
const KNOWN: usize = 24;
/// How far from where the ways meet it's looked whether a value is read, in blocks and in instructions.
const BLOCKS: usize = 6;
const AHEAD: usize = 32;

/// What tells places in memory apart.
struct Places {
    escaping: NumberSet,
    /// the registers written once that hold a variable's address, or that of a place in the frame
    fixed: ByNumber<Addr>,
}

impl Places {
    /// `addr`, by the variable's name if it's known to be one.
    fn named<'a>(&'a self, addr: &'a Addr) -> (&'a Base, i64, bool) {
        if let Addr { base: Base::Reg(v), index: None, disp } = addr
            && let Some(of) = self.fixed.get(v)
        {
            return (&of.base, of.disp + disp, true);
        }
        (&addr.base, addr.disp, addr.index.is_none() && !matches!(addr.base, Base::Reg(_)))
    }

    /// Whether it can be read at any time.
    fn always(&self, addr: &Addr) -> bool {
        let (base, _, whole) = self.named(addr);
        whole && matches!(base, Base::Symbol(_) | Base::Slot(_))
    }

    /// Whether the two may have a byte in common.
    fn meet(&self, a: &Addr, size: i64, b: &Addr, other: i64) -> bool {
        let ((x, at, one), (y, to, two)) = (self.named(a), self.named(b));
        match (x, y) {
            (x, y) if x == y => (one && two || a.base == b.base && a.index == b.index).then(|| at < to + other && to < at + size).unwrap_or(true),
            (Base::Slot(_), Base::Slot(_)) | (Base::Symbol(_), Base::Symbol(_)) | (Base::Slot(_), Base::Symbol(_)) | (Base::Symbol(_), Base::Slot(_)) => false,
            (Base::Slot(slot), _) | (_, Base::Slot(slot)) => self.escaping.contains(slot),
            _ => true,
        }
    }

    /// Whether what's at `addr` may be something else after `ins`.
    fn changes(&self, ins: &Ins, addr: &Addr, size: u8) -> bool {
        let to = |to: &Addr, bytes: i64| self.meet(addr, i64::from(size), to, bytes);
        match ins {
            Ins::Store { addr, size, .. } | Ins::MemBin { addr, size, .. } => to(addr, i64::from(*size)),
            Ins::FStore { addr, single, .. } => to(addr, if *single { 4 } else { 8 }),
            Ins::PairStore { addr, .. } | Ins::Move16 { to: addr, .. } => to(addr, 16),
            ins if ins.math() => false,
            Ins::Vector(_) | Ins::Wide(_) => true,
            ins => ins.stores() && !matches!(&addr.base, Base::Slot(slot) if !self.escaping.contains(slot)),
        }
    }
}

fn same(a: &Held, addr: &Addr, size: u8, signed: bool, wide: bool, f: &Func) -> bool {
    a.size == size && a.signed == signed && a.addr == *addr && f.wide[a.value] == wide
}

/// What an instruction reads from memory whole into a register, as `Held`.
fn read(f: &Func, ins: &Ins) -> Option<Held> {
    let Ins::Load { dst, addr, size, signed } = ins else { return None };
    // (a byte is most often only compared, where it is: that needs no register, and nothing waits for it)
    if *size == 1 {
        return None;
    }
    // (bytes that fill the register are the same signed or not)
    Some(Held { addr: addr.clone(), size: *size, signed: *signed || *size == if f.wide[*dst] { 8 } else { 4 }, value: *dst })
}

/// What's known after `ins`, before which it was `known`.
fn after(f: &Func, places: &Places, known: &mut Vec<Held>, ins: &Ins) {
    let defs = ins.defs();
    known.retain(|k| !defs.contains(&k.value) && !made_of(&k.addr, &defs) && !places.changes(ins, &k.addr, k.size));
    let new = match ins {
        Ins::Store { addr, src: Op::R(src), size } if *size == if f.wide[*src] { 8 } else { 4 } => Some(Held { addr: addr.clone(), size: *size, signed: true, value: *src }),
        _ => read(f, ins).filter(|new| !made_of(&new.addr, &defs)),
    };
    if let Some(new) = new {
        known.retain(|k| !(k.addr == new.addr && k.size == new.size && k.signed == new.signed));
        if known.len() >= KNOWN {
            known.remove(0);
        }
        known.push(new);
    }
}

fn made_of(addr: &Addr, defs: &Few) -> bool {
    let mut of = Few::new();
    addr.uses(&mut of);
    defs.iter().any(|d| of.contains(d))
}

/// Whether what `k` is, is read after the start of block `from` before it's changed: how often (by the blocks' weights), and
/// whether always.
fn wanted(f: &Func, places: &Places, into: &[Vec<B>], from: B, k: &Held, wide: bool) -> (u64, bool) {
    let (mut how_often, mut always, mut ahead, mut blocks) = (0, false, AHEAD, 0);
    let mut todo = vec![(from, true)];
    'blocks: while let Some((b, mut sure)) = todo.pop() {
        blocks += 1;
        for ins in &f.blocks[b].ins {
            if ahead == 0 {
                return (how_often, always);
            }
            ahead -= 1;
            if let Ins::Load { dst, .. } = ins
                && f.wide[*dst] == wide
                && read(f, ins).is_some_and(|r| r.addr == k.addr && r.size == k.size && r.signed == k.signed)
            {
                how_often += f.blocks[b].weight as u64;
                always |= sure;
                continue 'blocks;
            }
            // (a check may end the program before it's read)
            sure &= ins.pure() || ins.reads_only() || matches!(ins, Ins::Store { .. } | Ins::FStore { .. });
            if made_of(&k.addr, &ins.defs()) || places.changes(ins, &k.addr, k.size) {
                continue 'blocks;
            }
        }
        let on = f.blocks[b].term.targets();
        let one = on.len() == 1;
        for to in on {
            if into[to].len() == 1 && blocks + todo.len() < BLOCKS && to != from {
                todo.push((to, sure && one));
            }
        }
    }
    (how_often, always)
}

/// See above. Whether there was any.
pub(super) fn known_on_most(f: &mut Func) -> bool {
    if f.order.len() < 3 || f.order.iter().all(|b| f.blocks[*b].ins.iter().all(|ins| !matches!(ins, Ins::Load { .. }))) {
        return false;
    }
    let mut into: Vec<Vec<B>> = vec![Vec::new(); f.blocks.len()];
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into[to].push(b);
        }
    }
    let order = reverse_postorder(f);
    let counted = counts(f);
    let (_, writes) = &*counted;
    let mut fixed: ByNumber<Addr> = Default::default();
    for ins in order.iter().flat_map(|b| &f.blocks[*b].ins) {
        let (dst, addr) = match ins {
            Ins::Lea { dst, addr: addr @ Addr { base: Base::Symbol(_) | Base::Slot(_), index: None, .. } } => (dst, addr.clone()),
            Ins::Lea { dst, addr: Addr { base: Base::Reg(of), index: None, disp } } | Ins::Bin { op: BinOp::Add, wide: true, dst, a: of, b: Op::I(disp) } => match fixed.get(of) {
                Some(of) => (dst, Addr { disp: of.disp + disp, ..of.clone() }),
                None => continue,
            },
            _ => continue,
        };
        if writes[*dst] == 1 {
            fixed.insert(*dst, addr);
        }
    }
    let places = Places { escaping: escaping_places(f), fixed };
    let mut at_end: Vec<Option<Vec<Held>>> = vec![None; f.blocks.len()];
    let mut any = false;
    for (n, b) in order.into_iter().enumerate() {
        let mut known: Vec<Held> = match into[b][..] {
            [only] if n > 0 => at_end[only].clone().unwrap_or_default(),
            ref ways if n > 0 && ways.len() > 1 && ways.iter().all(|p| at_end[*p].is_some()) => met(f, &places, &into, &mut at_end, b, &mut any),
            _ => Vec::new(),
        };
        for i in 0..f.blocks[b].ins.len() {
            if let Ins::Load { dst, addr, size, signed } = &f.blocks[b].ins[i] {
                let wide = f.wide[*dst];
                let signed = *signed || *size == if wide { 8 } else { 4 };
                if let Some(k) = known.iter().find(|k| same(k, addr, *size, signed, wide, f))
                    && k.value != *dst
                {
                    f.blocks[b].ins[i] = Ins::Mov { dst: *dst, src: Op::R(k.value) };
                }
            }
            after(f, &places, &mut known, &f.blocks[b].ins[i]);
        }
        at_end[b] = Some(known);
    }
    any
}

/// What's known where the ways into block `b` meet, with what only some of them know if that's of use.
fn met(f: &mut Func, places: &Places, into: &[Vec<B>], at_end: &mut [Option<Vec<Held>>], b: B, any: &mut bool) -> Vec<Held> {
    let ways = &into[b];
    let mut all: Vec<Held> = Vec::new();
    let mut looked: Vec<Held> = Vec::new();
    for &p in ways {
        for k in at_end[p].clone().unwrap_or_default() {
            let wide = f.wide[k.value];
            if looked.iter().any(|l| same(l, &k.addr, k.size, k.signed, wide, f)) {
                continue;
            }
            looked.push(k.clone());
            let has: Vec<Option<V>> = ways.iter().map(|w| at_end[*w].as_ref().and_then(|known| known.iter().find(|o| same(o, &k.addr, k.size, k.signed, wide, f)).map(|o| o.value))).collect();
            if has.iter().all(|v| *v == Some(k.value)) {
                all.push(k);
                continue;
            }
            if looked.len() > KNOWN * 2 {
                break;
            }
            // (a way without it is one that goes nowhere else)
            let without: Vec<B> = ways.iter().zip(&has).filter(|(_, v)| v.is_none()).map(|(w, _)| *w).collect();
            if without.iter().any(|w| !matches!(f.blocks[*w].term, Term::Jmp(_))) {
                continue;
            }
            let (how_often, always) = wanted(f, places, into, b, &k, wide);
            let sooner = without.iter().map(|w| if rare(&f.blocks[*w]) { 0 } else { f.blocks[*w].weight as u64 }).sum::<u64>();
            if how_often == 0 || !always && !(places.always(&k.addr) && how_often >= 2 * sooner) {
                continue;
            }
            let value = f.fresh(wide, false);
            for (w, v) in ways.iter().zip(&has) {
                f.blocks[*w].ins.push(match v {
                    Some(v) => Ins::Mov { dst: value, src: Op::R(*v) },
                    None => Ins::Load { dst: value, addr: k.addr.clone(), size: k.size, signed: k.signed },
                });
            }
            *any = true;
            all.push(Held { value, ..k });
        }
    }
    all
}
