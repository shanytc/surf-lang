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

/// A line of code: as it came, or another in its place.
type Line<'a> = std::borrow::Cow<'a, str>;

/// `optimize` for the code of one function, at the end of `out`.
fn one(asm: &str, wide: bool, out: &mut String) {
    let mut lines: Vec<Line> = asm.lines().map(Line::from).collect();
    // (a pass is made where there's an instruction it's about)
    let has = |lines: &[Line], start: &str| lines.iter().any(|l| l.trim_start().starts_with(start));
    // each pass can make room for another (a dead `jmp` gone puts two lines side by side)
    for _ in 0..16 {
        let before = lines.clone();
        lines = pairs(lines, wide);
        if has(&lines, "movsxd rax, ") {
            lines = sign_extensions(lines);
        }
        if has(&lines, "xchg") {
            lines = swaps(lines);
        }
        lines = dead_code(lines);
        if has(&lines, "j") {
            lines = jumps(lines);
        }
        if has(&lines, "set") {
            lines = set_branches(lines);
        }
        if has(&lines, "j") {
            lines = jumps_over(lines);
        }
        if has(&lines, "cmp") || has(&lines, "test") {
            lines = repeated_compares(lines);
        }
        if has(&lines, "test") {
            lines = logic_tests(lines);
            lines = sign_tests(lines);
        }
        if has(&lines, "lea") {
            lines = addresses_into_arguments(lines);
        }
        lines = moved_back(lines);
        if has(&lines, "imul") {
            lines = multiplies_by_one(lines);
        }
        if lines == before {
            break;
        }
    }
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    out.push('\n');
}

/// The instruction on `line`, if it's one (indented by four spaces, and not data).
fn instr(line: &str) -> Option<&str> {
    fn data(word: &[u8]) -> bool {
        matches!(word, b"db" | b"dw" | b"dd" | b"dq" | b"rb" | b"rw" | b"rd" | b"rq" | b"times" | b"align" | b"dup")
    }
    let text = line.strip_prefix("    ")?;
    // (nearly every line is one with nothing around it)
    let text = if text.as_bytes().first().is_some_and(|c| *c > b' ') && text.as_bytes().last().is_some_and(|c| (b'!'..0x80).contains(c)) { text } else { text.trim() };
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
    Some(text)
}

/// Where each `what` in `line` starts.
fn places<'t>(line: &'t str, what: &'t str) -> impl Iterator<Item = usize> + 't {
    let (bytes, what) = (line.as_bytes(), what.as_bytes());
    (0..(bytes.len() + 1).saturating_sub(what.len())).filter(move |i| bytes[*i] == what[0] && bytes[*i..].starts_with(what))
}

/// The label `line` places, if it's a label alone (`label_3:`).
fn label(line: &str) -> Option<&str> {
    let name = line.strip_suffix(':')?;
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '@' | '$'))).then_some(name)
}

