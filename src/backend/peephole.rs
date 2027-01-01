//! Peephole clean-ups of generated assembly (`-O1` and up): short runs of instructions replaced
//! by fewer that do the same. They're the same in MASM's, NASM's and FASM's syntax: instructions
//! are the lines indented by four spaces (the code generators' `emit`), labels are whole lines
//! ending in `:`, and nothing else (functions' starts and ends, data, imports) is touched.
//!
//! - `push A` then `pop A`: nothing; `push A` then `pop B` (registers): `mov B, A`
//! - `xchg rax, r11`, a load into rax, `xchg rax, r11`: the load into r11 (and the same with
//!   `eax` and `ebx` on 32-bit targets)
//! - a store of rax to a variable followed by a load of it back into rax: just the store
//! - `mov rax, rax`: nothing
//! - `cmp rbx, 0`: `test rbx, rbx`
//! - `or eax, esi` then `test eax, eax`: just the `or` (and `and`, `xor`), which sets the flags as
//!   the `test` does
//! - `imul eax, eax, 8`: `shl eax, 3`; `imul eax, eax, 5`: `lea eax, [rax+rax*4]`
//! - `sar eax, 16` then `and eax, 65535` (an unsigned 32-bit number shifted): `shr eax, 16`
//! - `mov rcx, 300`: `mov ecx, 300` (shorter, the same for a number from 0 up); `mov rcx, 0`:
//!   `xor ecx, ecx` when the flags aren't read
//! - `lea rax, [rbp-64]` then `add rax, 28`: `lea rax, [rbp-36]` (unless the flags are read next)
//! - `lea rax, [rbp-36]` then a load through rax into rax: the load from `[rbp-36]`
//! - code after a `jmp` or `ret`, up to the next label: never runs, so left out
//! - `jmp L` with `L:` next (labels between only): nothing; a jump to a label that only jumps on
//!   goes straight there

/// `asm` with its peephole clean-ups done. (`wide`: it's 64-bit code, where an address is made of 64-bit registers.)
pub fn optimize(asm: &str, wide: bool) -> String {
    // each function on its own (an empty line ends one), on several threads where there are more than a few
    let functions: Vec<&str> = asm.split_inclusive("\n\n").collect();
    let made = crate::fast::parts_of(&functions, 64, |part| {
        let mut out = String::with_capacity(part.iter().map(|f| f.len()).sum());
        part.iter().for_each(|f| one(f, wide, &mut out));
        out
    });
    made.concat()
}

/// A line of code, as it came or another in its place, taken apart once: the passes ask again and again what's on it.
#[derive(Clone)]
struct Line<'a> {
    text: std::borrow::Cow<'a, str>,
    /// where its instruction is in it (both 0 if it has none), and where its mnemonic ends
    from: u16,
    to: u16,
    word: u16,
    /// its operands: how many (none has more than 4), and where each is
    count: u8,
    all: [(u16, u16); 4],
    /// what it is, of what the passes look for (`J`, ...)
    kind: u16,
    /// made in this round of passes
    new: bool,
}

/// What a line's instruction is: one bit each.
const J: u16 = 1;
const SET: u16 = 1 << 1;
const COMPARE: u16 = 1 << 2;
const TEST: u16 = 1 << 3;
const LEA: u16 = 1 << 4;
const IMUL: u16 = 1 << 5;
const XCHG: u16 = 1 << 6;
const EXTENDED: u16 = 1 << 7;
const MOV: u16 = 1 << 8;
/// one that nothing after it is run
const ENDS: u16 = 1 << 9;
/// the first of a pair of instructions `pairs` may make another
const FIRST: u16 = 1 << 10;

impl<'a> Line<'a> {
    fn new(text: std::borrow::Cow<'a, str>) -> Line<'a> {
        let mut line = Line { text, from: 0, to: 0, word: 0, count: 0, all: [(0, 0); 4], kind: 0, new: false };
        let Some((from, to)) = place(&line.text) else { return line };
        // (no instruction is that long)
        if to > usize::from(u16::MAX) {
            return line;
        }
        let bytes = &line.text.as_bytes()[..to];
        let word = (from..to).find(|i| bytes[*i] == b' ').unwrap_or(to);
        (line.from, line.to, line.word) = (from as u16, to as u16, word as u16);
        let trimmed = |mut from: usize, mut to: usize| {
            while from < to && bytes[from] == b' ' {
                from += 1;
            }
            while from < to && bytes[to - 1] == b' ' {
                to -= 1;
            }
            (from as u16, to as u16)
        };
        if word < to {
            let mut start = word + 1;
            for i in start..to {
                if bytes[i] == b',' && bytes.get(i + 1) == Some(&b' ') && i >= start && usize::from(line.count) < 3 {
                    line.all[usize::from(line.count)] = trimmed(start, i);
                    line.count += 1;
                    start = i + 2;
                }
            }
            line.all[usize::from(line.count)] = trimmed(start, to);
            line.count += 1;
        }
        line.kind = match (bytes[from], &bytes[from..word]) {
            (_, b"mov") => MOV | FIRST,
            (_, b"lea") => LEA | FIRST,
            (_, b"cmp") => COMPARE,
            (_, b"test") => COMPARE | TEST,
            (_, b"jmp") => J | ENDS,
            (_, b"ret") if word == to => ENDS,
            (_, b"push" | b"sar" | b"shl") => FIRST,
            (_, b"imul") => IMUL,
            (_, b"xchg") => XCHG,
            (_, b"movsxd") => EXTENDED,
            (b'j', _) => J,
            (b's', word) if word.starts_with(b"set") => SET,
            _ => 0,
        };
        line
    }

    /// Another in a line's place.
    fn made(text: String) -> Line<'a> {
        Line { new: true, ..Line::new(text.into()) }
    }

    fn is(&self, kind: u16) -> bool {
        self.kind & kind != 0
    }
}

/// Where in `line` its instruction is, if it has one (indented by four spaces, and not data).
fn place(line: &str) -> Option<(usize, usize)> {
    fn data(word: &[u8]) -> bool {
        matches!(word, b"db" | b"dw" | b"dd" | b"dq" | b"rb" | b"rw" | b"rd" | b"rq" | b"times" | b"align" | b"dup")
    }
    let text = line.strip_prefix("    ")?;
    // (nearly every line is one with nothing around it)
    let (from, text) = if text.as_bytes().first().is_some_and(|c| *c > b' ') && text.as_bytes().last().is_some_and(|c| (b'!'..0x80).contains(c)) {
        (4, text)
    } else {
        (line.len() - text.trim_start().len(), text.trim())
    };
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let first = bytes.iter().position(|c| *c == b' ').unwrap_or(bytes.len());
    if data(&bytes[..first]) {
        return None;
    }
    if let Some(rest) = bytes.get(first + 1..) {
        // (none of those is longer)
        let second = rest.iter().take(6).position(|c| *c == b' ').unwrap_or(rest.len());
        if data(&rest[..second]) {
            return None;
        }
    }
    Some((from, from + bytes.len()))
}

