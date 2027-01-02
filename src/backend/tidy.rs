//! `peephole`'s clean-ups, done to code as rows (see `assembler::rows`): the same, in the same order, for the same code (the
//! tests compare the two). What each pass is for is said there.

use crate::assembler::first::*;
use crate::assembler::kind::{self, *};
use crate::assembler::{At, LABEL as NUMBERED, NO, Opd, Reg, Row, Rows};

/// Clean up the code of a function.
pub fn tidy(code: &mut Rows) {
    let rows = &mut code.rows;
    // each pass can make room for another (a dead `jmp` gone puts two rows side by side)
    for _ in 0..16 {
        let before = rows.len();
        // (a pass is made where there's an instruction it's about: none of them makes one of another's, but `pairs`)
        let kinds = pairs(rows);
        if kinds & MOVSXD != 0 {
            sign_extensions(rows);
        }
        if kinds & XCHG != 0 {
            swaps(rows);
        }
        if kinds & ENDS != 0 {
            dead_code(rows);
        }
        if kinds & J != 0 {
            jumps(rows);
        }
        if kinds & SET != 0 {
            set_branches(rows);
        }
        if kinds & J != 0 {
            jumps_over(rows);
        }
        if kinds & COMPARE != 0 {
            repeated_compares(rows);
        }
        if kinds & TEST != 0 {
            logic_tests(rows);
            sign_tests(rows);
        }
        if kinds & LEA != 0 {
            addresses_into_arguments(rows);
        }
        moved_back(rows);
        if kinds & IMUL != 0 {
            multiplies_by_one(rows);
        }
        if rows.len() == before && !rows.iter().any(|row| row.is(NEW)) {
            break;
        }
    }
}

fn reg(size: u8, n: u8) -> Opd {
    Opd::Reg(Reg { size, n, rex: size == 1 && (4..8).contains(&n) })
}

/// The general-purpose register `operand` is, but for those of 32 bits with a number, and those of fewer.
fn register(operand: &Opd) -> Option<Reg> {
    match operand {
        Opd::Reg(r) if r.size == 8 || r.size == 4 && r.n < 8 => Some(*r),
        _ => None,
    }
}

/// The general-purpose register's 32 bits `operand` is.
fn register32(operand: &Opd) -> Option<Reg> {
    match operand {
        Opd::Reg(r) if r.size == 4 && r.n != 4 => Some(*r),
        _ => None,
    }
}

/// The registers in `operand`, a bit each.
fn families(operand: &Opd) -> u32 {
    let of = |n: u8| if n == NO { 0 } else { 1 << n };
    match operand {
        Opd::Reg(r) if r.size <= 8 => of(r.n),
        Opd::At(at) => of(at.base) | of(at.index),
        _ => 0,
    }
}

fn all_families(row: &Row) -> u32 {
    row.all().iter().fold(0, |all, o| all | families(o))
}

/// The 32-bit register that's cleared to clear general register `operand`.
fn low_half(operand: &Opd) -> Option<Opd> {
    register(operand).filter(|r| !matches!(r.n, 4 | 5)).map(|r| reg(4, r.n))
}

/// The address in a memory operand.
fn address(operand: &Opd) -> Option<At> {
    if let Opd::At(at) = operand { Some(At { size: 0, ..*at }) } else { None }
}

fn is_label(operand: &Opd) -> bool {
    matches!(operand, Opd::Name(_))
}

/// Whether the flags are no longer needed at row `from`: an instruction that sets them comes before any that reads them.
fn flags_dead(rows: &[Row], from: usize) -> bool {
    for row in rows.iter().skip(from) {
        if row.is(KEEPS) {
            continue;
        }
        return row.is(SETS);
    }
    false
}

/// `rows` without those `gone` says.
fn without(rows: &mut Vec<Row>, mut gone: impl FnMut(usize) -> bool) {
    let mut at = 0;
    rows.retain(|_| {
        at += 1;
        !gone(at - 1)
    });
}

