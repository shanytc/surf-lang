//! A function's code as rows, not as text: each instruction is what it is and its operands from where it's chosen until
//! its machine code is made of it. (Text takes longer to write, to tidy and to read again than all else that's done to
//! it. It's what the other assemblers are given, and what `--emit asm` shows: `backend::peephole` tidies that.)

use super::piece::Named;
use super::{Assembler, Fixup, Mem, Op, Operand, Piece, Reg, Section, What, instructions, number, register};
use crate::fast::HashMap;
use std::sync::OnceLock;

/// No register.
pub const NO: u8 = 0xff;
/// A name that's `label_` and a number: the number with this.
pub const LABEL: u32 = 1 << 31;

/// A place in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    /// as `Reg::size`, 0 if it isn't said
    pub size: u8,
    /// `NO` if there's none; and so is `index`, by `1 << scale`
    pub base: u8,
    pub index: u8,
    pub scale: u8,
    pub disp: i32,
    /// whose address it's from: a name's number and 1, 0 if none's
    pub name: u32,
}

/// An operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opd {
    No,
    Reg(Reg),
    At(At),
    Num(i64),
    /// a number of 64 bits that's no `i64`
    Big(u64),
    /// a function or a label
    Name(u32),
}

/// What an instruction is, of what's asked of one (see `backend::tidy`): one bit each.
pub mod kind {
    pub const J: u32 = 1;
    pub const JMP: u32 = 1 << 1;
    pub const SET: u32 = 1 << 2;
    pub const CMOV: u32 = 1 << 3;
    pub const COMPARE: u32 = 1 << 4;
    pub const TEST: u32 = 1 << 5;
    pub const LEA: u32 = 1 << 6;
    pub const IMUL: u32 = 1 << 7;
    pub const XCHG: u32 = 1 << 8;
    pub const MOVSXD: u32 = 1 << 9;
    /// movzx
    pub const MOVZX: u32 = 1 << 10;
    pub const MOVSX: u32 = 1 << 11;
    pub const MOV: u32 = 1 << 12;
    /// nothing after it is run
    pub const ENDS: u32 = 1 << 13;
    pub const CALL: u32 = 1 << 14;
    /// and, or, xor
    pub const LOGIC: u32 = 1 << 15;
    pub const K_ADD: u32 = 1 << 16;
    pub const K_SUB: u32 = 1 << 17;
    /// inc, dec, neg
    pub const STEP: u32 = 1 << 18;
    pub const PUSH: u32 = 1 << 19;
    pub const POP: u32 = 1 << 20;
    pub const SAR: u32 = 1 << 21;
    pub const SHL: u32 = 1 << 22;
    pub const SHR: u32 = 1 << 23;
    /// what it does to the flags
    pub const READS: u32 = 1 << 24;
    pub const SETS: u32 = 1 << 25;
    pub const KEEPS: u32 = 1 << 26;
    /// no instruction, but a label in the function
    pub const LABEL: u32 = 1 << 27;
    /// an instruction
    pub const INS: u32 = 1 << 28;
    pub const IDIV: u32 = 1 << 30;
    /// made in this round of passes
    pub const NEW: u32 = 1 << 31;
}

/// What a row that's no instruction is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Other {
    /// the function starts, and ends
    Start,
    End,
    Label,
    /// one that's seen from outside the function
    Seen,
    Align,
    /// how far one label is from another, 4 bytes
    Apart,
}

/// A row: an instruction, or one of `Other`.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// which it is (see `OPS`), or an `Other`
    pub op: u16,
    /// how many operands it has
    pub n: u8,
    /// `lock` or `rep` before it: that byte, or 0
    pub pre: u8,
    pub kind: u32,
    pub o: [Opd; 4],
}

/// The instructions there are: what each is, by its number, and the numbers by name. The first are those of `first`.
struct Ops {
    op: Vec<Op>,
    name: Vec<&'static str>,
    kind: Vec<u32>,
    /// (the same bits moved, joined or cleared, a byte shorter: that one's number, or its own)
    short: Vec<u16>,
    by_name: HashMap<&'static str, u16>,
}