/// `optimize` for the code of one function, at the end of `out`.
fn one(asm: &str, wide: bool, out: &mut String) {
    let mut lines: Vec<Line> = asm.lines().map(|line| Line::new(line.into())).collect();
    // each pass can make room for another (a dead `jmp` gone puts two lines side by side)
    for _ in 0..16 {
        let before = lines.len();
        lines.iter_mut().for_each(|line| line.new = false);
        lines = pairs(lines, wide);
        // (a pass is made where there's an instruction it's about: none of them makes one of another's, but `pairs`)
        let kinds = lines.iter().fold(0, |kinds, line| kinds | line.kind);
        if kinds & EXTENDED != 0 {
            lines = sign_extensions(lines);
        }
        if kinds & XCHG != 0 {
            lines = swaps(lines);
        }
        lines = dead_code(lines);
        if kinds & J != 0 {
            lines = jumps(lines);
        }
        if kinds & SET != 0 {
            lines = set_branches(lines);
        }
        if kinds & J != 0 {
            lines = jumps_over(lines);
        }
        if kinds & COMPARE != 0 {
            lines = repeated_compares(lines);
        }
        if kinds & TEST != 0 {
            lines = logic_tests(lines);
            lines = sign_tests(lines);
        }
        if kinds & LEA != 0 {
            lines = addresses_into_arguments(lines);
        }
        lines = moved_back(lines);
        if kinds & IMUL != 0 {
            lines = multiplies_by_one(lines);
        }
        if lines.len() == before && !lines.iter().any(|line| line.new) {
            break;
        }
    }
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&line.text);
    }
    out.push('\n');
}

/// The instruction on `line`, if it's one.
fn instr<'t>(line: &'t Line) -> Option<&'t str> {
    (line.to > 0).then(|| &line.text[usize::from(line.from)..usize::from(line.to)])
}

/// Its mnemonic and its operands (`mov`, [`rax`, `qword [rbp-8]`]).
fn parts<'t>(line: &'t Line) -> Option<(&'t str, Operands<'t>)> {
    let text: &'t str = &line.text;
    (line.to > 0).then(|| {
        let mut all = [""; 4];
        for (operand, (from, to)) in all.iter_mut().zip(&line.all[..usize::from(line.count)]) {
            *operand = &text[usize::from(*from)..usize::from(*to)];
        }
        (&text[usize::from(line.from)..usize::from(line.word)], Operands { count: usize::from(line.count), all })
    })
}

/// Where each `what` in `line` starts.
fn places<'t>(line: &'t str, what: &'t str) -> impl Iterator<Item = usize> + 't {
    let (bytes, what) = (line.as_bytes(), what.as_bytes());
    (0..(bytes.len() + 1).saturating_sub(what.len())).filter(move |i| bytes[*i] == what[0] && bytes[*i..].starts_with(what))
}

/// The label `line` places, if it's a label alone (`label_3:`).
fn label<'t>(line: &'t Line) -> Option<&'t str> {
    let name = line.text.strip_suffix(':')?;
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '@' | '$'))).then_some(name)
}

/// Whether `target` is somewhere a conditional jump can go: a label or a function's name, not a register's or memory's
/// address (`jmp r10`, as a call through a function pointer at a function's end is).
fn named(target: &str) -> bool {
    !target.is_empty() && !register(target) && target.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '@' | '$'))
}

/// Whether `operand` is a general-purpose register.
fn register(operand: &str) -> bool {
    matches!(
        operand.as_bytes(),
        b"rax" | b"rbx" | b"rcx" | b"rdx" | b"rsi" | b"rdi" | b"rbp" | b"rsp" | b"r8" | b"r9" | b"r10" | b"r11" | b"r12" | b"r13" | b"r14" | b"r15"
            | b"eax" | b"ebx" | b"ecx" | b"edx" | b"esi" | b"edi" | b"ebp" | b"esp"
    )
}

/// Whether `operand` is a general-purpose register's 32 bits (`eax`, `r8d`).
fn register32(operand: &str) -> bool {
    matches!(operand, "eax" | "ebx" | "ecx" | "edx" | "esi" | "edi" | "ebp")
        || operand.strip_prefix('r').and_then(|r| r.strip_suffix('d')).and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (8..=15).contains(&n))
}

/// The lowest `size` bytes (2 or 1) of a 32-bit register: `ax` or `al` of `eax`, `r8w` or `r8b` of `r8d`.
fn low_part(register: &str, size: u32) -> String {
    if let Some(numbered) = register.strip_prefix('r').and_then(|r| r.strip_suffix('d')) {
        return format!("r{numbered}{}", if size == 2 { "w" } else { "b" });
    }
    let two = &register[1..];
    match (size, two) {
        (2, _) => two.to_string(),
        (_, "si" | "di" | "bp") => format!("{two}l"),
        _ => format!("{}l", &two[..1]),
    }
}

/// An instruction's operands, as a list.
#[derive(Clone, Copy)]
struct Operands<'a> {
    count: usize,
    all: [&'a str; 4],
}

impl<'a> std::ops::Deref for Operands<'a> {
    type Target = [&'a str];
    fn deref(&self) -> &[&'a str] {
        &self.all[..self.count]
    }
}

/// `imul a, b, 1` (left by code put in place of a call, a step of 1): `mov a, b`, where nothing
/// reads the flags it sets.
fn multiplies_by_one<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut out = lines;
    for i in 0..out.len() {
        let Some((_, o)) = parts(&out[i]).filter(|_| out[i].is(IMUL)) else { continue };
        if o.len() == 3 && o[2] == "1" && register(o[0]) && register(o[1]) && flags_dead(&out, i + 1) {
            out[i] = Line::made(format!("    mov {}, {}", o[0], o[1]));
        }
    }
    out
}

/// `mov rbx, rcx` then `mov rcx, rbx`, with only moves and addresses made in other registers
/// between (an argument kept, then given on): the first alone, as the two hold the same. Of 32 bits
/// (`mov esi, edx`, `mov edx, esi`), where a call follows: what it's given has no upper half.
fn moved_back<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut out = lines;
    let mut i = 0;
    while i < out.len() {
        let copy = parts(&out[i]).filter(|(_, o)| out[i].is(MOV) && o.len() == 2 && register(o[0]) && register(o[1]) && o[0] != o[1]);
        let Some((_, o)) = copy else {
            i += 1;
            continue;
        };
        let (to, from) = (o[0], o[1]);
        let both = family(to) | family(from);
        // (whether `line` only gives a register other than these two a value, or writes to memory)
        let apart = |line: &Line| line.is(MOV | LEA) && parts(line).is_some_and(|(_, o)| o.len() == 2 && (o[0].contains('[') || families(o[0]) & both == 0));
        let back = (i + 1..out.len()).find(|j| !apart(&out[*j]));
        if let Some(j) = back
            && out[j].is(MOV)
            && parts(&out[j]).is_some_and(|(_, o)| o.len() == 2 && o[0] == from && o[1] == to)
            && (!register32(to) || (j + 1..out.len()).find(|k| !apart(&out[*k])).is_some_and(|k| instr(&out[k]).is_some_and(|text| text.starts_with("call "))))
        {
            out.remove(j);
            continue;
        }
        i += 1;
    }
    out
}

/// An address made in a register only to be moved into another right before a call (`lea rax,
/// [rsp+104]` / `mov rcx, rbx` / `mov r8, rax` / `call f`): made in that other register itself.
/// The first is rax, r10 or r11, which no call is given a value in (a C function with a variable
/// count of values is told how many are floats in al by an instruction of its own, right before
/// the call), so nothing reads it after the move; an instruction between may name neither.
fn addresses_into_arguments<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut out = lines;
    let mut i = 0;
    while i + 2 < out.len() {
        let Some((_, ops)) = parts(&out[i]).filter(|(_, o)| out[i].is(LEA) && o.len() == 2 && matches!(o[0], "rax" | "r10" | "r11")) else {
            i += 1;
            continue;
        };
        let (scratch, address) = (ops[0], ops[1]);
        let scratch_family = family(scratch);
        let address_families = families(address);
        // the move, right after or one instruction later, then the call
        let mut found = None;
        for j in [i + 1, i + 2] {
            let Some((next, (_, o))) = out.get(j).and_then(|l| instr(l).zip(parts(l))) else { break };
            if out[j].is(MOV) && o.len() == 2 && o[1] == scratch && register(o[0]) && o[0].len() > 2 && o[0].starts_with('r') {
                let target = o[0];
                let between_ok = (i + 1..j).all(|k| {
                    instr(&out[k]).is_some_and(|between| {
                        let ends = out[k].is(J) || matches!(between.split(' ').next(), Some("call" | "ret"));
                        !ends && families(between) & (scratch_family | family(target) | address_families) == 0
                    })
                });
                let then_call = out.get(j + 1).and_then(|l| instr(l)).is_some_and(|c| c.starts_with("call "));
                if between_ok && then_call && address_families & family(target) == 0 {
                    found = Some((j, format!("    lea {target}, {address}")));
                }
                break;
            }
            if families(next) & scratch_family != 0 {
                break;
            }
        }
        if let Some((j, made)) = found {
            out[i] = Line::made(made);
            out.remove(j);
        }
        i += 1;
    }
    out
}