/// Two instructions side by side, simplified. Gives the kinds of all there are then.
fn pairs(rows: &mut Vec<Row>) -> u32 {
    let (mut i, mut to, mut kinds) = (0, 0, 0);
    let len = rows.len();
    while i < len {
        rows[i].kind &= !NEW;
        let kind = rows[i].kind;
        if kind & (MOV | LEA | PUSH | SAR | SHL) != 0
            && i + 1 < len
            && let Some(made) = two(rows, i, to)
        {
            to -= usize::from(made.back);
            for row in [made.first, made.second].into_iter().flatten() {
                kinds |= row.kind;
                rows[to] = row;
                to += 1;
            }
            i += 2;
            continue;
        }
        if kind & (MOV | IMUL | COMPARE) != 0
            && let Some(made) = one(rows, i)
        {
            if let Some(row) = made {
                kinds |= row.kind;
                rows[to] = row;
                to += 1;
            }
            i += 1;
            continue;
        }
        kinds |= kind;
        if to != i {
            rows[to] = rows[i];
        }
        to += 1;
        i += 1;
    }
    rows.truncate(to);
    kinds
}

/// What's in place of two rows; `back`: and of the one before.
#[derive(Default)]
struct Made {
    back: bool,
    first: Option<Row>,
    second: Option<Row>,
}

/// What rows `i` and the next are simplified to, if they are: the rows before are those up to `to`.
fn two(rows: &[Row], i: usize, to: usize) -> Option<Made> {
    let (a, b) = (&rows[i], &rows[i + 1]);
    let (oa, ob) = (a.all(), b.all());
    let only = |op: u16, operands: &[Opd]| Some(Made { first: Some(Row::made(op, operands)), ..Made::default() });
    let as_it_was = |row: &Row| Some(Row { kind: row.kind & !NEW, ..*row });
    if a.is(PUSH) {
        // push A / pop B
        if !b.is(POP) || oa.len() != 1 || ob.len() != 1 || register(&oa[0]).is_none() || register(&ob[0]).is_none() {
            return None;
        }
        return if oa[0] == ob[0] { Some(Made::default()) } else { only(MOV_, &[ob[0], oa[0]]) };
    }
    let ([a0, a1], [b0, b1]) = (oa, ob) else { return None };
    if a.is(LEA) {
        // lea R, [M] / add R, n: lea R, [M+n]
        if b.is(K_ADD | K_SUB) && b0 == a0
            && let Opd::Num(n) = b1
            && let Opd::At(at) = a1
            && at.index == NO
            && let Some(by) = if b.is(K_ADD) { Some(*n) } else { n.checked_neg() }
            && (at.name == 0 || by.unsigned_abs() < 1 << 30)
            && let Some(disp) = i64::from(at.disp).checked_add(by).and_then(|n| i32::try_from(n).ok())
            && flags_dead(rows, i + 2)
        {
            return only(LEA_, &[*a0, Opd::At(At { disp, ..*at })]);
        }
        // lea R, [M] / a load of [R] into R: the load from [M]
        if b.is(MOV | MOVSXD | MOVZX | MOVSX)
            && let Opd::Reg(r) = a0
            && r.size == 8
            && (b0 == a0 || r.n == 0 && *b0 == reg(4, 0))
            && let Opd::At(from) = b1
            && (from.base, from.index, from.disp, from.name) == (r.n, NO, 0, 0)
            && let Opd::At(at) = a1
            && at.size == 0
        {
            return only(b.op, &[*b0, Opd::At(At { size: from.size, ..*at })]);
        }
        return None;
    }
    if a.is(SAR) {
        let r = register32(a0)?;
        let Opd::Num(k) = a1 else { return None };
        // sar R, k / and R, 2^(32 - k) - 1 (32 bits): shr R, k
        if b.op == AND_ && a0 == b0 && (1..32).contains(k) && *b1 == Opd::Num((1i64 << (32 - k)) - 1) && flags_dead(rows, i + 2) {
            return only(SHR_, &[*a0, *a1]);
        }
        // (and by 16 or 24, what's left of it taken alone: `movzx eax, ax`)
        if b.is(MOVZX) && a0 == b0 && (*k == 16 && *b1 == reg(2, r.n) || *k == 24 && *b1 == reg(1, r.n)) && flags_dead(rows, i + 2) {
            return only(SHR_, &[*a0, *a1]);
        }
        return None;
    }
    if a.is(SHL) {
        // shl R, 32 / shr R, 32 (64 bits): the lower half of it alone
        if b.is(SHR) && a0 == b0 && *a1 == Opd::Num(32) && *b1 == Opd::Num(32)
            && let Some(half) = low_half(a0)
            && flags_dead(rows, i + 2)
        {
            let copied = to.checked_sub(1).map(|at| &rows[at]).filter(|row| row.is(MOV) && row.n == 2 && row.o[0] == *a0).and_then(|row| low_half(&row.o[1]));
            return Some(Made { back: copied.is_some(), first: Some(Row::made(MOV_, &[half, copied.unwrap_or(half)])), second: None });
        }
        return None;
    }
    if !a.is(MOV) || !b.is(MOV | MOVSXD) {
        return None;
    }
    // mov R, [rsp+n] / mov [rsp+n], R: what's there is there; nor is it read if R gets something else next
    if b.is(MOV) && a0 == b1 && a1 == b0 && matches!(a1, Opd::At(at) if at.base == 4) && register(a0).is_some() {
        let other = rows.get(i + 2).is_some_and(|c| c.is(MOV) && c.n == 2 && c.o[0] == *a0 && families(&c.o[1]) & families(a0) == 0);
        return Some(Made { first: if other { None } else { as_it_was(a) }, ..Made::default() });
    }
    // a store of rax (eax) to memory, then a load of the same back into it
    let (Some(stored), Some(loaded)) = (address(a0), address(b1)) else { return None };
    if stored != loaded {
        return None;
    }
    let (rax, eax) = (reg(8, 0), reg(4, 0));
    // an int's 4 bytes stored and read back sign-extended: extended from eax
    if *a1 == eax && *b0 == rax && b.is(MOVSXD) {
        return Some(Made { back: false, first: as_it_was(a), second: Some(Row::made(MOVSXD_, &[rax, eax])) });
    }
    let reloads = *a1 == rax && *b0 == rax || *a1 == eax && *b0 == eax && b.is(MOV);
    (reloads && !matches!(a0, Opd::At(at) if at.size == 1)).then(|| Made { first: as_it_was(a), ..Made::default() })
}

