//! A variable whose address is only lent to calls lives in a register.
//!
//! C gives a second result back through a pointer: `p += get(p, &t);`. `t` has an address, so it has a place in the frame, and
//! each read of it read memory, also where no call was near; and as a pointer to it had been given away, any write through another
//! pointer (`kinds[i] = t`) might have changed it. But `get` only reads and writes through what it's given (see
//! `unkept_params`): once it's back, nothing knows where `t` is. So `t` is in a register, and its place in the frame holds it
//! while such a call runs: written before it, if the register was given a value since the last one, and read again after it.
//!
//! ```text
//!     lea rdx, [rsp+32]                       lea rdx, [rsp+32]
//!     call get                                mov dword ptr [rsp+32], edi
//!     ...                                     call get
//!     mov ecx, dword ptr [rsp+32]             mov edi, dword ptr [rsp+32]
//!     mov dword ptr [rsi+rbx*4], ecx          ...
//!     mov ecx, dword ptr [rsp+32]             mov dword ptr [rsi+rbx*4], edi
//!     add r12, rcx                            add r12, rdi
//! ```
//!
//! Only where that's fewer reads and writes of memory, counted by how often each is run; and not for the shorter code, which the
//! writing and reading around the calls would make longer.
use super::*;

/// What a place in the frame is used for.
#[derive(Default)]
struct Use {
    /// how it's read and written: its bytes, and whether as a float; None if not always the same way
    how: Option<(u8, bool)>,
    /// whether a read makes it longer with its sign, if it's of 1 or 2 bytes
    signed: Option<bool>,
    /// how often it's read and written, and how often it's lent
    named: u64,
    lent: u64,
    /// it can't be in a register
    never: bool,
}