/// `test R, R` right after `and`, `or` or `xor` into R: the flags are already set that way (the
/// carry and the overflow 0, the rest by what's in R), so the `test` goes.
fn logic_tests<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    for line in lines {
        if line.is(TEST)
            && let Some((_, o)) = parts(&line)
            && o.len() == 2
            && o[0] == o[1]
            && !o[0].contains('[')
            && let Some((before, b)) = out.last().and_then(parts)
            && matches!(before, "and" | "or" | "xor")
            && b.len() == 2
            && b[0] == o[0]
        {
            continue;
        }
        out.push(line);
    }
    out
}

/// `test R, R` right after an addition or a subtraction into R, where all that's asked is R's sign or whether it's 0: the flags
/// say both already, so the `test` goes, and `l` (which asks for the overflow too, 0 after a `test`) is `s`, `ge` is `ns`.
fn sign_tests<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut out = lines;
    let mut i = 1;
    while i < out.len() {
        let tested = parts(&out[i]).filter(|(_, o)| out[i].is(TEST) && o.len() == 2 && o[0] == o[1] && register(o[0])).map(|(_, o)| o[0]);
        let summed = |reg: &str| parts(&out[i - 1]).is_some_and(|(name, o)| matches!(name, "add" | "sub" | "inc" | "dec" | "neg") && o.first() == Some(&reg));
        if tested.is_some_and(summed)
            && let Some(readers) = by_sign(&out, i + 1)
        {
            for (at, line) in readers {
                out[at] = Line::made(line);
            }
            out.remove(i);
            continue;
        }
        i += 1;
    }
    out
}

/// The instructions from line `from` on that read the flags, asking for the sign alone (and where they are), if each may and
/// nothing reads the flags after them.
fn by_sign(lines: &[Line], from: usize) -> Option<Vec<(usize, String)>> {
    let mut readers = Vec::new();
    let mut at = from;
    while !flags_dead(lines, at) {
        let line = instr(lines.get(at)?)?;
        if reads_flags(line) {
            let (name, rest) = line.split_once(' ')?;
            let (kind, cc) = ["cmov", "set", "j"].iter().find_map(|kind| name.strip_prefix(kind).map(|cc| (*kind, cc)))?;
            let cc = match cc {
                "e" | "ne" | "s" | "ns" => cc,
                "l" => "s",
                "ge" => "ns",
                _ => return None,
            };
            readers.push((at, format!("    {kind}{cc} {rest}")));
        } else if !matches!(line.split(' ').next(), Some("mov" | "movzx" | "movsx" | "movsxd" | "lea")) {
            return None;
        }
        at += 1;
    }
    (!readers.is_empty()).then_some(readers)
}

/// Two instructions side by side, simplified.
fn pairs<'a>(lines: Vec<Line<'a>>, wide: bool) -> Vec<Line<'a>> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        if lines[i].is(FIRST)
            && let (Some((ma, oa)), Some((mb, ob))) = (parts(&lines[i]), lines.get(i + 1).and_then(parts))
        {
            // push A / pop B
            if ma == "push" && mb == "pop" && oa.len() == 1 && ob.len() == 1 && register(oa[0]) && register(ob[0]) {
                if oa[0] != ob[0] {
                    out.push(Line::made(format!("    mov {}, {}", ob[0], oa[0])));
                }
                i += 2;
                continue;
            }
            // lea R, [M] / add R, n: lea R, [M+n]
            if ma == "lea" && oa.len() == 2 && matches!(mb, "add" | "sub") && ob.len() == 2 && ob[0] == oa[0]
                && let Ok(n) = ob[1].parse::<i64>()
                && let Some(moved) = offset(oa[1], if mb == "add" { n } else { -n })
                && flags_dead(&lines, i + 2)
            {
                out.push(Line::made(format!("    lea {}, {moved}", oa[0])));
                i += 2;
                continue;
            }
            // sar R, k / and R, 2^(32 - k) - 1 (32 bits): shr R, k (an unsigned number shifted:
            // the sign's copies cleared; the flags they leave differ, so only where those aren't
            // read)
            if ma == "sar" && mb == "and" && oa.len() == 2 && ob.len() == 2 && oa[0] == ob[0] && register32(oa[0])
                && let Ok(k) = oa[1].parse::<u32>()
                && (1..32).contains(&k)
                && ob[1].parse::<i64>() == Ok((1i64 << (32 - k)) - 1)
                && flags_dead(&lines, i + 2)
            {
                out.push(Line::made(format!("    shr {}, {k}", oa[0])));
                i += 2;
                continue;
            }
            // mov R, [rsp+n] / mov [rsp+n], R: what's there is there (two values that share a place in the frame); nor is it read if R
            // gets something else next
            if ma == "mov" && mb == "mov" && oa.len() == 2 && ob.len() == 2 && oa[0] == ob[1] && oa[1] == ob[0] && oa[1].contains("[rsp") && register(oa[0]) {
                let other = lines.get(i + 2).and_then(parts).is_some_and(|(m, o)| m == "mov" && o.len() == 2 && o[0] == oa[0] && families(o[1]) & family(oa[0]) == 0);
                if !other {
                    out.push(lines[i].clone());
                }
                i += 2;
                continue;
            }
            // shl R, 32 / shr R, 32 (64 bits): the lower half of it alone, `mov eax, eax`; of what was copied to it just before,
            // `mov eax, ecx` in place of all three
            if ma == "shl" && mb == "shr" && oa.len() == 2 && ob.len() == 2 && oa[0] == ob[0] && oa[1] == "32" && ob[1] == "32"
                && let Some(half) = low_half(oa[0])
                && flags_dead(&lines, i + 2)
            {
                let copied = out.last().filter(|line| line.is(MOV)).and_then(parts).and_then(|(_, o)| (o.len() == 2 && o[0] == oa[0]).then(|| low_half(o[1])).flatten());
                if let Some(from) = copied {
                    out.pop();
                    out.push(Line::made(format!("    mov {half}, {from}")));
                } else {
                    out.push(Line::made(format!("    mov {half}, {half}")));
                }
                i += 2;
                continue;
            }
            // (and by 16 or 24, what's left of it taken alone: `movzx eax, ax`)
            if ma == "sar" && mb == "movzx" && oa.len() == 2 && ob.len() == 2 && oa[0] == ob[0] && register32(oa[0])
                && ((oa[1] == "16" && ob[1] == low_part(oa[0], 2)) || (oa[1] == "24" && ob[1] == low_part(oa[0], 1)))
                && flags_dead(&lines, i + 2)
            {
                out.push(Line::made(format!("    shr {}, {}", oa[0], oa[1])));
                i += 2;
                continue;
            }
            // lea R, [M] / a load of [R] into R: the load from [M]
            if ma == "lea" && oa.len() == 2 && matches!(mb, "mov" | "movsxd" | "movzx" | "movsx") && ob.len() == 2
                && (ob[0] == oa[0] || (oa[0] == "rax" && ob[0] == "eax"))
                && let Some(size) = ob[1].strip_suffix(&format!("[{}]", oa[0]))
                && oa[1].starts_with('[')
            {
                out.push(Line::made(format!("    {mb} {}, {size}{}", ob[0], oa[1])));
                i += 2;
                continue;
            }
            // a store of rax (eax) to memory, then a load of the same back into it
            if ma == "mov" && oa.len() == 2 && mb.starts_with("mov") && ob.len() == 2 {
                let stored = memory(oa[0]);
                let loaded = memory(ob[1]);
                // an int's 4 bytes stored and read back sign-extended: extended from eax
                if oa[1] == "eax" && ob[0] == "rax" && mb == "movsxd" && stored.is_some() && stored == loaded {
                    out.push(lines[i].clone());
                    out.push(Line::made("    movsxd rax, eax".to_string()));
                    i += 2;
                    continue;
                }
                let reloads = match (oa[1], ob[0], mb) {
                    ("rax", "rax", "movsxd" | "mov") => true,
                    ("eax", "eax", "mov") => true,
                    _ => false,
                };
                if reloads && stored.is_some() && stored == loaded && !oa[0].contains("byte") {
                    out.push(lines[i].clone());
                    i += 2;
                    continue;
                }
            }
        }
        if lines[i].is(MOV | IMUL | COMPARE)
            && let Some((m, o)) = parts(&lines[i])
        {
            // mov rax, rax (a 64-bit register to itself; `mov eax, eax` clears the upper half)
            if m == "mov" && o.len() == 2 && o[0] == o[1] && o[0].starts_with('r') && register(o[0]) {
                i += 1;
                continue;
            }
            // imul R, R, 2^k: shl R, k; imul R, R, 3|5|9: lea R, [R+R*2|4|8] (faster; the flags they
            // leave differ, so only where those aren't read)
            if m == "imul" && o.len() == 3 && o[0] == o[1] && register(o[0])
                && let Ok(by) = o[2].parse::<i64>()
                && flags_dead(&lines, i + 1)
            {
                let wide = if wide && o[0].starts_with('e') { format!("r{}", &o[0][1..]) } else { o[0].to_string() };
                let replaced = match by {
                    2 | 4 | 8 | 16 | 32 | 64 | 128 | 256 | 512 | 1024 | 2048 | 4096 => Some(format!("    shl {}, {}", o[0], by.trailing_zeros())),
                    3 | 5 | 9 => Some(format!("    lea {}, [{wide}+{wide}*{}]", o[0], by - 1)),
                    _ => None,
                };
                if let Some(replaced) = replaced {
                    out.push(Line::made(replaced));
                    i += 1;
                    continue;
                }
            }
            // cmp R, 0: test R, R (shorter; the same flags)
            if m == "cmp" && o.len() == 2 && o[1] == "0" && register(o[0]) {
                out.push(Line::made(format!("    test {0}, {0}", o[0])));
                i += 1;
                continue;
            }
            // mov R, 0: xor R, R (shorter; it changes the flags, so only if they aren't read)
            if m == "mov" && o.len() == 2 && o[1] == "0"
                && let Some(low) = low_half(o[0])
                && flags_dead(&lines, i + 1)
            {
                out.push(Line::made(format!("    xor {low}, {low}")));
                i += 1;
                continue;
            }
            // mov R64, n for a number from 0 up: mov R32, n (two bytes shorter in MASM's and FASM's
            // hands; writing the low half clears the upper one)
            if m == "mov" && o.len() == 2 && o[0].starts_with('r') && o[1].starts_with(|c: char| c.is_ascii_digit())
                && o[1].parse::<i64>().is_ok_and(|n| (0..=i64::from(i32::MAX)).contains(&n))
                && let Some(low) = low_half(o[0])
            {
                out.push(Line::made(format!("    mov {low}, {}", o[1])));
                i += 1;
                continue;
            }
        }
        out.push(lines[i].clone());
        i += 1;
    }
    out
}

