//! Strings let go that were never held.
//!
//! A function that holds strings of its own on some way through it (`strings.rs`: hidden places, cleared as it
//! starts) lets go of them at each of its ends. On a way that puts nothing there (a key that's found, a loop that
//! ends at once) the places are as clear as they were, and there's nothing to let go of: no call.

use super::*;

/// The calls of `release` (`__sf_str_release_all(places, n)`) that come to places still clear left out.
pub(super) fn never_held(f: &mut Func, release: &[String]) {
    let is_release = |ins: &Ins| matches!(ins, Ins::Call { symbol, args, .. } if args.len() == 2 && release.contains(symbol));
    if !f.order.iter().any(|b| f.blocks[*b].ins.iter().any(is_release)) {
        return;
    }
    let Some(&entry) = f.order.first() else { return };
    // (a loop back to the start would clear them again, with their address known by then)
    if f.order.iter().any(|b| f.blocks[*b].term.targets().contains(&entry)) {
        return;
    }
    let (reads, writes) = counts(f);
    // the registers that hold a place's address for such a call only
    let mut calls_with: HashMap<V, u32> = HashMap::default();
    for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
        if is_release(ins)
            && let Ins::Call { args, .. } = ins
            && let (Op::R(at), _) = args[0]
        {
            *calls_with.entry(at).or_default() += 1;
        }
    }
    let mut places: HashMap<V, usize> = HashMap::default();
    for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
        if let Ins::Lea { dst, addr: Addr { base: Base::Slot(slot), index: None, disp: 0, .. } } = ins
            && writes[*dst] == 1
            && calls_with.get(dst) == Some(&reads[*dst])
        {
            places.insert(*dst, *slot);
        }
    }
    // (which place a call is given, and how many strings are there)
    let given = |ins: &Ins| match ins {
        Ins::Call { args, .. } if is_release(ins) => match (&args[0].0, &args[1].0) {
            (Op::R(at), Op::I(n)) if *n > 0 => Some((*places.get(at)?, *n)),
            _ => None,
        },
        _ => None,
    };
    let mut needed: HashMap<usize, i64> = HashMap::default();
    for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
        if let Some((slot, n)) = given(ins) {
            let most = needed.entry(slot).or_default();
            *most = n.max(*most);
        }
    }
    if needed.is_empty() {
        return;
    }

    // what a block leaves clear of what it finds clear; the first block clears them
    let after = |b: B, mut clear: HashSet<usize>, calls: &mut dyn FnMut(usize, &HashSet<usize>)| {
        let mut zeros: HashMap<usize, HashSet<i64>> = HashMap::default();
        let mut touched: HashSet<usize> = HashSet::default();
        for (at, ins) in f.blocks[b].ins.iter().enumerate() {
            let mut cleared = |addr: &Addr, bytes: i64| match addr {
                Addr { base: Base::Slot(slot), index: None, disp, .. } if needed.contains_key(slot) => {
                    let done = zeros.entry(*slot).or_default();
                    done.extend((0..bytes / 8).map(|k| disp + 8 * k));
                    if b == entry && !touched.contains(slot) && (0..needed[slot]).all(|k| done.contains(&(8 * k))) {
                        clear.insert(*slot);
                    }
                    true
                }
                _ => false,
            };
            let done = match ins {
                Ins::Store { addr, src: Op::I(0), size: 8 } => cleared(addr, 8),
                Ins::Move16 { to, from: None } => cleared(to, 16),
                Ins::Load { .. } => true,
                Ins::Lea { dst, .. } => places.contains_key(dst),
                _ if is_release(ins) => {
                    calls(at, &clear);
                    given(ins).is_some()
                }
                _ => false,
            };
            if done {
                continue;
            }
            let mut touch = |slot: usize| {
                touched.insert(slot);
                clear.remove(&slot);
            };
            match ins {
                Ins::Vector(_) => needed.keys().for_each(|slot| touch(*slot)),
                Ins::Utf8 { slot, .. } => touch(*slot),
                ins => {
                    if let Ins::Call { kept, .. } = ins {
                        kept.iter().flatten().for_each(|(slot, ..)| touch(*slot));
                    }
                    for addr in ins.clone().addrs_mut() {
                        if let Base::Slot(slot) = addr.base {
                            touch(slot);
                        }
                    }
                }
            }
        }
        clear
    };
    let all: HashSet<usize> = needed.keys().copied().collect();
    let mut left: HashMap<B, HashSet<usize>> = f.order.iter().map(|b| (*b, all.clone())).collect();
    let mut before: HashMap<B, Vec<B>> = HashMap::default();
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            before.entry(to).or_default().push(b);
        }
    }
    let found = |b: B, left: &HashMap<B, HashSet<usize>>| -> HashSet<usize> {
        let from = before.get(&b).map(Vec::as_slice).unwrap_or_default();
        if b == entry || from.is_empty() { HashSet::default() } else { all.iter().copied().filter(|slot| from.iter().all(|p| left[p].contains(slot))).collect() }
    };
    loop {
        let mut changed = false;
        for &b in &f.order {
            let now = after(b, found(b, &left), &mut |_, _| {});
            if now != left[&b] {
                left.insert(b, now);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut gone: Vec<(B, usize)> = Vec::new();
    for &b in &f.order {
        after(b, found(b, &left), &mut |at, clear| {
            if given(&f.blocks[b].ins[at]).is_some_and(|(slot, _)| clear.contains(&slot)) {
                gone.push((b, at));
            }
        });
    }
    for (b, at) in gone.into_iter().rev() {
        f.blocks[b].ins.remove(at);
    }
}
