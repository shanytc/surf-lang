//! The assembler built in: the 64-bit MASM code Surf writes made into a Windows object (COFF) here, byte for
//! byte as `ml64.exe` encodes it (`tests/assembler.rs` compares the two). Starting `ml64` for each part of a
//! program takes longer than all of this. It knows what Surf writes and no more: anything else is an error,
//! and that code goes to `ml64` instead (see `toolchain::assemble_parts`).

use crate::fast::HashMap;
use std::sync::OnceLock;

mod piece;
mod room;
mod rows;
pub use piece::{Piece, Placed, assemble_pieces, piece};
pub use room::assemble_in_room;
pub use rows::{At, LABEL, NO, Opd, Other, Row, Rows, first, kind, word};

/// The object for assembly `text`, or what in it isn't known here.
pub fn assemble(text: &str) -> Result<Vec<u8>, String> {
    assemble_like(text, None)
}

/// `assemble`, each jump as long as it is in `like`, the same code from `ml64`, for the tests to compare the
/// two: `ml64` makes a few long that needn't be.
#[doc(hidden)]
pub fn assemble_like<'t>(text: &'t str, like: Option<&'t [u8]>) -> Result<Vec<u8>, String> {
    Assembler { like, ..Assembler::default() }.read(text)?.object()
}

// ---- operands ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reg {
    /// 1, 2, 4 or 8 bytes; 16 for an xmm register, 32 for a ymm one
    pub size: u8,
    pub n: u8,
    /// `sil`, `dil`, `bpl`, `spl`: with a REX prefix only (without one it's `dh`...)
    pub rex: bool,
}

#[derive(Clone, Copy, Debug)]
struct Mem {
    /// as `Reg::size`, 0 if it isn't written
    size: u8,
    base: Option<u8>,
    index: Option<(u8, u8)>,
    disp: i64,
    symbol: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
enum Operand {
    Reg(Reg),
    Mem(Mem),
    Imm(i128),
    /// a function or a label
    Symbol(u32),
}

fn register(s: &str) -> Option<Reg> {
    let b = s.as_bytes();
    let made = |size, n| Some(Reg { size, n, rex: false });
    if b.len() < 2 || b.len() > 5 {
        return None;
    }
    if &b[1..] == b"mm" || b.len() > 3 && &b[1..3] == b"mm" {
        let n: u8 = s[3..].parse().ok().filter(|n| *n < 16)?;
        return match b[0] {
            b'x' => made(16, n),
            b'y' => made(32, n),
            _ => None,
        };
    }
    if b[0] == b'r' && b[1].is_ascii_digit() {
        let (digits, size) = match b[b.len() - 1] {
            b'd' => (&s[1..s.len() - 1], 4),
            b'w' => (&s[1..s.len() - 1], 2),
            b'b' => (&s[1..s.len() - 1], 1),
            _ => (&s[1..], 8),
        };
        let n: u8 = digits.parse().ok().filter(|n| (8..16).contains(n))?;
        return made(size, n);
    }
    const NAMES: [&[u8]; 8] = [b"ax", b"cx", b"dx", b"bx", b"sp", b"bp", b"si", b"di"];
    let named = |name: &[u8]| NAMES.iter().position(|n| *n == name).map(|n| n as u8);
    match b {
        [b'r', rest @ ..] if rest.len() == 2 => made(8, named(rest)?),
        [b'e', rest @ ..] if rest.len() == 2 => made(4, named(rest)?),
        [_, _] if named(b).is_some() => made(2, named(b)?),
        [first, b'l'] => made(1, [b'a', b'c', b'd', b'b'].iter().position(|c| c == first)? as u8),
        [_, _, b'l'] => Some(Reg { size: 1, n: named(&b[..2]).filter(|n| *n >= 4)?, rex: true }),
        _ => None,
    }
}

/// A number as MASM writes one: `12`, `-12`, `0FFh`.
fn number(s: &str) -> Option<i128> {
    let (minus, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, s),
    };
    if !digits.as_bytes().first()?.is_ascii_digit() {
        return None;
    }
    let n = match digits.strip_suffix(['h', 'H']) {
        Some(hex) => i128::from(u64::from_str_radix(hex, 16).ok()?),
        None => i128::from(digits.parse::<u64>().ok()?),
    };
    Some(if minus { -n } else { n })
}

/// Whether `s` is a name (of a function, a label or data).
fn is_name(s: &str) -> bool {
    let part = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$' | b'@' | b'?' | b'.');
    s.as_bytes().first().is_some_and(|c| !c.is_ascii_digit()) && s.bytes().all(part)
}

// ---- instructions ----

/// The prefix that's part of an instruction (0: none).
const P66: u8 = 0x66;
const F2: u8 = 0xf2;
const F3: u8 = 0xf3;