/// The numbers of the instructions the code here makes itself: those of `FIRST`.
pub mod first {
    pub const MOV_: u16 = 0;
    pub const LEA_: u16 = 1;
    pub const TEST_: u16 = 2;
    pub const CMP: u16 = 3;
    pub const XOR_: u16 = 4;
    pub const ADD: u16 = 5;
    pub const SUB: u16 = 6;
    pub const AND_: u16 = 7;
    pub const OR_: u16 = 8;
    pub const SHL_: u16 = 9;
    pub const SHR_: u16 = 10;
    pub const SAR_: u16 = 11;
    pub const MOVZX_: u16 = 12;
    pub const MOVSX_: u16 = 13;
    pub const MOVSXD_: u16 = 14;
    pub const PUSH_: u16 = 15;
    pub const POP_: u16 = 16;
    pub const CALL_: u16 = 17;
    pub const RET: u16 = 18;
    pub const JMP_: u16 = 19;
    pub const INC: u16 = 20;
    pub const DEC: u16 = 21;
    pub const IMUL_: u16 = 22;
    pub const NEG: u16 = 23;
    pub const NOT: u16 = 24;
    pub const CQO: u16 = 25;
    /// `je` is `J + 4`: the condition as it's encoded
    pub const J_: u16 = 32;
    pub const SET_: u16 = 48;
    pub const CMOV_: u16 = 64;
}
const FIRST: [&str; 26] = [
    "mov", "lea", "test", "cmp", "xor", "add", "sub", "and", "or", "shl", "shr", "sar", "movzx", "movsx", "movsxd", "push", "pop", "call", "ret", "jmp", "inc", "dec", "imul", "neg", "not", "cqo",
];
/// A condition's letters, by its number. (What's the opposite of one is 1 more or less.)
const LETTERS: [&str; 16] = ["o", "no", "b", "ae", "e", "ne", "be", "a", "s", "ns", "p", "np", "l", "ge", "le", "g"];

fn ops() -> &'static Ops {
    static MADE: OnceLock<Ops> = OnceLock::new();
    MADE.get_or_init(|| {
        let all = instructions();
        let mut names: Vec<&'static str> = FIRST.to_vec();
        names.resize(usize::from(first::J_), "");
        for letter in ["j", "set", "cmov"] {
            names.extend(LETTERS.iter().map(|cc| &**all.get_key_value(format!("{letter}{cc}").as_str()).expect("a condition's").0));
        }
        let mut by_name: HashMap<&'static str, u16> = names.iter().enumerate().filter(|(_, name)| !name.is_empty()).map(|(i, name)| (*name, i as u16)).collect();
        for (name, op) in all {
            // (`jz` is `je`)
            let same = match op {
                Op::Jump(Some(cc)) => first::J_ + u16::from(*cc),
                Op::Set(cc) => first::SET_ + u16::from(*cc),
                Op::CMov(cc) => first::CMOV_ + u16::from(*cc),
                _ => names.len() as u16,
            };
            by_name.entry(name).or_insert_with(|| {
                if usize::from(same) == names.len() {
                    names.push(name);
                }
                same
            });
        }
        let op = names.iter().map(|name| all.get(*name).copied().unwrap_or(Op::Plain(&[]))).collect();
        let mut short: Vec<u16> = (0..names.len() as u16).collect();
        for (long, than) in [("movapd", "movaps"), ("xorpd", "xorps"), ("andpd", "andps"), ("andnpd", "andnps"), ("orpd", "orps"), ("unpcklpd", "movlhps")] {
            short[usize::from(by_name[long])] = by_name[than];
        }
        Ops { op, short, kind: names.iter().map(|name| kind_of(name)).collect(), name: names, by_name }
    })
}

/// What instruction `op` (see `first`) is called.
pub fn word(op: u16) -> &'static str {
    ops().name[usize::from(op)]
}