/// See above. Returns whether any variable is in a register now.
pub(super) fn lent(f: &mut Func) -> bool {
    let is_place = |ins: &Ins| matches!(ins, Ins::Lea { addr: Addr { base: Base::Slot(_), index: None, disp: 0 }, .. });
    if !some(f, is_place) || !some(f, |ins| matches!(ins, Ins::Call { .. })) {
        return false;
    }
    // (whether a call keeps what it's given there no longer than it runs, nor gives it back to who reads it)
    let lends = |symbol: &str, at: usize, statement: bool| f.lends.get(symbol).and_then(|how| how.get(at)).is_some_and(|how| *how == 0 || *how == 1 && statement);
    let counted = counts(f);
    let (_, writes) = &*counted;
    // (the registers that hold a place's address, and nothing else)
    let mut holds: ByNumber<usize> = Default::default();
    loop {
        let before = holds.len();
        for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
            let of = match ins {
                Ins::Lea { dst, addr: Addr { base: Base::Slot(slot), index: None, disp: 0 } } => Some((*dst, *slot)),
                Ins::Mov { dst, src: Op::R(src) } => holds.get(src).map(|slot| (*dst, *slot)),
                _ => None,
            };
            if let Some((v, slot)) = of.filter(|(v, _)| writes[*v] == 1) {
                holds.entry(v).or_insert(slot);
            }
        }
        if holds.len() == before {
            break;
        }
    }
    let mut uses: ByNumber<Use> = Default::default();
    fn seen(uses: &mut ByNumber<Use>, slot: usize, how: (u8, bool), signed: Option<bool>, weight: u64) {
        let u = uses.entry(slot).or_default();
        u.never |= u.how.is_some_and(|h| h != how) || signed.is_some() && u.signed.is_some() && u.signed != signed;
        u.how = Some(how);
        u.signed = u.signed.or(signed);
        u.named += weight;
    }
    for &b in &f.order {
        let weight = f.blocks[b].weight;
        for ins in &f.blocks[b].ins {
            match ins {
                // (made, or moved to another that holds it)
                Ins::Lea { dst, addr: Addr { base: Base::Slot(slot), index: None, disp: 0 } } if holds.contains_key(dst) => _ = uses.entry(*slot).or_default(),
                Ins::Mov { dst, src: Op::R(src) } if holds.contains_key(dst) && holds.contains_key(src) => {}
                Ins::Load { addr: Addr { base: Base::Slot(slot), index: None, disp: 0 }, size, signed, dst } if *size < 8 || f.wide[*dst] => {
                    seen(&mut uses, *slot, (*size, false), (*size < 4).then_some(*signed), weight);
                }
                Ins::Store { addr: Addr { base: Base::Slot(slot), index: None, disp: 0 }, size, src } => {
                    // (a place's own address in a place: it's known to more than calls)
                    if let Op::R(v) = src
                        && let Some(of) = holds.get(v)
                    {
                        uses.entry(*of).or_default().never = true;
                    }
                    if matches!(src, Op::R(v) if *size == 8 && !f.wide[*v]) {
                        uses.entry(*slot).or_default().never = true;
                    }
                    seen(&mut uses, *slot, (*size, false), None, weight);
                }
                Ins::FLoad { addr: Addr { base: Base::Slot(slot), index: None, disp: 0 }, single: false, .. } | Ins::FStore { addr: Addr { base: Base::Slot(slot), index: None, disp: 0 }, single: false, .. } => {
                    seen(&mut uses, *slot, (8, true), None, weight);
                }
                Ins::Call { symbol, args, kept, ret, .. } => {
                    for (slot, ..) in kept.iter().flatten() {
                        uses.entry(*slot).or_default().never = true;
                    }
                    for (i, (arg, _)) in args.iter().enumerate() {
                        if let Op::R(v) = arg
                            && let Some(slot) = holds.get(v)
                        {
                            let u = uses.entry(*slot).or_default();
                            u.lent += weight;
                            u.never |= !lends(symbol, i, ret.is_none());
                        }
                    }
                }
                other => {
                    for v in other.uses() {
                        if let Some(slot) = holds.get(&v) {
                            uses.entry(*slot).or_default().never = true;
                        }
                    }
                    for addr in other.addrs() {
                        if let Base::Slot(slot) = addr.base {
                            uses.entry(slot).or_default().never = true;
                        }
                    }
                    if let Ins::Utf8 { slot, .. } = other {
                        uses.entry(*slot).or_default().never = true;
                    }
                    if matches!(other, Ins::Vector(_) | Ins::Wide(_)) {
                        return false;
                    }
                }
            }
        }
        for v in f.blocks[b].term.uses() {
            if let Some(slot) = holds.get(&v) {
                uses.entry(*slot).or_default().never = true;
            }
        }
        if let Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } = &f.blocks[b].term
            && let Base::Slot(slot) = addr.base
        {
            uses.entry(slot).or_default().never = true;
        }
    }
    // (lent at all, always the same bytes of it named here, whatever else there is that only the calls know of, and named more than
    // it's lent)
    let mut chosen: Vec<(usize, u8, bool, bool)> = uses
        .iter()
        .filter(|(_, u)| !u.never && u.lent > 0 && u.named > u.lent && u.how.is_some())
        .map(|(slot, u)| (*slot, u.how.unwrap().0, u.how.unwrap().1, u.signed.unwrap_or(false)))
        .collect();
    if chosen.is_empty() {
        return false;
    }
    chosen.sort_unstable();
    let mut held: ByNumber<(V, u8, bool, bool)> = Default::default();
    for (slot, size, float, signed) in chosen {
        let v = if float { f.fresh_float(false) } else { f.fresh(size == 8, false) };
        held.insert(slot, (v, size, float, signed));
    }
    // where each may have been given a value the frame hasn't got: at the start of each block
    let gives = |ins: &Ins| match ins {
        Ins::Store { addr: Addr { base: Base::Slot(slot), .. }, .. } | Ins::FStore { addr: Addr { base: Base::Slot(slot), .. }, .. } => held.contains_key(slot).then_some(*slot),
        _ => None,
    };
    let lent_to = |ins: &Ins| -> Vec<usize> {
        let Ins::Call { args, .. } = ins else { return Vec::new() };
        let mut all: Vec<usize> = args.iter().filter_map(|(arg, _)| if let Op::R(v) = arg { holds.get(v) } else { None }).copied().filter(|slot| held.contains_key(slot)).collect();
        all.sort_unstable();
        all.dedup();
        all
    };
    // (a bit for each of them)
    let slots: Vec<usize> = held.keys().copied().collect();
    let nth: ByNumber<usize> = slots.iter().enumerate().map(|(k, slot)| (*slot, k)).collect();
    let words = slots.len().div_ceil(64).max(1);
    // (and what each block does with each last: gives it a value, or lends it)
    let (mut gave, mut lent_last) = (vec![0u64; words * f.blocks.len()], vec![0u64; words * f.blocks.len()]);
    for &b in &f.order {
        let (gave, lent_last) = (&mut gave[b * words..][..words], &mut lent_last[b * words..][..words]);
        for ins in &f.blocks[b].ins {
            if let Some(slot) = gives(ins) {
                put(gave, nth[&slot]);
                take(lent_last, nth[&slot]);
            }
            for slot in lent_to(ins) {
                take(gave, nth[&slot]);
                put(lent_last, nth[&slot]);
            }
        }
    }
    let mut given = vec![0u64; words * f.blocks.len()];
    let mut todo: Vec<B> = f.order.iter().rev().copied().collect();
    let mut waits = vec![true; f.blocks.len()];
    while let Some(b) = todo.pop() {
        waits[b] = false;
        for to in f.blocks[b].term.targets() {
            let mut more = false;
            for w in 0..words {
                let now = given[b * words + w] & !lent_last[b * words + w] | gave[b * words + w];
                more |= now & !given[to * words + w] != 0;
                given[to * words + w] |= now;
            }
            if more && !std::mem::replace(&mut waits[to], true) {
                todo.push(to);
            }
        }
    }
    for b in f.order.clone() {
        let mut now: NumberSet = ones(&given[b * words..][..words]).map(|k| slots[k]).collect();
        let old = std::mem::take(&mut f.blocks[b].ins);
        let mut new = Vec::with_capacity(old.len() + 4);
        for ins in old {
            let lent = lent_to(&ins);
            if let Some(slot) = gives(&ins) {
                now.insert(slot);
            }
            let place = |addr: &Addr| match addr.base {
                Base::Slot(slot) => held.get(&slot).copied(),
                _ => None,
            };
            if !lent.is_empty() {
                for slot in &lent {
                    let (v, size, float, _) = held[slot];
                    if now.remove(slot) {
                        new.push(if float { Ins::FStore { addr: Addr::slot(*slot), src: v, single: false } } else { Ins::Store { addr: Addr::slot(*slot), src: Op::R(v), size } });
                    }
                }
                new.push(ins);
                for slot in &lent {
                    let (v, size, float, signed) = held[slot];
                    new.push(if float { Ins::FLoad { dst: v, addr: Addr::slot(*slot), single: false } } else { Ins::Load { dst: v, addr: Addr::slot(*slot), size, signed: signed || size >= 4 } });
                }
                continue;
            }
            let named = match &ins {
                Ins::Load { addr, .. } | Ins::Store { addr, .. } | Ins::FLoad { addr, .. } | Ins::FStore { addr, .. } => place(addr),
                _ => None,
            };
            let Some((v, _, _, signed)) = named else {
                new.push(ins);
                continue;
            };
            new.push(match ins {
                Ins::Load { dst, size: 1 | 2 | 4, signed: true, .. } if f.wide[dst] => Ins::Ext { dst, src: v },
                Ins::Load { dst, size: size @ (1 | 2 | 4), .. } if f.wide[dst] => Ins::Range { dst, src: v, len: 1 << (8 * size), at: Name::default(), checked: false },
                Ins::Load { dst, .. } => Ins::Mov { dst, src: Op::R(v) },
                Ins::Store { src: Op::R(src), size: size @ (1 | 2), .. } => Ins::Narrow { signed, size, dst: v, src },
                Ins::Store { src: Op::I(c), size: size @ (1 | 2), .. } => Ins::Mov {
                    dst: v,
                    src: Op::I(match (signed, size) {
                        (true, 1) => i64::from(c as i8),
                        (false, 1) => c & 255,
                        (true, _) => i64::from(c as i16),
                        (false, _) => c & 65535,
                    }),
                },
                Ins::Store { src, .. } => Ins::Mov { dst: v, src },
                Ins::FLoad { dst, .. } => Ins::FMov { dst, src: v },
                Ins::FStore { src, .. } => Ins::FMov { dst: v, src },
                other => other,
            });
        }
        f.blocks[b].ins = new;
    }
    true
}