/// The 32-bit register `xor` clears to clear general register `register` (writing the low 32 bits
/// clears the upper ones): `rax` and `eax` are `eax`, `r8` is `r8d`.
fn low_half(register: &str) -> Option<String> {
    if !self::register(register) || matches!(register, "rsp" | "rbp" | "esp" | "ebp") {
        return None;
    }
    Some(match register.strip_prefix('r') {
        Some(n) if n.starts_with(|c: char| c.is_ascii_digit()) => format!("{register}d"),
        Some(rest) => format!("e{rest}"),
        None => register.to_string(),
    })
}

/// The register a name is part of, as a bit (`eax`, `ax` and `al` are part of `rax`; `r8d` of `r8`): 0 if it's none's.
fn family(name: &str) -> u32 {
    1 << match name.as_bytes() {
        b"rax" | b"eax" | b"ax" | b"al" | b"ah" => 0,
        b"rbx" | b"ebx" | b"bx" | b"bl" | b"bh" => 1,
        b"rcx" | b"ecx" | b"cx" | b"cl" | b"ch" => 2,
        b"rdx" | b"edx" | b"dx" | b"dl" | b"dh" => 3,
        b"rsi" | b"esi" | b"si" | b"sil" => 4,
        b"rdi" | b"edi" | b"di" | b"dil" => 5,
        b"rbp" | b"ebp" | b"bp" | b"bpl" => 6,
        b"rsp" | b"esp" | b"sp" | b"spl" => 7,
        [b'r', digit @ b'8'..=b'9'] | [b'r', digit @ b'8'..=b'9', b'd' | b'w' | b'b'] => digit - b'0',
        [b'r', b'1', digit @ b'0'..=b'5'] | [b'r', b'1', digit @ b'0'..=b'5', b'd' | b'w' | b'b'] => 10 + digit - b'0',
        _ => return 0,
    }
}

/// The registers named in `operand` (`dword [rbx+rax*4]`: `rbx` and `rax`), a bit each (see `family`).
fn families(operand: &str) -> u32 {
    let letter = |c: &u8| c.is_ascii_alphanumeric() || *c >= 0x80;
    operand.as_bytes().split(|c| !letter(c)).filter(|word| (2..=4).contains(&word.len())).fold(0, |all, word| all | std::str::from_utf8(word).map_or(0, family))
}

/// A comparison made again, nothing between changing the flags or what it compares (`cmp a, b` /
/// `setl r8b` / `cmp a, b` / `cmovl ...`): it goes. Moves, `lea`, `set` and `cmov` leave the flags,
/// and so does a conditional jump for what follows it (`cmp a, b` / `je` / `cmp a, b` / `setg`).
fn repeated_compares<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    // the last comparison (where it is in `out`), the registers it reads, and whether it reads memory
    let mut last: Option<(usize, u32, bool)> = None;
    for line in lines {
        let Some((mnemonic, ops)) = parts(&line) else {
            last = None;
            out.push(line);
            continue;
        };
        if line.is(COMPARE) {
            if last.is_some_and(|(at, ..)| instr(&out[at]) == instr(&line)) {
                continue;
            }
            last = Some((out.len(), ops.iter().fold(0, |all, o| all | families(o)), ops.iter().any(|o| o.contains('['))));
            out.push(line);
            continue;
        }
        if let Some((_, read, memory)) = last {
            let keeps = matches!(mnemonic, "mov" | "lea" | "movzx" | "movsx" | "movsxd") || line.is(SET) || mnemonic.starts_with("cmov") || (line.is(J) && mnemonic != "jmp");
            let to = ops.first().copied().unwrap_or_default();
            let changes = if to.contains('[') { memory } else { families(to) & read != 0 };
            if !keeps || changes {
                last = None;
            }
        }
        out.push(line);
    }
    out
}