/// What an instruction's name says of how it's encoded. Opcodes are those after `0F` (map 1), `0F 38` (2) or
/// `0F 3A` (3), but where it says otherwise.
#[derive(Clone, Copy, Debug)]
enum Op {
    /// add, or, adc, sbb, and, sub, xor, cmp
    Alu(u8),
    Test,
    Mov,
    /// movzx, movsx: the opcode for a byte (for 16 bits, one more)
    Extend(u8),
    Movsxd,
    Lea,
    Push,
    Pop,
    /// inc, dec
    Step(u8),
    /// not, neg, mul, div, idiv: the opcode's `/n`
    One(u8),
    Imul,
    Shift(u8),
    Set(u8),
    CMov(u8),
    /// a jump: its condition, none for `jmp`
    Jump(Option<u8>),
    Call,
    Bit(u8),
    Xchg,
    /// xadd, cmpxchg: the opcode for a byte
    Exchange(u8),
    /// these bytes
    Plain(&'static [u8]),
    /// a register from a register or memory: tzcnt, bsf
    Count(u8, u8),
    /// `bswap`
    Swap,
    Prefetch(u8),
    /// xmm from xmm or memory: prefix, map, opcode, whether a number follows
    Sse(u8, u8, u8, bool),
    /// a move, xmm from xmm or memory, or to memory: prefix, opcode, opcode to memory
    SseMove(u8, u8, u8),
    /// a move that's only from or to memory (`movhpd`)
    SseHalf(u8, u8, u8),
    /// a shift by an xmm, or by a number: opcode, opcode with a number, its `/n`
    SseShift(u8, u8, u8),
    /// a comparison whose name says which: prefix, which
    SseCompare(u8, u8),
    /// a register from an xmm or memory: prefix, opcode
    ToInt(u8, u8),
    /// an xmm from a register or memory: prefix, opcode
    FromInt(u8, u8),
    Movd,
    Movq,
    /// the same, encoded with VEX: prefix, map, opcode, W, whether it takes two values, whether a number follows
    Vex(u8, u8, u8, bool, bool, bool),
    VexMove(u8, u8, u8),
    VexShift(u8, u8, u8),
    VexCompare(u8, u8),
    /// half a ymm to an xmm or memory: opcode (map 3)
    VexHalf(u8),
    VexMovd,
    VexMovq,
}

const CONDITIONS: [(&str, u8); 28] = [
    ("o", 0), ("no", 1), ("b", 2), ("c", 2), ("nae", 2), ("ae", 3), ("nb", 3), ("nc", 3), ("e", 4), ("z", 4), ("ne", 5), ("nz", 5), ("be", 6), ("na", 6),
    ("a", 7), ("nbe", 7), ("s", 8), ("ns", 9), ("p", 10), ("pe", 10), ("np", 11), ("po", 11), ("l", 12), ("nge", 12), ("ge", 13), ("le", 14), ("ng", 14), ("g", 15),
];

fn instructions() -> &'static HashMap<String, Op> {
    static MADE: OnceLock<HashMap<String, Op>> = OnceLock::new();
    MADE.get_or_init(|| {
        let mut all: HashMap<String, Op> = HashMap::default();
        for (i, name) in ["add", "or", "adc", "sbb", "and", "sub", "xor", "cmp"].iter().enumerate() {
            all.insert(name.to_string(), Op::Alu(i as u8));
        }
        for (name, n) in [("rol", 0), ("ror", 1), ("shl", 4), ("shr", 5), ("sar", 7)] {
            all.insert(name.to_string(), Op::Shift(n));
        }
        for (cond, n) in CONDITIONS {
            all.insert(format!("j{cond}"), Op::Jump(Some(n)));
            all.insert(format!("set{cond}"), Op::Set(n));
            all.insert(format!("cmov{cond}"), Op::CMov(n));
        }
        for (name, op) in [
            ("test", Op::Test),
            ("mov", Op::Mov),
            ("movzx", Op::Extend(0xb6)),
            ("movsx", Op::Extend(0xbe)),
            ("movsxd", Op::Movsxd),
            ("lea", Op::Lea),
            ("push", Op::Push),
            ("pop", Op::Pop),
            ("inc", Op::Step(0)),
            ("dec", Op::Step(1)),
            ("not", Op::One(2)),
            ("neg", Op::One(3)),
            ("mul", Op::One(4)),
            ("div", Op::One(6)),
            ("idiv", Op::One(7)),
            ("imul", Op::Imul),
            ("jmp", Op::Jump(None)),
            ("call", Op::Call),
            ("bt", Op::Bit(4)),
            ("bts", Op::Bit(5)),
            ("btr", Op::Bit(6)),
            ("btc", Op::Bit(7)),
            ("xchg", Op::Xchg),
            ("xadd", Op::Exchange(0xc0)),
            ("cmpxchg", Op::Exchange(0xb0)),
            ("ret", Op::Plain(&[0xc3])),
            ("ud2", Op::Plain(&[0x0f, 0x0b])),
            ("syscall", Op::Plain(&[0x0f, 0x05])),
            ("cdq", Op::Plain(&[0x99])),
            ("cqo", Op::Plain(&[0x48, 0x99])),
            ("cpuid", Op::Plain(&[0x0f, 0xa2])),
            ("xgetbv", Op::Plain(&[0x0f, 0x01, 0xd0])),
            ("pause", Op::Plain(&[0xf3, 0x90])),
            ("mfence", Op::Plain(&[0x0f, 0xae, 0xf0])),
            ("stosd", Op::Plain(&[0xab])),
            ("stosq", Op::Plain(&[0x48, 0xab])),
            ("stosb", Op::Plain(&[0xaa])),
            ("movsb", Op::Plain(&[0xa4])),
            ("movsq", Op::Plain(&[0x48, 0xa5])),
            ("vzeroupper", Op::Plain(&[0xc5, 0xf8, 0x77])),
            ("tzcnt", Op::Count(F3, 0xbc)),
            ("lzcnt", Op::Count(F3, 0xbd)),
            ("popcnt", Op::Count(F3, 0xb8)),
            ("bswap", Op::Swap),
            ("bsf", Op::Count(0, 0xbc)),
            ("bsr", Op::Count(0, 0xbd)),
            ("prefetchnta", Op::Prefetch(0)),
            ("prefetcht0", Op::Prefetch(1)),
            ("movd", Op::Movd),
            ("movq", Op::Movq),
            ("vmovd", Op::VexMovd),
            ("vmovq", Op::VexMovq),
            ("cvttsd2si", Op::ToInt(F2, 0x2c)),
            ("cvtsd2si", Op::ToInt(F2, 0x2d)),
            ("cvttss2si", Op::ToInt(F3, 0x2c)),
            ("cvtsi2sd", Op::FromInt(F2, 0x2a)),
            ("cvtsi2ss", Op::FromInt(F3, 0x2a)),
            ("movmskps", Op::ToInt(0, 0x50)),
            ("movmskpd", Op::ToInt(P66, 0x50)),
            ("pmovmskb", Op::ToInt(P66, 0xd7)),
            ("movhpd", Op::SseHalf(P66, 0x16, 0x17)),
            ("movlpd", Op::SseHalf(P66, 0x12, 0x13)),
            ("movhps", Op::SseHalf(0, 0x16, 0x17)),
            ("movlps", Op::SseHalf(0, 0x12, 0x13)),
            ("movhlps", Op::Sse(0, 1, 0x12, false)),
            ("movlhps", Op::Sse(0, 1, 0x16, false)),
            ("vextracti128", Op::VexHalf(0x39)),
            ("vextractf128", Op::VexHalf(0x19)),
        ] {
            all.insert(name.to_string(), op);
        }
        for (name, pre, load, store) in [
            ("movups", 0, 0x10, 0x11),
            ("movupd", P66, 0x10, 0x11),
            ("movss", F3, 0x10, 0x11),
            ("movsd", F2, 0x10, 0x11),
            ("movaps", 0, 0x28, 0x29),
            ("movapd", P66, 0x28, 0x29),
            ("movdqa", P66, 0x6f, 0x7f),
            ("movdqu", F3, 0x6f, 0x7f),
        ] {
            all.insert(name.to_string(), Op::SseMove(pre, load, store));
            all.insert(format!("v{name}"), Op::VexMove(pre, load, store));
        }
        // (the VEX form of each takes two values, but where it says `one`)
        for (name, pre, map, op, one, imm) in [
            ("sqrtsd", F2, 1, 0x51, false, false),
            ("sqrtss", F3, 1, 0x51, false, false),
            ("sqrtpd", P66, 1, 0x51, true, false),
            ("sqrtps", 0, 1, 0x51, true, false),
            ("addsd", F2, 1, 0x58, false, false),
            ("addss", F3, 1, 0x58, false, false),
            ("addpd", P66, 1, 0x58, false, false),
            ("addps", 0, 1, 0x58, false, false),
            ("mulsd", F2, 1, 0x59, false, false),
            ("mulss", F3, 1, 0x59, false, false),
            ("mulpd", P66, 1, 0x59, false, false),
            ("mulps", 0, 1, 0x59, false, false),
            ("subsd", F2, 1, 0x5c, false, false),
            ("subss", F3, 1, 0x5c, false, false),
            ("subpd", P66, 1, 0x5c, false, false),
            ("subps", 0, 1, 0x5c, false, false),
            ("minsd", F2, 1, 0x5d, false, false),
            ("minss", F3, 1, 0x5d, false, false),
            ("minpd", P66, 1, 0x5d, false, false),
            ("minps", 0, 1, 0x5d, false, false),
            ("divsd", F2, 1, 0x5e, false, false),
            ("divss", F3, 1, 0x5e, false, false),
            ("divpd", P66, 1, 0x5e, false, false),
            ("divps", 0, 1, 0x5e, false, false),
            ("maxsd", F2, 1, 0x5f, false, false),
            ("maxss", F3, 1, 0x5f, false, false),
            ("maxpd", P66, 1, 0x5f, false, false),
            ("maxps", 0, 1, 0x5f, false, false),
            ("andps", 0, 1, 0x54, false, false),
            ("andpd", P66, 1, 0x54, false, false),
            ("andnps", 0, 1, 0x55, false, false),
            ("andnpd", P66, 1, 0x55, false, false),
            ("orps", 0, 1, 0x56, false, false),
            ("orpd", P66, 1, 0x56, false, false),
            ("xorps", 0, 1, 0x57, false, false),
            ("xorpd", P66, 1, 0x57, false, false),
            ("ucomisd", P66, 1, 0x2e, true, false),
            ("ucomiss", 0, 1, 0x2e, true, false),
            ("comisd", P66, 1, 0x2f, true, false),
            ("cvtss2sd", F3, 1, 0x5a, false, false),
            ("cvtsd2ss", F2, 1, 0x5a, false, false),
            ("cvtps2pd", 0, 1, 0x5a, true, false),
            ("cvtdq2pd", F3, 1, 0xe6, true, false),
            ("cvtdq2ps", 0, 1, 0x5b, true, false),
            ("unpcklps", 0, 1, 0x14, false, false),
            ("unpcklpd", P66, 1, 0x14, false, false),
            ("unpckhps", 0, 1, 0x15, false, false),
            ("unpckhpd", P66, 1, 0x15, false, false),
            ("shufps", 0, 1, 0xc6, false, true),
            ("shufpd", P66, 1, 0xc6, false, true),
            ("cmpsd", F2, 1, 0xc2, false, true),
            ("cmpss", F3, 1, 0xc2, false, true),
            ("cmppd", P66, 1, 0xc2, false, true),
            ("cmpps", 0, 1, 0xc2, false, true),
            ("pshufd", P66, 1, 0x70, true, true),
            ("pshuflw", F2, 1, 0x70, true, true),
            ("pshufhw", F3, 1, 0x70, true, true),
            ("punpcklbw", P66, 1, 0x60, false, false),
            ("punpcklwd", P66, 1, 0x61, false, false),
            ("punpckldq", P66, 1, 0x62, false, false),
            ("punpcklqdq", P66, 1, 0x6c, false, false),
            ("punpckhbw", P66, 1, 0x68, false, false),
            ("punpckhwd", P66, 1, 0x69, false, false),
            ("punpckhdq", P66, 1, 0x6a, false, false),
            ("punpckhqdq", P66, 1, 0x6d, false, false),
            ("pcmpeqb", P66, 1, 0x74, false, false),
            ("pcmpeqw", P66, 1, 0x75, false, false),
            ("pcmpeqd", P66, 1, 0x76, false, false),
            ("pcmpgtb", P66, 1, 0x64, false, false),
            ("pcmpgtw", P66, 1, 0x65, false, false),
            ("pcmpgtd", P66, 1, 0x66, false, false),
            ("paddb", P66, 1, 0xfc, false, false),
            ("paddw", P66, 1, 0xfd, false, false),
            ("paddd", P66, 1, 0xfe, false, false),
            ("paddq", P66, 1, 0xd4, false, false),
            ("psubb", P66, 1, 0xf8, false, false),
            ("psubw", P66, 1, 0xf9, false, false),
            ("psubd", P66, 1, 0xfa, false, false),
            ("psubq", P66, 1, 0xfb, false, false),
            ("psubusb", P66, 1, 0xd8, false, false),
            ("pminub", P66, 1, 0xda, false, false),
            ("pmaxub", P66, 1, 0xde, false, false),
            ("pand", P66, 1, 0xdb, false, false),
            ("pandn", P66, 1, 0xdf, false, false),
            ("por", P66, 1, 0xeb, false, false),
            ("pxor", P66, 1, 0xef, false, false),
            ("pmuludq", P66, 1, 0xf4, false, false),
            ("pmullw", P66, 1, 0xd5, false, false),
            ("psadbw", P66, 1, 0xf6, false, false),
            ("pavgb", P66, 1, 0xe0, false, false),
            ("pavgw", P66, 1, 0xe3, false, false),
            ("psubusw", P66, 1, 0xd9, false, false),
            ("paddusb", P66, 1, 0xdc, false, false),
            ("paddusw", P66, 1, 0xdd, false, false),
            ("pmulhuw", P66, 1, 0xe4, false, false),
            ("pmulhw", P66, 1, 0xe5, false, false),
            ("pmaxsw", P66, 1, 0xee, false, false),
            ("pminsw", P66, 1, 0xea, false, false),
            ("pmaddwd", P66, 1, 0xf5, false, false),
        ] {
            all.insert(name.to_string(), Op::Sse(pre, map, op, imm));
            all.insert(format!("v{name}"), Op::Vex(pre, map, op, false, !one, imm));
        }
        for (name, map, op, w, two, imm) in [
            ("vpabsd", 2, 0x1e, false, false, false),
            ("vpmulld", 2, 0x40, false, true, false),
            ("vpmuldq", 2, 0x28, false, true, false),
            ("vpminsd", 2, 0x39, false, true, false),
            ("vpminud", 2, 0x3b, false, true, false),
            ("vpmaxsd", 2, 0x3d, false, true, false),
            ("vpmaxud", 2, 0x3f, false, true, false),
            ("vpminsb", 2, 0x38, false, true, false),
            ("vpminuw", 2, 0x3a, false, true, false),
            ("vpmaxsb", 2, 0x3c, false, true, false),
            ("vpmaxuw", 2, 0x3e, false, true, false),
            ("vpcmpeqq", 2, 0x29, false, true, false),
            ("vpcmpgtq", 2, 0x37, false, true, false),
            ("vpbroadcastb", 2, 0x78, false, false, false),
            ("vpbroadcastw", 2, 0x79, false, false, false),
            ("vpbroadcastd", 2, 0x58, false, false, false),
            ("vpbroadcastq", 2, 0x59, false, false, false),
            ("vpermq", 3, 0x00, true, false, true),
            ("vpermpd", 3, 0x01, true, false, true),
            ("vbroadcastsd", 2, 0x19, false, false, false),
            ("vptest", 2, 0x17, false, false, false),
            ("vtestps", 2, 0x0e, false, false, false),
            ("vperm2i128", 3, 0x46, false, true, true),
            ("vperm2f128", 3, 0x06, false, true, true),
            ("vinserti128", 3, 0x38, false, true, true),
            ("vinsertf128", 3, 0x18, false, true, true),
            ("vblendvpd", 3, 0x4b, false, true, true),
            ("vpblendvb", 3, 0x4c, false, true, true),
            ("vpalignr", 3, 0x0f, false, true, true),
        ] {
            all.insert(name.to_string(), Op::Vex(P66, map, op, w, two, imm));
        }
        for (name, op) in [("fmadd", 8), ("fmsub", 0xa), ("fnmadd", 0xc), ("fnmsub", 0xe)] {
            for (order, high) in [("132", 0x90), ("213", 0xa0), ("231", 0xb0)] {
                for (kind, scalar, w) in [("pd", 0, true), ("ps", 0, false), ("sd", 1, true), ("ss", 1, false)] {
                    all.insert(format!("v{name}{order}{kind}"), Op::Vex(P66, 2, high + op + scalar, w, true, false));
                }
            }
        }
        for (name, op, imm, n) in [
            ("psrlw", 0xd1, 0x71, 2),
            ("psrld", 0xd2, 0x72, 2),
            ("psrlq", 0xd3, 0x73, 2),
            ("psraw", 0xe1, 0x71, 4),
            ("psrad", 0xe2, 0x72, 4),
            ("psllw", 0xf1, 0x71, 6),
            ("pslld", 0xf2, 0x72, 6),
            ("psllq", 0xf3, 0x73, 6),
            // (these have no form with an xmm: 0)
            ("psrldq", 0, 0x73, 3),
            ("pslldq", 0, 0x73, 7),
        ] {
            all.insert(name.to_string(), Op::SseShift(op, imm, n));
            all.insert(format!("v{name}"), Op::VexShift(op, imm, n));
        }
        for (which, name) in ["eq", "lt", "le", "unord", "neq", "nlt", "nle", "ord"].iter().enumerate() {
            for (kind, pre) in [("pd", P66), ("ps", 0), ("sd", F2), ("ss", F3)] {
                all.insert(format!("cmp{name}{kind}"), Op::SseCompare(pre, which as u8));
                all.insert(format!("vcmp{name}{kind}"), Op::VexCompare(pre, which as u8));
            }
        }
        all
    })
}

