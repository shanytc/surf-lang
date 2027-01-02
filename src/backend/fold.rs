//! Optimized programs: functions whose code is the same are kept once (a list of ints and one of characters are freed the
//! same way, say), one that does nothing but go on in another is another name of that, and one that ends going on in
//! another has that right after it, with no jump; and a function or a text nothing names any more isn't kept (what was
//! put in place of its calls may have needed none of it). The code is assembly, MASM's or NASM's, each function's between empty
//! lines, in which every label's name is its own; the program's functions and the runtime's are two objects.

use crate::fast::{HashMap, HashSet};

/// A function's code in the assembly.
struct Function<'a> {
    name: &'a str,
    /// its lines after the one with its name (without MASM's last, its end)
    lines: Vec<&'a str>,
    /// what's before that, if it starts at a multiple of something
    aligned: &'a str,
    /// all of it, and where that starts
    whole: &'a str,
    at: usize,
    /// whether it's in the runtime's object
    runtime: bool,
}

/// What a line that starts a function says it's called.
fn started(line: &str, masm: bool) -> Option<&str> {
    let name = if masm { line.strip_suffix(" proc") } else { line.strip_suffix(':') }?;
    (!name.is_empty() && !name.contains([' ', '"']) && !name.starts_with("label_")).then_some(name)
}

/// `code`, a function's, as the line that says what it starts at a multiple of, if there's one, and the rest.
pub fn aligned(code: &str) -> (&str, &str) {
    code.split_at(if code.starts_with("    align ") { code.find('\n').map_or(0, |end| end + 1) } else { 0 })
}

/// The functions that stop the program.
pub const STOPS: [&str; 5] = ["sf___sf_out_of_range_at", "sf___sf_out_of_range", "sf___sf_division_by_zero", "sf___sf_null_used", "sf___sf_trapped"];

/// Whether nothing after `line`, a function's last, is gone on into: it's a `ret`, a jump (or the table of one), or a call of what
/// stops the program.
pub fn is_end(line: &str) -> bool {
    line == "    ret" || line.starts_with("    jmp ") || line.starts_with("    dd ") || line.strip_prefix("    call ").is_some_and(|name| STOPS.contains(&name))
}

fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The assembly `asm`, of an optimized program, with one of each function and only what's named: in it,
/// or by the code made ahead that's linked with it (`ahead`: the names it says).
pub fn fold(mut asm: String, masm: bool, ahead: &[String]) -> String {
    // (first, as one gone on into with no jump isn't named; and what only one not kept named goes the next time)
    if let Some((less, _)) = without_unnamed(&asm, masm, ahead, &[]) {
        asm = less;
    }
    one_of_each(asm, masm)
}