/// Whether the flags are no longer needed at line `from` of `lines`: an instruction that sets them
/// (or a call or `ret`) comes before any that reads them. A label, a jump or an instruction not
/// known here counts as reading them.
fn flags_dead(lines: &[Line], from: usize) -> bool {
    const SET: &[&str] = &["cmp", "test", "xor", "and", "or", "add", "sub", "neg", "imul", "idiv", "sahf", "comisd", "ucomisd", "comiss", "ucomiss"];
    const KEEP: &[&str] = &["mov", "movsxd", "movzx", "movsx", "lea", "push", "pop", "xchg", "cdq", "cqo", "movq", "movsd", "movss", "shl", "sar", "shr", "nop"];
    for line in lines.iter().skip(from) {
        let Some(instruction) = instr(line) else { return false };
        let mnemonic = instruction.split(' ').next().unwrap_or_default();
        if reads_flags(instruction) {
            return false;
        }
        if SET.contains(&mnemonic) || mnemonic == "call" || mnemonic == "ret" {
            return true;
        }
        // x87 instructions (but fcomi and fucomi, which set the flags) and conversions leave them
        let keeps = KEEP.contains(&mnemonic) || mnemonic.starts_with("cvt") || (mnemonic.starts_with('f') && !mnemonic.contains("comi"));
        if !keeps {
            return false;
        }
    }
    false
}

/// The opposite condition's letters: `e` for `ne`, `ge` for `l`, ...
fn opposite(cc: &str) -> Option<&'static str> {
    const PAIRS: [(&str, &str); 10] = [("e", "ne"), ("z", "nz"), ("l", "ge"), ("le", "g"), ("b", "ae"), ("be", "a"), ("s", "ns"), ("o", "no"), ("p", "np"), ("c", "nc")];
    PAIRS.iter().find_map(|(a, b)| if *a == cc { Some(*b) } else if *b == cc { Some(*a) } else { None })
}

/// A conditional jump over a `jmp`, `jl A` / `jmp B` / `A:`, is the opposite conditional jump:
/// `jge B` / `A:` (labels in between, that nothing jumps to, go).
fn jumps_over<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    // (the jump over, the `jmp`, and what's in place of both)
    let mut found: Vec<(usize, usize, String)> = Vec::new();
    let mut referenced: Option<crate::fast::HashSet<&str>> = None;
    let mut i = 0;
    while i < lines.len() {
        if lines[i].is(J)
            && let Some((m, o)) = parts(&lines[i])
            && m != "jmp"
            && o.len() == 1
            // unused labels, then `jmp B`, then labels with `A:` among them
            && let Some(k) = (i + 1..lines.len()).find(|k| label(&lines[*k]).is_none())
            && let Some(b) = instr(&lines[k]).and_then(|l| l.strip_prefix("jmp ")).filter(|to| named(to))
            && lines[k + 1..].iter().map_while(label).any(|l| l == o[0])
            && let Some(cc) = m.strip_prefix('j').and_then(opposite)
        {
            // (the labels a table has, too)
            let table = |line: &'_ Line<'_>| line.to == 0 && line.text.starts_with("    dd ");
            let referenced = referenced.get_or_insert_with(|| {
                let of_tables = lines.iter().filter(|line| table(line)).flat_map(|line| line.text[7..].split([',', '-', ' ']));
                lines.iter().filter_map(instr).filter_map(|i| i.split_once(' ').map(|(_, o)| o.trim())).chain(of_tables).collect()
            });
            if !lines[i + 1..k].iter().filter_map(label).any(|l| referenced.contains(l)) {
                found.push((i, k, format!("    j{cc} {b}")));
                i = k + 1;
                continue;
            }
        }
        i += 1;
    }
    let mut found = found.into_iter().peekable();
    let mut out: Vec<Line> = Vec::with_capacity(if found.peek().is_some() { lines.len() } else { 0 });
    if found.peek().is_none() {
        return lines;
    }
    for (i, line) in lines.into_iter().enumerate() {
        match found.peek() {
            Some((from, to, _)) if (*from..=*to).contains(&i) => {
                if i == *to {
                    out.extend(found.next().map(|(.., made)| Line::made(made)));
                }
            }
            _ => out.push(line),
        }
    }
    out
}

/// A condition kept as a 0 or 1 and tested right away, `cmp eax, 102` / `sete bl` / `test ebx,
/// ebx` / `je L`, jumps on the comparison itself: `setcc` leaves the flags as they were, so `jne L`
/// does what `test` / `je` did (the 0 or 1 is still made, for what else reads it).
fn set_branches<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    fn same(cc: &str) -> Option<&'static str> {
        opposite(cc).and_then(opposite)
    }
    // the 32-bit register a byte register is the low part of
    fn whole(byte: &str) -> Option<String> {
        Some(match byte {
            "al" | "bl" | "cl" | "dl" => format!("e{}x", &byte[..1]),
            "sil" | "dil" | "bpl" => format!("e{}", &byte[..2]),
            _ => format!("{}d", byte.strip_suffix('b').filter(|r| r.starts_with('r'))?),
        })
    }
    let mut out = lines;
    let mut i = 0;
    while i < out.len() {
        let Some((mnemonic, operands)) = parts(&out[i]).filter(|_| out[i].is(SET)) else {
            i += 1;
            continue;
        };
        let (Some(cc), [byte]) = (mnemonic.strip_prefix("set"), &*operands) else {
            i += 1;
            continue;
        };
        let Some(reg) = whole(byte) else {
            i += 1;
            continue;
        };
        // (past a `movzx` of it)
        let mut at = i + 1;
        if out.get(at).and_then(|l| instr(l)).is_some_and(|l| l == format!("movzx {reg}, {byte}")) {
            at += 1;
        }
        let tested = out.get(at).and_then(|l| instr(l)).is_some_and(|l| l == format!("test {reg}, {reg}"));
        let jump = out.get(at + 1).and_then(parts);
        if let (true, Some((j @ ("je" | "jne"), target)), Some(cc_same), Some(cc_not)) = (tested, jump, same(cc), opposite(cc))
            && target.len() == 1
            && flags_dead(&out, at + 2)
        {
            let letters = if j == "je" { cc_not } else { cc_same };
            let indent = &out[at + 1].text[..usize::from(out[at + 1].from)];
            out[at + 1] = Line::made(format!("{indent}j{letters} {}", target[0]));
            out.remove(at);
        }
        i += 1;
    }
    out
}

/// Whether `instruction` reads the flags (a conditional jump, `setcc`, `cmovcc`, ...).
fn reads_flags(instruction: &str) -> bool {
    let mnemonic = instruction.split(' ').next().unwrap_or_default();
    (mnemonic.starts_with('j') && mnemonic != "jmp")
        || ["set", "cmov", "adc", "sbb", "pushf", "lahf", "rcl", "rcr"].iter().any(|m| mnemonic.starts_with(m))
}

/// Memory operand `[...]` moved on by `by` bytes: `[rbp-64]` by 28 is `[rbp-36]`, `[rel sf_x]` by
/// 8 is `[rel sf_x+8]`.
fn offset(operand: &str, by: i64) -> Option<String> {
    let inside = operand.strip_prefix('[')?.strip_suffix(']')?;
    let (base, n) = match inside.find(['+', '-']) {
        Some(at) => (&inside[..at], inside[at..].parse::<i64>().ok()?),
        None => (inside, 0),
    };
    if !register(base) {
        return (!inside.contains('*') && by.unsigned_abs() < 1 << 30).then(|| format!("[{inside}{by:+}]"));
    }
    // (32 bits are what an instruction has for it)
    let total = n + by;
    i32::try_from(total).ok()?;
    Some(if total == 0 { format!("[{base}]") } else { format!("[{base}{total:+}]") })
}