// ---- the object ----

#[derive(Clone, Copy, Debug, PartialEq)]
enum Section {
    Code,
    Data,
    /// data that starts as zeros
    Zeros,
    /// data nothing writes to
    Fixed,
}

#[derive(Clone, Copy, Debug)]
enum Where {
    Nowhere,
    /// another object's
    Outside,
    /// in the code: at this point (see `Point`)
    Point(u32),
    Data(u32),
    Zeros(u32),
    Fixed(u32),
}

struct Symbol<'t> {
    name: &'t str,
    at: Where,
    public: bool,
    function: bool,
}

/// Somewhere in the code whose size or place is known only once all of it has been read. `at` is how much of
/// the other code comes before it.
#[derive(Clone, Copy)]
struct Point {
    at: u32,
    what: What,
}

#[derive(Clone, Copy)]
enum What {
    Label,
    /// one with room before it for the code from so many points on to so many to be in few lines (see `room`)
    Room(u32, u32),
    Align(u32),
    /// a jump: its condition (none for `jmp`), where to, whether it takes its long form
    Jump(Option<u8>, u32, bool),
}

/// An address the linker fills in: where, whose, and how many bytes of the instruction come after it (for the
/// data's, which are whole addresses, none).
#[derive(Clone, Copy)]
struct Fixup {
    at: u32,
    symbol: u32,
    after: u8,
    /// a call: made here if the function is in this code
    call: bool,
    /// not an address: how far it is from this one, both of them labels in this code
    from: Option<u32>,
}

#[derive(Default)]
struct Assembler<'t> {
    /// see `assemble_like`
    like: Option<&'t [u8]>,
    section: Option<Section>,
    names: HashMap<&'t str, u32>,
    symbols: Vec<Symbol<'t>>,
    /// the code but for its jumps and what aligns it
    code: Vec<u8>,
    points: Vec<Point>,
    code_fixups: Vec<Fixup>,
    data: Vec<u8>,
    data_fixups: Vec<Fixup>,
    zeros: u32,
    fixed: Vec<u8>,
    /// whether the code's section is aligned by 64, not by 16
    lines: bool,
    /// whether `loops_in_lines` has been done
    lined: bool,
    /// whether it isn't at all
    close: bool,
    /// where the code is in the program's, if that's known, and how many bytes are before its first function
    from: u32,
    start: u32,
    /// the points the code before doesn't go on to: after a `ret` or a `jmp`; whether that's so here
    unreached: Vec<u32>,
    ended: bool,
}

const UNKNOWN: &str = "the built-in assembler doesn't know this";

type Done<T = ()> = Result<T, String>;

fn unknown<T>() -> Done<T> {
    Err(UNKNOWN.to_string())
}

impl<'t> Assembler<'t> {
    fn symbol(&mut self, name: &'t str) -> u32 {
        *self.names.entry(name).or_insert_with(|| {
            self.symbols.push(Symbol { name, at: Where::Nowhere, public: false, function: false });
            self.symbols.len() as u32 - 1
        })
    }

    fn define(&mut self, name: &'t str, at: Where) -> Done<u32> {
        if !is_name(name) || register(name).is_some() {
            return unknown();
        }
        let id = self.symbol(name);
        let symbol = &mut self.symbols[id as usize];
        if !matches!(symbol.at, Where::Nowhere) {
            return Err("defined twice".to_string());
        }
        symbol.at = at;
        Ok(id)
    }

    fn point(&mut self, what: What) -> u32 {
        if self.ended && matches!(what, What::Label) {
            self.unreached.push(self.points.len() as u32);
        }
        self.points.push(Point { at: self.code.len() as u32, what });
        self.points.len() as u32 - 1
    }

    fn line(&mut self, line: &'t str) -> Done {
        let text = line.trim_ascii();
        if text.is_empty() || text.starts_with(';') {
            return Ok(());
        }
        // (a comment after the code, not a `;` in a string)
        let text = match text.find(';') {
            Some(at) if !text[..at].contains(['"', '\'']) => text[..at].trim_ascii_end(),
            Some(_) if text.rfind(['"', '\'']).is_some_and(|quote| text[quote..].contains(';')) => return unknown(),
            _ => text,
        };
        let (word, rest) = text.split_once(' ').map_or((text, ""), |(word, rest)| (word, rest.trim_ascii_start()));
        if let Some(name) = word.strip_suffix(':').filter(|_| rest.is_empty()) {
            if self.section != Some(Section::Code) {
                return unknown();
            }
            let point = self.point(What::Label);
            return self.define(name.strip_suffix(':').unwrap_or(name), Where::Point(point)).map(|_| ());
        }
        match (word, rest) {
            ("option", "casemap:none") | ("end", "") => return Ok(()),
            (".code", "") => self.section = Some(Section::Code),
            // (the same section, a loop in it at the start of a line the processor caches instructions by)
            ("surf_text", "segment align(64) alias(\".text$mn\") 'CODE'") => {
                self.section = Some(Section::Code);
                self.lines = true;
            }
            // (the same of a program made small: only what's in it asks for more)
            ("surf_text", "segment align(1) alias(\".text$mn\") 'CODE'") => {
                self.section = Some(Section::Code);
                self.close = true;
            }
            ("surf_text", "ends") => self.section = None,
            (".data", "") => self.section = Some(Section::Data),
            (".data?", "") => self.section = Some(Section::Zeros),
            (".const", "") => self.section = Some(Section::Fixed),
            ("extrn", _) => {
                let Some((name, "proc" | "byte" | "qword" | "dword")) = rest.split_once(':') else { return unknown() };
                self.define(name, Where::Outside)?;
            }
            ("public", name) if is_name(name) => {
                let id = self.symbol(name);
                self.symbols[id as usize].public = true;
            }
            ("align", n) => return self.align(n.parse().ok().filter(|n: &u32| n.is_power_of_two() && *n <= if self.lines { 64 } else { 16 }).ok_or(UNKNOWN)?),
            ("db" | "dw" | "dd" | "dq", values) => return self.values(word, values),
            _ if self.section == Some(Section::Code) => {
                return match rest {
                    "proc" | "label near" => {
                        let point = self.point(What::Label);
                        let id = self.define(word, Where::Point(point))?;
                        let symbol = &mut self.symbols[id as usize];
                        // (a function's other name isn't seen elsewhere unless that's said)
                        symbol.public |= rest == "proc";
                        symbol.function |= rest == "proc";
                        Ok(())
                    }
                    "endp" => Ok(()),
                    _ => {
                        self.ended = false;
                        self.instruction(word, rest)?;
                        // (a failed check's call: see `common::TRAPPED`)
                        self.ended = matches!(word, "ret" | "jmp" | "ud2") || word == "call" && rest.ends_with(crate::backend::common::TRAPPED);
                        Ok(())
                    }
                };
            }
            _ => {
                let at = match self.section {
                    Some(Section::Data) => Where::Data(self.data.len() as u32),
                    Some(Section::Zeros) => Where::Zeros(self.zeros),
                    Some(Section::Fixed) => Where::Fixed(self.fixed.len() as u32),
                    _ => return unknown(),
                };
                self.define(word, at)?;
                let (kind, values) = rest.split_once(' ').ok_or(UNKNOWN)?;
                return self.values(kind, values.trim_ascii_start());
            }
        }
        Ok(())
    }

    fn align(&mut self, n: u32) -> Done {
        match self.section {
            Some(Section::Code) => {
                self.point(What::Align(n));
                self.close &= n == 1;
            }
            Some(Section::Data) => self.data.resize(self.data.len().next_multiple_of(n as usize), 0),
            Some(Section::Zeros) => self.zeros = self.zeros.next_multiple_of(n),
            Some(Section::Fixed) => self.fixed.resize(self.fixed.len().next_multiple_of(n as usize), 0),
            None => return unknown(),
        }
        Ok(())
    }