/// `asm` without its functions and texts that nothing else in it names, nor `ahead`, if there are any; nor those that only
/// such ones name, and so on; and which of `functions`, whose code isn't in the text (each one's name, and the names in it), are
/// kept.
pub fn without_unnamed(asm: &str, masm: bool, ahead: &[String], functions: &[(&str, Vec<&str>)]) -> Option<(String, Vec<bool>)> {
    fn text(line: &str) -> Option<&str> {
        let (name, _) = Some(line).filter(|line| line.starts_with("lit"))?.split_once(" db ")?;
        name.strip_prefix("lit").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then_some(name)
    }
    // (a line that says a name is in the other object, or may be used there)
    fn said(line: &str) -> Option<&str> {
        let word = match line.as_bytes().first()? {
            b'p' => "public ",
            b'g' => "global ",
            b'e' if line.starts_with("extrn ") => "extrn ",
            b'e' => "extern ",
            _ => return None,
        };
        let rest = line.strip_prefix(word)?;
        Some(rest.split(|c| !is_name(c)).next().unwrap_or(rest))
    }
    let mut all: Vec<(&str, usize, usize)> = Vec::new();
    // (each name said, and which of `all` it's said in, if in any)
    let mut said_in: Vec<(&str, Option<usize>)> = ahead.iter().map(|name| (name.as_str(), None)).collect();
    for (name, names) in functions.iter() {
        let inside = name.starts_with("sf_").then_some(all.len());
        said_in.extend(names.iter().filter(|other| *other != name).map(|other| (*other, inside)));
        // (nothing to cut out)
        all.extend(inside.map(|_| (*name, asm.len(), asm.len())));
    }
    for block in asm.split("\n\n") {
        let at = block.as_ptr() as usize - asm.as_ptr() as usize;
        let skipped = block.split_once('\n').filter(|(first, _)| first.starts_with("section") || first.contains(" segment ")).map_or(0, |(first, _)| first.len() + 1);
        let code = &block[skipped..];
        let mut inside = None;
        if let Some((first, _)) = aligned(code).1.split_once('\n')
            && let Some(name) = started(first, masm)
            && name.starts_with("sf_")
            && let Some(last) = code.trim_end().lines().last()
            && (if masm { last.strip_suffix(" endp") == Some(name) } else { is_end(last) })
        {
            inside = Some((name, all.len()));
            all.push((name, at + skipped, (at + block.len() + 2).min(asm.len())));
        }
        let mut in_text: Option<(&str, usize)> = None;
        for line in block.lines() {
            let start = line.as_ptr() as usize - asm.as_ptr() as usize;
            if let Some(name) = text(line) {
                in_text = Some((name, all.len()));
                all.push((name, start, start + line.len() + 1));
            } else if in_text.is_some() && line.starts_with("    db ") {
                all.last_mut().expect("the text's").2 = start + line.len() + 1;
            } else {
                in_text = None;
            }
            if said(line).is_some() {
                continue;
            }
            // (no other names are asked for)
            if !line.bytes().fold(false, |any, b| any | (b == b's') | (b == b'l')) {
                continue;
            }
            for (_, word) in words(line).filter(|(_, word)| word.starts_with("sf_") || word.starts_with("lit")) {
                if inside.is_none_or(|(name, _)| name != word) && in_text.is_none_or(|(name, _)| name != word) {
                    said_in.push((word, in_text.or(inside).map(|(_, i)| i)));
                }
            }
        }
    }
    // (how often each is named, and which it names)
    let mut named: HashMap<&str, usize> = all.iter().map(|(name, ..)| (*name, 0)).collect();
    let mut names: Vec<Vec<&str>> = vec![Vec::new(); all.len()];
    for (word, by) in said_in {
        if let Some(n) = named.get_mut(word) {
            *n += 1;
            if let Some(by) = by {
                names[by].push(word);
            }
        }
    }
    let mut places: HashMap<&str, Vec<usize>> = HashMap::default();
    all.iter().enumerate().for_each(|(i, (name, ..))| places.entry(name).or_default().push(i));
    let mut todo: Vec<&str> = named.iter().filter(|(_, n)| **n == 0).map(|(name, _)| *name).collect();
    if todo.is_empty() {
        return None;
    }
    let mut gone: HashSet<&str> = todo.iter().copied().collect();
    while let Some(name) = todo.pop() {
        for i in &places[name] {
            for other in &names[*i] {
                let n = named.get_mut(other).expect("one of them");
                *n -= 1;
                if *n == 0 && gone.insert(*other) {
                    todo.push(other);
                }
            }
        }
    }
    all.retain(|(name, ..)| gone.contains(name));
    for line in asm.lines() {
        if let Some(name) = said(line).filter(|n| gone.contains(n)) {
            let start = line.as_ptr() as usize - asm.as_ptr() as usize;
            all.push((name, start, start + line.len() + 1));
        }
    }
    all.sort_unstable_by_key(|(_, start, _)| *start);
    let mut out = String::with_capacity(asm.len());
    let mut from = 0;
    for (_, start, end) in all {
        out.push_str(&asm[from..start]);
        from = end.min(asm.len());
    }
    out.push_str(&asm[from..]);
    Some((out, functions.iter().map(|(name, _)| !gone.contains(name)).collect()))
}

