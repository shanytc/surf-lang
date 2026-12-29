//! A file is whole pieces of 512 bytes, and most programs' code leaves some of its last one. A program made small has that
//! room used: the processor reads code by lines of 64 bytes, and a short loop that's in two of them where one would do
//! takes longer a round (measured: up to a sixth of a program's time). So its short loops and functions are moved on by a
//! few bytes, as many of them as there's room for, the deepest loops first. The bytes go where nothing runs, after a
//! jump or a function's end, wherever there's such a place.

use super::{Assembler, Point, What, Where, jump_size};
use std::collections::BTreeMap;

/// How many bytes of code the processor reads at once, and keeps together once they're made ready.
const LINE: u32 = 64;

/// The most that are looked at, the longest loop, and how many there's no room for one after another before it's enough.
const MOVED: (usize, u32, usize) = (400, 2 * LINE, 24);

/// The most bytes that do nothing where the code runs into them: one instruction.
const RUN: u32 = 9;

/// A loop, or a function.
struct Part {
    /// which text it's in, the points it starts and ends at, and the last before it (or its own) that the code before
    /// doesn't go on to
    object: usize,
    start: usize,
    end: usize,
    before: usize,
    /// whether there's such a point
    free: bool,
    /// where it is with nothing moved, and how long
    at: u32,
    size: u32,
    /// how many loops it's in, and is
    deep: usize,
}

/// How far what's at `at`, `size` bytes long, is to go on to be in as few lines as it can be.
pub(super) fn moved(at: u32, size: u32) -> u32 {
    let into = at % LINE;
    if into + size > size.next_multiple_of(LINE) { LINE - into } else { 0 }
}

