//! Places in the frame shared by values that are never there at the same time.
//!
//! A value that gets no register has a place in the frame, and each had one of its own: in a big function hundreds, nearly all of
//! them for a few instructions somewhere. The frame was kilobytes long, and most places too far from `rsp` for a short instruction
//! to name them. Here two values whose times don't overlap have the same place, the ones named most the nearest.
use super::*;

/// No more places than this are looked at (each is a bit for every block, twice).
const MOST: usize = 20_000;

/// The place each of `f`'s is kept in: its own, or that of another it's never needed at the same time as. `uses`: how often each is
/// named; those not `named` aren't there at all.
pub(super) fn shared(f: &Func, named: &[bool], uses: &[i64]) -> Vec<usize> {
    let mut to: Vec<usize> = (0..f.slots.len()).collect();
    // (those of 8 bytes, read and written by name from their start, whose address nothing has)
    let mut fine: Vec<bool> = f.slots.iter().zip(named).map(|(size, named)| *named && *size == 8).collect();
    if fine.iter().filter(|fine| **fine).count() < 2 {
        return to;
    }
    // (the most bytes read of each, and the fewest written)
    let (mut read, mut written) = (vec![0u8; f.slots.len()], vec![8u8; f.slots.len()]);
    fn plain(addr: &Addr) -> Option<usize> {
        if let Addr { base: Base::Slot(s), index: None, disp: 0 } = addr { Some(*s) } else { None }
    }
    let of = |addr: &Addr| if let Base::Slot(s) = addr.base { Some(s) } else { None };
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            match ins {
                Ins::Vector(_) | Ins::Wide(_) => return to,
                Ins::Store { addr, size, .. } if plain(addr).is_some() => {
                    let s = plain(addr).unwrap();
                    written[s] = written[s].min(*size);
                }
                Ins::FStore { addr, single, .. } if plain(addr).is_some() => {
                    let s = plain(addr).unwrap();
                    written[s] = written[s].min(if *single { 4 } else { 8 });
                }
                Ins::Load { addr, size, .. } if plain(addr).is_some() => {
                    let s = plain(addr).unwrap();
                    read[s] = read[s].max(*size);
                }
                Ins::BinMem { addr, wide, .. } | Ins::Set { cmp: Cmp::Right(_, addr), wide, .. } | Ins::Cmov { cmp: Cmp::Right(_, addr), long: wide, .. } if plain(addr).is_some() => {
                    let s = plain(addr).unwrap();
                    read[s] = read[s].max(if *wide { 8 } else { 4 });
                }
                Ins::MemBin { addr, size, .. } | Ins::Set { cmp: Cmp::Left(addr, size, _), .. } | Ins::Cmov { cmp: Cmp::Left(addr, size, _), .. } if plain(addr).is_some() => {
                    let s = plain(addr).unwrap();
                    read[s] = read[s].max(*size);
                }
                Ins::FLoad { addr, .. } | Ins::FBinMem { b: FMem::At(addr), .. } if plain(addr).is_some() => read[plain(addr).unwrap()] = 8,
                Ins::Call { kept, .. } => kept.iter().flatten().for_each(|(s, wide, float)| read[*s] = read[*s].max(if *wide || *float { 8 } else { 4 })),
                Ins::Utf8 { slot, .. } => fine[*slot] = false,
                other => other.addrs().filter_map(of).for_each(|s| fine[s] = false),
            }
        }
        if let Term::Br { cmp: cmp @ (Cmp::Left(addr, ..) | Cmp::Right(_, addr)), wide, .. } = &f.blocks[b].term {
            match plain(addr) {
                Some(s) => read[s] = read[s].max(if let Cmp::Left(_, size, _) = cmp { *size } else if *wide { 8 } else { 4 }),
                None => of(addr).into_iter().for_each(|s| fine[s] = false),
            }
        }
    }
    let mut which: Vec<usize> = (0..f.slots.len()).filter(|s| fine[*s]).collect();
    if which.len() < 2 || which.len() > MOST {
        return to;
    }
    // (those named most first: they get the places nearest `rsp`)
    which.sort_by_key(|s| (std::cmp::Reverse(uses[*s]), *s));
    let n = which.len();
    let words = n.div_ceil(64);
    let mut number = vec![usize::MAX; f.slots.len()];
    which.iter().enumerate().for_each(|(i, s)| number[*s] = i);
    let place = |addr: &Addr| of(addr).map(|s| number[s]).filter(|i| *i != usize::MAX);
    // (a write of all that's read of it anywhere: what was there before isn't needed any more)
    let whole = |ins: &Ins| match ins {
        Ins::Store { addr, .. } | Ins::FStore { addr, .. } => place(addr).filter(|i| read[which[*i]] <= written[which[*i]]),
        _ => None,
    };
    let names = |ins: &Ins, note: &mut dyn FnMut(usize)| {
        ins.addrs().filter_map(place).for_each(&mut *note);
        if let Ins::Call { kept, .. } = ins {
            kept.iter().flatten().map(|(s, ..)| number[*s]).filter(|i| *i != usize::MAX).for_each(&mut *note);
        }
    };
    // what's needed at each block's start, from its end back
    let back = |b: B, live: &mut Vec<u64>, seen: &mut dyn FnMut(usize, &[u64])| {
        if let Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } = &f.blocks[b].term
            && let Some(i) = place(addr)
        {
            live[i / 64] |= 1 << (i % 64);
        }
        for ins in f.blocks[b].ins.iter().rev() {
            if let Some(i) = whole(ins) {
                live[i / 64] &= !(1 << (i % 64));
                seen(i, live);
                continue;
            }
            names(ins, &mut |i| {
                live[i / 64] |= 1 << (i % 64);
            });
            // (one written in part, or changed: it's there from here on)
            if matches!(ins, Ins::Store { .. } | Ins::FStore { .. } | Ins::MemBin { .. }) {
                names(ins, &mut |i| seen(i, live));
            }
        }
    };
    let mut starts: Vec<Vec<u64>> = vec![Vec::new(); f.blocks.len()];
    f.order.iter().for_each(|b| starts[*b] = vec![0; words]);
    let at_end = |b: B, starts: &[Vec<u64>]| {
        let mut live = vec![0u64; words];
        for t in f.blocks[b].term.targets() {
            live.iter_mut().zip(&starts[t]).for_each(|(live, start)| *live |= start);
        }
        live
    };
    loop {
        let mut changed = false;
        for &b in f.order.iter().rev() {
            let mut live = at_end(b, &starts);
            back(b, &mut live, &mut |_, _| {});
            if live != starts[b] {
                starts[b] = live;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // which are there at the same time: at each write of one, all that's needed after it
    let mut apart = vec![vec![0u64; words]; n];
    for &b in &f.order {
        let mut live = at_end(b, &starts);
        back(b, &mut live, &mut |i, live| apart[i].iter_mut().zip(live).for_each(|(apart, live)| *apart |= live));
    }
    // (and what's read before anything was written there, on some way through the function: from its start on)
    let first = starts[f.order[0]].clone();
    for i in 0..n {
        if first[i / 64] >> (i % 64) & 1 != 0 {
            apart[i].iter_mut().zip(&first).for_each(|(apart, live)| *apart |= live);
        }
    }
    let mut given: Vec<Vec<usize>> = Vec::new();
    for i in 0..n {
        let clash = |other: usize| apart[i][other / 64] >> (other % 64) & 1 != 0 || apart[other][i / 64] >> (i % 64) & 1 != 0;
        match given.iter_mut().find(|those| !those.iter().any(|other| clash(*other))) {
            Some(those) => {
                to[which[i]] = which[those[0]];
                those.push(i);
            }
            None => given.push(vec![i]),
        }
    }
    to
}