/// What row `i` is simplified to, if it is: nothing, or another.
fn one(rows: &[Row], i: usize) -> Option<Option<Row>> {
    let row = &rows[i];
    let o = row.all();
    if row.is(IMUL) {
        // imul R, R, 2^k: shl R, k; imul R, R, 3|5|9: lea R, [R+R*2|4|8]
        let [a, b, Opd::Num(by)] = o else { return None };
        let r = register(a).filter(|_| a == b)?;
        if !matches!(by, 2 | 4 | 8 | 16 | 32 | 64 | 128 | 256 | 512 | 1024 | 2048 | 4096 | 3 | 5 | 9) || !flags_dead(rows, i + 1) {
            return None;
        }
        if by % 2 == 0 {
            return Some(Some(Row::made(SHL_, &[*a, Opd::Num(by.trailing_zeros().into())])));
        }
        let scale = (by - 1).trailing_zeros() as u8;
        // (rsp is no index: none is multiplied)
        return (r.n != 4).then(|| Some(Row::made(LEA_, &[*a, Opd::At(At { size: 0, base: r.n, index: r.n, scale, disp: 0, name: 0 })])));
    }
    let [a, b] = o else { return None };
    if row.op == CMP {
        // cmp R, 0: test R, R
        return (*b == Opd::Num(0) && register(a).is_some()).then(|| Some(Row::made(TEST_, &[*a, *a])));
    }
    if !row.is(MOV) {
        return None;
    }
    // mov rax, rax (a 64-bit register to itself; `mov eax, eax` clears the upper half)
    if a == b {
        return register(a).is_some_and(|r| r.size == 8).then_some(None);
    }
    let Opd::Num(n) = b else { return None };
    let low = low_half(a)?;
    // mov R, 0: xor R, R (it changes the flags, so only if they aren't read)
    if *n == 0 && flags_dead(rows, i + 1) {
        return Some(Some(Row::made(XOR_, &[low, low])));
    }
    // mov R64, n for a number from 0 up: mov R32, n
    (low != *a && (0..=i64::from(i32::MAX)).contains(n)).then(|| Some(Row::made(MOV_, &[low, *b])))
}

/// `imul a, b, 1`: `mov a, b`, where nothing reads the flags it sets.
fn multiplies_by_one(rows: &mut [Row]) {
    for i in 0..rows.len() {
        if rows[i].is(IMUL)
            && let [a, b, Opd::Num(1)] = rows[i].all()
            && register(a).is_some()
            && register(b).is_some()
            && flags_dead(rows, i + 1)
        {
            rows[i] = Row::made(MOV_, &[*a, *b]);
        }
    }
}