/// `asm` with functions of the same code kept once, and those that end in another put before it.
fn one_of_each(asm: String, masm: bool) -> String {
    let runtime_at = asm.find(crate::toolchain::RUNTIME_PART).unwrap_or(asm.len());
    let functions: Vec<Function> = asm
        .split("\n\n")
        .filter_map(|block| {
            // (the first after a section's line)
            let block = block.split_once('\n').filter(|(first, _)| first.starts_with("section") || first.contains(" segment ")).map_or(block, |(_, rest)| rest);
            let (aligned, code) = aligned(block);
            let (first, body) = code.split_once('\n')?;
            let name = started(first, masm)?;
            let mut lines: Vec<&str> = body.lines().collect();
            if masm && lines.pop()?.strip_suffix(" endp") != Some(name) {
                return None;
            }
            // (what comes after it isn't gone on into)
            lines.last().is_some_and(|l| is_end(l)).then(|| Function { name, lines, aligned, whole: block, at: block.as_ptr() as usize - asm.as_ptr() as usize, runtime: block.as_ptr() as usize - asm.as_ptr() as usize > runtime_at })
        })
        .collect();
    let known: HashMap<&str, usize> = functions.iter().enumerate().map(|(i, f)| (f.name, i)).collect();
    if known.len() != functions.len() {
        return asm;
    }
    // (most are like no other at first sight: nothing more to do for them)
    let maybe = perhaps_alike(&functions);
    // (each one's labels, by their place)
    let labels: Vec<HashMap<&str, usize>> = functions.iter().zip(&maybe).map(|(f, maybe)| f.lines.iter().filter(|_| *maybe).filter_map(|l| l.strip_suffix(':')).enumerate().map(|(i, l)| (l, i)).collect()).collect();
    // (and of those, the ones that aren't even if none has to be kept apart: a program with none at all that are is the usual
    // one, and whose address is kept needn't be looked for in it)
    // (a call of one that only goes on in another is a call of that: `alike_and_free` finds them out one by one)
    let on = |f: &Function| match &f.lines[..] {
        [only] => only.strip_prefix("    jmp ").and_then(|name| known.get(name)).copied(),
        _ => None,
    };
    let mut goes = known.clone();
    for f in functions.iter().filter(|f| f.lines.len() == 1) {
        let end = std::iter::successors(on(f), |n| on(&functions[*n])).take(functions.len()).last();
        end.into_iter().for_each(|end| _ = goes.insert(f.name, end));
    }
    let nearly = alike(&functions, &labels, &goes, &vec![false; functions.len()], &maybe);
    let mut count = vec![0usize; functions.len()];
    nearly.iter().for_each(|first| count[*first] += 1);
    let maybe: Vec<bool> = functions.iter().zip(&nearly).map(|(f, first)| count[*first] > 1 || matches!(&f.lines[..], [only] if only.starts_with("    jmp "))).collect();
    let same = if maybe.contains(&true) { alike_and_free(&asm, &functions, &labels, &known, &maybe) } else { Some((0..functions.len()).collect()) };
    let Some(same) = same else {
        return asm;
    };

    // what goes right after each: the function it ends going on in, if that's after no other
    let mut after: Vec<Option<usize>> = vec![None; functions.len()];
    let mut first: Vec<usize> = (0..functions.len()).collect();
    let mut placed = vec![false; functions.len()];
    for (i, f) in functions.iter().enumerate().filter(|(i, _)| same[*i] == *i) {
        let next = f.lines.last().and_then(|l| l.strip_prefix("    jmp ")).and_then(|name| known.get(name)).map(|n| same[*n]);
        if let Some(next) = next.filter(|n| !placed[*n] && functions[*n].runtime == f.runtime && first[i] != *n) {
            after[i] = Some(next);
            placed[next] = true;
            // (all that follow it are behind the same one)
            let (mut one, start) = (Some(next), first[i]);
            while let Some(k) = one {
                first[k] = start;
                one = after[k];
            }
        }
    }

    // written again: each one's other names before its own
    let mut names: Vec<Vec<&str>> = vec![Vec::new(); functions.len()];
    for (i, s) in same.iter().enumerate().filter(|(i, s)| i != *s) {
        names[*s].push(functions[i].name);
    }
    let mut out = String::with_capacity(asm.len());
    let mut from = 0;
    for (i, f) in functions.iter().enumerate() {
        out.push_str(&asm[from..f.at]);
        from = (f.at + f.whole.len() + 2).min(asm.len());
        let mut one = Some(i).filter(|i| same[*i] == *i && !placed[*i]);
        while let Some(k) = one {
            for other in &names[k] {
                out.push_str(&if masm { format!("{other} label near\n") } else { format!("{other}:\n") });
            }
            let whole = functions[k].whole.trim_end_matches('\n');
            let end = if masm { whole.rfind('\n').expect("its end's line") } else { whole.len() };
            // (a jump to what comes right after it)
            let code = if after[k].is_some() { &whole[..whole[..end].rfind('\n').expect("its name's line")] } else { &whole[..end] };
            out.push_str(code);
            out.push_str(&whole[end..]);
            out.push_str("\n\n");
            one = after[k];
        }
    }
    out.push_str(&asm[from..]);
    out
}