/// The objects of `texts`, to be linked one after another, with no more than `room` bytes added to all of them for their
/// loops and short functions to be in few lines. None if none is to be moved, or something in the texts isn't known here.
pub fn assemble_in_room(texts: &[&str], room: u32) -> Option<Vec<Vec<u8>>> {
    let (mut all, mut parts, mut sizes) = (Vec::new(), Vec::new(), Vec::new());
    for (object, text) in texts.iter().enumerate() {
        let mut a = Assembler::default().read(text).ok()?;
        // (one after the last jump)
        a.point(What::Label);
        let (places, length) = a.places().ok()?;
        // (the jumps back, the last to each place)
        let mut back: BTreeMap<usize, usize> = BTreeMap::new();
        for (i, point) in a.points.iter().enumerate() {
            if let What::Jump(_, symbol, _) = point.what
                && let Where::Point(to) = a.symbols[symbol as usize].at
                && (to as usize) < i
            {
                back.insert(to as usize, i);
            }
        }
        let before = |start: usize| a.unreached[..a.unreached.partition_point(|p| *p as usize <= start)].last().map(|p| *p as usize);
        for (&start, &end) in &back {
            let What::Jump(cond, _, long) = a.points[end].what else { continue };
            let size = places[end] + jump_size(cond, long) - places[start];
            let innermost = !back.range(start + 1..end).any(|(_, other)| *other < end);
            if size <= MOVED.1 && innermost && !a.points[start..end].iter().any(|p| matches!(p.what, What::Align(_))) {
                let deep = 1 + back.range(..start).filter(|(_, other)| **other > end).count();
                // (to after its last jump: the point after that)
                parts.push(Part { object, start, end: end + 1, before: before(start).unwrap_or(start), free: before(start).is_some(), at: places[start], size, deep });
            }
        }
        // (a short function with no loop in it: one of those called in loops, maybe)
        let mut functions: Vec<usize> = a.symbols.iter().filter(|s| s.function).filter_map(|s| if let Where::Point(at) = s.at { Some(at as usize) } else { None }).collect();
        functions.push(a.points.len() - 1);
        functions.sort_unstable();
        for pair in functions.windows(2) {
            let (start, end) = (pair[0], pair[1]);
            let size = places[end] - places[start];
            if size <= LINE && back.range(start..end).next().is_none() && !a.points[start..end].iter().any(|p| matches!(p.what, What::Align(_))) {
                parts.push(Part { object, start, end, before: before(start).unwrap_or(start), free: before(start).is_some(), at: places[start], size, deep: 0 });
            }
        }
        sizes.push((length, a.section_align()));
        all.push(a);
    }

    // as many of them as there's room for, each tried with those before it, from every place the code may start at
    parts.sort_by_key(|p| (std::cmp::Reverse(p.deep), p.object, p.size));
    parts.truncate(MOVED.0);
    // (how much is added for `chosen`, which are in the order they're in the program, if they can all be)
    let added = |chosen: &[&Part], start: u32| -> Option<u32> {
        let (mut from, mut added, mut next) = (0u32, start, 0);
        for (object, (length, align)) in sizes.iter().enumerate() {
            let mut last = 0;
            while let Some(p) = chosen.get(next).filter(|p| p.object == object) {
                let by = moved(from + added + p.at, p.size);
                if by > RUN && (p.before < last || !p.free) {
                    return None;
                }
                (added, last, next) = (added + by, p.end, next + 1);
            }
            from = (from + length).next_multiple_of(*align);
        }
        Some(added)
    };
    let choose = |room: u32| -> (Vec<&Part>, u32) {
        let (mut chosen, mut start, mut failed): (Vec<&Part>, u32, usize) = (Vec::new(), 0, 0);
        for p in &parts {
            let at = chosen.partition_point(|c| (c.object, c.at) < (p.object, p.at));
            chosen.insert(at, p);
            // (as it starts now, or from where the least is added)
            let fits = |s: &u32| added(&chosen, *s).is_some_and(|all| all <= room);
            let best = if fits(&start) { Some(start) } else { (0..LINE.min(room + 1)).filter_map(|s| added(&chosen, s).map(|all| (all, s))).min().map(|(_, s)| s).filter(fits) };
            match best {
                Some(s) => (start, failed) = (s, 0),
                None => {
                    chosen.remove(at);
                    failed += 1;
                    if failed == MOVED.2 {
                        break;
                    }
                }
            }
        }
        (chosen, start)
    };
    // (a jump over what's added may need its long form, which takes some of the room: less is moved then)
    let points: Vec<Vec<Point>> = all.iter().map(|a| a.points.clone()).collect();
    let mut left = room;
    for _ in 0..8 {
        let (chosen, start) = choose(left);
        if added(&chosen, start)? == 0 {
            return None;
        }
        let (mut last, mut from, mut grown) = ((0, 0), 0, 0);
        for (object, a) in all.iter_mut().enumerate() {
            a.points.copy_from_slice(&points[object]);
            for p in chosen.iter().filter(|p| p.object == object) {
                let at = if p.before >= last.1 || object != last.0 { p.before } else { p.start };
                a.points[at].what = What::Room((p.start - at) as u32, (p.end - at) as u32);
                last = (object, p.end);
            }
            from = u32::next_multiple_of(from, a.section_align());
            (a.from, a.start) = (from, if object == 0 { start } else { 0 });
            let length = a.places().ok()?.1;
            from += length;
            grown += length.saturating_sub(sizes[object].0);
        }
        if grown <= room {
            return all.into_iter().map(|a| a.object().ok()).collect();
        }
        left = left.saturating_sub(grown - room);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = "extrn other:proc\nsurf_text segment align(1) alias(\".text$mn\") 'CODE'\npublic main\nmain proc\n    sub rsp, 40\n    xor eax, eax\n    jmp label_2\nlabel_1:\n    add rax, rcx\n    inc rcx\nlabel_2:\n    cmp rcx, 100\n    jl label_1\n    call other\n    add rsp, 40\n    ret\nmain endp\nsurf_text ends\nend\n";

    /// `PROGRAM` with `n` bytes of code in front of its loop.
    fn with(n: usize) -> String {
        PROGRAM.replacen("    xor eax, eax\n", &format!("    xor eax, eax\n{}", "    inc eax\n".repeat(n / 2)), 1)
    }

    /// The code of `object`, and where the loop's first and last bytes are in it.
    fn of(object: &[u8]) -> (Vec<u8>, usize, usize) {
        let code = crate::linker::code_of(object).0;
        let start = code.windows(6).position(|w| w == [0x48, 0x03, 0xc1, 0x48, 0xff, 0xc1]).expect("the loop");
        (code, start, start + 11)
    }

    /// Wherever the loop is, it's in one line if there's room for that, no byte is put where the code runs into it, and
    /// no more are than there's room for.
    #[test]
    fn a_loop_in_one_line() {
        let mut moved = 0;
        for n in (0..140).step_by(2) {
            let text = with(n);
            let plain = of(&super::super::assemble(&text).unwrap());
            let in_one = |(_, start, end): &(Vec<u8>, usize, usize)| start / 64 == end / 64;
            for room in [0, 3, 20, 63] {
                match assemble_in_room(&[&text], room) {
                    Some(objects) => {
                        let now = of(&objects[0]);
                        assert!(!in_one(&plain) && in_one(&now) && now.0.len() <= plain.0.len() + room as usize, "{n} {room}");
                        // (the code is the same: all that's new is in front of it or right after the jump over the loop)
                        let kept: Vec<u8> = now.0.iter().copied().skip_while(|b| *b == 0xcc).collect();
                        assert_eq!(kept.len() - (now.1 - (now.0.len() - kept.len()) - plain.1), plain.0.len());
                        moved += 1;
                    }
                    None => assert!(in_one(&plain) || room < 11, "{n} {room}"),
                }
            }
        }
        assert!(moved > 10, "only {moved}");
    }

    /// The second object's loop is told by where the first one ends.
    #[test]
    fn one_object_after_another() {
        let second = with(0).replace("main", "other").replace("extrn other:proc", "extrn main:proc").replace("call other", "call main");
        for n in (0..140).step_by(2) {
            let first = with(n);
            let Some(objects) = assemble_in_room(&[&first, &second], 126) else { continue };
            let (a, b) = (of(&objects[0]), of(&objects[1]));
            assert!(a.1 / 64 == a.2 / 64 && (a.0.len() + b.1) / 64 == (a.0.len() + b.2) / 64, "{n}");
        }
    }
}
