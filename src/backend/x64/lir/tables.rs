//! Many tests of one number for what it is, one after another, made a jump through a table.
//!
//! A `switch`, a `match` or `if`s with an `else if` each come here as blocks that do nothing but compare the same register with
//! a number: a search of up to eight comparisons for 188 cases, each a jump the processor has to guess. Where most numbers
//! between the least and the greatest have a case, where to go is looked up instead:
//!
//! ```text
//!     cmp ecx, 187        ; (any other number: what none of the cases is for)
//!     ja  label_1
//!     lea rax, [label_2]
//!     movsxd rcx, dword ptr [rax+rcx*4]
//!     add rcx, rax
//!     jmp rcx
//! label_2:
//!     dd label_3-label_2, label_4-label_2, ...
//! ```
//!
//! The table is after the jump, in the code: how far each place is from it is known once the function's code is laid out,
//! and nothing's left for the linker or for the system to fill in as the program is started.
use super::*;

/// The fewest numbers with a place of their own to go to that a table is made for.
const FEWEST: usize = 6;
/// The most entries a table has for each of them; and the most it has at all. (Four bytes each: with more, a game's dozen keys take
/// four times what their tests do.)
const FOR_EACH: i64 = 4;
const MOST: i64 = 4096;
/// The most tests looked at for one table.
const TESTS: usize = 8192;
/// The most tests gone through in a function that no table is made for, and so many times its blocks.
const ENOUGH: usize = 100_000;

/// Numbers from one to another, both of them too.
pub(super) type Range = (i64, i64);

/// What a block's last test is, if it's of a register with a number: the register, whether all 64 bits of it, the comparison and
/// the number, and where to go to if it holds and if it doesn't.
pub(super) fn test(block: &Block) -> Option<(V, bool, Cc, i64, B, B)> {
    match &block.term {
        Term::Br { cc, wide, cmp: Cmp::Regs(v, Op::I(k)), yes, no } => Some((*v, *wide, *cc, *k, *yes, *no)),
        _ => None,
    }
}

/// The numbers from the least to the most that `cc` holds for compared with `k`, or doesn't (and which): None if that isn't known here.
fn bounds(cc: Cc, k: i64) -> Option<(i64, i64, bool)> {
    Some(match cc {
        Cc::E => (k, k, true),
        Cc::Ne => (k, k, false),
        Cc::L => (k, i64::MAX, false),
        Cc::Ge => (k, i64::MAX, true),
        Cc::G => (i64::MIN, k, false),
        Cc::Le => (i64::MIN, k, true),
        // (as numbers without a sign: those below 0 are above all others)
        Cc::B if k > 0 => (0, k - 1, true),
        Cc::Ae if k > 0 => (0, k - 1, false),
        Cc::Be if k >= 0 => (0, k, true),
        Cc::A if k >= 0 => (0, k, false),
        _ => return None,
    })
}

/// The numbers of `range` that `cc` holds for compared with `k`, and those it doesn't: None if that isn't known here.
pub(super) fn parted((from, to): Range, cc: Cc, k: i64) -> Option<(Vec<Range>, Vec<Range>)> {
    let (least, most, holds) = bounds(cc, k)?;
    let inside: Vec<Range> = Some((from.max(least), to.min(most))).filter(|(a, b)| a <= b).into_iter().collect();
    let mut outside = Vec::new();
    if from < least {
        outside.push((from, to.min(least - 1)));
    }
    if to > most {
        outside.push((from.max(most + 1), to));
    }
    Some(if holds { (inside, outside) } else { (outside, inside) })
}

/// The same of several ranges, one after another: most of them stay as they are, where a test is for one number of thousands.
fn all_parted(mut ranges: Vec<Range>, cc: Cc, k: i64) -> Option<(Vec<Range>, Vec<Range>)> {
    let (least, most, holds) = bounds(cc, k)?;
    let first = ranges.partition_point(|r| r.1 < least);
    let after = ranges.partition_point(|r| r.0 <= most);
    let mut inside = Vec::new();
    if first < after {
        inside.extend(ranges[first..after].iter().map(|(from, to)| (*from.max(&least), *to.min(&most))));
        let before = Some((ranges[first].0, least.saturating_sub(1))).filter(|_| ranges[first].0 < least);
        let behind = Some((most.saturating_add(1), ranges[after - 1].1)).filter(|_| ranges[after - 1].1 > most);
        ranges.splice(first..after, before.into_iter().chain(behind));
    }
    Some(if holds { (inside, ranges) } else { (ranges, inside) })
}