fn kind_of(name: &str) -> u32 {
    use kind::*;
    INS | match name {
        "mov" => MOV | KEEPS,
        "lea" => LEA | KEEPS,
        "cmp" => COMPARE | SETS,
        "test" => COMPARE | TEST | SETS,
        "jmp" => J | JMP | ENDS,
        "ret" => ENDS | SETS,
        "call" => CALL | SETS,
        "push" => PUSH | KEEPS,
        "pop" => POP | KEEPS,
        "sar" => SAR | KEEPS,
        "shl" => SHL | KEEPS,
        "shr" => SHR | KEEPS,
        "and" | "or" | "xor" => LOGIC | SETS,
        "add" => K_ADD | SETS,
        "sub" => K_SUB | SETS,
        "inc" | "dec" => STEP,
        "neg" => STEP | SETS,
        "imul" => IMUL | SETS,
        "idiv" => IDIV | SETS,
        "xchg" => XCHG | KEEPS,
        "movsxd" => MOVSXD | KEEPS,
        "movzx" => MOVZX | KEEPS,
        "movsx" => MOVSX | KEEPS,
        "comisd" | "ucomisd" | "comiss" | "ucomiss" => SETS,
        "cdq" | "cqo" | "movq" | "movsd" | "movss" => KEEPS,
        "adc" | "sbb" => READS,
        _ if name.starts_with("cvt") => KEEPS,
        _ if name.starts_with('j') => J | READS,
        _ if name.starts_with("set") => SET | READS,
        _ if name.starts_with("cmov") => CMOV | READS,
        _ => 0,
    }
}

impl Row {
    /// Instruction `op` (see `first`) of these.
    pub fn of(op: u16, operands: &[Opd]) -> Row {
        let mut o = [Opd::No; 4];
        o[..operands.len()].copy_from_slice(operands);
        Row { op, n: operands.len() as u8, pre: 0, kind: ops().kind[usize::from(op)], o }
    }

    /// Another in a row's place.
    pub fn made(op: u16, operands: &[Opd]) -> Row {
        let row = Row::of(op, operands);
        Row { kind: row.kind | kind::NEW, ..row }
    }

    pub fn other(what: Other, a: Opd, b: Opd) -> Row {
        Row { op: what as u16, n: 0, pre: 0, kind: if what == Other::Label { kind::LABEL } else { 0 }, o: [a, b, Opd::No, Opd::No] }
    }

    pub fn is(&self, kind: u32) -> bool {
        self.kind & kind != 0
    }

    /// Its operands.
    pub fn all(&self) -> &[Opd] {
        &self.o[..usize::from(self.n)]
    }

    /// The condition of a `jcc`, `setcc` or `cmovcc`.
    pub fn condition(&self) -> u16 {
        self.op & 15
    }

    /// The label it places, if it's one only the function has.
    pub fn label(&self) -> Option<u32> {
        match self.o[0] {
            Opd::Name(name) if self.is(kind::LABEL) => Some(name),
            _ => None,
        }
    }

    /// The same instruction of the same operands.
    pub fn same(&self, other: &Row) -> bool {
        (self.op, self.pre, self.n) == (other.op, other.pre, other.n) && self.o == other.o
    }
}

/// The names in a function's code, but for its labels: each has a number.
#[derive(Clone, Default)]
struct Names {
    text: String,
    at: Vec<(u32, u32)>,
    /// by what's made of its letters
    by: HashMap<u64, u32>,
}

impl Names {
    fn get(&self, n: u32) -> &str {
        let (from, to) = self.at[n as usize];
        &self.text[from as usize..to as usize]
    }

    fn number(&mut self, name: &str) -> u32 {
        // (none has as many labels)
        if let Some(digits) = name.strip_prefix("label_")
            && digits.len() < 9
            && (digits == "0" || !digits.starts_with('0'))
            && let Ok(n) = digits.parse::<u32>()
        {
            return LABEL | n;
        }
        let mut key = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
        loop {
            match self.by.get(&key) {
                Some(n) if self.get(*n) == name => return *n,
                // (another that comes to the same)
                Some(_) => key = key.wrapping_add(1),
                None => {
                    let (n, from) = (self.at.len() as u32, self.text.len() as u32);
                    self.text.push_str(name);
                    self.at.push((from, self.text.len() as u32));
                    self.by.insert(key, n);
                    return n;
                }
            }
        }
    }
}