/// `movsxd rax, eax` left out where the upper half of rax isn't read before an instruction writes
/// eax (which clears that half whatever it held): `imul eax, eax, 75` / `movsxd rax, eax` /
/// `add eax, 74` needs no sign extension in between. Instructions that only read eax, or don't
/// touch rax at all, may come between; a label, a jump, a call or any use of rax as 64 bits keeps
/// the `movsxd`.
fn sign_extensions<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut keep = vec![true; lines.len()];
    // (a load that's sign-extended for nothing is a plain 32-bit load: `mov eax, ...`)
    let mut plain: Vec<Option<Line>> = vec![None; lines.len()];
    for i in 0..lines.len() {
        let Some(source) = instr(&lines[i]).filter(|_| lines[i].is(EXTENDED)).and_then(|l| l.strip_prefix("movsxd rax, ")) else { continue };
        if source.contains("rax") {
            continue;
        }
        for line in &lines[i + 1..] {
            let Some((instruction, (mnemonic, operands))) = instr(line).zip(parts(line)) else { break };
            if mnemonic.starts_with('j') || matches!(mnemonic, "call" | "ret" | "push" | "pop" | "xchg" | "cqo") || instruction.contains("rax") {
                break;
            }
            let writes_eax = operands.first() == Some(&"eax")
                && matches!(mnemonic, "mov" | "movzx" | "movsx" | "add" | "sub" | "imul" | "and" | "or" | "xor" | "neg" | "not" | "shl" | "sar" | "shr" | "lea");
            if writes_eax || mnemonic == "idiv" {
                if source == "eax" {
                    keep[i] = false;
                } else {
                    plain[i] = Some(Line::made(format!("    mov eax, {source}")));
                }
                break;
            }
            // anything else only reads eax (or parts of it), or leaves rax alone
            let reads_part = operands.iter().skip(1).any(|o| o.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "ax" | "al" | "ah")));
            if reads_part && !matches!(mnemonic, "mov" | "cmp" | "test" | "add" | "sub" | "and" | "or" | "xor") {
                break;
            }
            if operands.first().is_some_and(|o| matches!(*o, "ax" | "al" | "ah")) {
                break; // a write to part of eax keeps the rest, the upper half too
            }
        }
    }
    lines.into_iter().zip(keep).zip(plain).filter_map(|((line, keep), plain)| keep.then(|| plain.unwrap_or(line))).collect()
}

/// The address in a memory operand (`qword [rbp-8]`, `dword ptr [rbp-8]`): `[rbp-8]`.
fn memory(operand: &str) -> Option<&str> {
    let start = operand.find('[')?;
    operand.ends_with(']').then(|| &operand[start..])
}

/// `xchg rax, r11` / a load into rax / `xchg rax, r11`: the load into r11 (32-bit: `eax`, `ebx`).
fn swaps<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let three = (instr(&lines[i]).filter(|_| lines[i].is(XCHG)), lines.get(i + 1).filter(|l| l.to > 0), lines.get(i + 2).and_then(instr));
        if let (Some(a), Some(load), Some(c)) = three
            && a == c
            && let Some(moved) = match a {
                "xchg rax, r11" => into(load, &[("rax", "r11"), ("eax", "r11d")], &["rax", "eax", "ax", "al", "ah", "r11", "r11d", "r11w", "r11b"]),
                "xchg eax, ebx" => into(load, &[("eax", "ebx")], &["eax", "ax", "al", "ah", "ebx", "bx", "bl", "bh"]),
                _ => None,
            }
        {
            out.push(Line::made(format!("    {moved}")));
            i += 3;
            continue;
        }
        out.push(lines[i].clone());
        i += 1;
    }
    out
}

/// Load `load` (into the first register of a pair in `renames`) made to load into the second, if
/// it doesn't read either register in `swapped` (between the swaps each holds the other's value):
/// it reads memory, a number, a label or another register (a variable's).
fn into(load: &Line, renames: &[(&str, &str)], swapped: &[&str]) -> Option<String> {
    let (m, o) = parts(load)?;
    if !matches!(m, "mov" | "movsxd" | "movzx" | "movsx" | "lea") || o.len() != 2 {
        return None;
    }
    let (_, to) = renames.iter().find(|(from, _)| *from == o[0])?;
    let source = o[1];
    if source.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| swapped.contains(&w)) {
        return None;
    }
    Some(format!("{m} {to}, {source}"))
}

/// Instructions after a `jmp` or `ret`, up to the next label something names (or anything else): never
/// run.
fn dead_code<'a>(mut lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    // (looked for once there's a label to ask it of)
    let names = |lines: &[Line]| {
        let mut named: crate::fast::HashSet<String> = crate::fast::HashSet::default();
        for line in lines.iter().filter(|l| label(l).is_none()) {
            for at in places(&line.text, "label_") {
                named.insert(line.text[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect());
            }
        }
        named
    };
    // (whether there's anything after one, and a label to ask that of)
    let (mut after, mut any, mut asked) = (false, false, false);
    for line in &lines {
        let here = after && line.to == 0 && line.text.starts_with("label_") && label(line).is_some();
        any |= here || after && line.to > 0;
        asked |= here;
        // (what's after what's left out, too)
        after = if line.to > 0 { after || line.is(ENDS) } else { here };
    }
    if !any {
        return lines;
    }
    let named = if asked { names(&lines) } else { crate::fast::HashSet::default() };
    let mut dead = false;
    lines.retain(|line| {
        if dead && label(line).is_some_and(|l| l.starts_with("label_") && !named.contains(l)) {
            return false;
        }
        if line.to == 0 {
            dead = false;
            return true;
        }
        if dead {
            return false;
        }
        dead = line.is(ENDS);
        true
    });
    lines
}