/// `mov rbx, rcx` then `mov rcx, rbx`, with only moves and addresses made in other registers between: the first alone.
fn moved_back(rows: &mut Vec<Row>) {
    let mut i = 0;
    while i < rows.len() {
        let copy = match rows[i].all() {
            [to @ Opd::Reg(a), from @ Opd::Reg(b)] if rows[i].is(MOV) && a.n != b.n && register(to).is_some() && register(from).is_some() => Some((*to, *from)),
            _ => None,
        };
        let Some((to, from)) = copy else {
            i += 1;
            continue;
        };
        let both = families(&to) | families(&from);
        // (whether `row` only gives a register other than these two a value, or writes to memory)
        let apart = |row: &Row| row.is(MOV | LEA) && row.n == 2 && (matches!(row.o[0], Opd::At(_)) || families(&row.o[0]) & both == 0);
        let back = (i + 1..rows.len()).find(|j| !apart(&rows[*j]));
        if let Some(j) = back
            && rows[j].is(MOV)
            && rows[j].n == 2
            && rows[j].o[0] == from
            && rows[j].o[1] == to
            && (register32(&to).is_none() || (j + 1..rows.len()).find(|k| !apart(&rows[*k])).is_some_and(|k| rows[k].is(CALL)))
        {
            rows.remove(j);
            continue;
        }
        i += 1;
    }
}

/// An address made in a register only to be moved into another right before a call: made in that other register itself.
fn addresses_into_arguments(rows: &mut Vec<Row>) {
    let mut i = 0;
    while i + 2 < rows.len() {
        let (scratch, address) = match rows[i].all() {
            [scratch @ Opd::Reg(Reg { size: 8, n: 0 | 10 | 11, .. }), address] if rows[i].is(LEA) => (*scratch, *address),
            _ => {
                i += 1;
                continue;
            }
        };
        let (scratch_family, address_families) = (families(&scratch), families(&address));
        // the move, right after or one instruction later, then the call
        let mut found = None;
        for j in [i + 1, i + 2] {
            let Some(next) = rows.get(j).filter(|row| row.is(INS)) else { break };
            if next.is(MOV) && next.n == 2 && next.o[1] == scratch && matches!(next.o[0], Opd::Reg(r) if r.size == 8) {
                let target = next.o[0];
                let between_ok = (i + 1..j).all(|k| {
                    let row = &rows[k];
                    row.is(INS) && !(row.is(J | CALL) || row.op == RET) && all_families(row) & (scratch_family | families(&target) | address_families) == 0
                });
                let then_call = rows.get(j + 1).is_some_and(|row| row.is(CALL));
                if between_ok && then_call && address_families & families(&target) == 0 {
                    found = Some((j, target));
                }
                break;
            }
            if all_families(next) & scratch_family != 0 {
                break;
            }
        }
        if let Some((j, target)) = found {
            rows[i] = Row::made(LEA_, &[target, address]);
            rows.remove(j);
        }
        i += 1;
    }
}

/// `test R, R` right after `and`, `or` or `xor` into R: the `test` goes.
fn logic_tests(rows: &mut Vec<Row>) {
    let (mut to, mut i) = (0, 0);
    while i < rows.len() {
        let row = &rows[i];
        let needless = row.is(TEST)
            && to > 0
            && row.n == 2
            && row.o[0] == row.o[1]
            && !matches!(row.o[0], Opd::At(_))
            && rows[to - 1].is(LOGIC)
            && rows[to - 1].n == 2
            && rows[to - 1].o[0] == row.o[0];
        if !needless {
            if to != i {
                rows[to] = rows[i];
            }
            to += 1;
        }
        i += 1;
    }
    rows.truncate(to);
}

/// `test R, R` right after an addition or a subtraction into R, where all that's asked is R's sign or whether it's 0.
fn sign_tests(rows: &mut Vec<Row>) {
    let mut i = 1;
    while i < rows.len() {
        let row = &rows[i];
        if row.is(TEST) && row.n == 2 && row.o[0] == row.o[1] && register(&row.o[0]).is_some()
            && rows[i - 1].is(K_ADD | K_SUB | STEP)
            && rows[i - 1].n > 0
            && rows[i - 1].o[0] == row.o[0]
            && let Some(readers) = by_sign(rows, i + 1)
        {
            for (at, op) in readers {
                rows[at] = Row::made(op, &rows[at].o[..usize::from(rows[at].n)]);
            }
            rows.remove(i);
            continue;
        }
        i += 1;
    }
}