/// What a tree of tests goes to: for each range of numbers, in their order, where; and how many tests there are.
fn leaves(f: &Func, root: B) -> Option<(Vec<(Range, B)>, usize)> {
    let (v, wide, ..) = test(&f.blocks[root])?;
    let all = if wide { (i64::MIN, i64::MAX) } else { (i64::from(i32::MIN), i64::from(i32::MAX)) };
    let mut found: Vec<(Range, B)> = Vec::new();
    let mut tests = 0;
    let mut todo = vec![(root, vec![all])];
    while let Some((b, ranges)) = todo.pop() {
        if ranges.is_empty() {
            continue;
        }
        let next = test(&f.blocks[b]).filter(|t| t.0 == v && t.1 == wide && (b == root && tests == 0 || b != root && f.blocks[b].ins.is_empty()));
        match next.filter(|(_, _, cc, k, ..)| bounds(*cc, *k).is_some()) {
            Some((_, _, cc, k, yes, no)) => {
                tests += 1;
                if tests > TESTS {
                    return None;
                }
                let (holds, not) = all_parted(ranges, cc, k)?;
                todo.extend([(yes, holds), (no, not)]);
            }
            None => found.extend(ranges.into_iter().map(|range| (range, b))),
        }
    }
    found.sort_unstable();
    // (ranges next to each other that go to the same place are one)
    let mut merged: Vec<(Range, B)> = Vec::with_capacity(found.len());
    for ((from, to), b) in found {
        match merged.last_mut() {
            Some((last, place)) if *place == b && last.1 + 1 == from => last.1 = to,
            _ => merged.push(((from, to), b)),
        }
    }
    Some((merged, tests))
}

/// What the table's address is called in block `b`'s code until its label has a name.
pub(super) fn named(b: B) -> String {
    format!("\u{1}table{b}")
}

/// Whether a table of `span` entries is worth it in place of `tests` tests, `cases` numbers with places of their own.
fn worth(f: &Func, span: i64, tests: usize, cases: i64) -> bool {
    if f.small {
        // (a comparison and its jump take about 7 bytes, the way through the table 28 and each entry 4)
        4 * span + 28 < 7 * tests as i64
    } else {
        tests >= FEWEST && span <= FOR_EACH * cases + 10
    }
}