/// Jumps to the next line left out, and jumps to a jump sent to where that one goes.
fn jumps<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    // where each label's code jumps straight on to, if it starts with a `jmp`
    let mut on: crate::fast::HashMap<&str, &str> = crate::fast::HashMap::default();
    let mut names: Vec<&str> = Vec::new();
    for line in &lines {
        if line.to == 0
            && let Some(name) = label(line)
        {
            names.push(name);
            continue;
        }
        if !names.is_empty() {
            if let Some(target) = instr(line).and_then(|i| i.strip_prefix("jmp ")) {
                names.iter().for_each(|name| {
                    on.insert(*name, target);
                });
            }
            names.clear();
        }
    }
    let follow = |target: &'_ str| {
        let mut at = on.get(target).copied()?;
        for _ in 1..8 {
            match on.get(at) {
                Some(next) if *next != at => at = *next,
                _ => break,
            }
        }
        (at != target).then(|| at.to_string())
    };
    // (each jump that goes, or goes elsewhere)
    let mut other: Vec<(usize, Option<String>)> = Vec::new();
    for (i, line) in lines.iter().enumerate().filter(|(_, line)| line.is(J)) {
        if let Some(target) = instr(line).and_then(|i| i.strip_prefix("jmp ")) {
            // `jmp L` with only labels before `L:`
            if lines[i + 1..].iter().map_while(label).any(|l| l == target) {
                other.push((i, None));
            } else if let Some(to) = follow(target) {
                other.push((i, Some(format!("    jmp {to}"))));
            }
        } else if let Some((m, o)) = parts(line)
            && o.len() == 1
            && let Some(to) = follow(o[0]).filter(|to| named(to))
        {
            other.push((i, Some(format!("    {m} {to}"))));
        }
    }
    let mut lines = lines;
    let mut gone: Vec<usize> = Vec::new();
    for (i, made) in other {
        match made {
            Some(made) => lines[i] = Line::made(made),
            None => gone.push(i),
        }
    }
    if !gone.is_empty() {
        let (mut at, mut next) = (0, gone.iter().peekable());
        lines.retain(|_| {
            at += 1;
            next.next_if(|i| **i == at - 1).is_none()
        });
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(lines: &[&str]) -> Vec<String> {
        let asm: String = lines.iter().map(|l| format!("{l}\n")).collect();
        optimize(&asm, !asm.contains("esp")).lines().map(str::to_string).collect()
    }

    #[test]
    fn code_nothing_jumps_to() {
        assert_eq!(clean(&["    je f", "    jmp g", "label_4:", "    jmp f"]), vec!["    je f", "    jmp g"]);
        // (a conditional jump can't go to where a register says)
        let kept = ["    je label_4", "    jmp r10", "label_4:", "    ret"];
        assert_eq!(clean(&kept), kept.to_vec());
        let kept = ["    je label_4", "    ret", "label_4:", "    jmp r10"];
        assert_eq!(clean(&kept), kept.to_vec());
        // (a label a table names)
        let kept = ["    jmp rax", "label_4:", "    ret", "    dd label_4"];
        assert_eq!(clean(&kept), kept.to_vec());
    }

    #[test]
    fn push_pop() {
        assert_eq!(clean(&["    push rax", "    pop rax", "    ret"]), vec!["    ret"]);
        assert_eq!(clean(&["    push rax", "    pop r11"]), vec!["    mov r11, rax"]);
        // not a register: kept
        assert_eq!(clean(&["    push 5", "    pop rax"]), vec!["    push 5", "    pop rax"]);
    }

    #[test]
    fn swaps_load_straight_in() {
        assert_eq!(clean(&["    xchg rax, r11", "    movsxd rax, dword [rbp-8]", "    xchg rax, r11"]), vec!["    movsxd r11, dword [rbp-8]"]);
        assert_eq!(clean(&["    xchg eax, ebx", "    mov eax, dword ptr [ebp-8]", "    xchg eax, ebx"]), vec!["    mov ebx, dword ptr [ebp-8]"]);
        // reading the register it writes: kept
        for kept in [
            ["    xchg rax, r11", "    mov rax, qword [rax]", "    xchg rax, r11"],
            ["    xchg rax, r11", "    movsxd rax, dword [r11+8]", "    xchg rax, r11"],
            ["    xchg eax, ebx", "    mov eax, dword ptr [ebx]", "    xchg eax, ebx"],
        ] {
            assert_eq!(clean(&kept), kept.to_vec());
        }
        // a variable whose name only contains a register's, or in another register: fine
        assert_eq!(clean(&["    xchg rax, r11", "    movsxd rax, dword [rel sf_balance]", "    xchg rax, r11"]), vec!["    movsxd r11, dword [rel sf_balance]"]);
        assert_eq!(clean(&["    xchg rax, r11", "    movsxd rax, ebx", "    xchg rax, r11"]), vec!["    movsxd r11, ebx"]);
        assert_eq!(clean(&["    xchg eax, ebx", "    mov eax, esi", "    xchg eax, ebx"]), vec!["    mov ebx, esi"]);
        let kept = ["    xchg eax, ebx", "    mov eax, ebx", "    xchg eax, ebx"];
        assert_eq!(clean(&kept), kept.to_vec());
    }

    #[test]
    fn addresses() {
        assert_eq!(clean(&["    lea rax, [rbp-64]", "    add rax, 28", "    movsxd rax, dword [rax]", "    ret"]), vec!["    movsxd rax, dword [rbp-36]", "    ret"]);
        assert_eq!(clean(&["    lea eax, [ebp-8]", "    add eax, 8", "    mov eax, dword ptr [eax]", "    ret"]), vec!["    mov eax, dword ptr [ebp]", "    ret"]);
        assert_eq!(clean(&["    lea rax, [rbp-9]", "    movzx eax, byte [rax]"]), vec!["    movzx eax, byte [rbp-9]"]);
        assert_eq!(clean(&["    lea rax, [rel sf_g]", "    sub rax, 4", "    push rax", "    call f"]), vec!["    lea rax, [rel sf_g-4]", "    push rax", "    call f"]);
        // the flags read next, an index register, a load into another register: kept
        for kept in [
            vec!["    lea rax, [rbp-8]", "    add rax, 8", "    jz a"],
            vec!["    lea rax, [rbp+rcx*4]", "    add rax, 8", "    push rax"],
            vec!["    lea rax, [rbp-8]", "    mov rcx, qword [rax]"],
        ] {
            assert_eq!(clean(&kept), kept);
        }
    }

    #[test]
    fn short_numbers() {
        assert_eq!(clean(&["    mov rcx, 300", "    mov r8, 2147483647", "    call f"]), vec!["    mov ecx, 300", "    mov r8d, 2147483647", "    call f"]);
        // negative, too big, a 32-bit register already, memory: kept
        for kept in [
            vec!["    mov rcx, -1", "    call f"],
            vec!["    mov rcx, 2147483648", "    call f"],
            vec!["    mov ecx, 5", "    call f"],
            vec!["    mov qword [rbp-8], 5", "    call f"],
        ] {
            assert_eq!(clean(&kept), kept);
        }
    }

    #[test]
    fn needless_sign_extensions() {
        assert_eq!(clean(&["    imul eax, eax, 75", "    movsxd rax, eax", "    add eax, 74", "    movsxd rax, eax", "    ret"]), vec!["    imul eax, eax, 75", "    add eax, 74", "    movsxd rax, eax", "    ret"]);
        assert_eq!(clean(&["    movsxd rax, eax", "    mov ecx, 7", "    cdq", "    idiv ecx", "    ret"]), vec!["    mov ecx, 7", "    cdq", "    idiv ecx", "    ret"]);
        assert_eq!(clean(&["    mov dword [rbx], eax", "    movsxd rax, dword [rbx]", "    ret"]), vec!["    mov dword [rbx], eax", "    movsxd rax, eax", "    ret"]);
        assert_eq!(clean(&["    movsxd rax, dword [rbx+8]", "    imul eax, eax, 24", "    ret"]), vec!["    mov eax, dword [rbx+8]", "    imul eax, eax, 24", "    ret"]);
        assert_eq!(clean(&["    movsxd rax, esi", "    mov ecx, 24", "    cdq", "    idiv ecx", "    ret"]), vec!["    mov eax, esi", "    mov ecx, 24", "    cdq", "    idiv ecx", "    ret"]);
        // rax read as 64 bits, a label, a jump, a call, a part of eax written: kept
        for kept in [
            vec!["    movsxd rax, eax", "    mov r11, rax", "    add eax, 1"],
            vec!["    movsxd rax, eax", "    cmp rax, 5", "    mov eax, 1"],
            vec!["    movsxd rax, eax", "a:", "    mov eax, 1"],
            vec!["    movsxd rax, eax", "    jne a", "    mov eax, 1"],
            vec!["    movsxd rax, eax", "    call f", "    mov eax, 1"],
            vec!["    movsxd rax, eax", "    sete al", "    mov eax, 1"],
            vec!["    movsxd rax, eax", "    mov ecx, 1"],
        ] {
            assert_eq!(clean(&kept), kept);
        }
    }

    #[test]
    fn multiplies() {
        assert_eq!(clean(&["    imul eax, eax, 8", "    ret"]), vec!["    shl eax, 3", "    ret"]);
        assert_eq!(clean(&["    imul rax, rax, 4", "    ret"]), vec!["    shl rax, 2", "    ret"]);
        // (64-bit code: an address is made of 64-bit registers, whether or not the code names rsp)
        assert_eq!(clean(&["    imul eax, eax, 3", "    ret"]), vec!["    lea eax, [rax+rax*2]", "    ret"]);
        assert_eq!(clean(&["    sub rsp, 8", "    imul eax, eax, 5", "    ret"]), vec!["    sub rsp, 8", "    lea eax, [rax+rax*4]", "    ret"]);
        assert_eq!(clean(&["    sub rsp, 8", "    imul ebx, ebx, 9", "    ret"]), vec!["    sub rsp, 8", "    lea ebx, [rbx+rbx*8]", "    ret"]);
        // (32-bit code)
        assert_eq!(clean(&["    sub esp, 8", "    imul eax, eax, 3", "    ret"]), vec!["    sub esp, 8", "    lea eax, [eax+eax*2]", "    ret"]);
        // another factor, another register, the flags read: kept
        for kept in [vec!["    imul eax, eax, 24", "    ret"], vec!["    imul eax, ebx, 8", "    ret"], vec!["    imul eax, eax, 8", "    jo a"]] {
            assert_eq!(clean(&kept), kept);
        }
    }

    #[test]
    fn unsigned_shifts() {
        assert_eq!(clean(&["    sar eax, 16", "    and eax, 65535", "    xor ecx, eax"]), vec!["    shr eax, 16", "    xor ecx, eax"]);
        assert_eq!(clean(&["    sar r9d, 1", "    and r9d, 2147483647", "    ret"]), vec!["    shr r9d, 1", "    ret"]);
        assert_eq!(clean(&["    sar edx, 31", "    and edx, 1", "    test edx, edx", "    je a"]), vec!["    shr edx, 31", "    test edx, edx", "    je a"]);
        // another mask, another register, 64 bits, the flags read: kept
        for kept in [
            vec!["    sar eax, 16", "    and eax, 255", "    ret"],
            vec!["    sar eax, 16", "    and ecx, 65535", "    ret"],
            vec!["    sar rax, 48", "    and rax, 65535", "    ret"],
            vec!["    sar eax, 16", "    and eax, 65535", "    je a"],
        ] {
            assert_eq!(clean(&kept), kept);
        }
    }

    #[test]
    fn tests_after_logic() {
        assert_eq!(clean(&["    or eax, esi", "    test eax, eax", "    je a"]), vec!["    or eax, esi", "    je a"]);
        assert_eq!(clean(&["    and r8d, 7", "    test r8d, r8d", "    jg a"]), vec!["    and r8d, 7", "    jg a"]);
        // another register, a label between, an `add` (whose carry and overflow differ): kept
        for kept in [
            vec!["    or eax, esi", "    test ecx, ecx", "    je a"],
            vec!["    or eax, esi", "b:", "    test eax, eax", "    je a"],
            vec!["    add eax, esi", "    test eax, eax", "    jl a"],
        ] {
            assert_eq!(clean(&kept), kept);
        }
    }

    #[test]
    fn tests_after_sums() {
        let after = ["    cmp esi, ebx", "    cmovle esi, ebx", "    ret"];
        let with = |lines: &[&'static str]| [lines, &after[..]].concat();
        assert_eq!(clean(&with(&["    add ebx, esi", "    test ebx, ebx", "    cmovl ebx, edx"])), with(&["    add ebx, esi", "    cmovs ebx, edx"]));
        assert_eq!(clean(&with(&["    sub ebx, esi", "    test ebx, ebx", "    jge a"])), with(&["    sub ebx, esi", "    jns a"]));
        assert_eq!(clean(&with(&["    add ebx, esi", "    test ebx, ebx", "    mov eax, 1", "    cmove ebx, eax"])), with(&["    add ebx, esi", "    mov eax, 1", "    cmove ebx, eax"]));
        // greater than 0 (which asks for the overflow), another size, a value moved, the flags read further on: kept
        for kept in [
            with(&["    add ebx, esi", "    test ebx, ebx", "    cmovle ebx, edx"]),
            with(&["    add ebx, esi", "    test rbx, rbx", "    cmovl rbx, rdx"]),
            with(&["    add ebx, esi", "    lea ebx, [rbx+4]", "    test ebx, ebx", "    cmovl ebx, edx"]),
            with(&["    add ebx, esi", "    test ebx, ebx", "    jl a", "    jg b"]),
            vec!["    add ebx, esi", "    test ebx, ebx", "    jl a", "b:", "    ret"],
        ] {
            assert_eq!(clean(&kept), kept);
        }
    }

    #[test]
    fn compare_with_zero() {
        assert_eq!(clean(&["    cmp r14, 0", "    je a"]), vec!["    test r14, r14", "    je a"]);
        assert_eq!(clean(&["    cmp ebx, 0", "    jle a"]), vec!["    test ebx, ebx", "    jle a"]);
        let kept = ["    cmp dword [rbp-8], 0", "    je a"];
        assert_eq!(clean(&kept), kept.to_vec());
    }

    #[test]
    fn zeroing() {
        assert_eq!(clean(&["    mov rbx, 0", "    ret"]), vec!["    xor ebx, ebx", "    ret"]);
        assert_eq!(clean(&["    mov r12, 0", "    ret"]), vec!["    xor r12d, r12d", "    ret"]);
        assert_eq!(clean(&["    mov eax, 0", "    ret"]), vec!["    xor eax, eax", "    ret"]);
        // the flags read next, memory, the last line: kept
        for kept in [
            vec!["    cmp rax, r11", "    mov eax, 0", "    setl al"],
            vec!["    mov qword [rbp-8], 0", "    ret"],
            vec!["    mov eax, 0", "a:", "    ret"],
            vec!["    sahf", "    mov eax, 0", "    mov ecx, 0", "    setne al", "    setp cl"],
        ] {
            assert_eq!(clean(&kept), kept);
        }
    }

    #[test]
    fn load_then_store() {
        let place = |r: &str| [format!("    mov {r}, dword ptr [rsp+8]"), format!("    mov dword ptr [rsp+8], {r}")];
        let [load, store] = place("eax");
        assert_eq!(clean(&[&load, &store]), vec![load.clone()]);
        // (and where the register gets something else, neither is left)
        assert_eq!(clean(&[&load, &store, "    mov eax, dword ptr [rsp+16]"]), vec!["    mov eax, dword ptr [rsp+16]"]);
        let kept = [&load, "    mov dword ptr [rsp+12], eax"];
        assert_eq!(clean(&kept), kept.to_vec());
        let read = [load.as_str(), "    mov eax, dword ptr [rcx+rax*4]"];
        assert_eq!(clean(&[&load, &store, read[1]]), read.to_vec());
    }

    #[test]
    fn store_then_load() {
        assert_eq!(clean(&["    mov qword [rbp-8], rax", "    movsxd rax, dword [rbp-8]"]), vec!["    mov qword [rbp-8], rax"]);
        assert_eq!(clean(&["    mov dword ptr [ebp-4], eax", "    mov eax, dword ptr [ebp-4]"]), vec!["    mov dword ptr [ebp-4], eax"]);
        // another place: kept
        let kept = ["    mov qword [rbp-8], rax", "    movsxd rax, dword [rbp-16]"];
        assert_eq!(clean(&kept), kept.to_vec());
    }

    #[test]
    fn jumps_and_dead_code() {
        assert_eq!(clean(&["    jmp a", "    mov eax, 1", "a:", "    ret"]), vec!["a:", "    ret"]);
        assert_eq!(clean(&["    jmp b", "a:", "b:", "    ret"]), vec!["a:", "b:", "    ret"]);
        // a jump to a jump
        // (and that jump, to the next label, is left out too)
        assert_eq!(clean(&["    je a", "    ret", "a:", "    jmp b", "b2:", "b:", "    ret"]), vec!["    je b", "    ret", "a:", "b2:", "b:", "    ret"]);
        // not instructions: kept
        assert_eq!(clean(&["    ret", "main endp", "    dd 0"]), vec!["    ret", "main endp", "    dd 0"]);
        assert_eq!(clean(&["    ret", "    align 8", "    lit0 db 1, 0"]), vec!["    ret", "    align 8", "    lit0 db 1, 0"]);
    }
}