/// The instructions from row `from` on that read the flags, asking for the sign alone (and where they are), if each may and
/// nothing reads the flags after them.
fn by_sign(rows: &[Row], from: usize) -> Option<Vec<(usize, u16)>> {
    let mut readers = Vec::new();
    let mut at = from;
    while !flags_dead(rows, at) {
        let row = rows.get(at).filter(|row| row.is(INS))?;
        if row.is(READS) {
            if !row.is(J | SET | CMOV) {
                return None;
            }
            let cc = match row.condition() {
                cc @ (4 | 5 | 8 | 9) => cc,
                // (`l` is `s`, `ge` is `ns`)
                12 => 8,
                13 => 9,
                _ => return None,
            };
            readers.push((at, row.op - row.condition() + cc));
        } else if !row.is(MOV | MOVZX | MOVSX | MOVSXD | LEA) {
            return None;
        }
        at += 1;
    }
    (!readers.is_empty()).then_some(readers)
}

/// A comparison made again, nothing between changing the flags or what it compares: it goes.
fn repeated_compares(rows: &mut Vec<Row>) {
    // the last comparison (where it is), the registers it reads, and whether it reads memory
    let mut last: Option<(usize, u32, bool)> = None;
    let (mut to, mut i) = (0, 0);
    while i < rows.len() {
        let row = &rows[i];
        if row.is(COMPARE) {
            if last.is_some_and(|(at, ..)| rows[at].same(row)) {
                i += 1;
                continue;
            }
            last = Some((to, all_families(row), row.all().iter().any(|o| matches!(o, Opd::At(_)))));
        } else if let Some((_, read, memory)) = last {
            let keeps = row.is(MOV | LEA | MOVZX | MOVSX | MOVSXD | SET | CMOV) || row.is(J) && !row.is(JMP);
            let changes = match row.o[0] {
                Opd::At(_) => memory,
                other => families(&other) & read != 0,
            };
            if !keeps || changes {
                last = None;
            }
        }
        if to != i {
            rows[to] = rows[i];
        }
        to += 1;
        i += 1;
    }
    rows.truncate(to);
}

/// Something known of each label (or other name): by its number.
struct Known<T> {
    labels: Vec<T>,
    names: Vec<T>,
}

impl<T: Copy> Known<T> {
    fn new() -> Known<T> {
        Known { labels: Vec::new(), names: Vec::new() }
    }

    fn get(&self, name: u32) -> Option<T> {
        let list = if name & NUMBERED != 0 { &self.labels } else { &self.names };
        list.get((name & !NUMBERED) as usize).copied()
    }

    fn set(&mut self, name: u32, to: T, without: T) {
        let list = if name & NUMBERED != 0 { &mut self.labels } else { &mut self.names };
        let at = (name & !NUMBERED) as usize;
        if list.len() <= at {
            list.resize((at + 1).next_power_of_two().max(64), without);
        }
        list[at] = to;
    }
}

/// A conditional jump over a `jmp`, `jl A` / `jmp B` / `A:`, is the opposite conditional jump: `jge B` / `A:`.
fn jumps_over(rows: &mut Vec<Row>) {
    // (the jump over, the `jmp`, and what's in place of both)
    let mut found: Vec<(usize, usize, Row)> = Vec::new();
    let mut referenced: Option<Known<bool>> = None;
    let mut i = 0;
    while i < rows.len() {
        let row = &rows[i];
        if row.is(J) && !row.is(JMP) && row.n == 1
            // unused labels, then `jmp B`, then labels with `A:` among them
            && let Some(k) = (i + 1..rows.len()).find(|k| rows[*k].label().is_none())
            && rows[k].is(JMP)
            && is_label(&rows[k].o[0])
            && rows[k + 1..].iter().map_while(Row::label).any(|l| row.o[0] == Opd::Name(l))
        {
            // (the labels a table has, too)
            let referenced = referenced.get_or_insert_with(|| {
                let mut all = Known::new();
                rows.iter().filter(|row| !row.is(kind::LABEL)).for_each(|row| named(row, &mut |name| all.set(name, true, false)));
                all
            });
            if !rows[i + 1..k].iter().filter_map(Row::label).any(|l| referenced.get(l) == Some(true)) {
                found.push((i, k, Row::made(row.op ^ 1, &[rows[k].o[0]])));
                i = k + 1;
                continue;
            }
        }
        i += 1;
    }
    if found.is_empty() {
        return;
    }
    for (_, to, made) in &found {
        rows[*to] = *made;
    }
    let mut next = found.iter().peekable();
    without(rows, |i| {
        while next.next_if(|(_, to, _)| *to <= i).is_some() {}
        next.peek().is_some_and(|(from, ..)| *from <= i)
    });
}