/// Whether `operand` is a general-purpose register.
fn register(operand: &str) -> bool {
    const NAMES: &[&str] = &[
        "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15", "eax", "ebx", "ecx", "edx",
        "esi", "edi", "ebp", "esp",
    ];
    NAMES.contains(&operand)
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

/// `mnemonic` and its operands (`mov`, [`rax`, `qword [rbp-8]`]).
fn parts(instruction: &str) -> (&str, Operands<'_>) {
    let mut operands = Operands { count: 0, all: [""; 8] };
    match instruction.split_once(' ') {
        Some((mnemonic, rest)) => {
            // (none has more; what's beyond is left out)
            let mut from = 0;
            for to in places(rest, ", ").chain([rest.len()]).take(8) {
                // (`, , `)
                if to < from {
                    continue;
                }
                operands.all[operands.count] = rest[from..to].trim();
                operands.count += 1;
                from = to + 2;
            }
            (mnemonic, operands)
        }
        None => (instruction, operands),
    }
}

/// An instruction's operands, as a list.
#[derive(Clone, Copy)]
struct Operands<'a> {
    count: usize,
    all: [&'a str; 8],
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
        let Some(text) = instr(&out[i]) else { continue };
        let (m, o) = parts(text);
        if m == "imul" && o.len() == 3 && o[2] == "1" && register(o[0]) && register(o[1]) && flags_dead(&out, i + 1) {
            out[i] = format!("    mov {}, {}", o[0], o[1]).into();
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
        let copy = instr(&out[i]).map(parts).filter(|(m, o)| *m == "mov" && o.len() == 2 && register(o[0]) && register(o[1]) && o[0] != o[1]);
        let Some((_, o)) = copy else {
            i += 1;
            continue;
        };
        let (to, from) = (o[0].to_string(), o[1].to_string());
        let (one, other) = (family(&to), family(&from));
        // (whether `line` only gives a register other than these two a value, or writes to memory)
        let apart = |line: &str| {
            instr(line).map(parts).is_some_and(|(m, o)| matches!(m, "mov" | "lea") && o.len() == 2 && (o[0].contains('[') || !families(o[0]).iter().any(|f| Some(f) == one.as_ref() || Some(f) == other.as_ref())))
        };
        let back = (i + 1..out.len()).find(|j| !apart(&out[*j]));
        if let Some(j) = back
            && instr(&out[j]).is_some_and(|text| text == format!("mov {from}, {to}"))
            && (!register32(&to) || (j + 1..out.len()).find(|k| !apart(&out[*k])).is_some_and(|k| instr(&out[k]).is_some_and(|text| text.starts_with("call "))))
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
        let Some(lea) = instr(&out[i]) else {
            i += 1;
            continue;
        };
        let (mnemonic, ops) = parts(lea);
        if mnemonic != "lea" || ops.len() != 2 || !matches!(ops[0], "rax" | "r10" | "r11") {
            i += 1;
            continue;
        }
        let (scratch, address) = (ops[0].to_string(), ops[1].to_string());
        let scratch_family = family(&scratch);
        let address_families = families(&address);
        // the move, right after or one instruction later, then the call
        let mut found = None;
        for j in [i + 1, i + 2] {
            let Some(next) = out.get(j).and_then(|l| instr(l)) else { break };
            let (m, o) = parts(next);
            if m == "mov" && o.len() == 2 && o[1] == scratch && register(o[0]) && o[0].len() > 2 && o[0].starts_with('r') {
                let target = o[0].to_string();
                let between_ok = (i + 1..j).all(|k| {
                    instr(&out[k]).is_some_and(|between| {
                        let (bm, _) = parts(between);
                        let named = families(between);
                        !bm.starts_with('j') && bm != "call" && bm != "ret" && named.iter().all(|f| Some(f) != scratch_family.as_ref() && Some(f) != family(&target).as_ref() && !address_families.contains(f))
                    })
                });
                let then_call = out.get(j + 1).and_then(|l| instr(l)).is_some_and(|c| c.starts_with("call "));
                if between_ok && then_call && !address_families.contains(&family(&target).unwrap_or_default()) {
                    found = Some((j, target));
                }
                break;
            }
            if families(next).iter().any(|f| Some(f) == scratch_family.as_ref()) {
                break;
            }
        }
        if let Some((j, target)) = found {
            out[i] = format!("    lea {target}, {address}").into();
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
        if let Some((name, o)) = instr(&line).map(parts)
            && name == "test"
            && o.len() == 2
            && o[0] == o[1]
            && !o[0].contains('[')
            && let Some((before, b)) = out.last().and_then(|l| instr(l)).map(parts)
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
        let tested = instr(&out[i]).map(parts).filter(|(name, o)| *name == "test" && o.len() == 2 && o[0] == o[1] && register(o[0])).map(|(_, o)| o[0].to_string());
        let summed = |reg: &String| instr(&out[i - 1]).map(parts).is_some_and(|(name, o)| matches!(name, "add" | "sub" | "inc" | "dec" | "neg") && o.first() == Some(&&reg[..]));
        if tested.as_ref().is_some_and(summed)
            && let Some(readers) = by_sign(&out, i + 1)
        {
            for (at, line) in readers {
                out[at] = line.into();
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
        let here = instr(&lines[i]);
        let next = lines.get(i + 1).and_then(|l| instr(l));
        if let (Some(a), Some(b)) = (here, next) {
            let ((ma, oa), (mb, ob)) = (parts(a), parts(b));
            // push A / pop B
            if ma == "push" && mb == "pop" && oa.len() == 1 && ob.len() == 1 && register(oa[0]) && register(ob[0]) {
                if oa[0] != ob[0] {
                    out.push(format!("    mov {}, {}", ob[0], oa[0]).into());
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
                out.push(format!("    lea {}, {moved}", oa[0]).into());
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
                out.push(format!("    shr {}, {k}", oa[0]).into());
                i += 2;
                continue;
            }
            // shl R, 32 / shr R, 32 (64 bits): the lower half of it alone, `mov eax, eax`; of what was copied to it just before,
            // `mov eax, ecx` in place of all three
            if ma == "shl" && mb == "shr" && oa.len() == 2 && ob.len() == 2 && oa[0] == ob[0] && oa[1] == "32" && ob[1] == "32"
                && let Some(half) = low_half(oa[0])
                && flags_dead(&lines, i + 2)
            {
                let copied = out.last().and_then(|line| {
                    let (m, o) = parts(line.trim());
                    (m == "mov" && o.len() == 2 && o[0] == oa[0]).then(|| low_half(o[1])).flatten()
                });
                if let Some(from) = copied {
                    out.pop();
                    out.push(format!("    mov {half}, {from}").into());
                } else {
                    out.push(format!("    mov {half}, {half}").into());
                }
                i += 2;
                continue;
            }
            // (and by 16 or 24, what's left of it taken alone: `movzx eax, ax`)
            if ma == "sar" && mb == "movzx" && oa.len() == 2 && ob.len() == 2 && oa[0] == ob[0] && register32(oa[0])
                && ((oa[1] == "16" && ob[1] == low_part(oa[0], 2)) || (oa[1] == "24" && ob[1] == low_part(oa[0], 1)))
                && flags_dead(&lines, i + 2)
            {
                out.push(format!("    shr {}, {}", oa[0], oa[1]).into());
                i += 2;
                continue;
            }
            // lea R, [M] / a load of [R] into R: the load from [M]
            if ma == "lea" && oa.len() == 2 && matches!(mb, "mov" | "movsxd" | "movzx" | "movsx") && ob.len() == 2
                && (ob[0] == oa[0] || (oa[0] == "rax" && ob[0] == "eax"))
                && let Some(size) = ob[1].strip_suffix(&format!("[{}]", oa[0]))
                && oa[1].starts_with('[')
            {
                out.push(format!("    {mb} {}, {size}{}", ob[0], oa[1]).into());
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
                    out.push("    movsxd rax, eax".to_string().into());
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
        if let Some(a) = here {
            let (m, o) = parts(a);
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
                    out.push(replaced.into());
                    i += 1;
                    continue;
                }
            }
            // cmp R, 0: test R, R (shorter; the same flags)
            if m == "cmp" && o.len() == 2 && o[1] == "0" && register(o[0]) {
                out.push(format!("    test {0}, {0}", o[0]).into());
                i += 1;
                continue;
            }
            // mov R, 0: xor R, R (shorter; it changes the flags, so only if they aren't read)
            if m == "mov" && o.len() == 2 && o[1] == "0"
                && let Some(low) = low_half(o[0])
                && flags_dead(&lines, i + 1)
            {
                out.push(format!("    xor {low}, {low}").into());
                i += 1;
                continue;
            }
            // mov R64, n for a number from 0 up: mov R32, n (two bytes shorter in MASM's and FASM's
            // hands; writing the low half clears the upper one)
            if m == "mov" && o.len() == 2 && o[0].starts_with('r')
                && o[1].parse::<i64>().is_ok_and(|n| (0..=i64::from(i32::MAX)).contains(&n))
                && let Some(low) = low_half(o[0])
            {
                out.push(format!("    mov {low}, {}", o[1]).into());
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

/// The register a name is part of (`eax`, `ax` and `al` are part of `rax`: `a`; `r8d` of `r8`).
fn family(name: &str) -> Option<String> {
    const OLD: &[(&str, &[&str])] = &[
        ("a", &["rax", "eax", "ax", "al", "ah"]),
        ("b", &["rbx", "ebx", "bx", "bl", "bh"]),
        ("c", &["rcx", "ecx", "cx", "cl", "ch"]),
        ("d", &["rdx", "edx", "dx", "dl", "dh"]),
        ("si", &["rsi", "esi", "si", "sil"]),
        ("di", &["rdi", "edi", "di", "dil"]),
        ("bp", &["rbp", "ebp", "bp", "bpl"]),
        ("sp", &["rsp", "esp", "sp", "spl"]),
    ];
    if let Some((f, _)) = OLD.iter().find(|(_, names)| names.contains(&name)) {
        return Some((*f).to_string());
    }
    let rest = name.strip_prefix('r')?;
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    (digits > 0 && matches!(&rest[digits..], "" | "d" | "w" | "b")).then(|| format!("r{}", &rest[..digits]))
}

/// The registers named in `operand` (`dword [rbx+rax*4]`: `b` and `a`).
fn families(operand: &str) -> Vec<String> {
    operand.split(|c: char| !c.is_alphanumeric()).filter_map(family).collect()
}

/// A comparison made again, nothing between changing the flags or what it compares (`cmp a, b` /
/// `setl r8b` / `cmp a, b` / `cmovl ...`): it goes. Moves, `lea`, `set` and `cmov` leave the flags,
/// and so does a conditional jump for what follows it (`cmp a, b` / `je` / `cmp a, b` / `setg`).
fn repeated_compares<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    let mut out = Vec::with_capacity(lines.len());
    // the last comparison, the registers it reads, and whether it reads memory
    let mut last: Option<(String, Vec<String>, bool)> = None;
    for line in lines {
        let Some(ins) = instr(&line) else {
            last = None;
            out.push(line);
            continue;
        };
        let (mnemonic, ops) = parts(ins);
        if matches!(mnemonic, "cmp" | "test") {
            if last.as_ref().is_some_and(|(seen, ..)| seen == ins) {
                continue;
            }
            last = Some((ins.to_string(), ops.iter().flat_map(|o| families(o)).collect(), ops.iter().any(|o| o.contains('['))));
            out.push(line);
            continue;
        }
        if let Some((_, read, memory)) = &last {
            let keeps = matches!(mnemonic, "mov" | "lea" | "movzx" | "movsx" | "movsxd") || mnemonic.starts_with("set") || mnemonic.starts_with("cmov") || (mnemonic.starts_with('j') && mnemonic != "jmp");
            let to = ops.first().copied().unwrap_or_default();
            let changes = if to.contains('[') { *memory } else { families(to).iter().any(|f| read.contains(f)) };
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
    let referenced: crate::fast::HashSet<&str> = lines.iter().filter_map(|l| instr(l)).filter_map(|i| i.split_once(' ').map(|(_, o)| o.trim())).collect();
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let conditional = instr(&lines[i]).map(parts).filter(|(m, o)| m.starts_with('j') && *m != "jmp" && o.len() == 1);
        if let Some((m, o)) = conditional
            && let Some(cc) = m.strip_prefix('j').and_then(opposite)
        {
            let a = o[0];
            // unused labels, then `jmp B`, then labels with `A:` among them
            let mut k = i + 1;
            while k < lines.len() && label(&lines[k]).is_some_and(|l| !referenced.contains(l)) {
                k += 1;
            }
            let over = lines.get(k).and_then(|l| instr(l)).and_then(|l| l.strip_prefix("jmp "));
            let lands = lines[(k + 1).min(lines.len())..].iter().take_while(|l| label(l).is_some()).any(|l| label(l) == Some(a));
            if let (Some(b), true) = (over, lands) {
                out.push(format!("    j{cc} {b}").into());
                i = k + 1;
                continue;
            }
        }
        out.push(lines[i].clone());
        i += 1;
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
    let mut out = lines.clone();
    let mut i = 0;
    while i < out.len() {
        let Some(set) = instr(&out[i]) else {
            i += 1;
            continue;
        };
        let (mnemonic, operands) = parts(set);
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
        let jump = out.get(at + 1).and_then(|l| instr(l)).map(parts);
        if let (true, Some((j @ ("je" | "jne"), target)), Some(cc_same), Some(cc_not)) = (tested, jump, same(cc), opposite(cc))
            && target.len() == 1
            && flags_dead(&out, at + 2)
        {
            let letters = if j == "je" { cc_not } else { cc_same };
            let indent = &out[at + 1][..out[at + 1].len() - out[at + 1].trim_start().len()];
            out[at + 1] = format!("{indent}j{letters} {}", target[0]).into();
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
        return (!inside.contains('*')).then(|| format!("[{inside}{by:+}]"));
    }
    let total = n + by;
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
        let Some(source) = instr(&lines[i]).and_then(|l| l.strip_prefix("movsxd rax, ")) else { continue };
        if source.contains("rax") {
            continue;
        }
        for line in &lines[i + 1..] {
            let Some(instruction) = instr(line) else { break };
            let (mnemonic, operands) = parts(instruction);
            if mnemonic.starts_with('j') || matches!(mnemonic, "call" | "ret" | "push" | "pop" | "xchg" | "cqo") || instruction.contains("rax") {
                break;
            }
            let writes_eax = operands.first() == Some(&"eax")
                && matches!(mnemonic, "mov" | "movzx" | "movsx" | "add" | "sub" | "imul" | "and" | "or" | "xor" | "neg" | "not" | "shl" | "sar" | "shr" | "lea");
            if writes_eax || mnemonic == "idiv" {
                if source == "eax" {
                    keep[i] = false;
                } else {
                    plain[i] = Some(format!("    mov eax, {source}").into());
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
        let three = (instr(&lines[i]), lines.get(i + 1).and_then(|l| instr(l)), lines.get(i + 2).and_then(|l| instr(l)));
        if let (Some(a), Some(load), Some(c)) = three
            && a == c
            && let Some(moved) = match a {
                "xchg rax, r11" => into(load, &[("rax", "r11"), ("eax", "r11d")], &["rax", "eax", "ax", "al", "ah", "r11", "r11d", "r11w", "r11b"]),
                "xchg eax, ebx" => into(load, &[("eax", "ebx")], &["eax", "ax", "al", "ah", "ebx", "bx", "bl", "bh"]),
                _ => None,
            }
        {
            out.push(format!("    {moved}").into());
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
fn into(load: &str, renames: &[(&str, &str)], swapped: &[&str]) -> Option<String> {
    let (m, o) = parts(load);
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
fn dead_code<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    // (looked for once there's a label to ask it of)
    let names = |lines: &[Line]| {
        let mut named: crate::fast::HashSet<String> = crate::fast::HashSet::default();
        for line in lines.iter().filter(|l| label(l).is_none()) {
            for at in places(line, "label_") {
                named.insert(line[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect());
            }
        }
        named
    };
    let mut after = false;
    let asked = lines.iter().any(|line| {
        let here = after && label(line).is_some_and(|l| l.starts_with("label_"));
        // (what's after what's left out, too)
        after = instr(line).map_or(here, |i| after || i == "ret" || i.starts_with("jmp "));
        here
    });
    let named = if asked { names(&lines) } else { crate::fast::HashSet::default() };
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    let mut dead = false;
    for line in lines {
        if dead && label(&line).is_some_and(|l| l.starts_with("label_") && !named.contains(l)) {
            continue;
        }
        match instr(&line) {
            Some(_) if dead => continue,
            Some(i) => {
                dead = i == "ret" || i.starts_with("jmp ");
                out.push(line);
            }
            None => {
                dead = false;
                out.push(line);
            }
        }
    }
    out
}

/// Jumps to the next line left out, and jumps to a jump sent to where that one goes.
fn jumps<'a>(lines: Vec<Line<'a>>) -> Vec<Line<'a>> {
    // where each label's code jumps straight on to, if it starts with a `jmp`
    let mut on: crate::fast::HashMap<String, String> = crate::fast::HashMap::default();
    for (i, line) in lines.iter().enumerate() {
        if let Some(name) = label(line) {
            let first = lines[i + 1..].iter().find(|l| label(l).is_none());
            if let Some(target) = first.and_then(|l| instr(l)).and_then(|i| i.strip_prefix("jmp ")) {
                on.insert(name.to_string(), target.to_string());
            }
        }
    }
    let follow = |target: &str| {
        let mut at = target.to_string();
        for _ in 0..8 {
            match on.get(&at) {
                Some(next) if *next != at => at = next.clone(),
                _ => break,
            }
        }
        at
    };
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        if let Some(target) = instr(line).and_then(|i| i.strip_prefix("jmp ")) {
            // `jmp L` with only labels before `L:`
            let next_labels = lines[i + 1..].iter().take_while(|l| label(l).is_some());
            if next_labels.clone().any(|l| label(l) == Some(target)) {
                continue;
            }
            out.push(format!("    jmp {}", follow(target)).into());
            continue;
        }
        if let Some(i) = instr(line)
            && let (m, o) = parts(i)
            && m.starts_with('j')
            && o.len() == 1
            && on.contains_key(o[0])
        {
            out.push(format!("    {m} {}", follow(o[0])).into());
            continue;
        }
        out.push(line.clone());
    }
    out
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