/// The code of a function.
#[derive(Clone, Default)]
pub struct Rows {
    pub rows: Vec<Row>,
    names: Names,
    /// whether there was something in it that isn't known here
    unknown: bool,
}

impl Rows {
    /// Have none, for the next function.
    pub fn clear(&mut self) {
        self.rows.clear();
        self.names.text.clear();
        self.names.at.clear();
        self.names.by.clear();
        self.unknown = false;
    }

    /// The number of `name`.
    pub fn name(&mut self, name: &str) -> u32 {
        self.names.number(name)
    }

    /// The function starts here, or ends: `name` is its.
    pub fn put(&mut self, what: Other, name: &str) {
        let name = Opd::Name(self.name(name));
        self.rows.push(Row::other(what, name, Opd::No));
    }

    /// The instruction that's `text`, or what else can be in a function's code (`align 16`, `dd a-b, c-b`).
    pub fn instruction(&mut self, text: &str) {
        if self.read(text).is_none() {
            self.unknown = true;
        }
    }

    /// The code of a function that's `text`.
    pub fn function(&mut self, text: &str) {
        for line in text.lines().map(str::trim_ascii).filter(|line| !line.is_empty()) {
            if let Some(name) = line.strip_suffix("::") {
                self.put(Other::Seen, name);
            } else if let Some(name) = line.strip_suffix(':') {
                self.put(Other::Label, name);
            } else if let Some(name) = line.strip_suffix(" proc") {
                self.put(Other::Start, name);
            } else if let Some(name) = line.strip_suffix(" endp") {
                self.put(Other::End, name);
            } else {
                self.instruction(line);
            }
        }
    }

    /// Instruction `op` (see `first`) of `to`, what's jumped to or called.
    pub fn to(&mut self, op: u16, to: &str) {
        match self.operand(to) {
            Some(to) => self.rows.push(Row::of(op, &[to])),
            None => self.unknown = true,
        }
    }

    /// The place in memory that's `size` bytes (0: it isn't said) at `symbol`, or at a register and maybe another by 1, 2, 4
    /// or 8, and `disp` on: as `memory` reads it, where it's one that it can read.
    pub fn at(&mut self, size: u8, base: Result<u8, &str>, index: Option<(u8, i64)>, disp: i64) -> Option<At> {
        let disp = disp.try_into().ok()?;
        let name = match base {
            Ok(_) => 0,
            Err(symbol) if index.is_none() && super::is_name(symbol) && register(symbol).is_none() => self.name(symbol) + 1,
            Err(_) => return None,
        };
        let (index, scale) = index.map_or((NO, 0), |(r, by)| (r, by.trailing_zeros() as u8));
        Some(At { size, base: base.unwrap_or(NO), index, scale, disp, name })
    }

    /// Whether the last row is the one `text` is read as.
    #[cfg(debug_assertions)]
    pub fn last_is(&mut self, text: &str) -> bool {
        self.instruction(text);
        let read = self.rows.pop();
        matches!((read, self.rows.last()), (Some(read), Some(last)) if read.same(last) && read.kind == last.kind)
    }