/// The names in `row`.
fn named(row: &Row, name: &mut impl FnMut(u32)) {
    for o in &row.o {
        match o {
            Opd::Name(n) => name(*n),
            Opd::At(at) if at.name != 0 => name(at.name - 1),
            _ => {}
        }
    }
}

/// A condition kept as a 0 or 1 and tested right away jumps on the comparison itself.
fn set_branches(rows: &mut Vec<Row>) {
    let mut i = 0;
    while i < rows.len() {
        let byte = match rows[i].o[0] {
            Opd::Reg(r) if rows[i].is(SET) && r.size == 1 && r.n != 4 => r.n,
            _ => {
                i += 1;
                continue;
            }
        };
        let whole = reg(4, byte);
        // (past a `movzx` of it)
        let mut at = i + 1;
        if rows.get(at).is_some_and(|row| row.is(MOVZX) && row.all() == [whole, rows[i].o[0]]) {
            at += 1;
        }
        let tested = rows.get(at).is_some_and(|row| row.is(TEST) && row.all() == [whole, whole]);
        if tested
            && let Some(jump) = rows.get(at + 1).copied()
            && matches!(jump.op, J_E | J_NE)
            && jump.n == 1
            && flags_dead(rows, at + 2)
        {
            let cc = rows[i].condition() ^ u16::from(jump.op == J_E);
            rows[at + 1] = Row::made(J_ + cc, &[jump.o[0]]);
            rows.remove(at);
        }
        i += 1;
    }
}
const J_E: u16 = J_ + 4;
const J_NE: u16 = J_ + 5;

/// `movsxd rax, eax` left out where the upper half of rax isn't read before an instruction writes eax.
fn sign_extensions(rows: &mut Vec<Row>) {
    let (rax, eax) = (reg(8, 0), reg(4, 0));
    let whole = |o: &Opd| *o == rax || matches!(o, Opd::At(at) if at.base == 0 || at.index == 0);
    let mut gone: Vec<usize> = Vec::new();
    for i in 0..rows.len() {
        if !rows[i].is(MOVSXD) || rows[i].o[0] != rax || whole(&rows[i].o[1]) {
            continue;
        }
        let source = rows[i].o[1];
        for j in i + 1..rows.len() {
            let row = &rows[j];
            if !row.is(INS) || row.is(J | CALL | PUSH | POP | XCHG) || matches!(row.op, RET | CQO) || row.all().iter().any(whole) {
                break;
            }
            let first = row.all().first();
            let writes = row.is(MOV | MOVZX | MOVSX | K_ADD | K_SUB | IMUL | LOGIC | SHL | SAR | SHR | LEA) || matches!(row.op, NEG | NOT);
            if first == Some(&eax) && writes || row.is(IDIV) {
                if source == eax {
                    gone.push(i);
                } else {
                    rows[i] = Row::made(MOV_, &[eax, source]);
                }
                break;
            }
            // anything else only reads eax (or parts of it), or leaves rax alone
            let part = |o: &Opd| matches!(o, Opd::Reg(Reg { size: 1 | 2, n: 0, .. }));
            if row.all().iter().skip(1).any(part) && !(row.is(MOV | COMPARE | LOGIC) || matches!(row.op, ADD | SUB)) {
                break;
            }
            // (a write to part of eax keeps the rest, the upper half too)
            if first.is_some_and(part) {
                break;
            }
        }
    }
    if !gone.is_empty() {
        let mut next = gone.iter().peekable();
        without(rows, |i| next.next_if(|at| **at == i).is_some());
    }
}