/// The function each of `functions` is another name of, itself if it's none: one with the same code, or the one it does nothing
/// but go on in. Not one whose address is kept, nor one with a label that's named elsewhere too, by a table say. (Only those of
/// `maybe` are looked at. `None`: labels of two are named the same.)
fn alike_and_free(asm: &str, functions: &[Function], labels: &[HashMap<&str, usize>], known: &HashMap<&str, usize>, maybe: &[bool]) -> Option<Vec<usize>> {
    let mut inside = 0;
    let mut own: HashMap<&str, usize> = HashMap::default();
    for (f, labels) in functions.iter().zip(labels).filter(|(_, labels)| !labels.is_empty()) {
        inside += labels.len();
        own.extend(labels.keys().map(|l| (*l, 0)));
        for (_, word) in words(f.whole).filter(|(_, w)| labels.contains_key(w)) {
            *own.get_mut(word).expect("just put in") += 1;
        }
    }
    if own.len() != inside {
        return None;
    }
    let mut taken: HashSet<&str> = HashSet::default();
    let asked: HashSet<&str> = functions.iter().zip(maybe).filter(|(_, maybe)| **maybe).map(|(f, _)| f.name).collect();
    for line in asm.lines().filter(|_| !asked.is_empty()) {
        // (a table's first line is where its name is: `table dq sf_f, sf_g`)
        let data = !line.starts_with(' ') && line.split_once(' ').is_some_and(|(_, rest)| rest.trim_start().starts_with("dq "));
        for (_, word) in words(line) {
            if let Some(n) = own.get_mut(word) {
                *n = n.wrapping_sub(1);
            }
            // (a function of the program's own whose address is kept is told from the others by it)
            if (data || line.starts_with("    ") && !line.starts_with("    call ") && !line.starts_with("    j"))
                && !word.starts_with("sf___sf_")
                && let Some(name) = asked.get(word)
            {
                taken.insert(name);
            }
        }
    }
    let alone: Vec<bool> = functions.iter().zip(labels).map(|(f, labels)| taken.contains(f.name) || f.name == "main" || labels.keys().any(|l| own[l] != 0)).collect();

    // the function each is another name of
    let mut same = alike(functions, labels, known, &alone, maybe);
    loop {
        let mut changed = false;
        let mut seen: HashMap<String, usize> = HashMap::default();
        for (i, f) in functions.iter().enumerate() {
            if same[i] != i || !maybe[i] {
                continue;
            }
            let to = |name: &str| known.get(name).map(|n| same[*n]);
            // (nothing but a jump to another)
            let on = match &f.lines[..] {
                [only] if !alone[i] => only.strip_prefix("    jmp ").and_then(to).filter(|n| *n != i && functions[*n].runtime == f.runtime),
                _ => None,
            };
            let first = on.or_else(|| {
                let mut code = String::with_capacity(f.whole.len() + 1);
                code.push(if f.runtime { '1' } else { '0' });
                code.push_str(f.aligned);
                for line in &f.lines {
                    let mut from = 0;
                    for (at, word) in words(line) {
                        let place = match labels[i].get(word) {
                            _ if alone[i] => None,
                            Some(n) => Some(format!("@{n}")),
                            None => to(word).map(|n| if n == i { "@@".to_string() } else { format!("@@{n}") }),
                        };
                        if let Some(place) = place {
                            code.push_str(&line[from..at]);
                            code.push_str(&place);
                            from = at + word.len();
                        }
                    }
                    code.push_str(&line[from..]);
                    code.push('\n');
                }
                Some(*seen.entry(code).or_insert(i)).filter(|n| *n != i && !alone[i])
            });
            if let Some(first) = first {
                same[i] = first;
                // (those that were another name of this one)
                same.iter_mut().filter(|s| **s == i).for_each(|s| *s = first);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    Some(same)
}

/// The first function each of `functions` is the same as, itself if it's the first: with the same code but for its labels'
/// names, and calls of functions that are the same. (All with the same code are the same at first, whatever they call; then those
/// that call what isn't the same are told apart, until none is. The other way round, two that call each other would never be the
/// same as two others that do.)
/// (Only those that may be the same as another by `perhaps_alike`, `maybe`, are looked at.)
fn alike(functions: &[Function], labels: &[HashMap<&str, usize>], known: &HashMap<&str, usize>, alone: &[bool], maybe: &[bool]) -> Vec<usize> {
    let mut kinds: HashMap<String, usize> = HashMap::default();
    let mut calls: Vec<Vec<usize>> = Vec::with_capacity(functions.len());
    let mut kind: Vec<usize> = Vec::with_capacity(functions.len());
    for (i, f) in functions.iter().enumerate() {
        let (mut code, mut called) = (String::with_capacity(f.whole.len() + 1), Vec::new());
        code.push(if f.runtime { '1' } else { '0' });
        code.push_str(f.aligned);
        if alone[i] || !maybe[i] {
            code.push_str(f.name);
        } else {
            for line in &f.lines {
                let mut from = 0;
                for (at, word) in words(line) {
                    let place = match labels[i].get(word) {
                        Some(n) => format!("@{n}"),
                        None => match known.get(word) {
                            Some(n) => {
                                called.push(*n);
                                "@@".to_string()
                            }
                            None => continue,
                        },
                    };
                    code.push_str(&line[from..at]);
                    code.push_str(&place);
                    from = at + word.len();
                }
                code.push_str(&line[from..]);
                code.push('\n');
            }
        }
        let next = kinds.len();
        kind.push(*kinds.entry(code).or_insert(next));
        calls.push(called);
    }
    let mut count = kinds.len();
    loop {
        let mut seen: HashMap<(usize, Vec<usize>), usize> = HashMap::default();
        let finer: Vec<usize> = calls
            .iter()
            .enumerate()
            .map(|(i, called)| {
                let next = seen.len();
                *seen.entry((kind[i], called.iter().map(|n| kind[*n]).collect())).or_insert(next)
            })
            .collect();
        kind = finer;
        if seen.len() == count {
            break;
        }
        count = seen.len();
    }
    let mut first: HashMap<usize, usize> = HashMap::default();
    kind.iter().enumerate().map(|(i, k)| *first.entry(*k).or_insert(i)).collect()
}

/// A number for the instructions on `lines`, whatever they're done with: the same for the same ones.
fn instructions<'a>(lines: impl Iterator<Item = &'a str>) -> u64 {
    lines.fold(0u64, |all, line| {
        // (a line with a label on it is as any other of these)
        let instruction = line.strip_prefix("    ").map_or("", |line| line.split(' ').next().unwrap_or(line));
        instruction.bytes().fold(all.rotate_left(7) ^ 1, |all, c| (all ^ u64::from(c)).wrapping_mul(0x517c_c1b7_2722_0a95))
    })
}

/// Whether each of `functions` may come to be the same as another: it's one jump, or there's another in its object with as many
/// lines, the same instructions on them (what they're done with may be named another way: see `alike`).
fn perhaps_alike(functions: &[Function]) -> Vec<bool> {
    let first: Vec<(bool, usize, u64)> = functions
        .iter()
        .map(|f| {
            (f.runtime, f.lines.len(), instructions(f.lines.iter().copied()))
        })
        .collect();
    let mut count: HashMap<(bool, usize, u64), usize> = HashMap::default();
    first.iter().for_each(|f| *count.entry(*f).or_default() += 1);
    first.iter().map(|f| f.1 == 1 || count[f] > 1).collect()
}

/// The words of `line` that may be names, and where they are.
pub fn words(line: &str) -> impl Iterator<Item = (usize, &str)> {
    let bytes = line.as_bytes();
    let part = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut at = 0;
    std::iter::from_fn(move || {
        loop {
            while at < bytes.len() && !part(bytes[at]) {
                at += 1;
            }
            let start = at;
            while at < bytes.len() && part(bytes[at]) {
                at += 1;
            }
            if start == at {
                return None;
            }
            if at - start > 1 && !bytes[start].is_ascii_digit() {
                return Some((start, &line[start..at]));
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The functions `code` made one program of, as each assembler writes them.
    fn folded(functions: &[(&str, &str)], masm: bool) -> String {
        let mut asm = String::new();
        for (name, code) in functions {
            let code: String = code.split(';').map(|l| if l.ends_with(':') { format!("{l}\n") } else { format!("    {}\n", l.trim()) }).collect();
            asm.push_str(&if masm { format!("{name} proc\n{code}{name} endp\n\n") } else { format!("{name}:\n{code}\n") });
        }
        fold(asm, masm, &[])
    }

    /// Each function's place in `asm`, by its name; none if it isn't there.
    fn at(asm: &str, name: &str) -> Option<usize> {
        [" proc\n", ":\n", " label near\n"].iter().find_map(|end| asm.match_indices(&format!("{name}{end}")).map(|(at, _)| at).find(|at| *at == 0 || asm.as_bytes()[at - 1] == b'\n'))
    }

    #[test]
    fn one_of_those_that_are_the_same() {
        for masm in [true, false] {
            let asm = folded(
                &[
                    ("main", "call sf_a;call sf_b;call sf_on;call sf_c;ret"),
                    ("sf_a", "label_1:;dec ecx;jne label_1;ret"),
                    ("sf_b", "label_2:;dec ecx;jne label_2;ret"),
                    ("sf_c", "label_3:;dec edx;jne label_3;ret"),
                    ("sf_on", "jmp sf_b"),
                ],
                masm,
            );
            assert_eq!((asm.matches("dec ecx").count(), asm.matches("dec edx").count(), asm.matches("jmp sf_").count()), (1, 1, 0), "{asm}");
            assert!(["sf_a", "sf_b", "sf_c", "sf_on"].iter().all(|name| at(&asm, name).is_some()), "{asm}");
        }
    }

    /// Two that call each other are the same as two others that do, unless one of these calls something else.
    #[test]
    fn those_that_call_each_other() {
        for masm in [true, false] {
            let all = [
                ("main", "call sf_a;call sf_c;call sf_e;call sf_more;ret"),
                ("sf_a", "inc eax;call sf_b;ret"),
                ("sf_b", "dec edx;call sf_a;ret"),
                ("sf_c", "inc eax;call sf_d;ret"),
                ("sf_d", "dec edx;call sf_c;ret"),
                ("sf_e", "inc eax;call sf_f;ret"),
                ("sf_f", "dec edx;call sf_other;ret"),
                ("sf_other", "neg ecx;ret;label_9:;call sf___sf_division_by_zero"),
                ("sf_more", "neg ecx;ret;label_8:;call sf___sf_division_by_zero"),
            ];
            let asm = folded(&all, masm);
            // (and what ends in a call that never comes back is a function as any is)
            assert_eq!((asm.matches("inc eax").count(), asm.matches("dec edx").count(), asm.matches("neg ecx").count()), (2, 2, 1), "{asm}");
            assert!(at(&asm, "sf_c").is_some() && at(&asm, "sf_d").is_some(), "{asm}");
        }
    }

    /// What's gone on into comes right after, and is kept though nothing names it then.
    #[test]
    fn one_after_the_other() {
        for masm in [true, false] {
            let asm = folded(&[("main", "call sf_a;ret"), ("sf_a", "inc ecx;jmp sf_c"), ("sf_b", "ret"), ("sf_c", "mov eax, ecx;ret")], masm);
            assert!(!asm.contains("jmp"), "{asm}");
            assert!(at(&asm, "sf_a").unwrap() < at(&asm, "sf_c").unwrap() && at(&asm, "sf_b").is_none(), "{asm}");
        }
        // (two that end in each other: one jump stays)
        let asm = folded(&[("main", "call sf_a;ret"), ("sf_a", "dec ecx;jmp sf_b"), ("sf_b", "inc edx;jmp sf_a")], true);
        assert_eq!(asm.matches("jmp sf_").count(), 1, "{asm}");
    }

    /// Functions and texts that nothing names go, with what only they named and the lines that say they're shared.
    #[test]
    fn what_nothing_names() {
        let asm = "public sf_a\npublic lit0\npublic lit1\n.const\nlit0 db \"one\"\n    db \"more\",0\nlit1 db \"two\",0\nlit2 db \"lit1\",0\n\nmain proc\n    lea rcx, [lit1]\n    call puts\n    ret\nmain endp\n\nsf_a proc\n    lea rcx, [lit2]\n    jmp sf_b\nsf_a endp\n\nsf_b proc\n    lea rcx, [lit0]\n    call sf_a\n    ret\nsf_b endp\n\n";
        let kept = fold(asm.replace("jmp sf_b", "jmp sf_a"), true, &[]);
        assert!(at(&kept, "sf_b").is_none() && at(&kept, "sf_a").is_none() && !kept.contains("lit0") && !kept.contains("more") && !kept.contains("lit2 ") && kept.contains("public lit1") && kept.contains("lit1 db"), "{kept}");
        // (but for one that code made ahead names, and what that names)
        let kept = fold(asm.replace("jmp sf_b", "jmp sf_a"), true, &["sf_b".to_string()]);
        assert!(at(&kept, "sf_b").is_some() && at(&kept, "sf_a").is_some() && kept.contains("lit0 db") && kept.contains("lit2 db"), "{kept}");
    }

    /// The program's own function whose address is kept stays apart from another with its code.
    #[test]
    fn an_address_kept() {
        let asm = folded(&[("main", "lea rcx, [sf_a];lea rdx, [sf_b];call sf_b;ret"), ("sf_a", "inc eax;ret"), ("sf_b", "inc eax;ret")], true);
        assert_eq!(asm.matches("inc eax").count(), 2, "{asm}");
    }
}