    fn read(&mut self, text: &str) -> Option<()> {
        let (mut word, mut rest) = text.split_once(' ').unwrap_or((text, ""));
        let pre = match word {
            "lock" => 0xf0,
            "rep" => 0xf3,
            _ => 0,
        };
        if pre != 0 {
            (word, rest) = rest.split_once(' ').unwrap_or((rest, ""));
        }
        let ops = ops();
        let Some(op) = ops.by_name.get(word) else {
            match word {
                "align" => self.rows.push(Row::other(Other::Align, Opd::Num(rest.parse::<u32>().ok().filter(|n| n.is_power_of_two() && *n <= 64)?.into()), Opd::No)),
                "dd" => {
                    for pair in rest.split(", ") {
                        let (name, from) = pair.split_once('-')?;
                        let (name, from) = (self.name(name), self.name(from));
                        self.rows.push(Row::other(Other::Apart, Opd::Name(name), Opd::Name(from)));
                    }
                }
                _ => return None,
            }
            return Some(());
        };
        let mut row = Row { op: *op, n: 0, pre, kind: if pre == 0 { ops.kind[usize::from(*op)] } else { kind::INS }, o: [Opd::No; 4] };
        if !rest.is_empty() {
            for part in rest.split(',') {
                *row.o.get_mut(usize::from(row.n))? = self.operand(part.trim_ascii())?;
                row.n += 1;
            }
        }
        let short = ops.short[usize::from(row.op)];
        // (only of two registers: half of what's in memory is another instruction's)
        if short != row.op && !(matches!(ops.op[usize::from(short)], Op::Sse(0, 1, 0x16, _)) && matches!(row.o[1], Opd::At(_))) {
            row.op = short;
        }
        self.rows.push(row);
        Some(())
    }

    fn operand(&mut self, s: &str) -> Option<Opd> {
        if let Some(r) = register(s) {
            return Some(Opd::Reg(r));
        }
        if let Some(inner) = s.strip_suffix(']') {
            let (size, inner) = inner.split_once('[')?;
            let size = match size.trim_ascii_end() {
                "" => 0,
                "byte ptr" => 1,
                "word ptr" => 2,
                "dword ptr" => 4,
                "qword ptr" => 8,
                "xmmword ptr" => 16,
                "ymmword ptr" => 32,
                _ => return None,
            };
            return self.memory(size, inner).map(Opd::At);
        }
        if let Some(n) = number(s) {
            return i64::try_from(n).map(Opd::Num).ok().or_else(|| u64::try_from(n).ok().map(Opd::Big));
        }
        super::is_name(s).then(|| Opd::Name(self.name(s)))
    }

    /// (See `Assembler::memory`.)
    fn memory(&mut self, size: u8, inner: &str) -> Option<At> {
        let mut at = At { size, base: NO, index: NO, scale: 0, disp: 0, name: 0 };
        let (mut rest, mut minus, mut disp) = (inner, false, 0i64);
        loop {
            let end = rest.find(['+', '-']).unwrap_or(rest.len());
            let term = rest[..end].trim_ascii();
            if let Some(n) = number(term) {
                disp += if minus { -n as i64 } else { n as i64 };
            } else if minus {
                return None;
            } else if let Some((r, scale)) = term.split_once('*') {
                let r = register(r).filter(|r| r.size == 8 && r.n != 4 && at.index == NO)?;
                let scale = match scale {
                    "1" => 0,
                    "2" => 1,
                    "4" => 2,
                    "8" => 3,
                    _ => return None,
                };
                (at.index, at.scale) = (r.n, scale);
            } else if let Some(r) = register(term) {
                match (r.size, at.base, at.index) {
                    (8, NO, _) => at.base = r.n,
                    // (`rsp` can only be the base)
                    (8, base, NO) if r.n == 4 && base != 4 => (at.base, at.index) = (4, base),
                    (8, _, NO) if r.n != 4 => at.index = r.n,
                    _ => return None,
                }
            } else if super::is_name(term) && at.name == 0 {
                at.name = self.name(term) + 1;
            } else {
                return None;
            }
            if end == rest.len() {
                break;
            }
            minus = rest.as_bytes()[end] == b'-';
            rest = &rest[end + 1..];
        }
        at.disp = disp.try_into().ok()?;
        let registers = at.base != NO || at.index != NO;
        (registers != (at.name != 0)).then_some(at)
    }