/// `xchg rax, r11` / a load into rax / `xchg rax, r11`: the load into r11 (32-bit: `eax`, `ebx`).
fn swaps(rows: &mut Vec<Row>) {
    let (mut i, mut to) = (0, 0);
    while i < rows.len() {
        if rows[i].is(XCHG)
            && let Some([a, load, c]) = rows.get(i..i + 3)
            && a.same(c)
            && load.is(MOV | MOVSXD | MOVZX | MOVSX | LEA)
            && load.n == 2
            && let (Opd::Reg(x), Opd::Reg(y), Opd::Reg(r)) = (a.o[0], a.o[1], load.o[0])
            && (x.size, x.n, y.size, y.n) == (8, 0, 8, 11)
            && matches!(r, Reg { size: 4 | 8, n: 0, .. })
            && families(&load.o[1]) & (1 | 1 << 11) == 0
        {
            rows[to] = Row::made(load.op, &[reg(r.size, 11), load.o[1]]);
            to += 1;
            i += 3;
            continue;
        }
        if to != i {
            rows[to] = rows[i];
        }
        to += 1;
        i += 1;
    }
    rows.truncate(to);
}

/// Instructions after a `jmp` or `ret`, up to the next label something names (or anything else): never run.
fn dead_code(rows: &mut Vec<Row>) {
    let numbered = |row: &Row| row.label().is_some_and(|l| l & NUMBERED != 0);
    // (whether there's anything after one, and a label to ask that of)
    let (mut after, mut any, mut asked) = (false, false, false);
    for row in rows.iter() {
        let here = after && numbered(row);
        any |= here || after && row.is(INS);
        asked |= here;
        // (what's after what's left out, too)
        after = if row.is(INS) { after || row.is(ENDS) } else { here };
    }
    if !any {
        return;
    }
    // (looked for once there's a label to ask it of)
    let mut all = Known::new();
    if asked {
        rows.iter().filter(|row| !row.is(kind::LABEL)).for_each(|row| named(row, &mut |name| if name & NUMBERED != 0 { all.set(name, true, false) }));
    }
    let mut dead = false;
    rows.retain(|row| {
        if dead && row.label().is_some_and(|l| l & NUMBERED != 0 && all.get(l) != Some(true)) {
            return false;
        }
        if !row.is(INS) {
            dead = false;
            return true;
        }
        if dead {
            return false;
        }
        dead = row.is(ENDS);
        true
    });
}

/// Jumps to the next row left out, and jumps to a jump sent to where that one goes.
fn jumps(rows: &mut Vec<Row>) {
    // where each label's code jumps straight on to, if it starts with a `jmp`
    let mut on: Known<Opd> = Known::new();
    let (mut names, mut any) = (0, false);
    for i in 0..rows.len() {
        if rows[i].is(kind::LABEL) {
            names += 1;
            continue;
        }
        if names > 0 && rows[i].is(JMP) {
            any = true;
            for label in rows[i - names..i].iter().filter_map(Row::label) {
                on.set(label, rows[i].o[0], Opd::No);
            }
        }
        names = 0;
    }
    let goes = |at: &Opd| if let Opd::Name(name) = at { on.get(*name).filter(|to| *to != Opd::No) } else { None };
    let follow = |target: &Opd| {
        let mut at = goes(target)?;
        for _ in 1..8 {
            match goes(&at) {
                Some(next) if next != at => at = next,
                _ => break,
            }
        }
        (at != *target).then_some(at)
    };
    let mut gone: Vec<usize> = Vec::new();
    for i in 0..rows.len() {
        let row = &rows[i];
        if !row.is(J) || row.n != 1 {
            continue;
        }
        let target = row.o[0];
        if row.is(JMP) {
            // `jmp L` with only labels before `L:`
            if is_label(&target) && rows[i + 1..].iter().map_while(Row::label).any(|l| target == Opd::Name(l)) {
                gone.push(i);
                continue;
            }
        }
        if any
            && let Some(to) = follow(&target).filter(|to| row.is(JMP) || is_label(to))
        {
            rows[i] = Row::made(row.op, &[to]);
        }
    }
    if !gone.is_empty() {
        let mut next = gone.iter().peekable();
        without(rows, |i| next.next_if(|at| **at == i).is_some());
    }
}