    /// The bytes of section `to`.
    fn bytes(&mut self, to: Section) -> &mut Vec<u8> {
        match to {
            Section::Code => &mut self.code,
            Section::Fixed => &mut self.fixed,
            Section::Data | Section::Zeros => &mut self.data,
        }
    }

    /// Data: `db "text",10,0`, `dq lit0+4, 5`, `db 8 dup(?)`.
    fn values(&mut self, kind: &str, values: &'t str) -> Done {
        let size: usize = match kind {
            "db" => 1,
            "dw" => 2,
            "dd" => 4,
            "dq" => 8,
            _ => return unknown(),
        };
        if let Some((count, value)) = values.split_once(" dup(") {
            let count: u32 = count.parse().map_err(|_| UNKNOWN)?;
            let bytes = count.checked_mul(size as u32).ok_or(UNKNOWN)?;
            match (self.section, value) {
                (Some(Section::Zeros), "?)") => self.zeros = self.zeros.checked_add(bytes).ok_or(UNKNOWN)?,
                (Some(Section::Data), "?)" | "0)") => self.data.resize(self.data.len() + bytes as usize, 0),
                _ => return unknown(),
            }
            return Ok(());
        }
        let section = self.section.filter(|to| *to != Section::Zeros).ok_or(UNKNOWN)?;
        let mut rest = values;
        loop {
            rest = rest.trim_ascii_start();
            if let Some(quote) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) {
                if size != 1 {
                    return unknown();
                }
                // (a quote in the text is written twice)
                let mut from = 1;
                loop {
                    let to = from + rest[from..].find(quote).ok_or(UNKNOWN)?;
                    let out = self.bytes(section);
                    out.extend(&rest.as_bytes()[from..to]);
                    if !rest[to + 1..].starts_with(quote) {
                        rest = rest[to + 1..].trim_ascii_start();
                        break;
                    }
                    out.push(quote as u8);
                    from = to + 2;
                }
            } else {
                let end = rest.find(',').unwrap_or(rest.len());
                let value = rest[..end].trim_ascii_end();
                rest = &rest[end..];
                let n = match number(value) {
                    Some(n) => n,
                    None if size == 8 && section == Section::Data => {
                        let (name, plus) = value.split_once('+').map_or((value, Some(0)), |(name, n)| (name, number(n)));
                        if !is_name(name) {
                            return unknown();
                        }
                        let symbol = self.symbol(name);
                        self.data_fixups.push(Fixup { at: self.data.len() as u32, symbol, after: 0, call: false, from: None });
                        plus.ok_or(UNKNOWN)?
                    }
                    // (how far one label is from another, in a table a function jumps through)
                    None if size == 4 && section == Section::Code => {
                        let (name, from) = value.split_once('-').filter(|(a, b)| is_name(a) && is_name(b)).ok_or(UNKNOWN)?;
                        let (symbol, from) = (self.symbol(name), self.symbol(from));
                        self.code_fixups.push(Fixup { at: self.code.len() as u32, symbol, after: 0, call: false, from: Some(from) });
                        0
                    }
                    None => return unknown(),
                };
                let bits = size as u32 * 8;
                if n >= 1 << bits || n < -(1 << (bits - 1)) {
                    return unknown();
                }
                let out = self.bytes(section);
                out.extend(&n.to_le_bytes()[..size]);
            }
            match rest.strip_prefix(',') {
                Some(more) => rest = more,
                None if rest.is_empty() => return Ok(()),
                None => return unknown(),
            }
        }
    }

    fn operand(&mut self, s: &'t str) -> Done<Operand> {
        if let Some(r) = register(s) {
            return Ok(Operand::Reg(r));
        }
        if let Some(inner) = s.strip_suffix(']') {
            let (size, inner) = inner.split_once('[').ok_or(UNKNOWN)?;
            let size = match size.trim_ascii_end() {
                "" => 0,
                "byte ptr" => 1,
                "word ptr" => 2,
                "dword ptr" => 4,
                "qword ptr" => 8,
                "xmmword ptr" => 16,
                "ymmword ptr" => 32,
                _ => return unknown(),
            };
            return self.memory(size, inner).map(Operand::Mem);
        }
        if let Some(n) = number(s) {
            return Ok(Operand::Imm(n));
        }
        if is_name(s) { Ok(Operand::Symbol(self.symbol(s))) } else { unknown() }
    }

    fn memory(&mut self, size: u8, inner: &'t str) -> Done<Mem> {
        let mut m = Mem { size, base: None, index: None, disp: 0, symbol: None };
        let mut rest = inner;
        let mut minus = false;
        loop {
            let end = rest.find(['+', '-']).unwrap_or(rest.len());
            let term = rest[..end].trim_ascii();
            if let Some(n) = number(term) {
                m.disp += if minus { -n as i64 } else { n as i64 };
            } else if minus {
                return unknown();
            } else if let Some((r, scale)) = term.split_once('*') {
                let r = register(r).filter(|r| r.size == 8 && r.n != 4).ok_or(UNKNOWN)?;
                let scale = match scale {
                    "1" => 0,
                    "2" => 1,
                    "4" => 2,
                    "8" => 3,
                    _ => return unknown(),
                };
                if m.index.replace((r.n, scale)).is_some() {
                    return unknown();
                }
            } else if let Some(r) = register(term) {
                match (r.size, m.base, m.index) {
                    (8, None, _) => m.base = Some(r.n),
                    // (`rsp` can only be the base)
                    (8, Some(base), None) if r.n == 4 && base != 4 => (m.base, m.index) = (Some(4), Some((base, 0))),
                    (8, Some(_), None) if r.n != 4 => m.index = Some((r.n, 0)),
                    _ => return unknown(),
                }
            } else if is_name(term) && m.symbol.is_none() {
                m.symbol = Some(self.symbol(term));
            } else {
                return unknown();
            }
            if end == rest.len() {
                break;
            }
            minus = rest.as_bytes()[end] == b'-';
            rest = &rest[end + 1..];
        }
        // (a symbol's address is where it is from here: with no registers. One of 32 bits can't be made with)
        if m.symbol.is_some() && (m.base.is_some() || m.index.is_some()) || i32::try_from(m.disp).is_err() {
            return unknown();
        }
        // (`[rcx*1+rdx]` is written as `[rdx+rcx]`, but `[rcx*1]` alone has only an index)
        if m.symbol.is_none() && m.base.is_none() && m.index.is_none() {
            return unknown();
        }
        Ok(m)
    }

    // ---- encoding ----

    /// The ModRM byte and what follows it: `reg` and `rm`; `after` bytes come after it.
    fn modrm(&mut self, reg: u8, rm: &Operand, after: u8) {
        let reg = (reg & 7) << 3;
        let m = match rm {
            Operand::Reg(r) => return self.code.push(0xc0 | reg | r.n & 7),
            Operand::Mem(m) => m,
            _ => unreachable!("a register or memory"),
        };
        let disp = m.disp as i32;
        if let Some(symbol) = m.symbol {
            self.code.push(reg | 5);
            self.code_fixups.push(Fixup { at: self.code.len() as u32, symbol, after, call: false, from: None });
            self.code.extend(disp.to_le_bytes());
            return;
        }
        let Some(base) = m.base else {
            let (index, scale) = m.index.expect("a register at least");
            self.code.extend([reg | 4, scale << 6 | (index & 7) << 3 | 5]);
            self.code.extend(disp.to_le_bytes());
            return;
        };
        let mode = match disp {
            0 if base & 7 != 5 => 0,
            -128..=127 => 0x40,
            _ => 0x80,
        };
        match m.index {
            Some((index, scale)) => self.code.extend([mode | reg | 4, scale << 6 | (index & 7) << 3 | base & 7]),
            None if base & 7 == 4 => self.code.extend([mode | reg | 4, 0x24]),
            None => self.code.push(mode | reg | base & 7),
        }
        match mode {
            0x40 => self.code.push(disp as u8),
            0x80 => self.code.extend(disp.to_le_bytes()),
            _ => {}
        }
    }

    /// An instruction: its prefix, whether it's a 64-bit one, map (0: no `0F`), opcode, `reg` and `rm`, with
    /// `after` bytes to come. `rex`: a REX prefix even if nothing in it is set.
    #[allow(clippy::too_many_arguments)]
    fn encode(&mut self, pre: u8, wide: bool, map: u8, op: u8, reg: u8, rm: &Operand, rex: bool, after: u8) {
        if pre != 0 {
            self.code.push(pre);
        }
        let (x, b) = high(rm);
        let bits = u8::from(wide) << 3 | (reg >> 3) << 2 | x << 1 | b;
        if bits != 0 || rex {
            self.code.push(0x40 | bits);
        }
        match map {
            0 => {}
            1 => self.code.push(0x0f),
            2 => self.code.extend([0x0f, 0x38]),
            _ => self.code.extend([0x0f, 0x3a]),
        }
        self.code.push(op);
        self.modrm(reg, rm, after);
    }

    /// The same with a VEX prefix, and `v`, the first of two values (0 if there's one).
    #[allow(clippy::too_many_arguments)]
    fn vex(&mut self, pre: u8, map: u8, op: u8, wide: bool, long: bool, reg: u8, v: u8, rm: &Operand, after: u8) {
        let pp = match pre {
            P66 => 1,
            F3 => 2,
            F2 => 3,
            _ => 0,
        };
        let (x, b) = high(rm);
        let last = (!v & 15) << 3 | u8::from(long) << 2 | pp;
        let r = (reg >> 3 ^ 1) << 7;
        if map == 1 && !wide && x == 0 && b == 0 {
            self.code.extend([0xc5, r | last]);
        } else {
            self.code.extend([0xc4, r | (x ^ 1) << 6 | (b ^ 1) << 5 | map, u8::from(wide) << 7 | last]);
        }
        self.code.push(op);
        self.modrm(reg, rm, after);
    }

    /// An instruction with ints of `size` bytes, its opcode `op` for bytes and one more for others.
    fn ints(&mut self, size: u8, map: u8, op: u8, reg: u8, rm: &Operand, rex: bool, after: u8) {
        let rex = rex || matches!(rm, Operand::Reg(r) if r.rex);
        self.encode(if size == 2 { P66 } else { 0 }, size == 8, map, op + u8::from(size > 1), reg, rm, rex, after);
    }

    fn number(&mut self, n: i64, bytes: u8) {
        self.code.extend(&n.to_le_bytes()[..bytes as usize]);
    }

    fn instruction(&mut self, name: &'t str, rest: &'t str) -> Done {
        if matches!(name, "lock" | "rep") {
            self.code.push(if name == "lock" { 0xf0 } else { 0xf3 });
            let (name, rest) = rest.split_once(' ').map_or((rest, ""), |(name, rest)| (name, rest.trim_ascii_start()));
            return if matches!(name, "lock" | "rep") { unknown() } else { self.instruction(name, rest) };
        }
        let mut all = [Operand::Imm(0); 4];
        let mut count = 0;
        if !rest.is_empty() {
            for part in rest.split(',') {
                if count == 4 {
                    return unknown();
                }
                all[count] = self.operand(part.trim_ascii())?;
                count += 1;
            }
        }
        // (`movsd` without values is another instruction)
        if name == "movsd" && count == 0 {
            self.code.push(0xa5);
            return Ok(());
        }
        let op = *instructions().get(name).ok_or(UNKNOWN)?;
        self.encoded(op, &all[..count])
    }

    fn encoded(&mut self, op: Op, all: &[Operand]) -> Done {
        use Operand::{Imm, Mem as M, Reg as R, Symbol};
        match (op, all) {
            (Op::Plain(bytes), []) => self.code.extend(bytes),
            // (`ret 40`: and what the caller was given is off the stack)
            (Op::Plain([0xc3]), [Imm(n)]) if (0..1 << 16).contains(n) => {
                self.code.push(0xc2);
                self.number(*n as i64, 2);
            }
            (Op::Jump(cond), [Symbol(to)]) => {
                self.point(What::Jump(cond, *to, false));
            }
            (Op::Call, [Symbol(to)]) => {
                self.code.push(0xe8);
                self.code_fixups.push(Fixup { at: self.code.len() as u32, symbol: *to, after: 0, call: true, from: None });
                self.code.extend([0; 4]);
            }
            (Op::Call | Op::Jump(None), [rm @ (R(Reg { size: 8, .. }) | M(Mem { size: 8, .. }))]) => {
                self.encode(0, false, 0, 0xff, if matches!(op, Op::Call) { 2 } else { 4 }, rm, false, 0);
            }
            (Op::Mov, [R(d), rm @ (R(_) | M(_))]) if d.size <= 8 && fits(rm, d.size) => self.ints(d.size, 0, 0x8a, d.n, rm, d.rex, 0),
            (Op::Mov, [rm @ M(_), R(s)]) if s.size <= 8 && fits(rm, s.size) => self.ints(s.size, 0, 0x88, s.n, rm, s.rex, 0),
            (Op::Mov, [R(d), Imm(n)]) if d.size <= 8 => {
                if d.size == 8 && i32::try_from(*n).is_ok() {
                    self.encode(0, true, 0, 0xc7, 0, &all[0], false, 4);
                    self.number(*n as i64, 4);
                    return Ok(());
                }
                let n = cut(*n, d.size)?;
                if d.size == 2 {
                    self.code.push(P66);
                }
                let rex = u8::from(d.size == 8) << 3 | d.n >> 3;
                if rex != 0 || d.rex {
                    self.code.push(0x40 | rex);
                }
                self.code.push(if d.size == 1 { 0xb0 } else { 0xb8 } | d.n & 7);
                self.number(n, d.size);
            }
            (Op::Mov, [rm @ M(m), Imm(n)]) if (1..=8).contains(&m.size) => {
                let (n, bytes) = (cut(*n, m.size)?, m.size.min(4));
                if m.size == 8 && i32::try_from(n).is_err() {
                    return unknown();
                }
                self.ints(m.size, 0, 0xc6, 0, rm, false, bytes);
                self.number(n, bytes);
            }
            (Op::Alu(k), [R(d), rm @ (R(_) | M(_))]) if d.size <= 8 && fits(rm, d.size) => self.ints(d.size, 0, k * 8 + 2, d.n, rm, d.rex, 0),
            (Op::Alu(k), [rm @ M(_), R(s)]) if s.size <= 8 && fits(rm, s.size) => self.ints(s.size, 0, k * 8, s.n, rm, s.rex, 0),
            (Op::Alu(k), [rm, Imm(n)]) => {
                let size = size_of(rm)?;
                let n = cut(*n, size)?;
                if size == 8 && i32::try_from(n).is_err() {
                    return unknown();
                }
                let full = size.min(4);
                let short = size == 1 || i8::try_from(n).is_ok();
                if matches!(rm, R(Reg { n: 0, .. })) && (size == 1 || !short) {
                    // (`al`, `ax`, `eax` and `rax` have forms of their own)
                    if size == 2 {
                        self.code.push(P66);
                    } else if size == 8 {
                        self.code.push(0x48);
                    }
                    self.code.push(k * 8 + if size == 1 { 4 } else { 5 });
                    self.number(n, full);
                } else if short && size > 1 {
                    self.ints(size, 0, 0x82, k, rm, false, 1);
                    self.number(n, 1);
                } else {
                    self.ints(size, 0, 0x80, k, rm, false, full);
                    self.number(n, full);
                }
            }
            (Op::Test, [rm @ M(_), R(r)] | [R(r), rm @ (R(_) | M(_))]) if r.size <= 8 && fits(rm, r.size) => self.ints(r.size, 0, 0x84, r.n, rm, r.rex, 0),
            (Op::Test, [rm, Imm(n)]) => {
                let size = size_of(rm)?;
                let n = cut(*n, size)?;
                if size == 8 && i32::try_from(n).is_err() {
                    return unknown();
                }
                let full = size.min(4);
                if matches!(rm, R(Reg { n: 0, .. })) {
                    if size == 2 {
                        self.code.push(P66);
                    } else if size == 8 {
                        self.code.push(0x48);
                    }
                    self.code.push(if size == 1 { 0xa8 } else { 0xa9 });
                } else {
                    self.ints(size, 0, 0xf6, 0, rm, false, full);
                }
                self.number(n, full);
            }
            (Op::Extend(op), [R(d), rm]) if matches!(d.size, 2 | 4 | 8) => {
                let from = size_of(rm)?;
                if from > 2 || from >= d.size {
                    return unknown();
                }
                let rex = matches!(rm, R(r) if r.rex);
                self.encode(if d.size == 2 { P66 } else { 0 }, d.size == 8, 1, op + u8::from(from == 2), d.n, rm, rex, 0);
            }
            (Op::Movsxd, [R(d), rm]) if d.size == 8 && size_of(rm)? == 4 => self.encode(0, true, 0, 0x63, d.n, rm, false, 0),
            (Op::Lea, [R(d), rm @ M(_)]) if matches!(d.size, 4 | 8) => self.encode(0, d.size == 8, 0, 0x8d, d.n, rm, false, 0),
            (Op::Push | Op::Pop, [R(r)]) if r.size == 8 => {
                if r.n > 7 {
                    self.code.push(0x41);
                }
                self.code.push(if matches!(op, Op::Push) { 0x50 } else { 0x58 } | r.n & 7);
            }
            (Op::Push, [Imm(n)]) => {
                let n = i32::try_from(*n).map_err(|_| UNKNOWN)?;
                let bytes = if i8::try_from(n).is_ok() { 1 } else { 4 };
                self.code.push(if bytes == 1 { 0x6a } else { 0x68 });
                self.number(n.into(), bytes);
            }
            (Op::Push, [rm @ M(Mem { size: 8, .. })]) => self.encode(0, false, 0, 0xff, 6, rm, false, 0),
            (Op::Pop, [rm @ M(Mem { size: 8, .. })]) => self.encode(0, false, 0, 0x8f, 0, rm, false, 0),
            (Op::Step(k), [rm]) => self.ints(size_of(rm)?, 0, 0xfe, k, rm, false, 0),
            (Op::One(k), [rm]) => self.ints(size_of(rm)?, 0, 0xf6, k, rm, false, 0),
            (Op::Imul, [rm]) => self.ints(size_of(rm)?, 0, 0xf6, 5, rm, false, 0),
            (Op::Imul, [R(d), rm @ (R(_) | M(_))]) if matches!(d.size, 4 | 8) && fits(rm, d.size) => self.encode(0, d.size == 8, 1, 0xaf, d.n, rm, false, 0),
            (Op::Imul, [R(d), Imm(_)] | [R(d), R(_) | M(_), Imm(_)]) if matches!(d.size, 4 | 8) => {
                let (rm, Imm(n)) = (&all[all.len() - 2], all[all.len() - 1]) else { unreachable!("matched above") };
                if !fits(rm, d.size) {
                    return unknown();
                }
                let n = i32::try_from(cut(n, d.size)?).map_err(|_| UNKNOWN)?;
                let bytes = if i8::try_from(n).is_ok() { 1 } else { 4 };
                self.encode(0, d.size == 8, 0, if bytes == 1 { 0x6b } else { 0x69 }, d.n, rm, false, bytes);
                self.number(n.into(), bytes);
            }
            (Op::Shift(k), [rm, R(Reg { size: 1, n: 1, .. })]) => self.ints(size_of(rm)?, 0, 0xd2, k, rm, false, 0),
            (Op::Shift(k), [rm, Imm(1)]) => self.ints(size_of(rm)?, 0, 0xd0, k, rm, false, 0),
            (Op::Shift(k), [rm, Imm(n)]) => {
                let n = u8::try_from(*n).map_err(|_| UNKNOWN)?;
                self.ints(size_of(rm)?, 0, 0xc0, k, rm, false, 1);
                self.code.push(n);
            }
            (Op::Set(cond), [rm]) if size_of(rm)? == 1 => self.encode(0, false, 1, 0x90 + cond, 0, rm, matches!(rm, R(r) if r.rex), 0),
            (Op::CMov(cond), [R(d), rm]) if matches!(d.size, 4 | 8) && fits(rm, d.size) => self.encode(0, d.size == 8, 1, 0x40 + cond, d.n, rm, false, 0),
            (Op::Swap, [R(r)]) if matches!(r.size, 4 | 8) => {
                let rex = u8::from(r.size == 8) << 3 | r.n >> 3;
                if rex != 0 {
                    self.code.push(0x40 | rex);
                }
                self.code.extend([0x0f, 0xc8 | r.n & 7]);
            }
            (Op::Count(pre, op), [R(d), rm]) if matches!(d.size, 4 | 8) && fits(rm, d.size) => self.encode(pre, d.size == 8, 1, op, d.n, rm, false, 0),
            (Op::Bit(k), [rm @ (R(_) | M(_)), by]) if matches!(size_of(rm)?, 4 | 8) => {
                let wide = size_of(rm)? == 8;
                match by {
                    Imm(n) => {
                        let n = u8::try_from(*n).map_err(|_| UNKNOWN)?;
                        self.encode(0, wide, 1, 0xba, k, rm, false, 1);
                        self.code.push(n);
                    }
                    R(r) if fits(rm, r.size) => self.encode(0, wide, 1, 0x83 + k * 8, r.n, rm, false, 0),
                    _ => return unknown(),
                }
            }
            (Op::Xchg, [R(a), R(b)]) if a.size == b.size && matches!(a.size, 4 | 8) => {
                if a.n == 0 || b.n == 0 {
                    let other = a.n | b.n;
                    let rex = u8::from(a.size == 8) << 3 | other >> 3;
                    if rex != 0 {
                        self.code.push(0x40 | rex);
                    }
                    self.code.push(0x90 | other & 7);
                } else {
                    self.ints(a.size, 0, 0x86, a.n, &all[1], false, 0);
                }
            }
            (Op::Xchg, [rm @ M(_), R(r)] | [R(r), rm @ M(_)]) if r.size <= 8 && fits(rm, r.size) => self.ints(r.size, 0, 0x86, r.n, rm, r.rex, 0),
            (Op::Exchange(op), [rm @ (R(_) | M(_)), R(r)]) if r.size <= 8 && fits(rm, r.size) => self.ints(r.size, 1, op, r.n, rm, r.rex, 0),
            (Op::Prefetch(k), [rm @ M(_)]) => self.encode(0, false, 1, 0x18, k, rm, false, 0),

            (Op::Sse(pre, map, op, false), [R(d), rm @ (R(_) | M(_))]) if xmms(d, rm, 16) => self.encode(pre, false, map, op, d.n, rm, false, 0),
            (Op::Sse(pre, map, op, true), [R(d), rm @ (R(_) | M(_)), Imm(n)]) if xmms(d, rm, 16) => {
                let n = u8::try_from(*n).map_err(|_| UNKNOWN)?;
                self.encode(pre, false, map, op, d.n, rm, false, 1);
                self.code.push(n);
            }
            (Op::SseMove(pre, load, _), [R(d), rm @ (R(_) | M(_))]) if xmms(d, rm, 16) => self.encode(pre, false, 1, load, d.n, rm, false, 0),
            (Op::SseMove(pre, _, store) | Op::SseHalf(pre, _, store), [rm @ M(_), R(s)]) if s.size == 16 => self.encode(pre, false, 1, store, s.n, rm, false, 0),
            (Op::SseHalf(pre, load, _), [R(d), rm @ M(_)]) if d.size == 16 => self.encode(pre, false, 1, load, d.n, rm, false, 0),
            (Op::SseShift(_, op, k), [rm @ R(Reg { size: 16, .. }), Imm(n)]) => {
                let n = u8::try_from(*n).map_err(|_| UNKNOWN)?;
                self.encode(P66, false, 1, op, k, rm, false, 1);
                self.code.push(n);
            }
            (Op::SseShift(op, ..), [R(d), rm @ (R(_) | M(_))]) if op != 0 && xmms(d, rm, 16) => self.encode(P66, false, 1, op, d.n, rm, false, 0),
            (Op::SseCompare(pre, which), [R(d), rm @ (R(_) | M(_))]) if xmms(d, rm, 16) => {
                self.encode(pre, false, 1, 0xc2, d.n, rm, false, 1);
                self.code.push(which);
            }
            (Op::ToInt(pre, op), [R(d), rm @ (R(Reg { size: 16, .. }) | M(_))]) if matches!(d.size, 4 | 8) => self.encode(pre, d.size == 8, 1, op, d.n, rm, false, 0),
            (Op::FromInt(pre, op), [R(d), rm]) if d.size == 16 && matches!(size_of(rm)?, 4 | 8) => self.encode(pre, size_of(rm)? == 8, 1, op, d.n, rm, false, 0),
            (Op::Movd | Op::Movq, [R(d @ Reg { size: 16, .. }), rm @ R(Reg { size: 4 | 8, .. })]) => self.encode(P66, size_of(rm)? == 8, 1, 0x6e, d.n, rm, false, 0),
            (Op::Movd | Op::Movq, [rm @ R(Reg { size: 4 | 8, .. }), R(s @ Reg { size: 16, .. })]) => self.encode(P66, size_of(rm)? == 8, 1, 0x7e, s.n, rm, false, 0),
            (Op::Movd, [R(d @ Reg { size: 16, .. }), rm @ M(Mem { size: 4, .. })]) => self.encode(P66, false, 1, 0x6e, d.n, rm, false, 0),
            (Op::Movd, [rm @ M(Mem { size: 4, .. }), R(s @ Reg { size: 16, .. })]) => self.encode(P66, false, 1, 0x7e, s.n, rm, false, 0),
            (Op::Movq, [R(d), rm @ (R(_) | M(Mem { size: 8, .. }))]) if xmms(d, rm, 16) => self.encode(F3, false, 1, 0x7e, d.n, rm, false, 0),
            (Op::Movq, [rm @ M(Mem { size: 8, .. }), R(s @ Reg { size: 16, .. })]) => self.encode(P66, false, 1, 0xd6, s.n, rm, false, 0),

            (Op::Vex(pre, map, op, w, false, false), [R(d), rm @ (R(_) | M(_))]) if d.size >= 16 && size_of_vector(rm) => self.vex(pre, map, op, w, d.size == 32, d.n, 0, rm, 0),
            (Op::Vex(pre, map, op, w, false, true), [R(d), rm @ (R(_) | M(_)), Imm(n)]) if d.size >= 16 && size_of_vector(rm) => {
                let n = u8::try_from(*n).map_err(|_| UNKNOWN)?;
                self.vex(pre, map, op, w, d.size == 32, d.n, 0, rm, 1);
                self.code.push(n);
            }
            (Op::Vex(pre, map, op, w, true, false), [R(d), R(v), rm @ (R(_) | M(_))]) if d.size >= 16 && v.size == d.size && size_of_vector(rm) => {
                self.vex(pre, map, op, w, d.size == 32, d.n, v.n, rm, 0);
            }
            // (a fourth register, in the upper half of a byte after the rest)
            (Op::Vex(pre, map, op @ (0x4b | 0x4c), w, true, true), [R(d), R(v), rm @ (R(_) | M(_)), R(last)]) if d.size >= 16 && v.size == d.size && last.size == d.size && size_of_vector(rm) => {
                self.vex(pre, map, op, w, d.size == 32, d.n, v.n, rm, 1);
                self.code.push(last.n << 4);
            }
            (Op::Vex(pre, map, op, w, true, true), [R(d), R(v), rm @ (R(_) | M(_)), Imm(n)]) if d.size >= 16 && v.size == d.size && size_of_vector(rm) => {
                let n = u8::try_from(*n).map_err(|_| UNKNOWN)?;
                self.vex(pre, map, op, w, d.size == 32, d.n, v.n, rm, 1);
                self.code.push(n);
            }
            (Op::VexMove(pre, load, _), [R(d), rm @ (R(_) | M(_))]) if d.size >= 16 && size_of_vector(rm) && !(matches!(pre, F2 | F3) && load == 0x10 && matches!(rm, R(_))) => {
                self.vex(pre, 1, load, false, d.size == 32, d.n, 0, rm, 0);
            }
            (Op::VexMove(pre, load, _), [R(d), R(v), rm @ R(s)]) if matches!(pre, F2 | F3) && load == 0x10 && d.size == 16 && v.size == 16 && s.size == 16 => {
                self.vex(pre, 1, load, false, false, d.n, v.n, rm, 0);
            }
            (Op::VexMove(pre, _, store), [rm @ M(_), R(s)]) if s.size >= 16 => self.vex(pre, 1, store, false, s.size == 32, s.n, 0, rm, 0),
            (Op::VexShift(_, op, k), [R(d), rm @ R(s), Imm(n)]) if d.size >= 16 && s.size == d.size => {
                let n = u8::try_from(*n).map_err(|_| UNKNOWN)?;
                self.vex(P66, 1, op, false, d.size == 32, k, d.n, rm, 1);
                self.code.push(n);
            }
            (Op::VexShift(op, ..), [R(d), R(v), rm @ (R(Reg { size: 16, .. }) | M(_))]) if op != 0 && d.size >= 16 && v.size == d.size => {
                self.vex(P66, 1, op, false, d.size == 32, d.n, v.n, rm, 0);
            }
            (Op::VexCompare(pre, which), [R(d), R(v), rm @ (R(_) | M(_))]) if d.size >= 16 && v.size == d.size && size_of_vector(rm) => {
                self.vex(pre, 1, 0xc2, false, d.size == 32, d.n, v.n, rm, 1);
                self.code.push(which);
            }
            (Op::VexHalf(op), [rm @ (R(Reg { size: 16, .. }) | M(_)), R(s @ Reg { size: 32, .. }), Imm(n @ 0..=1)]) => {
                self.vex(P66, 3, op, false, true, s.n, 0, rm, 1);
                self.code.push(*n as u8);
            }
            (Op::VexMovd, [R(d @ Reg { size: 16, .. }), rm @ (R(Reg { size: 4, .. }) | M(Mem { size: 4, .. }))]) => self.vex(P66, 1, 0x6e, false, false, d.n, 0, rm, 0),
            (Op::VexMovd, [rm @ (R(Reg { size: 4, .. }) | M(Mem { size: 4, .. })), R(s @ Reg { size: 16, .. })]) => self.vex(P66, 1, 0x7e, false, false, s.n, 0, rm, 0),
            (Op::VexMovq, [R(d @ Reg { size: 16, .. }), rm @ R(Reg { size: 8, .. })]) => self.vex(P66, 1, 0x6e, true, false, d.n, 0, rm, 0),
            (Op::VexMovq, [rm @ R(Reg { size: 8, .. }), R(s @ Reg { size: 16, .. })]) => self.vex(P66, 1, 0x7e, true, false, s.n, 0, rm, 0),
            (Op::VexMovq, [R(d @ Reg { size: 16, .. }), rm @ (R(Reg { size: 16, .. }) | M(Mem { size: 8, .. }))]) => self.vex(F3, 1, 0x7e, false, false, d.n, 0, rm, 0),
            (Op::VexMovq, [rm @ M(Mem { size: 8, .. }), R(s @ Reg { size: 16, .. })]) => self.vex(P66, 1, 0xd6, false, false, s.n, 0, rm, 0),
            _ => return unknown(),
        }
        Ok(())
    }

    fn read(mut self, text: &'t str) -> Done<Self> {
        self.code.reserve(text.len() / 5);
        self.points.reserve(text.len() / 200);
        for line in text.lines() {
            self.line(line).map_err(|what| format!("{what}: {}", line.trim()))?;
        }
        Ok(self)
    }

    /// What the code's section starts at a multiple of.
    fn section_align(&self) -> u32 {
        if self.lines { 64 } else if self.close { 1 } else { 16 }
    }

    // ---- the object's file ----

    /// The processor reads code by lines of 64 bytes, and a loop that would fit in one but is in two takes up to twice as
    /// long a round. One that's aligned and that short goes on by what it's short of being in one line, not to the next
    /// multiple of what was asked for: nothing, mostly.
    fn loops_in_lines(&mut self) {
        // (one after the last jump)
        self.point(What::Label);
        let mut ends: HashMap<u32, u32> = HashMap::default();
        for (i, point) in self.points.iter().enumerate() {
            if let What::Jump(_, symbol, _) = point.what
                && let Where::Point(to) = self.symbols[symbol as usize].at
                && (to as usize) < i
            {
                ends.insert(to, i as u32);
            }
        }
        for i in 0..self.points.len() {
            if !matches!(self.points[i].what, What::Align(16..)) {
                continue;
            }
            let at = self.points[i].at;
            let labels = self.points[i + 1..].iter().take_while(|p| p.at == at && matches!(p.what, What::Label)).count();
            let Some((start, end)) = (i + 1..=i + labels).find_map(|l| ends.get(&(l as u32)).map(|end| (l, *end as usize))) else { continue };
            let inside = &self.points[start..=end];
            let jumps: u32 = inside.iter().map(|p| if let What::Jump(cond, _, long) = p.what { jump_size(cond, long) } else { 0 }).sum();
            if inside[inside.len() - 1].at - at + jumps <= 64 && !inside.iter().any(|p| matches!(p.what, What::Align(_) | What::Room(..))) {
                self.points[i].what = What::Room((start - i) as u32, (end + 1 - i) as u32);
            }
        }
    }

    /// Where each point of the code ends up (its first byte), each jump as short as where it goes allows, and
    /// how long the code is.
    fn places(&mut self) -> Done<(Vec<u32>, u32)> {
        let to: Vec<Where> = self.symbols.iter().map(|s| s.at).collect();
        for point in &mut self.points {
            if let What::Jump(_, symbol, long) = &mut point.what {
                match to[*symbol as usize] {
                    Where::Point(_) => {}
                    Where::Outside => *long = true,
                    _ => return Err("a jump to nowhere".to_string()),
                }
            }
        }
        if self.like.is_none() && self.lines && !self.lined {
            self.lined = true;
            self.loops_in_lines();
        }
        let mut places = vec![0; self.points.len()];
        if let Some(like) = self.like {
            let mut more = 0;
            for point in &mut self.points {
                let now = point.at + more;
                more += match &mut point.what {
                    What::Label | What::Room(..) => 0,
                    What::Align(n) => now.next_multiple_of(*n) - now,
                    What::Jump(cond, _, long) => {
                        *long = matches!(like.get(now as usize), Some(0x0f | 0xe9));
                        jump_size(*cond, *long)
                    }
                };
            }
        }
        // (a jump that has become long stays so: each time round makes some so, or none and it's done)
        let ahead = (self.from, self.start);
        let mut length = lay(&self.points, &mut places, ahead);
        loop {
            let mut grown = false;
            for i in 0..self.points.len() {
                if !reaches(&self.points, &places, &to, i)
                    && let What::Jump(_, _, long) = &mut self.points[i].what
                {
                    (*long, grown) = (true, true);
                }
            }
            if !grown {
                break;
            }
            length = lay(&self.points, &mut places, ahead);
        }
        if self.like.is_some() {
            return Ok((places, length + self.code.len() as u32));
        }
        // (a few needn't be, once what aligns the code around them has settled: each is made short again if
        // all the short ones still reach)
        let mut tries = 1_000_000 / self.points.len().max(1);
        let mut before = before_each(&self.points, &places, length, ahead);
        for i in 0..self.points.len() {
            let What::Jump(cond, symbol, true) = self.points[i].what else { continue };
            let Where::Point(target) = to[symbol as usize] else { continue };
            // (about as far as it'd be: aligned code takes in up to 63 bytes)
            let far = i64::from(places[target as usize]) - i64::from(places[i]);
            if !(-128 - 64..=127 + 72).contains(&far) {
                continue;
            }
            if tries == 0 {
                break;
            }
            tries -= 1;
            self.points[i].what = What::Jump(cond, symbol, false);
            if !shortened(&self.points, &mut places, &mut before, &to, i, ahead.0) {
                self.points[i].what = What::Jump(cond, symbol, true);
            }
        }
        length = before[self.points.len()];
        Ok((places, length + self.code.len() as u32))
    }

    fn object(mut self) -> Done<Vec<u8>> {
        let (places, length) = self.places()?;
        let place = |symbol: &Symbol| match symbol.at {
            Where::Point(p) => Some(places[p as usize]),
            _ => None,
        };
        // the code, its jumps and what aligns it in it; the addresses in it move with it
        let mut code: Vec<u8> = Vec::with_capacity(length as usize);
        let mut relocations: Vec<(u32, u32, u16)> = Vec::with_capacity(self.code_fixups.len());
        let mut used = vec![false; self.symbols.len()];
        let mut fixups = self.code_fixups.iter().peekable();
        // (what stops the program, between functions)
        code.resize(self.start as usize, 0xcc);
        let mut from = 0;
        for (i, point) in self.points.iter().enumerate().map(|(i, p)| (i, Some(p))).chain([(self.points.len(), None)]) {
            let to = point.map_or(self.code.len(), |p| p.at as usize);
            let more = code.len() as u32 - from as u32;
            code.extend(&self.code[from..to]);
            from = to;
            while let Some(fixup) = fixups.next_if(|f| (f.at as usize) < to) {
                let at = fixup.at + more;
                let symbol = &self.symbols[fixup.symbol as usize];
                if let Some(from) = fixup.from {
                    let (Some(to), Some(from)) = (place(symbol), place(&self.symbols[from as usize])) else { return unknown() };
                    code[at as usize..at as usize + 4].copy_from_slice(&to.wrapping_sub(from).to_le_bytes());
                    continue;
                }
                // (a label of a function's own is here too: nothing else knows it)
                let own = symbol.name.starts_with("label") && !symbol.function && !symbol.public;
                match place(symbol).filter(|_| fixup.call || own) {
                    Some(target) => code[at as usize..at as usize + 4].copy_from_slice(&(target.wrapping_sub(at + 4 + u32::from(fixup.after))).to_le_bytes()),
                    None => {
                        used[fixup.symbol as usize] = true;
                        // (IMAGE_REL_AMD64_REL32, or REL32_1 to _5: how many bytes come after it)
                        relocations.push((at, fixup.symbol, 4 + u16::from(fixup.after)));
                    }
                }
            }
            let Some(point) = point else { break };
            debug_assert!(code.len() as u32 == places[i] || matches!(point.what, What::Room(..)));
            match point.what {
                What::Label => {}
                What::Room(..) | What::Align(_) => {
                    let room = match point.what {
                        What::Align(n) => code.len().next_multiple_of(n as usize) - code.len(),
                        _ => places[i] as usize - code.len(),
                    };
                    for _ in 0..room / 15 {
                        code.extend(PADDING[15]);
                    }
                    code.extend(PADDING[room % 15]);
                }
                What::Jump(cond, symbol, long) => {
                    let end = code.len() as u32 + jump_size(cond, long);
                    let far = place(&self.symbols[symbol as usize]).map(|to| to.wrapping_sub(end));
                    match (cond, long) {
                        (None, false) => code.push(0xeb),
                        (Some(cond), false) => code.push(0x70 + cond),
                        (None, true) => code.push(0xe9),
                        (Some(cond), true) => code.extend([0x0f, 0x80 + cond]),
                    }
                    if !long {
                        let far = far.expect("a short jump is to here") as i32;
                        code.push(i8::try_from(far).expect("a short jump reaches where it goes") as u8);
                    } else {
                        if far.is_none() {
                            used[symbol as usize] = true;
                            relocations.push((code.len() as u32, symbol, 4));
                        }
                        code.extend(far.unwrap_or(0).to_le_bytes());
                    }
                }
            }
        }
        // (IMAGE_REL_AMD64_ADDR64)
        let addresses: Vec<(u32, u32, u16)> = self.data_fixups.iter().map(|f| (f.at, f.symbol, 1)).collect();
        addresses.iter().for_each(|(_, symbol, _)| used[*symbol as usize] = true);

        // the symbols other objects see, and those the addresses are of
        let mut names: Vec<u8> = Vec::new();
        let mut table: Vec<u8> = Vec::new();
        let mut entry = |name: &str, value: u32, section: i16, kind: u16, class: u8| {
            if name.len() <= 8 {
                let mut short = [0; 8];
                short[..name.len()].copy_from_slice(name.as_bytes());
                table.extend(short);
            } else {
                table.extend([0; 4]);
                table.extend((names.len() as u32 + 4).to_le_bytes());
                names.extend(name.as_bytes());
                names.push(0);
            }
            table.extend(value.to_le_bytes());
            table.extend(section.to_le_bytes());
            table.extend(kind.to_le_bytes());
            table.extend([class, 0]);
        };
        // (as `ml64` marks its objects)
        entry("@feat.00", 0x10, -1, 0, 3);
        let mut numbers = vec![0u32; self.symbols.len()];
        let mut count = 1;
        for (i, symbol) in self.symbols.iter().enumerate() {
            let (value, section) = match symbol.at {
                Where::Outside => (0, 0),
                Where::Point(p) => (places[p as usize], 1),
                Where::Data(at) => (at, 2),
                Where::Zeros(at) => (at, 3),
                Where::Fixed(at) => (at, 4),
                Where::Nowhere => return Err(format!("{} isn't defined", symbol.name)),
            };
            if !(symbol.public || section == 0 || used[i]) {
                continue;
            }
            entry(symbol.name, value, section, if symbol.function { 0x20 } else { 0 }, if symbol.public || section == 0 { 2 } else { 3 });
            numbers[i] = count;
            count += 1;
        }

        let sections: [(&[u8; 8], &[u8], u32, &[(u32, u32, u16)], u32); 4] = [
            (b".text$mn", &code, code.len() as u32, &relocations, if self.lines { 0x6070_0020 } else if self.close { 0x6010_0020 } else { 0x6050_0020 }),
            (b".data\0\0\0", &self.data, self.data.len() as u32, &addresses, 0xC050_0040),
            (b".bss\0\0\0\0", &[], self.zeros, &[], 0xC050_0080),
            (b".rdata\0\0", &self.fixed, self.fixed.len() as u32, &[], 0x4050_0040),
        ];
        let sections = &sections[..if self.fixed.is_empty() { 3 } else { 4 }];
        let headers = 20 + 40 * sections.len();
        // (IMAGE_SCN_LNK_NRELOC_OVFL: with more addresses than two bytes can say, how many there are is in an entry of its own
        // before them, that counts itself)
        let many = |places: &[(u32, u32, u16)]| places.len() >= 0xffff;
        let size: usize = sections.iter().map(|(_, bytes, _, places, _)| bytes.len() + 10 * (places.len() + usize::from(many(places)))).sum();
        let mut out: Vec<u8> = Vec::with_capacity(headers + size + table.len() + names.len() + 4);
        out.extend(0x8664u16.to_le_bytes());
        out.extend((sections.len() as u16).to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(((headers + size) as u32).to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend([0; 4]);
        let mut at = headers;
        for (name, bytes, length, places, flags) in sections {
            out.extend(*name);
            let start = if bytes.is_empty() { 0 } else { at };
            let list = if places.is_empty() { 0 } else { at + bytes.len() };
            let (listed, flags) = if many(places) { (0xffff, *flags | 0x0100_0000) } else { (places.len() as u32, *flags) };
            for v in [0, 0, *length, start as u32, list as u32, 0, listed, flags] {
                out.extend(v.to_le_bytes());
            }
            at += bytes.len() + 10 * (places.len() + usize::from(many(places)));
        }
        for (_, bytes, _, places, _) in sections {
            out.extend(*bytes);
            if many(places) {
                out.extend((places.len() as u32 + 1).to_le_bytes());
                out.extend([0; 6]);
            }
            for (at, symbol, kind) in *places {
                out.extend(at.to_le_bytes());
                out.extend(numbers[*symbol as usize].to_le_bytes());
                out.extend(kind.to_le_bytes());
            }
        }
        out.extend(&table);
        out.extend((names.len() as u32 + 4).to_le_bytes());
        out.extend(&names);
        Ok(out)
    }
}

/// Where each of `points` is; how many bytes its jumps and what aligns it add to the code.
/// (`from`: where the code is; `start`: how many bytes come first.)
fn lay(points: &[Point], places: &mut [u32], (from, start): (u32, u32)) -> u32 {
    let mut more = start;
    for (i, place) in places.iter_mut().enumerate() {
        (*place, more) = laid(points, i, more, from);
    }
    more
}

/// Where point `i` is, if the jumps and what aligns the code before it add `more` bytes, and how many they are with its own.
fn laid(points: &[Point], i: usize, more: u32, from: u32) -> (u32, u32) {
    let point = &points[i];
    let place = point.at + more;
    let adds = match point.what {
        What::Label => 0,
        What::Room(first, last) => {
            let size = |points: &[Point]| points[points.len() - 1].at - points[0].at + points[..points.len() - 1].iter().map(|p| if let What::Jump(cond, _, long) = p.what { jump_size(cond, long) } else { 0 }).sum::<u32>();
            let (first, last) = (i + first as usize, i + last as usize);
            let by = room::moved(from + place + size(&points[i..=first]), size(&points[first..=last]));
            return (place + by, more + by);
        }
        What::Align(n) => place.next_multiple_of(n) - place,
        What::Jump(cond, _, long) => jump_size(cond, long),
    };
    (place, more + adds)
}

/// How many bytes the jumps and what aligns the code add to it before each of `points`, as `lay` put them in `places`; and, last,
/// `length`, how many they all do.
fn before_each(points: &[Point], places: &[u32], length: u32, (_, start): (u32, u32)) -> Vec<u32> {
    let mut before = Vec::with_capacity(points.len() + 1);
    let mut more = start;
    for (point, place) in points.iter().zip(places) {
        before.push(more);
        // (what a loop kept in a line is moved by is in its place already)
        more = match point.what {
            What::Label => more,
            What::Room(..) => place - point.at,
            What::Align(n) => more + place.next_multiple_of(n) - place,
            What::Jump(cond, _, long) => more + jump_size(cond, long),
        };
    }
    debug_assert_eq!(more, length);
    before.push(more);
    before
}

/// Lay the code again now that jump `i` is a short one, as `lay` would, if it and all the others that are still reach where they go;
/// else `places` and `before` (see `before_each`) are left as they were. Only from there to where nothing has moved any more, mostly
/// what's aligned next: each of a program's jumps is tried, and there are thousands.
fn shortened(points: &[Point], places: &mut [u32], before: &mut [u32], to: &[Where], i: usize, from: u32) -> bool {
    // (the last thing that aligns the code before it goes by how long a loop it's in is, maybe)
    let aligned = points[..i].iter().rposition(|p| matches!(p.what, What::Room(..) | What::Align(_)));
    let start = aligned.filter(|k| matches!(points[*k].what, What::Room(_, last) if k + last as usize > i)).unwrap_or(i);
    let mut was: Vec<(u32, u32)> = Vec::new();
    let mut more = before[start];
    let mut end = start;
    while end < points.len() && (end <= i || before[end] != more) {
        was.push((places[end], before[end]));
        before[end] = more;
        (places[end], more) = laid(points, end, more, from);
        end += 1;
    }
    let length = before[points.len()];
    if end == points.len() {
        before[end] = more;
    }
    // (those that go there or come from there: a short one is no further off than a short jump reaches, as it was)
    let far = 130;
    let first = points[..start].iter().enumerate().rev().take_while(|(k, _)| places[*k] + far >= was[0].0).last().map_or(start, |(k, _)| k);
    let last = was[was.len() - 1].0 + far;
    let all = (first..end).chain((end..points.len()).take_while(|k| places[*k] <= last)).all(|k| reaches(points, places, to, k));
    if !all {
        for (k, (place, more)) in (start..end).zip(was) {
            (places[k], before[k]) = (place, more);
        }
        before[points.len()] = length;
    }
    all
}

/// Whether point `i` isn't a short jump to somewhere too far for one.
fn reaches(points: &[Point], places: &[u32], to: &[Where], i: usize) -> bool {
    let What::Jump(cond, symbol, false) = points[i].what else { return true };
    let Where::Point(target) = to[symbol as usize] else { return true };
    let far = i64::from(places[target as usize]) - i64::from(places[i] + jump_size(cond, false));
    i8::try_from(far).is_ok()
}

/// How many bytes a jump takes.
fn jump_size(cond: Option<u8>, long: bool) -> u32 {
    match (long, cond) {
        (false, _) => 2,
        (true, None) => 5,
        (true, Some(_)) => 6,
    }
}

/// The highest bits of the registers in `rm`: the index's, and the base's or the register's.
fn high(rm: &Operand) -> (u8, u8) {
    match rm {
        Operand::Reg(r) => (0, r.n >> 3),
        Operand::Mem(m) => (m.index.map_or(0, |(n, _)| n >> 3), m.base.map_or(0, |n| n >> 3)),
        _ => (0, 0),
    }
}

/// Whether `rm` can be a value of `size` bytes.
fn fits(rm: &Operand, size: u8) -> bool {
    match rm {
        Operand::Reg(r) => r.size == size,
        Operand::Mem(m) => m.size == size || m.size == 0,
        _ => false,
    }
}

/// How many bytes int `rm` is.
fn size_of(rm: &Operand) -> Done<u8> {
    match rm {
        Operand::Reg(r) if r.size <= 8 => Ok(r.size),
        Operand::Mem(m) if (1..=8).contains(&m.size) => Ok(m.size),
        _ => unknown(),
    }
}

/// Whether `d` is a register of `size` bytes, and `rm` one too, or memory.
fn xmms(d: &Reg, rm: &Operand, size: u8) -> bool {
    d.size == size && (matches!(rm, Operand::Mem(_)) || matches!(rm, Operand::Reg(r) if r.size == size))
}

/// Whether `rm` is an xmm or ymm register, or memory.
fn size_of_vector(rm: &Operand) -> bool {
    matches!(rm, Operand::Mem(_)) || matches!(rm, Operand::Reg(r) if r.size >= 16)
}

/// `n` as a signed number of `size` bytes.
fn cut(n: i128, size: u8) -> Done<i64> {
    let bits = u32::from(size) * 8;
    if n >= 1 << bits || n < -(1 << (bits - 1)) {
        return unknown();
    }
    let up = 64 - bits;
    Ok((n as i64) << up >> up)
}

/// What fills the room to where the code is aligned.
const PADDING: [&[u8]; 16] = [
    &[],
    &[0x90],
    &[0x66, 0x90],
    &[0x0f, 0x1f, 0x00],
    &[0x0f, 0x1f, 0x40, 0x00],
    &[0x0f, 0x1f, 0x44, 0x00, 0x00],
    &[0x66, 0x0f, 0x1f, 0x44, 0x00, 0x00],
    &[0x0f, 0x1f, 0x80, 0x00, 0x00, 0x00, 0x00],
    &[0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    &[0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    &[0x66, 0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    &[0x66, 0x66, 0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    &[0x66, 0x66, 0x66, 0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    &[0x66, 0x66, 0x66, 0x66, 0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    &[0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    &[0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x0f, 0x1f, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
];