    /// Whether nothing after `row`, a function's last, is gone on into (see `fold::is_end`).
    pub fn is_end(&self, row: &Row) -> bool {
        let stops = |o: &Opd| matches!(o, Opd::Name(n) if n & LABEL == 0 && crate::backend::fold::STOPS.contains(&self.names.get(*n)));
        if !row.is(kind::INS) {
            return row.op == Other::Apart as u16;
        }
        row.is(kind::JMP) || row.op == first::RET && row.n == 0 || row.is(kind::CALL) && stops(&row.o[0])
    }

    /// Its machine code, if all in it is known here, and the names in it: what `Piece::names` is to be given.
    pub fn piece(&self) -> Option<(Piece, String)> {
        if self.unknown {
            return None;
        }
        let mut a = Assembler { section: Some(Section::Code), ..Assembler::default() };
        a.code.reserve(self.rows.len() * 4);
        // (which of the piece's each name is, and each label: in the order they come)
        const NOT_YET: u32 = u32::MAX;
        let mut names = vec![NOT_YET; self.names.at.len()];
        let mut labels: Vec<u32> = Vec::new();
        let mut named: Vec<Named> = Vec::with_capacity(names.len() + 8);
        let mut which = |name: u32, named: &mut Vec<Named>| {
            let (place, at) = if name & LABEL == 0 {
                (&mut names[name as usize], self.names.at[name as usize])
            } else {
                let n = (name & !LABEL) as usize;
                if labels.len() <= n {
                    labels.resize((n + 1).next_power_of_two(), NOT_YET);
                }
                (&mut labels[n], (0, 0))
            };
            if *place == NOT_YET {
                *place = named.len() as u32;
                named.push(Named { at, label: None, function: false });
            }
            *place
        };
        let ops = ops();
        for row in &self.rows {
            if row.is(kind::INS) {
                let mut all = [Operand::Imm(0); 4];
                let n = usize::from(row.n);
                for (to, from) in all.iter_mut().zip(&row.o[..n]) {
                    *to = match from {
                        Opd::Reg(r) => Operand::Reg(*r),
                        Opd::Num(n) => Operand::Imm(i128::from(*n)),
                        Opd::Big(n) => Operand::Imm(i128::from(*n)),
                        Opd::Name(name) => Operand::Symbol(which(*name, &mut named)),
                        Opd::At(at) => Operand::Mem(Mem {
                            size: at.size,
                            base: (at.base != NO).then_some(at.base),
                            index: (at.index != NO).then_some((at.index, at.scale)),
                            disp: at.disp.into(),
                            symbol: (at.name != 0).then(|| which(at.name - 1, &mut named)),
                        }),
                        Opd::No => return None,
                    };
                }
                if row.pre != 0 {
                    a.code.push(row.pre);
                }
                let op = ops.op[usize::from(row.op)];
                // (`movsd` without values is another instruction)
                if n == 0 && matches!(op, Op::SseMove(super::F2, ..)) {
                    a.code.push(0xa5);
                    continue;
                }
                a.encoded(op, &all[..n]).ok()?;
                continue;
            }
            let (Opd::Name(first), Opd::No | Opd::Name(_)) = (row.o[0], row.o[1]) else {
                let Opd::Num(n) = row.o[0] else { return None };
                a.point(What::Align(n as u32));
                continue;
            };
            let first = which(first, &mut named);
            if let Opd::Name(from) = row.o[1] {
                let from = which(from, &mut named);
                a.code_fixups.push(Fixup { at: a.code.len() as u32, symbol: first, after: 0, call: false, from: Some(from) });
                a.code.extend([0; 4]);
            } else if row.op != Other::End as u16 {
                let point = a.point(What::Label);
                let name = &mut named[first as usize];
                name.function = row.op == Other::Start as u16;
                if name.label.replace(point).is_some() {
                    return None;
                }
            }
        }
        // (a label that's nowhere)
        if labels.iter().any(|n| *n != NOT_YET && named[*n as usize].label.is_none()) {
            return None;
        }
        Some((Piece { code: a.code, points: a.points, fixups: a.code_fixups, names: named }, self.names.text.clone()))
    }
}