/// See above.
pub(super) fn tables(f: &mut Func) {
    let mut gone: Vec<bool> = Vec::new();
    // (a test that another of the same number goes to is part of a bigger tree, whose first one may come later in the code: an
    // interpreter's loop has it at the end. So those are looked at after all others, if they're still there)
    let mut part = vec![false; f.blocks.len()];
    for b in &f.order {
        if let Some((v, wide, .., yes, no)) = test(&f.blocks[*b]) {
            for to in [yes, no] {
                part[to] |= to != *b && f.blocks[to].ins.is_empty() && test(&f.blocks[to]).is_some_and(|t| t.0 == v && t.1 == wide);
            }
        }
    }
    let (parts, first): (Vec<B>, Vec<B>) = f.order.iter().partition(|b| part[**b]);
    // (the tests gone through for nothing: of a row of thousands each is the first of those after it)
    let mut idle = 0;
    for root in first.into_iter().chain(parts) {
        if test(&f.blocks[root]).is_none() || gone.get(root).copied().unwrap_or(false) || idle > ENOUGH + 16 * f.blocks.len() {
            continue;
        }
        let found = leaves(f, root);
        idle += found.as_ref().map_or(TESTS, |(_, tests)| *tests);
        let Some((ranges, tests)) = found.filter(|(ranges, tests)| *tests >= 4 && ranges.len() > FEWEST) else { continue };
        // (the numbers below all cases and those above go to one place, that for all others)
        let [(first, other), .., (last, above)] = ranges[..] else { continue };
        if other != above {
            continue;
        }
        let (mut low, high) = (first.1 + 1, last.0 - 1);
        let Some(span) = high.checked_sub(low).and_then(|n| n.checked_add(1)).filter(|n| (1..=MOST).contains(n)) else { continue };
        // (how many numbers have a place of their own, those that go to the same one from the same range counted once or twice:
        // a range is found by two tests at most)
        let cases: i64 = ranges[1..ranges.len() - 1].iter().filter(|(_, b)| *b != other).map(|((from, to), _)| (to - from + 1).min(2)).sum();
        if !worth(f, span, tests, cases) {
            continue;
        }
        // (a few entries more, and there's nothing to take from the number)
        if (1..=if f.small { 0 } else { 8 }).contains(&low) {
            low = 0;
        }
        let (v, wide, ..) = test(&f.blocks[root]).expect("it was one");
        let mut to = Vec::with_capacity((high - low + 1) as usize);
        for ((from, upto), b) in &ranges {
            for _ in (*from).max(low)..=(*upto).min(high) {
                to.push(*b);
            }
        }
        let from = if low == 0 {
            v
        } else {
            let from = f.fresh(wide, false);
            f.blocks[root].ins.push(Ins::Bin { op: BinOp::Sub, wide, dst: from, a: v, b: Op::I(low) });
            from
        };
        let looked = f.blocks.len();
        f.blocks[root].term = Term::Br { cc: Cc::A, wide, cmp: Cmp::Regs(from, Op::I(high - low)), yes: other, no: looked };
        let mut ins = Vec::with_capacity(4);
        let index = if wide {
            from
        } else {
            let index = f.fresh(true, false);
            ins.push(Ins::Range { dst: index, src: from, len: high - low + 1, at: Name::default(), checked: false });
            index
        };
        let (table, far, by) = (f.fresh(true, false), f.fresh(true, false), f.fresh(true, false));
        ins.push(Ins::Lea { dst: table, addr: Addr::at(Base::Symbol(named(looked).into()), 0) });
        ins.push(Ins::Load { dst: far, addr: Addr { base: Base::Reg(table), index: Some((index, 4)), disp: 0 }, size: 4, signed: true });
        ins.push(Ins::Bin { op: BinOp::Add, wide: true, dst: by, a: far, b: Op::R(table) });
        let weight = f.blocks[root].weight;
        f.blocks.push(Block { ins, term: Term::Table { by, to, label: String::new() }, weight });
        let at = f.order.iter().position(|b| *b == root).expect("a block of the function");
        f.order.insert(at + 1, looked);
        // (the tests there's no way to any more)
        let mut reached = vec![false; f.blocks.len()];
        let mut todo = vec![f.order[0]];
        while let Some(b) = todo.pop() {
            if !std::mem::replace(&mut reached[b], true) {
                todo.extend(f.blocks[b].term.targets());
            }
        }
        gone = reached.iter().map(|r| !r).collect();
        idle = 0;
        f.order.retain(|b| reached[*b]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_ranges_are_parted_as_each_by_itself() {
        let all = [Cc::E, Cc::Ne, Cc::L, Cc::Le, Cc::G, Cc::Ge, Cc::B, Cc::Be, Cc::A, Cc::Ae];
        let ranges: Vec<Range> = vec![(i32::MIN.into(), -9), (-7, -7), (-5, -1), (0, 0), (2, 6), (7, 7), (9, 12), (14, i32::MAX.into())];
        for cc in all {
            for k in (-10..16).chain([i64::from(i32::MIN), i64::from(i32::MAX)]) {
                let one_by_one = ranges.iter().map(|r| parted(*r, cc, k)).collect::<Option<Vec<_>>>();
                let one_by_one = one_by_one.map(|parts| {
                    let (yes, no): (Vec<_>, Vec<_>) = parts.into_iter().unzip();
                    (yes.concat(), no.concat())
                });
                assert_eq!(all_parted(ranges.clone(), cc, k), one_by_one, "{cc:?} {k}");
            }
        }
    }

    #[test]
    fn numbers_are_parted_as_the_processor_compares_them() {
        let all = [Cc::E, Cc::Ne, Cc::L, Cc::Le, Cc::G, Cc::Ge, Cc::B, Cc::Be, Cc::A, Cc::Ae];
        let holds = |cc: Cc, a: i32, b: i32| match cc {
            Cc::E => a == b,
            Cc::Ne => a != b,
            Cc::L => a < b,
            Cc::Le => a <= b,
            Cc::G => a > b,
            Cc::Ge => a >= b,
            Cc::B => (a as u32) < b as u32,
            Cc::Be => a as u32 <= b as u32,
            Cc::A => a as u32 > b as u32,
            _ => a as u32 >= b as u32,
        };
        let numbers = [i32::MIN, -7, -1, 0, 1, 2, 5, 6, i32::MAX];
        for cc in all {
            for k in numbers {
                for from in numbers {
                    for to in numbers.into_iter().filter(|to| *to >= from) {
                        let Some((yes, no)) = parted((from.into(), to.into()), cc, k.into()) else { continue };
                        assert_eq!(all_parted(vec![(from.into(), to.into())], cc, k.into()), Some((yes.clone(), no.clone())));
                        for n in numbers.into_iter().filter(|n| (from..=to).contains(n)) {
                            let within = |ranges: &[Range]| ranges.iter().filter(|(a, b)| (*a..=*b).contains(&i64::from(n))).count();
                            assert_eq!((within(&yes), within(&no)), if holds(cc, n, k) { (1, 0) } else { (0, 1) }, "{n} against {k}, {from} to {to}");
                        }
                    }
                }
            }
        }
    }
}
