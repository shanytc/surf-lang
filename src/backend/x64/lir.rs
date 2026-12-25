//! The 64-bit generator's second way of making a function's code (`-O3`), the way optimizing C
//! compilers do it:
//!
//! 1. The function becomes blocks of simple operations on as many "virtual registers" as it
//!    takes (`Lower`): one per variable that needn't be in memory and one per value worked out on
//!    the way. Ints are 32-bit values there (their registers' upper halves hold anything);
//!    pointers are 64-bit.
//! 2. What's live where is worked out (`liveness`), and from it which virtual registers are
//!    needed at the same time (`Graph`). Each gets a machine register none of those has, one that
//!    the instructions it lives across leave alone (a call keeps only some; a division takes rax
//!    and rdx); the ones that can't get any live in the frame instead (`spill`).
//! 3. The code is written from that (`Emit`), with no frame pointer: the frame is made once
//!    (`sub rsp`), holds what's in memory and the room the calls need, and is addressed from rsp.
//!
//! Between 1 and 2 the operations get better: a small function's code, or one called from a
//! single place, goes where it's called (`Lower::inline`); a jump to a test whose outcome is
//! known goes straight on (`thread`); what's read from memory for one instruction is read by
//! that instruction (`fuse`); a value worked out twice is worked out once, a store that's
//! overwritten goes, and a division gives its quotient and its remainder at once (`reuse`); a
//! place in the frame is named itself where a register held its address (`direct_places`). And
//! what a loop's bounds say of its counters is used (`Lower::counters`): an index they keep in
//! range isn't checked, and one that can't be negative needs no sign extension.
//!
//! Floats are doubles in vector registers (xmm0 to xmm12; an `f32` is held as the double of its
//! value and rounded after each operation, as the first generator does it, so both give the same
//! results). A function the first way still makes (see `supported`: a very big one, one that calls
//! through a function's value) and one made this way call each other. Ints go to and come from a
//! function made this way as 32-bit values; one made the first way, and a C function, gets them
//! sign-extended; floats go as doubles, in the registers each system's convention says.

mod abreast;
mod sums;
mod twos;

use super::{is_comparison, CodeGen, SYSV_ARGS, WIN_ARGS};
use crate::backend::common::{self, Shown, VarKind};
use crate::backend::dialect::Syntax;
use crate::backend::ir_translator::Opt;
use crate::backend::Cpu;
use crate::backend::target::Os;
use crate::frontend::lower::{COPY, DROP_PREFIX, INDEX, NONNULL, ZERO};
use crate::frontend::optimize::children;
use crate::frontend::runtime;
use crate::frontend::types::{c_double_function, Ty, Types};
use crate::frontend::{Expr, IRNode, Literal, Part, PrintArg, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;
use crate::fast::{HashMap, HashSet};

/// A virtual register.
type V = usize;
/// A block.
type B = usize;

const RAX: u8 = 0;
const RCX: u8 = 1;
const RDX: u8 = 2;
const RBX: u8 = 3;
const RSP: u8 = 4;
const RBP: u8 = 5;
const RSI: u8 = 6;
const RDI: u8 = 7;
const R11: u8 = 11;
/// No register (a virtual register that's never used).
const NONE: u8 = 255;

const NAMES64: [&str; 16] = ["rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15"];
const NAMES32: [&str; 16] = ["eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d", "r15d"];
const NAMES16: [&str; 16] = ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w", "r13w", "r14w", "r15w"];
const NAMES8: [&str; 16] = ["al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b", "r13b", "r14b", "r15b"];

/// The first of the vector registers among the machine registers: xmm0 is 16, xmm15 is 31. A
/// float lives in one's low 8 bytes, as a double.
const XMM: u8 = 16;
const XMM_NAMES: [&str; 16] = ["xmm0", "xmm1", "xmm2", "xmm3", "xmm4", "xmm5", "xmm6", "xmm7", "xmm8", "xmm9", "xmm10", "xmm11", "xmm12", "xmm13", "xmm14", "xmm15"];
/// The vector register the code that's written keeps for itself (as r11 among the others).
const XMM_SCRATCH: &str = "xmm15";

/// Machine register `r`'s name as `size` bytes (a vector register's is its own).
fn name(r: u8, size: u8) -> &'static str {
    if r >= XMM && r != NONE {
        return XMM_NAMES[(r - XMM) as usize];
    }
    let names = match size {
        8 => &NAMES64,
        4 => &NAMES32,
        2 => &NAMES16,
        _ => &NAMES8,
    };
    names[r as usize]
}

/// The number of the 64-bit register called `name`.
fn register(name: &str) -> u8 {
    NAMES64.iter().position(|n| *n == name).expect("a 64-bit register") as u8
}

fn bit(r: u8) -> u32 {
    1 << r
}

/// The registers virtual ones can get: all but rsp, and r11, which the code that's written keeps
/// for itself (to pass an int whole on the stack, say).
const ALLOCATABLE: u32 = 0xFFFF & !(1 << RSP | 1 << R11);

/// The vector registers a float can get in function `f`: xmm0 to xmm14 (15 is the code's own, see
/// `XMM_SCRATCH`), or to xmm12 where there are vector loops, whose own 13 and 14 are (see
/// `Emit::kernel`).
fn float_allocatable(f: &Func) -> u32 {
    let vectors = f.order.iter().any(|b| f.blocks[*b].ins.iter().any(|ins| matches!(ins, Ins::Vector(_))));
    (if vectors { 0x1FFF } else { 0x7FFF }) << XMM
}

/// Every vector register.
const ALL_XMM: u32 = 0xFFFF << XMM;

/// The registers a call may change: on Windows xmm0 to xmm5 of the vector ones, on System V all.
fn caller_saved(os: Os) -> u32 {
    let common = bit(RAX) | bit(RCX) | bit(RDX) | bit(8) | bit(9) | bit(10) | bit(R11);
    if os == Os::Windows { common | 0x3F << XMM } else { common | bit(RSI) | bit(RDI) | ALL_XMM }
}

/// The registers a function gives back as it found them (on Windows xmm6 to xmm15 too, all 16
/// bytes of each).
fn callee_saved(os: Os) -> u32 {
    let common = bit(RBX) | bit(RBP) | bit(12) | bit(13) | bit(14) | bit(15);
    if os == Os::Windows { common | bit(RSI) | bit(RDI) | (0xFFC0 << XMM) } else { common }
}

/// The registers in the order they're tried: those with the shortest instructions first, and
/// those that cost nothing to use (a call may change them) before those that must be saved.
fn preference(os: Os) -> &'static [u8] {
    if os == Os::Windows { &[0, 1, 2, 8, 9, 10, 3, 6, 7, 5, 12, 13, 14, 15] } else { &[0, 1, 2, 6, 7, 8, 9, 10, 3, 5, 12, 13, 14, 15] }
}

/// The vector registers in the order they're tried for a float.
fn float_preference(os: Os) -> &'static [u8] {
    if os == Os::Windows {
        &[16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30]
    } else {
        &[16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30]
    }
}

/// The vector registers floats are passed in: on Windows the argument's place says which (xmm0
/// for the first, xmm1 for the second, ...), on System V the first eight floats get xmm0 to xmm7.
const FLOAT_ARGS: usize = 8;

/// Where an argument goes: a register, or the stack (its place among the arguments there).
#[derive(Clone, Copy, PartialEq, Debug)]
enum ArgAt {
    Reg(u8),
    Stack(usize),
}

/// Where each argument of a call goes, `floats` saying which are floats: on Windows by its place
/// (the first four in rcx, rdx, r8, r9 or xmm0 to xmm3, every one counted on the stack after
/// them), on System V the first six ints and the first eight floats in registers, the rest on the
/// stack in order.
fn arg_places(windows: bool, floats: &[bool]) -> Vec<ArgAt> {
    let (mut ints, mut doubles, mut stack) = (0, 0, 0);
    let mut out = Vec::with_capacity(floats.len());
    for (i, &float) in floats.iter().enumerate() {
        let at = if windows {
            match (WIN_ARGS.get(i), float) {
                (Some(_), true) => ArgAt::Reg(XMM + i as u8),
                (Some(r), false) => ArgAt::Reg(register(r)),
                (None, _) => ArgAt::Stack(i - WIN_ARGS.len()),
            }
        } else if float && doubles < FLOAT_ARGS {
            doubles += 1;
            ArgAt::Reg(XMM + doubles as u8 - 1)
        } else if !float && ints < SYSV_ARGS.len() {
            ints += 1;
            ArgAt::Reg(register(SYSV_ARGS[ints - 1]))
        } else {
            stack += 1;
            ArgAt::Stack(stack - 1)
        };
        out.push(at);
    }
    out
}

/// A register or a number.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    R(V),
    I(i64),
}

/// What an address starts from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Base {
    Reg(V),
    /// a place in the frame (a variable in memory, a struct's or array's bytes)
    Slot(usize),
    /// the stack as the function found it: its caller's arguments, by bytes above the return
    /// address
    Incoming(i64),
    /// a global variable or a literal
    Symbol(String),
}

/// A memory operand: `[base + index*scale + disp]`.
#[derive(Clone, Debug, PartialEq)]
struct Addr {
    base: Base,
    index: Option<(V, i64)>,
    disp: i64,
}

impl Addr {
    fn at(base: Base, disp: i64) -> Addr {
        Addr { base, index: None, disp }
    }

    fn slot(slot: usize) -> Addr {
        Addr::at(Base::Slot(slot), 0)
    }

    fn uses(&self, out: &mut Vec<V>) {
        if let Base::Reg(v) = self.base {
            out.push(v);
        }
        if let Some((v, _)) = self.index {
            out.push(v);
        }
    }

    fn uses_mut<'a>(&'a mut self, out: &mut Vec<&'a mut V>) {
        if let Base::Reg(v) = &mut self.base {
            out.push(v);
        }
        if let Some((v, _)) = &mut self.index {
            out.push(v);
        }
    }
}

/// How two values compare.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cc {
    E,
    Ne,
    L,
    Le,
    G,
    Ge,
    /// below, as unsigned numbers
    B,
    /// not below, as unsigned numbers
    Ae,
    /// above, as unsigned numbers (and floats compared: see `Cmp::Float`)
    A,
    /// not above, as unsigned numbers
    Be,
    /// of two floats compared (`Cmp::Float`): one's a NaN
    P,
    /// neither's a NaN
    Np,
}

impl Cc {
    fn of(op: &Token) -> Cc {
        match op {
            Token::Less => Cc::L,
            Token::LessEqual => Cc::Le,
            Token::Greater => Cc::G,
            Token::GreaterEqual => Cc::Ge,
            Token::EqualEqual => Cc::E,
            _ => Cc::Ne,
        }
    }

    /// The comparison with its sides swapped: `a < b` is `b > a`.
    fn swapped(self) -> Cc {
        match self {
            Cc::L => Cc::G,
            Cc::Le => Cc::Ge,
            Cc::G => Cc::L,
            Cc::Ge => Cc::Le,
            Cc::B => Cc::A,
            Cc::A => Cc::B,
            Cc::Ae => Cc::Be,
            Cc::Be => Cc::Ae,
            other => other,
        }
    }

    /// The comparison that holds when this one doesn't.
    fn negated(self) -> Cc {
        match self {
            Cc::E => Cc::Ne,
            Cc::Ne => Cc::E,
            Cc::L => Cc::Ge,
            Cc::Ge => Cc::L,
            Cc::Le => Cc::G,
            Cc::G => Cc::Le,
            Cc::B => Cc::Ae,
            Cc::Ae => Cc::B,
            Cc::A => Cc::Be,
            Cc::Be => Cc::A,
            Cc::P => Cc::Np,
            Cc::Np => Cc::P,
        }
    }

    /// The letters after `j` and `set`.
    fn letters(self) -> &'static str {
        match self {
            Cc::E => "e",
            Cc::Ne => "ne",
            Cc::L => "l",
            Cc::Le => "le",
            Cc::G => "g",
            Cc::Ge => "ge",
            Cc::B => "b",
            Cc::Ae => "ae",
            Cc::A => "a",
            Cc::Be => "be",
            Cc::P => "p",
            Cc::Np => "np",
        }
    }

    /// Whether `a cc b` holds for two numbers compared as 32 bits or (`wide`) 64.
    fn holds(self, wide: bool, a: i64, b: i64) -> bool {
        let unsigned = |n: i64| if wide { n as u64 } else { u64::from(n as u32) };
        match self {
            Cc::E => a == b,
            Cc::Ne => a != b,
            Cc::L => a < b,
            Cc::Le => a <= b,
            Cc::G => a > b,
            Cc::Ge => a >= b,
            Cc::B => unsigned(a) < unsigned(b),
            Cc::Ae => unsigned(a) >= unsigned(b),
            Cc::A => unsigned(a) > unsigned(b),
            Cc::Be => unsigned(a) <= unsigned(b),
            Cc::P => false,
            Cc::Np => true,
        }
    }
}

/// What a comparison compares: two registers (or one and a number), or one side straight from
/// memory.
#[derive(Clone, Debug)]
enum Cmp {
    Regs(V, Op),
    /// the `size` bytes at the address, with a register or a number
    Left(Addr, u8, Op),
    /// a register with what's at the address (as many bytes as are compared)
    Right(V, Addr),
    /// a bit of a register: `bt` (`Cc::B` where it's 1, `Cc::Ae` where it's 0)
    Bit(V, Op),
    /// some bits of a register: `test` (`Cc::E` where they're all 0)
    Test(V, i64),
    /// a register's lowest byte with a number below 256, both unsigned
    Byte(V, i64),
    /// two floats: `ucomisd`, which sets the flags as an unsigned comparison does (`Cc::A` where
    /// the first is greater, `Cc::Ae` where it's greater or equal: neither where one is a NaN)
    Float(V, V),
}

impl Cmp {
    fn uses(&self, out: &mut Vec<V>) {
        match self {
            Cmp::Regs(a, b) => {
                out.push(*a);
                if let Op::R(b) = b {
                    out.push(*b);
                }
            }
            Cmp::Left(addr, _, b) => {
                addr.uses(out);
                if let Op::R(b) = b {
                    out.push(*b);
                }
            }
            Cmp::Right(a, addr) => {
                out.push(*a);
                addr.uses(out);
            }
            Cmp::Bit(a, b) => {
                out.push(*a);
                if let Op::R(b) = b {
                    out.push(*b);
                }
            }
            Cmp::Test(a, _) | Cmp::Byte(a, _) => out.push(*a),
            Cmp::Float(a, b) => {
                out.push(*a);
                out.push(*b);
            }
        }
    }

    fn uses_mut<'a>(&'a mut self, out: &mut Vec<&'a mut V>) {
        match self {
            Cmp::Regs(a, b) => {
                out.push(a);
                if let Op::R(b) = b {
                    out.push(b);
                }
            }
            Cmp::Left(addr, _, b) => {
                addr.uses_mut(out);
                if let Op::R(b) = b {
                    out.push(b);
                }
            }
            Cmp::Right(a, addr) => {
                out.push(a);
                addr.uses_mut(out);
            }
            Cmp::Bit(a, b) => {
                out.push(a);
                if let Op::R(b) = b {
                    out.push(b);
                }
            }
            Cmp::Test(a, _) | Cmp::Byte(a, _) => out.push(a),
            Cmp::Float(a, b) => {
                out.push(a);
                out.push(b);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
}

impl BinOp {
    /// The instruction's name.
    fn word(self) -> &'static str {
        match self {
            BinOp::Add => "add",
            BinOp::Sub => "sub",
            BinOp::Mul => "imul",
            BinOp::And => "and",
            BinOp::Or => "or",
            BinOp::Xor => "xor",
        }
    }
}

/// An operation. `dst` is written after everything else is read (the code written for each sees
/// to that, whatever registers they're in). `wide` ones work on 64 bits, the others on 32.
#[derive(Clone, Debug)]
enum Ins {
    /// the function's parameters that arrive in registers, all at once: (where it lives, the
    /// register it arrives in)
    Params(Vec<(V, u8)>),
    /// `dst` = `src`, as many bits as `dst` has
    Mov { dst: V, src: Op },
    /// `dst` = the address
    Lea { dst: V, addr: Addr },
    /// `dst` = the `size` bytes at the address (fewer than `dst` has: sign-extended if `signed`,
    /// else zero-extended)
    Load { dst: V, addr: Addr, size: u8, signed: bool },
    /// the low `size` bytes of `src` to the address
    Store { addr: Addr, src: Op, size: u8 },
    /// `dst` = `a` plus the carry of comparison `cmp` (unsigned below; of 64 bits if `wide`), or (`sub`) `a` plus 1 less
    /// that carry: `cmp` / `adc dst, 0` (`sbb dst, -1`)
    Adc { dst: V, a: V, cmp: Cmp, wide: bool, sub: bool },
    Bin { op: BinOp, wide: bool, dst: V, a: V, b: Op },
    /// `dst` = `a op` what's at the address
    BinMem { op: BinOp, wide: bool, dst: V, a: V, addr: Addr },
    /// the `size` bytes at the address = themselves `op src`
    MemBin { op: BinOp, size: u8, addr: Addr, src: Op },
    /// `dst` = `-a` (`neg`) or `~a`, 32 bits
    Un { neg: bool, dst: V, a: V },
    /// `dst` = how many 0 bits `a` ends with, 32 bits (`tzcnt`, which processors without it run as
    /// `bsf`: the same for what isn't 0; see `halving`)
    Ctz { wide: bool, dst: V, a: V },
    /// `dst` = `a << count` (`left`) or `a >> count` (keeping the sign)
    Shift { left: bool, wide: bool, dst: V, a: V, count: Op },
    /// `dst` = `a / b` or (`rem`) `a % b`, 32 bits, toward zero
    Div { rem: bool, dst: V, a: V, b: V },
    /// `dst` = `a >> count`, 64 bits, zeros coming in at the top
    ShiftZeros { dst: V, a: V, count: Op },
    /// `dst` = `a / b` or (`rem`) `a % b`, 64 bits, `signed` (toward zero) or not
    DivWide { rem: bool, signed: bool, dst: V, a: V, b: V },
    /// `dst` = the high 64 bits of the product of `a` and `b`, `signed` or not
    MulHigh { signed: bool, dst: V, a: V, b: V },
    /// both at once: `quot` = `a / b` and `rem` = `a % b`
    DivRem { quot: V, rem: V, a: V, b: V },
    /// `dst` = `a / by` or (`rem`) `a % by`, 32 bits, toward zero, for `by` a power of two or its
    /// negative: with shifts instead of `idiv` (`positive`: `a` is known not to be negative)
    DivBy { rem: bool, dst: V, a: V, by: i64, positive: bool, small: bool },
    /// `dst` = 1 if the comparison holds, else 0
    Set { cc: Cc, wide: bool, dst: V, cmp: Cmp },
    /// `dst` = `yes` if the comparison of registers holds, else `no` (`long`: 64 bits): `cmov`
    Cmov { cc: Cc, wide: bool, cmp: Cmp, dst: V, yes: V, no: V, long: bool },
    /// `dst` (64 bits) = the int `src`, sign-extended
    Ext { dst: V, src: V },
    /// `dst` = the low byte of `src`, sign- or zero-extended
    Narrow { signed: bool, size: u8, dst: V, src: V },
    /// `dst` (64 bits) = the int `src`, which must be an index into `len` elements: from 0 up and
    /// below `len`, or the program stops with an error that says where (`at`). Not `checked` if
    /// it's known to be one.
    Range { dst: V, src: V, len: i64, at: String, checked: bool },
    /// the program stops with an error that says where (`at`) if `src` is 0 (a divisor)
    Zero { src: V, at: String },
    /// `bytes` bytes at the address in `to` cleared (or, with `from`, copied from there): `rep
    /// stos` / `rep movsb`, in rdi, rcx and rax (rsi): the shorter code
    Fill { to: V, from: Option<V>, bytes: i64 },
    /// the 16 bytes at `to` = those at `from`, or 0s if there's no `from` (SSE2, through xmm0:
    /// code made this way keeps nothing in the xmm registers)
    Move16 { to: Addr, from: Option<Addr> },
    /// the program stops with an error that says where (`at`) if `src` is null (a pointer used)
    Null { src: V, at: String },
    /// the processor fetches what's at the address into its cache, if anything is: nothing a
    /// program can tell but by the time it takes
    Prefetch { addr: Addr },
    /// `dst` = the address of frame place `slot`, where character `src` is written as UTF-8 text
    /// (for `print`)
    Utf8 { dst: V, src: V, slot: usize },
    /// a call: each argument and whether it's passed whole (a pointer, or an int for a function
    /// that expects it as 64 bits: sign-extended on the way); `ret` gets the result. An argument
    /// whose value is kept in the frame is passed from there (`kept`: its place and whether it's
    /// 64 bits), so a call with many arguments doesn't need a register for each.
    Call { symbol: String, args: Vec<(Op, bool)>, kept: Vec<Option<(usize, bool, bool)>>, ret: Option<V>, variadic: bool },
    /// a loop done several elements at a time
    Vector(Box<Kernel>),
    // floats: doubles in vector registers (an `f32` is held as the double of its value, and
    // rounded after each operation, as the first generator does)
    /// `dst` = the double with these bits
    FConst { dst: V, bits: u64 },
    /// `dst` = `src`, floats
    FMov { dst: V, src: V },
    /// `dst` = the float at the address: a double, or (`single`) an `f32` made a double
    FLoad { dst: V, addr: Addr, single: bool },
    /// the float `src` to the address: as a double, or (`single`) as an `f32`
    FStore { addr: Addr, src: V, single: bool },
    /// `dst` = `a op b`, rounded to an `f32`'s precision after if `single`
    FBin { op: FOp, dst: V, a: V, b: V, single: bool },
    /// `dst` = `-a`: its sign flipped (-0.0 is the negative of 0.0)
    FNeg { dst: V, a: V },
    /// `dst` = the float `a` without its sign: `andpd` with every bit but that one
    FAbs { dst: V, a: V },
    /// `dst` = the float `a` with its low 32 bits cleared: `andpd` too
    FHead { dst: V, a: V },
    /// `a`'s bits, 42 to the left: the steps in an exponential's kk, of 1024 to a power of 2
    FSteps { dst: V, a: V },
    /// `a`'s sign and exponent, its other bits 0
    FPower { dst: V, a: V },
    /// `dst` = the square root of the float `a`: `sqrtsd`, IEEE's correctly rounded root, the one
    /// C's `sqrt` gives
    FSqrt { dst: V, a: V },
    /// `dst` (a float) = the int `src`
    FFromInt { dst: V, src: V },
    /// `dst` (an int) = the float `src` without its fraction
    FToInt { dst: V, src: V },
    /// `dst` (an int) = the high 32 bits of the double `src` (`high`) or its low 32: `movq` and a
    /// shift, or `movd`, in registers (a double stored and read back as an int waits on the store)
    FBits { dst: V, src: V, high: bool },
    /// `dst` = the double whose high 32 bits are the int `hi` and low 32 `lo` (0 without one):
    /// `movd`s and `psllq` or `punpckldq`, in registers (two ints stored and read back as one
    /// double wait: the processor can't hand two stores to one load)
    FWords { dst: V, hi: V, lo: Option<V> },
    /// `dst` = the double `a`'s last `bits` bits with 1's sign and exponent: `andpd`, `orpd`
    FMantissa { dst: V, a: V, bits: u32 },
    /// `dst` = a positive double `a`'s exponent as it's stored, as a double: `psrlq`, `cvtdq2pd`
    /// (its bits never leave the vector registers)
    FExponent { dst: V, a: V },
    /// `dst` = `a` + a number of 64 bits, read from memory
    AddWide { dst: V, a: V, number: u64 },
    /// `dst` = that times two numbers, plus the two doubles at `at`: `pshufd`, `psrld`, `cvtdq2pd`,
    /// `mulpd`, `addpd` (see `exponents`)
    ExponentRow { dst: V, a: V, by: [u64; 2], at: Addr },
    /// `dst` (a wide int) = the double `src`'s 64 bits, and back: `movq`
    FRaw { dst: V, src: V },
    FOfRaw { dst: V, src: V },
    /// `dst` = `a * b - c` (`msub`), `a * b + c` (`madd`) or `c - a * b` (`nmadd`), rounded once:
    /// FMA3's `vfmsub`, `vfmadd`, `vfnmadd`
    FMulSub { op: &'static str, dst: V, a: V, b: V, c: V },
    /// `FBin`, `b` read from memory by the instruction itself (see `fuse`)
    FBinMem { op: FOp, dst: V, a: V, b: FMem, single: bool },
    /// `FMulSub`, `c` read from memory so
    FMulSubMem { op: &'static str, dst: V, a: V, b: V, c: FMem },
    /// `FMulSub`, `b` read from memory so
    FMulMemSub { op: &'static str, dst: V, a: V, b: FMem, c: V },
    /// `dst` = `src` rounded to an `f32`'s precision
    FRound { dst: V, src: V },
    /// `dst` (an int) = 1 if `a cc b` holds, else 0: false with a NaN, except `!=`
    FSet { cc: Cc, dst: V, a: V, b: V },
    /// `dst` = `yes` if the floats `a cc b`, else `no`, with no jumps: a mask of the comparison
    /// (`cmpsd`) picks the bits of one or the other
    FSelect { cc: Cc, dst: V, a: V, b: V, yes: V, no: V },
    /// `dst` = `a`, which isn't below 0, with the sign of `of`: `andpd`, `xorpd`
    FSigned { dst: V, a: V, of: V },
    /// the program stops with an error that says where (`at`) if the float `src` is 0 (a divisor)
    FZero { src: V, at: String },
    // two doubles in one vector register, one of each of two rounds of a loop (see `two_rounds`);
    // the first is the register read as one double
    /// `dst` = `a op b`, both at once: `addpd`, `andpd`, ...
    Pair { op: &'static str, dst: V, a: V, b: Two },
    /// `FMulSub`, both at once, `b` or `c` a number
    PairMulSub { op: &'static str, dst: V, a: V, b: Two, c: Two },
    PairSqrt { dst: V, a: V },
    /// `dst` = the same number twice
    PairConst { dst: V, bits: u64 },
    /// `dst` = `first` and `second`: `unpcklpd`
    PairOf { dst: V, first: V, second: V },
    /// `dst` = the doubles at two addresses: `movsd`, `movhpd`
    PairLoad { dst: V, first: Addr, second: Addr },
    /// `dst` = the second of the pair `a`, as one double: `pshufd`
    PairSecond { dst: V, a: V },
    /// `dst` = the first or the second of `a` (the low bit of `pick`) and of `b` (the next): `unpckhpd`, `shufpd`
    PairPick { dst: V, a: V, b: V, pick: u8 },
    /// `dst` (an int) = the top bits of four doubles, the first's lowest: two pairs' `shufps`, `movmskps`
    PairMask { dst: V, a: V, b: V },
    /// both doubles stored side by side: `movupd`
    PairStore { addr: Addr, src: V },
    /// the program stops with an error that says where (`at`) if either of the pair `src` isn't 0 (all its bits
    /// set: `cmpeqpd`'s answer)
    PairZero { src: V, at: String },
}

/// The second operand of an operation on pairs: a register, or a number twice in the program's data.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Two {
    Reg(V),
    Bits(u64),
    /// a pair waiting in the frame, in 16 bytes of its own that start at a multiple of 16
    At(usize),
}

/// Whether an operation on pairs gives something else with its operands turned round.
fn ordered(op: &str) -> bool {
    matches!(op, "subpd" | "divpd" | "cmpltpd" | "cmplepd" | "cmpnltpd" | "cmpnlepd")
}

/// The bytes of a pair's place in the frame. (Any other of 16 bytes is where such a place could be too.)
const PAIR: i64 = 16;

/// An operation on two floats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FOp {
    Add,
    Sub,
    Mul,
    Div,
    /// the sum of two doubles' bits as whole numbers (`math.sf`'s exponentials: a table's row and a power of 2)
    Bits,
}

impl FOp {
    fn word(self) -> &'static str {
        match self {
            FOp::Add => "addsd",
            FOp::Sub => "subsd",
            FOp::Mul => "mulsd",
            FOp::Div => "divsd",
            FOp::Bits => "paddq",
        }
    }
}

/// How a block ends.
#[derive(Clone, Debug)]
enum Term {
    /// not ended yet (while the function is lowered)
    Open,
    Jmp(B),
    Br { cc: Cc, wide: bool, cmp: Cmp, yes: B, no: B },
    /// the function's end, with its result if it has one
    Ret(Option<V>),
    /// nothing comes after: the block ends in a call that doesn't return (`exit`)
    Never,
}

impl Ins {
    fn defs(&self) -> Vec<V> {
        match self {
            Ins::Params(list) => list.iter().map(|(v, _)| *v).collect(),
            Ins::Mov { dst, .. }
            | Ins::Lea { dst, .. }
            | Ins::Load { dst, .. }
            | Ins::Bin { dst, .. }
            | Ins::BinMem { dst, .. }
            | Ins::Un { dst, .. }
            | Ins::Ctz { dst, .. }
            | Ins::Shift { dst, .. }
            | Ins::Div { dst, .. }
            | Ins::DivWide { dst, .. }
            | Ins::MulHigh { dst, .. }
            | Ins::ShiftZeros { dst, .. }
            | Ins::DivBy { dst, .. }
            | Ins::Adc { dst, .. }
            | Ins::Cmov { dst, .. }
            | Ins::Set { dst, .. }
            | Ins::Ext { dst, .. }
            | Ins::Narrow { dst, .. }
            | Ins::Utf8 { dst, .. }
            | Ins::Range { dst, .. }
            | Ins::FConst { dst, .. }
            | Ins::FMov { dst, .. }
            | Ins::FLoad { dst, .. }
            | Ins::FBin { dst, .. }
            | Ins::FNeg { dst, .. }
            | Ins::FAbs { dst, .. }
            | Ins::FHead { dst, .. }
            | Ins::FSteps { dst, .. }
            | Ins::FPower { dst, .. }
            | Ins::FSqrt { dst, .. }
            | Ins::FFromInt { dst, .. }
            | Ins::FToInt { dst, .. }
            | Ins::FBits { dst, .. }
            | Ins::FWords { dst, .. }
            | Ins::FMulSub { dst, .. }
            | Ins::FRound { dst, .. }
            | Ins::FBinMem { dst, .. }
            | Ins::FMulSubMem { dst, .. }
            | Ins::FMantissa { dst, .. }
            | Ins::FExponent { dst, .. }
            | Ins::AddWide { dst, .. }
            | Ins::FRaw { dst, .. }
            | Ins::FOfRaw { dst, .. }
            | Ins::FMulMemSub { dst, .. }
            | Ins::FSet { dst, .. }
            | Ins::FSelect { dst, .. }
            | Ins::FSigned { dst, .. }
            | Ins::Pair { dst, .. }
            | Ins::PairMulSub { dst, .. }
            | Ins::PairSqrt { dst, .. }
            | Ins::PairConst { dst, .. }
            | Ins::PairOf { dst, .. }
            | Ins::PairPick { dst, .. }
            | Ins::PairMask { dst, .. }
            | Ins::PairLoad { dst, .. }
            | Ins::ExponentRow { dst, .. }
            | Ins::PairSecond { dst, .. } => vec![*dst],
            Ins::DivRem { quot, rem, .. } => vec![*quot, *rem],
            Ins::Call { ret, .. } => ret.iter().copied().collect(),
            Ins::Vector(k) => k.defs(),
            Ins::Store { .. } | Ins::MemBin { .. } | Ins::Zero { .. } | Ins::Null { .. } | Ins::Prefetch { .. } | Ins::Move16 { .. } | Ins::FStore { .. } | Ins::PairStore { .. } | Ins::PairZero { .. } | Ins::FZero { .. } | Ins::Fill { .. } => Vec::new(),
        }
    }

    fn defs_mut(&mut self) -> Vec<&mut V> {
        match self {
            Ins::Params(list) => list.iter_mut().map(|(v, _)| v).collect(),
            Ins::Mov { dst, .. }
            | Ins::Lea { dst, .. }
            | Ins::Load { dst, .. }
            | Ins::Bin { dst, .. }
            | Ins::BinMem { dst, .. }
            | Ins::Un { dst, .. }
            | Ins::Ctz { dst, .. }
            | Ins::Shift { dst, .. }
            | Ins::Div { dst, .. }
            | Ins::DivWide { dst, .. }
            | Ins::MulHigh { dst, .. }
            | Ins::ShiftZeros { dst, .. }
            | Ins::DivBy { dst, .. }
            | Ins::Adc { dst, .. }
            | Ins::Cmov { dst, .. }
            | Ins::Set { dst, .. }
            | Ins::Ext { dst, .. }
            | Ins::Narrow { dst, .. }
            | Ins::Utf8 { dst, .. }
            | Ins::Range { dst, .. }
            | Ins::FConst { dst, .. }
            | Ins::FMov { dst, .. }
            | Ins::FLoad { dst, .. }
            | Ins::FBin { dst, .. }
            | Ins::FNeg { dst, .. }
            | Ins::FAbs { dst, .. }
            | Ins::FHead { dst, .. }
            | Ins::FSteps { dst, .. }
            | Ins::FPower { dst, .. }
            | Ins::FSqrt { dst, .. }
            | Ins::FFromInt { dst, .. }
            | Ins::FToInt { dst, .. }
            | Ins::FBits { dst, .. }
            | Ins::FWords { dst, .. }
            | Ins::FMulSub { dst, .. }
            | Ins::FRound { dst, .. }
            | Ins::FBinMem { dst, .. }
            | Ins::FMulSubMem { dst, .. }
            | Ins::FMantissa { dst, .. }
            | Ins::FExponent { dst, .. }
            | Ins::AddWide { dst, .. }
            | Ins::FRaw { dst, .. }
            | Ins::FOfRaw { dst, .. }
            | Ins::FMulMemSub { dst, .. }
            | Ins::FSet { dst, .. }
            | Ins::FSelect { dst, .. }
            | Ins::FSigned { dst, .. }
            | Ins::Pair { dst, .. }
            | Ins::PairMulSub { dst, .. }
            | Ins::PairSqrt { dst, .. }
            | Ins::PairConst { dst, .. }
            | Ins::PairOf { dst, .. }
            | Ins::PairPick { dst, .. }
            | Ins::PairMask { dst, .. }
            | Ins::PairLoad { dst, .. }
            | Ins::ExponentRow { dst, .. }
            | Ins::PairSecond { dst, .. } => vec![dst],
            Ins::DivRem { quot, rem, .. } => vec![quot, rem],
            Ins::Call { ret, .. } => ret.iter_mut().collect(),
            Ins::Vector(k) => k.defs_mut(),
            Ins::Store { .. } | Ins::MemBin { .. } | Ins::Zero { .. } | Ins::Null { .. } | Ins::Prefetch { .. } | Ins::Move16 { .. } | Ins::FStore { .. } | Ins::PairStore { .. } | Ins::PairZero { .. } | Ins::FZero { .. } | Ins::Fill { .. } => Vec::new(),
        }
    }

    fn uses(&self) -> Vec<V> {
        let mut out = Vec::new();
        let op = |o: &Op, out: &mut Vec<V>| {
            if let Op::R(v) = o {
                out.push(*v);
            }
        };
        match self {
            Ins::Params(_) => {}
            Ins::Mov { src, .. } => op(src, &mut out),
            Ins::Lea { addr, .. } | Ins::Load { addr, .. } => addr.uses(&mut out),
            Ins::Move16 { to, from } => {
                to.uses(&mut out);
                if let Some(from) = from {
                    from.uses(&mut out);
                }
            }
            Ins::Prefetch { addr } => addr.uses(&mut out),
            Ins::Store { addr, src, .. } | Ins::MemBin { addr, src, .. } => {
                addr.uses(&mut out);
                op(src, &mut out);
            }
            Ins::Bin { a, b, .. } => {
                out.push(*a);
                op(b, &mut out);
            }
            Ins::BinMem { a, addr, .. } => {
                out.push(*a);
                addr.uses(&mut out);
            }
            Ins::Set { cmp, .. } => cmp.uses(&mut out),
            Ins::Adc { a, cmp, .. } => {
                out.push(*a);
                cmp.uses(&mut out);
            }
            Ins::Cmov { cmp, yes, no, .. } => {
                cmp.uses(&mut out);
                out.push(*yes);
                out.push(*no);
            }
            Ins::Shift { a, count, .. } | Ins::ShiftZeros { a, count, .. } => {
                out.push(*a);
                op(count, &mut out);
            }
            Ins::Un { a, .. } | Ins::Ctz { a, .. } => out.push(*a),
            Ins::Div { a, b, .. } | Ins::DivWide { a, b, .. } | Ins::MulHigh { a, b, .. } | Ins::DivRem { a, b, .. } => {
                out.push(*a);
                out.push(*b);
            }
            Ins::Ext { src, .. } | Ins::Narrow { src, .. } | Ins::Range { src, .. } | Ins::Zero { src, .. } | Ins::Null { src, .. } | Ins::Utf8 { src, .. } | Ins::DivBy { a: src, .. } => out.push(*src),
            Ins::Fill { to, from, .. } => {
                out.push(*to);
                out.extend(*from);
            }
            Ins::Call { args, .. } => {
                for (arg, _) in args {
                    op(arg, &mut out);
                }
            }
            Ins::Vector(k) => k.uses(&mut out),
            Ins::FConst { .. } => {}
            Ins::FMov { src, .. } | Ins::FNeg { a: src, .. } | Ins::FAbs { a: src, .. } | Ins::FHead { a: src, .. } | Ins::FSteps { a: src, .. } | Ins::FPower { a: src, .. } | Ins::FSqrt { a: src, .. } | Ins::FFromInt { src, .. } | Ins::FToInt { src, .. } | Ins::FBits { src, .. } | Ins::FRound { src, .. } | Ins::FZero { src, .. } => out.push(*src),
            Ins::FWords { hi, lo, .. } => {
                out.push(*hi);
                out.extend(*lo);
            }
            Ins::FMulSub { a, b, c, .. } => out.extend([*a, *b, *c]),
            Ins::FMantissa { a, .. } | Ins::FExponent { a, .. } | Ins::AddWide { a, .. } | Ins::PairSqrt { a, .. } | Ins::PairSecond { a, .. } => out.push(*a),
            Ins::PairConst { .. } => {}
            Ins::PairOf { first, second, .. } | Ins::PairPick { a: first, b: second, .. } | Ins::PairMask { a: first, b: second, .. } => out.extend([*first, *second]),
            Ins::PairZero { src, .. } => out.push(*src),
            Ins::PairLoad { first, second, .. } => {
                first.uses(&mut out);
                second.uses(&mut out);
            }
            Ins::Pair { a, b, .. } => {
                out.push(*a);
                if let Two::Reg(b) = b {
                    out.push(*b);
                }
            }
            Ins::PairMulSub { a, b, c, .. } => {
                out.push(*a);
                for v in [b, c] {
                    if let Two::Reg(v) = v {
                        out.push(*v);
                    }
                }
            }
            Ins::FRaw { src, .. } | Ins::FOfRaw { src, .. } => out.push(*src),
            Ins::FBinMem { a, b, .. } => {
                out.push(*a);
                b.uses(&mut out);
            }
            Ins::FMulSubMem { a, b: other, c: mem, .. } | Ins::FMulMemSub { a, c: other, b: mem, .. } => {
                out.extend([*a, *other]);
                mem.uses(&mut out);
            }
            Ins::FLoad { addr, .. } => addr.uses(&mut out),
            Ins::ExponentRow { a, at, .. } => {
                out.push(*a);
                at.uses(&mut out);
            }
            Ins::FStore { addr, src, .. } | Ins::PairStore { addr, src } => {
                addr.uses(&mut out);
                out.push(*src);
            }
            Ins::FBin { a, b, .. } | Ins::FSet { a, b, .. } => {
                out.push(*a);
                out.push(*b);
            }
            Ins::FSelect { a, b, yes, no, .. } => out.extend([*a, *b, *yes, *no]),
            Ins::FSigned { a, of, .. } => out.extend([*a, *of]),
        }
        out
    }

    fn uses_mut(&mut self) -> Vec<&mut V> {
        let mut out = Vec::new();
        fn op<'a>(o: &'a mut Op, out: &mut Vec<&'a mut V>) {
            if let Op::R(v) = o {
                out.push(v);
            }
        }
        match self {
            Ins::Params(_) => {}
            Ins::Mov { src, .. } => op(src, &mut out),
            Ins::Lea { addr, .. } | Ins::Load { addr, .. } => addr.uses_mut(&mut out),
            Ins::Move16 { to, from } => {
                to.uses_mut(&mut out);
                if let Some(from) = from {
                    from.uses_mut(&mut out);
                }
            }
            Ins::Prefetch { addr } => addr.uses_mut(&mut out),
            Ins::Store { addr, src, .. } | Ins::MemBin { addr, src, .. } => {
                addr.uses_mut(&mut out);
                op(src, &mut out);
            }
            Ins::Bin { a, b, .. } => {
                out.push(a);
                op(b, &mut out);
            }
            Ins::BinMem { a, addr, .. } => {
                out.push(a);
                addr.uses_mut(&mut out);
            }
            Ins::Set { cmp, .. } => cmp.uses_mut(&mut out),
            Ins::Adc { a, cmp, .. } => {
                out.push(a);
                cmp.uses_mut(&mut out);
            }
            Ins::Cmov { cmp, yes, no, .. } => {
                cmp.uses_mut(&mut out);
                out.push(yes);
                out.push(no);
            }
            Ins::Shift { a, count, .. } | Ins::ShiftZeros { a, count, .. } => {
                out.push(a);
                op(count, &mut out);
            }
            Ins::Un { a, .. } | Ins::Ctz { a, .. } => out.push(a),
            Ins::Div { a, b, .. } | Ins::DivWide { a, b, .. } | Ins::MulHigh { a, b, .. } | Ins::DivRem { a, b, .. } => {
                out.push(a);
                out.push(b);
            }
            Ins::Ext { src, .. } | Ins::Narrow { src, .. } | Ins::Range { src, .. } | Ins::Zero { src, .. } | Ins::Null { src, .. } | Ins::Utf8 { src, .. } | Ins::DivBy { a: src, .. } => out.push(src),
            Ins::Fill { to, from, .. } => {
                out.push(to);
                out.extend(from.as_mut());
            }
            Ins::Call { args, .. } => {
                for (arg, _) in args {
                    op(arg, &mut out);
                }
            }
            Ins::Vector(k) => k.uses_mut(&mut out),
            Ins::FConst { .. } => {}
            Ins::FMov { src, .. } | Ins::FNeg { a: src, .. } | Ins::FAbs { a: src, .. } | Ins::FHead { a: src, .. } | Ins::FSteps { a: src, .. } | Ins::FPower { a: src, .. } | Ins::FSqrt { a: src, .. } | Ins::FFromInt { src, .. } | Ins::FToInt { src, .. } | Ins::FBits { src, .. } | Ins::FRound { src, .. } | Ins::FZero { src, .. } => out.push(src),
            Ins::FWords { hi, lo, .. } => {
                out.push(hi);
                out.extend(lo.as_mut());
            }
            Ins::FMulSub { a, b, c, .. } => out.extend([a, b, c]),
            Ins::FMantissa { a, .. } | Ins::FExponent { a, .. } | Ins::AddWide { a, .. } | Ins::PairSqrt { a, .. } | Ins::PairSecond { a, .. } => out.push(a),
            Ins::PairConst { .. } => {}
            Ins::PairOf { first, second, .. } | Ins::PairPick { a: first, b: second, .. } | Ins::PairMask { a: first, b: second, .. } => out.extend([first, second]),
            Ins::PairZero { src, .. } => out.push(src),
            Ins::PairLoad { first, second, .. } => {
                first.uses_mut(&mut out);
                second.uses_mut(&mut out);
            }
            Ins::Pair { a, b, .. } => {
                out.push(a);
                if let Two::Reg(b) = b {
                    out.push(b);
                }
            }
            Ins::PairMulSub { a, b, c, .. } => {
                out.push(a);
                for v in [b, c] {
                    if let Two::Reg(v) = v {
                        out.push(v);
                    }
                }
            }
            Ins::FRaw { src, .. } | Ins::FOfRaw { src, .. } => out.push(src),
            Ins::FBinMem { a, b, .. } => {
                out.push(a);
                b.uses_mut(&mut out);
            }
            Ins::FMulSubMem { a, b: other, c: mem, .. } | Ins::FMulMemSub { a, c: other, b: mem, .. } => {
                out.extend([a, other]);
                mem.uses_mut(&mut out);
            }
            Ins::FLoad { addr, .. } => addr.uses_mut(&mut out),
            Ins::ExponentRow { a, at, .. } => {
                out.push(a);
                at.uses_mut(&mut out);
            }
            Ins::FStore { addr, src, .. } | Ins::PairStore { addr, src } => {
                addr.uses_mut(&mut out);
                out.push(src);
            }
            Ins::FBin { a, b, .. } | Ins::FSet { a, b, .. } => {
                out.push(a);
                out.push(b);
            }
            Ins::FSigned { a, of, .. } => out.extend([a, of]),
            Ins::FSelect { a, b, yes, no, .. } => {
                out.push(a);
                out.push(b);
                out.push(yes);
                out.push(no);
            }
        }
        out
    }

    /// Its memory operands (and the address a `lea` makes).
    fn addrs_mut(&mut self) -> Vec<&mut Addr> {
        match self {
            Ins::Lea { addr, .. } | Ins::Prefetch { addr } | Ins::Load { addr, .. } | Ins::Store { addr, .. } | Ins::BinMem { addr, .. } | Ins::MemBin { addr, .. } | Ins::FLoad { addr, .. } | Ins::PairStore { addr, .. } | Ins::FStore { addr, .. } | Ins::ExponentRow { at: addr, .. } => vec![addr],
            Ins::Set { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } | Ins::Adc { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } => vec![addr],
            Ins::Move16 { to, from } => std::iter::once(to).chain(from.as_mut()).collect(),
            Ins::PairLoad { first, second, .. } => vec![first, second],
            Ins::FBinMem { b: FMem::At(addr), .. } | Ins::FMulSubMem { c: FMem::At(addr), .. } | Ins::FMulMemSub { b: FMem::At(addr), .. } => vec![addr],
            _ => Vec::new(),
        }
    }

    /// The operands that can be numbers as well as registers.
    fn numbers_mut(&mut self) -> Vec<&mut Op> {
        match self {
            Ins::Mov { src, .. } | Ins::Store { src, .. } | Ins::MemBin { src, .. } => vec![src],
            Ins::Bin { b, .. } | Ins::Set { cmp: Cmp::Regs(_, b) | Cmp::Left(_, _, b), .. } | Ins::Cmov { cmp: Cmp::Regs(_, b), .. } => vec![b],
            Ins::Shift { count, .. } | Ins::ShiftZeros { count, .. } => vec![count],
            Ins::Call { args, .. } => args.iter_mut().map(|(arg, _)| arg).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether it calls one of Surf's own math functions: nothing changes but its result.
    fn math(&self) -> bool {
        matches!(self, Ins::Call { symbol, ret: Some(_), .. } if runtime::math_symbol(symbol))
    }

    /// Whether it does nothing but give `dst` its value (so it can go if that's never read).
    fn pure(&self) -> bool {
        matches!(
            self,
            Ins::Mov { .. }
                | Ins::Lea { .. }
                | Ins::Bin { .. }
                | Ins::Un { .. }
                | Ins::Ctz { .. }
                | Ins::Shift { .. }
                | Ins::ShiftZeros { .. }
                | Ins::MulHigh { .. }
                | Ins::Set { cmp: Cmp::Regs(..), .. }
                | Ins::Cmov { cmp: Cmp::Regs(..), .. }
                | Ins::Ext { .. }
                | Ins::Narrow { .. }
                | Ins::Range { checked: false, .. }
                | Ins::DivBy { .. }
                | Ins::FConst { .. }
                | Ins::FMov { .. }
                | Ins::FBin { .. }
                | Ins::FNeg { .. }
                | Ins::FAbs { .. }
                | Ins::FHead { .. }
                | Ins::FSteps { .. }
                | Ins::FPower { .. }
                | Ins::FSqrt { .. }
                | Ins::FFromInt { .. }
                | Ins::FToInt { .. }
                | Ins::FBits { .. }
                | Ins::FWords { .. }
                | Ins::FMulSub { .. }
                | Ins::FMantissa { .. }
                | Ins::FExponent { .. }
                | Ins::AddWide { .. }
                | Ins::FRaw { .. }
                | Ins::FOfRaw { .. }
                | Ins::FRound { .. }
                | Ins::FSet { .. }
                | Ins::FSelect { .. }
                | Ins::FSigned { .. }
                | Ins::Pair { .. }
                | Ins::PairMulSub { .. }
                | Ins::PairSqrt { .. }
                | Ins::PairConst { .. }
                | Ins::PairOf { .. }
                | Ins::PairPick { .. }
                | Ins::PairMask { .. }
                | Ins::PairSecond { .. }
        )
    }
}

/// A double an instruction reads from memory: a constant's bits in the program's data, or what's
/// at an address.
#[derive(Debug, Clone, PartialEq)]
enum FMem {
    Bits(u64),
    At(Addr),
}

impl FMem {
    fn uses(&self, out: &mut Vec<V>) {
        if let FMem::At(addr) = self {
            addr.uses(out);
        }
    }

    fn uses_mut<'a>(&'a mut self, out: &mut Vec<&'a mut V>) {
        if let FMem::At(addr) = self {
            addr.uses_mut(out);
        }
    }
}

impl Term {
    fn uses(&self) -> Vec<V> {
        let mut out = Vec::new();
        match self {
            Term::Br { cmp, .. } => cmp.uses(&mut out),
            Term::Ret(Some(v)) => out.push(*v),
            Term::Ret(None) | Term::Open | Term::Never | Term::Jmp(_) => {}
        }
        out
    }

    fn uses_mut(&mut self) -> Vec<&mut V> {
        let mut out = Vec::new();
        match self {
            Term::Br { cmp, .. } => cmp.uses_mut(&mut out),
            Term::Ret(Some(v)) => out.push(v),
            Term::Ret(None) | Term::Open | Term::Never | Term::Jmp(_) => {}
        }
        out
    }

    fn targets(&self) -> Vec<B> {
        match self {
            Term::Jmp(to) => vec![*to],
            Term::Br { yes, no, .. } => vec![*yes, *no],
            Term::Open | Term::Never | Term::Ret(_) => Vec::new(),
        }
    }
}

// ---- loops done several elements at a time ----

/// The bytes of a vector register on `cpu`: SSE2's xmm, AVX2's ymm or AVX-512's zmm.
/// Which values of a kernel change from round to round: elements read, and what's worked out
/// from them.
fn lane_rounds<S>(values: &[LanesOf<S>]) -> Vec<bool> {
    let mut rounds = vec![false; values.len()];
    for (i, value) in values.iter().enumerate() {
        rounds[i] = match value {
            LanesOf::Load(_) | LanesOf::Counter => true,
            LanesOf::Splat(_) => false,
            LanesOf::Bin(_, a, b) | LanesOf::Mask { a, b, .. } | LanesOf::Ones { a, b, .. } => rounds[*a] || rounds[*b],
            LanesOf::Shift { a, .. } | LanesOf::Not(a) => rounds[*a],
        };
    }
    rounds
}

/// The vector registers (xmm0 to xmm14) of a kernel of doubles' values (see
/// `Emit::float_kernel`): those the same all through for good, each other one from where it's
/// worked out to its last use (by a value, or a store, made where `store_at` says), taking the
/// register of its first operand when that's its last use (`mulpd xmm2, xmm3`, no copy first).
/// None if there aren't enough.
fn lane_registers<S>(values: &[LanesOf<S>], rounds: &[bool], stores: &[(usize, usize)], store_at: &[usize]) -> Option<Vec<u8>> {
    let n = values.len();
    let mut last: Vec<usize> = (0..n).collect();
    for (i, value) in values.iter().enumerate() {
        if let LanesOf::Bin(_, a, b) = value {
            last[*a] = last[*a].max(i);
            last[*b] = last[*b].max(i);
        }
    }
    for (&(_, v), &at) in stores.iter().zip(store_at) {
        last[v] = last[v].max(at.saturating_sub(1));
    }
    let mut reg = vec![u8::MAX; n];
    let mut freed = vec![false; n];
    let mut free: Vec<u8> = (0..15).rev().collect();
    for i in 0..n {
        if !rounds[i] {
            reg[i] = free.pop()?;
        }
    }
    for i in 0..n {
        let mut took = None;
        if rounds[i] {
            reg[i] = match values[i] {
                LanesOf::Bin(_, a, _) if rounds[a] && last[a] == i => {
                    took = Some(a);
                    reg[a]
                }
                _ => free.pop()?,
            };
        }
        for v in 0..=i {
            if rounds[v] && !freed[v] && last[v] == i {
                freed[v] = true;
                if Some(v) != took {
                    free.push(reg[v]);
                }
            }
        }
    }
    Some(reg)
}

fn vector_bytes(cpu: Cpu) -> i64 {
    match cpu {
        Cpu::Sse2 => 16,
        Cpu::Avx2 => 32,
        Cpu::Avx512 => 64,
    }
}

/// The global that holds the numbers 0 to 15, 4 bytes each: what a vector of a loop's counter
/// adds to its lanes (see `Lanes::Counter`).
pub const LANE_NUMBERS: &str = "__sf_lanes";

/// The vector registers a kernel gives its values and its folds; the last three are the step of a
/// counter's lanes and room for what an operation needs along the way.
const KERNEL_REGISTERS: usize = 13;

/// An operation on every lane of two vectors.
#[derive(Clone, Copy, Debug, PartialEq)]
enum VBin {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Max,
    Min,
}

/// A value of a kernel, worked out in every lane of a vector register: `S` is what a value that's
/// the same in every lane is (an expression while the loop is looked at, then a register or a
/// number). Operands are the values before it.
#[derive(Clone, Debug, PartialEq)]
enum LanesOf<S> {
    /// the elements of one of the kernel's arrays, from the counter on
    Load(usize),
    /// the same in every lane
    Splat(S),
    /// the counter, the counter + 1, ...
    Counter,
    Bin(VBin, usize, usize),
    /// shifted left, or right keeping the sign, by a number of bits
    Shift { left: bool, a: usize, by: u8 },
    /// every bit flipped
    Not(usize),
    /// -1 in the lanes where the comparison holds, 0 in the others (as signed ints)
    Mask { cc: Cc, a: usize, b: usize },
    /// (bytes) 1 in the lanes where the comparison holds (of unsigned bytes), 0 in the others;
    /// `one` is the value with 1 in each
    Ones { cc: Cc, a: usize, b: usize, one: usize },
}

type Lanes = LanesOf<Op>;

/// How a variable takes in the lanes of a value, round after round: their sum, their greatest or
/// their least (with its own value); or, for a mask, the number it's given if any lane of any
/// round is set (`if (a[i] == k) found = 1`), its own value if none is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fold {
    Sum,
    /// the lanes' sum as bytes, unsigned, into an int
    Bytes,
    Max,
    Min,
    Any(i64),
}

/// A variable that a kernel folds a value into: read before the rounds (`from`), written after
/// them (`to`).
#[derive(Clone, Debug)]
struct Folded {
    how: Fold,
    value: usize,
    from: V,
    to: V,
}

/// A loop done `lanes` elements at a time in vector registers (`Ins::Vector`): from the counter's
/// value, round after round while the counter is at most each of `lasts` (64 bits), then the
/// counter is where the rounds got to (`counter_out`). Each round works out `values` in order
/// (those that are the same in every round, once before the first), writes `stores` (an array,
/// a value) and folds `folds`. The elements are `size` bytes; array `n` has element `i` at
/// `arrays[n]` + `i` × `size`. Code made this way keeps nothing in the vector registers, nor in
/// r11, which the rounds count in.
#[derive(Clone, Debug)]
struct Kernel {
    size: u8,
    lanes: i64,
    /// doubles, two to a vector register, each array's elements `stride` bytes apart from one
    /// round's lane to the next (see `Emit::float_kernel`)
    float: bool,
    stride: i64,
    /// (doubles: each store's place among the values, made once the values before it are)
    store_at: Vec<usize>,
    counter: V,
    counter_out: V,
    lasts: Vec<Op>,
    arrays: Vec<Addr>,
    values: Vec<Lanes>,
    stores: Vec<(usize, usize)>,
    folds: Vec<Folded>,
    /// a pass of bubble sort's instead (see `Lower::neighbour_pass`): ints of 32 bits, one
    /// element a round while the counter is below `lasts[0]` (32 bits), array 0 the pointer's
    /// element 0, the number of swaps added to fold 0; `Cc::G` puts the greater of two neighbours
    /// last, `Cc::L` the lesser
    pass: Option<Cc>,
}

impl Kernel {
    fn uses(&self, out: &mut Vec<V>) {
        out.push(self.counter);
        for last in &self.lasts {
            if let Op::R(v) = last {
                out.push(*v);
            }
        }
        for array in &self.arrays {
            array.uses(out);
        }
        for value in &self.values {
            if let LanesOf::Splat(Op::R(v)) = value {
                out.push(*v);
            }
        }
        out.extend(self.folds.iter().map(|f| f.from));
    }

    fn uses_mut<'a>(&'a mut self, out: &mut Vec<&'a mut V>) {
        out.push(&mut self.counter);
        for last in &mut self.lasts {
            if let Op::R(v) = last {
                out.push(v);
            }
        }
        for array in &mut self.arrays {
            array.uses_mut(out);
        }
        for value in &mut self.values {
            if let LanesOf::Splat(Op::R(v)) = value {
                out.push(v);
            }
        }
        out.extend(self.folds.iter_mut().map(|f| &mut f.from));
    }

    fn defs(&self) -> Vec<V> {
        std::iter::once(self.counter_out).chain(self.folds.iter().map(|f| f.to)).collect()
    }

    fn defs_mut(&mut self) -> Vec<&mut V> {
        std::iter::once(&mut self.counter_out).chain(self.folds.iter_mut().map(|f| &mut f.to)).collect()
    }
}

/// A pass of bubble sort's, as `Lower::neighbour_pass` finds it: `counter` from where it is to
/// below `limit`, the elements `pointer` points to put in order two by two (`cc` as in
/// `Kernel::pass`); each swap adds numbers to some variables (`adds`) and sets others to numbers
/// (`sets`).
struct Pass<'e> {
    counter: &'e str,
    limit: &'e Expr,
    pointer: &'e Expr,
    cc: Cc,
    adds: Vec<(String, i64)>,
    sets: Vec<(String, i64)>,
    /// where the pointer is checked not to be null, if it is (each round, before the comparison)
    null: Option<&'e str>,
}

/// What a value is in `Lower::swapped`: the element at the counter as it was before (`First`), the
/// one after it (`Second`), or a number.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    First,
    Second,
    Number(i64),
}

/// What the statements of a swap do, so far (`Lower::swapped`): the variables of their own (each
/// with what it holds once it's given something), the two elements, and the variables changed.
struct Swap<'a> {
    counter: &'a str,
    pointer: &'a str,
    /// (the pointer checked not to be null before the comparison: its checks after are no more)
    checked: bool,
    locals: HashMap<String, Option<Held>>,
    cells: [Held; 2],
    adds: Vec<(String, i64)>,
    sets: Vec<(String, i64)>,
}

/// An array a loop reads or writes, as `vector_plan` finds it: `pointer[counter + by + plus]`
/// (`plus`, if there is one, the same all through the loop).
struct ArrayRef<'e> {
    pointer: &'e Expr,
    /// (`pointer[counter * stride + by + plus]`: doubles only, see `Lower::strided`)
    stride: i64,
    by: i64,
    plus: Option<&'e Expr>,
    /// how many elements it has, if its index is checked against that
    len: Option<i64>,
    /// what it starts from (a variable in memory, or a pointer variable) and how many bytes on from
    /// there element 0 is: two arrays from the same start overlap only as those say
    root: String,
    bytes: i64,
    /// whether it starts from a pointer, which can point anywhere
    pointed: bool,
}

/// A loop that can be done several elements at a time (see `Lower::vector_plan`).
struct Plan<'e> {
    counter: &'e str,
    /// the loop goes on while the counter is below this (or at most this, `inclusive`)
    limit: &'e Expr,
    inclusive: bool,
    size: u8,
    refs: Vec<ArrayRef<'e>>,
    /// the pointers the loop checks aren't null, and where
    nulls: Vec<(&'e Expr, &'e str)>,
    values: Vec<LanesOf<&'e Expr>>,
    stores: Vec<(usize, usize)>,
    folds: Vec<(&'e str, Fold, usize)>,
    /// whether it's of doubles (see `Lower::float_lanes`); the variables of the loop's body each
    /// round gives one value (`double up = u[i * N + p]`), and that value; the arrays written so
    /// far in the round
    float: bool,
    temps: Vec<(&'e str, usize)>,
    stored: Vec<usize>,
    /// each store's place: how many values there were when the loop got to it
    store_at: Vec<usize>,
    /// the arrays the round reads (not doubles) after it has written: with how many stores before
    late: Vec<(usize, usize)>,
}

/// The variables whose address `nodes` take other than to read a part of them right there
/// (`*(&v + 8)`): to write to them, pass the address on or keep it. A loop that doesn't touch a
/// variable in the frame whose address nothing else knows leaves what's in it as it is.
fn frames_touched(nodes: &[IRNode], out: &mut HashSet<String>) {
    // (every variable whose address is in `e`)
    fn all(e: &Expr, out: &mut HashSet<String>) {
        if let Expr::Unary { op: Token::Ampersand, expr } = e
            && let Expr::Variable(v) = &**expr
        {
            out.insert(v.clone());
        }
        for c in crate::frontend::optimize::children(e) {
            all(c, out);
        }
    }
    fn read_at(e: &Expr) -> bool {
        match e {
            Expr::Cast { expr, .. } => read_at(expr),
            Expr::Unary { op: Token::Ampersand, expr } => matches!(**expr, Expr::Variable(_)),
            Expr::Binary { left, op: Token::Plus | Token::Minus, right } => CodeGen::constant(right).is_some() && read_at(left),
            _ => false,
        }
    }
    fn walk(e: &Expr, out: &mut HashSet<String>) {
        match e {
            // (`&*(&v + 8)`: the address itself, handed on or kept)
            Expr::Unary { op: Token::Ampersand, expr: inner } if matches!(**inner, Expr::Unary { op: Token::Star, .. }) => all(inner, out),
            Expr::Unary { op: Token::Star, expr } if read_at(expr) => {}
            Expr::Unary { op: Token::Ampersand, expr } if matches!(**expr, Expr::Variable(_)) => {
                let Expr::Variable(v) = &**expr else { unreachable!() };
                out.insert(v.clone());
            }
            _ => {
                for c in crate::frontend::optimize::children(e) {
                    walk(c, out);
                }
            }
        }
    }
    for node in nodes {
        match node {
            IRNode::Store { dst, value } => {
                // (what's written to: every variable its address reaches)
                let mut written = HashSet::default();
                all(dst, &mut written);
                out.extend(written);
                walk(value, out);
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    walk(cond, out);
                }
                frames_touched(body, out);
                frames_touched(step, out);
            }
            IRNode::If { cond, then_branch, else_branch } => {
                walk(cond, out);
                frames_touched(then_branch, out);
                frames_touched(else_branch.as_deref().unwrap_or_default(), out);
            }
            other => top_exprs(std::slice::from_ref(other), &mut |e| walk(e, out)),
        }
    }
}

/// The names `nodes` assign or declare, at any depth.
fn assigned_names(nodes: &[IRNode], out: &mut HashSet<String>) {
    for node in nodes {
        match node {
            IRNode::Assign { name, .. } => {
                out.insert(name.clone());
            }
            IRNode::VarDecl(locals) => out.extend(locals.iter().map(|l| l.name.clone())),
            IRNode::Loop { body, step, .. } => {
                assigned_names(body, out);
                assigned_names(step, out);
            }
            IRNode::If { then_branch, else_branch, .. } => {
                assigned_names(then_branch, out);
                assigned_names(else_branch.as_deref().unwrap_or_default(), out);
            }
            _ => {}
        }
    }
}

/// Whether working out `e` calls a function (anything but the checks of an index, which only
/// stop the program, as reading the element would).
fn calls_anything(e: &Expr) -> bool {
    match e {
        Expr::Call { name, args } if name == INDEX => args.iter().any(calls_anything),
        Expr::Call { .. } | Expr::Method { .. } | Expr::StructLit { .. } | Expr::ArrayLit { .. } => true,
        _ => children(e).into_iter().any(calls_anything),
    }
}

/// Whether working out `e` takes a root.
fn calls_sqrt(e: &Expr) -> bool {
    matches!(e, Expr::Call { name, .. } if name == "sqrt") || children(e).into_iter().any(calls_sqrt)
}

/// Whether `e` reads variable `name`.
fn reads_var(e: &Expr, name: &str) -> bool {
    match e {
        Expr::Variable(v) => v == name,
        _ => children(e).into_iter().any(|c| reads_var(c, name)),
    }
}

/// The variable that says where a loop down a heap is, if `node` is one: `c` where a round makes
/// `c = 2 * r + 1` and goes on from there, `r = c`.
fn heap_child(node: &IRNode) -> Option<String> {
    let IRNode::Loop { body, step, .. } = node else { return None };
    let given = || body.iter().chain(step).filter_map(|n| if let IRNode::Assign { name, value } = n { Some((name, bare(value))) } else { None });
    let is = |e: &Expr, k: i64| CodeGen::constant(e) == Some(k);
    given().find_map(|(c, value)| {
        let Expr::Binary { left, op: Token::Plus, right } = value else { return None };
        let Expr::Binary { left: x, op: Token::Star, right: y } = bare(left) else { return None };
        let r = match (bare(x), bare(y)) {
            (Expr::Variable(r), k) | (k, Expr::Variable(r)) if is(k, 2) => r,
            _ => return None,
        };
        (is(right, 1) && given().any(|(name, value)| name == r && matches!(value, Expr::Variable(v) if v == c))).then(|| c.clone())
    })
}

/// A 0, for the lanes of a value taken away from nothing.
static ZERO_EXPR: Expr = Expr::Literal(Literal::Int(0));
static ONE_EXPR: Expr = Expr::Literal(Literal::Int(1));

/// Whether a value of type `ty` is an int of 32 bits or fewer.
fn small_int(ty: &Ty) -> bool {
    matches!(ty, Ty::Int | Ty::U32 | Ty::U8 | Ty::I8 | Ty::U16 | Ty::I16 | Ty::Bool | Ty::Char)
}

/// The variables declared in `nodes` that only ever hold 0 or 1: each value they're given is one
/// of those numbers (`found = 1`, `full = 0`, `swapped = true`, which is 1 made a bool).
fn flags(nodes: &[IRNode]) -> HashSet<String> {
    fn bit(e: &Expr) -> bool {
        match e {
            Expr::Literal(Literal::Int(0 | 1)) => true,
            Expr::Cast { expr, .. } => bit(expr),
            _ => false,
        }
    }
    fn walk(nodes: &[IRNode], declared: &mut HashSet<String>, other: &mut HashSet<String>) {
        for node in nodes {
            match node {
                IRNode::VarDecl(locals) => {
                    for local in locals {
                        if matches!(local.init, None | Some(Literal::Int(0 | 1))) && !matches!(local.ty, Type::Array(..)) {
                            declared.insert(local.name.clone());
                        } else {
                            other.insert(local.name.clone());
                        }
                    }
                }
                IRNode::Assign { name, value } if !bit(value) => {
                    other.insert(name.clone());
                }
                IRNode::Loop { body, step, .. } => {
                    walk(body, declared, other);
                    walk(step, declared, other);
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    walk(then_branch, declared, other);
                    walk(else_branch.as_deref().unwrap_or_default(), declared, other);
                }
                _ => {}
            }
        }
    }
    let (mut declared, mut other) = (HashSet::default(), HashSet::default());
    walk(nodes, &mut declared, &mut other);
    declared.retain(|name| !other.contains(name));
    declared
}

/// `text` (an expression written out by `Debug`) without where its parts are written (`at:
/// "prog.sf:5:7"`): what's the same but for that is the same.
fn without_places(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("at: \"") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 5..];
        rest = after.find('"').map_or("", |end| &after[end + 1..]);
    }
    out.push_str(rest);
    out
}

/// The comparison that holds exactly when `op` doesn't (ints and pointers: no NaN).
fn turned_round(op: &Token) -> Option<Token> {
    Some(match op {
        Token::EqualEqual => Token::BangEqual,
        Token::BangEqual => Token::EqualEqual,
        Token::Less => Token::GreaterEqual,
        Token::GreaterEqual => Token::Less,
        Token::Greater => Token::LessEqual,
        Token::LessEqual => Token::Greater,
        _ => return None,
    })
}

/// Whether a statement only marks where the code is written.
/// What `halving` finds: the number, the test of its parity (and whether that holds for the even
/// ones), what's done to an odd one, and the counters.
struct Halving<'a> {
    n: String,
    parity: &'a Expr,
    even: bool,
    odd: &'a [IRNode],
    counters: Vec<String>,
}

/// The variable `j` of a loop test `j > 0 && ...` (or `0 < j`) that the loop lowers by 1 at most in
/// a round: one `j = j - 1` in its body or its step, not in an `if` or a loop there, and nothing
/// else gives `j` a value.
fn counted_down(cond: &Expr, body: &[IRNode], step: &[IRNode]) -> Option<String> {
    let mut first = cond;
    while let Expr::Binary { left, op: Token::AndAnd, .. } = first {
        first = left;
    }
    let j = match bare(first) {
        Expr::Binary { left, op: Token::Greater, right } if CodeGen::constant(right) == Some(0) => match bare(left) {
            Expr::Variable(j) => j,
            _ => return None,
        },
        Expr::Binary { left, op: Token::Less, right } if CodeGen::constant(left) == Some(0) => match bare(right) {
            Expr::Variable(j) => j,
            _ => return None,
        },
        _ => return None,
    };
    let down = |node: &IRNode| {
        matches!(node, IRNode::Assign { name, value } if name == j
            && matches!(bare(value), Expr::Binary { left, op: Token::Minus, right } if matches!(bare(left), Expr::Variable(v) if v == j) && CodeGen::constant(right) == Some(1)))
    };
    let nodes: Vec<&IRNode> = body.iter().chain(step).collect();
    let downs = nodes.iter().filter(|node| down(node)).count();
    let other = nodes.iter().filter(|node| !down(node)).any(|node| assigns(std::slice::from_ref(*node), j));
    (downs == 1 && !other).then(|| j.clone())
}

/// Whether variable `v` is named in `e`.
fn names_in(e: &Expr, v: &str) -> bool {
    matches!(e, Expr::Variable(x) if x == v) || crate::frontend::optimize::children(e).into_iter().any(|c| names_in(c, v))
}

/// A test `a && b && ...`'s first part, and the rest (if there is more).
fn first_and_rest(cond: &Expr) -> (Expr, Option<Expr>) {
    fn chain<'e>(e: &'e Expr, parts: &mut Vec<&'e Expr>) {
        match e {
            Expr::Binary { left, op: Token::AndAnd, right } => {
                chain(left, parts);
                chain(right, parts);
            }
            _ => parts.push(e),
        }
    }
    let mut parts = Vec::new();
    chain(cond, &mut parts);
    let rest = parts[1..].iter().map(|e| (*e).clone()).reduce(|a, b| Expr::Binary { left: Part::new(a), op: Token::AndAnd, right: Part::new(b) });
    (parts[0].clone(), rest)
}

/// How many rounds of a loop `Lower::jam` does at once.
const JAM: i64 = 4;

/// What `Lower::jammed` finds.
struct Jam {
    j: String,
    k: String,
    sum: String,
    ty: Ty,
    limit: Expr,
    jam_limit: Expr,
    k_first: Expr,
    k_limit: Expr,
    k_inclusive: bool,
    sum_first: Expr,
    node: IRNode,
    reads: Vec<(Expr, Affine, Option<i64>)>,
    written: (Expr, Affine, Option<i64>),
}

/// An index as a sum of terms, each a number times (a value the same all through, or 1) times
/// (`j`, `k`, or 1): `i * n + k` is `1 * i * n` and `1 * k`.
#[derive(Clone, Debug)]
struct Affine {
    terms: Vec<IndexTerm>,
}

#[derive(Clone, Debug)]
struct IndexTerm {
    /// 0: none, 1: `j`, 2: `k`
    counter: u8,
    by: i64,
    factor: Option<Expr>,
}

impl Affine {
    fn of(e: &Expr, j: &str, k: &str, same: &dyn Fn(&Expr) -> bool) -> Option<Affine> {
        let term = |counter: u8, by: i64, factor: Option<Expr>| Affine { terms: vec![IndexTerm { counter, by, factor }] };
        let scaled = |a: Affine, by: i64| -> Option<Affine> {
            Some(Affine { terms: a.terms.into_iter().map(|t| t.by.checked_mul(by).map(|b| IndexTerm { by: b, ..t })).collect::<Option<_>>()? })
        };
        let a = match e {
            Expr::At { expr, .. } => Affine::of(expr, j, k, same)?,
            _ if CodeGen::constant(e).is_some() => term(0, CodeGen::constant(e)?, None),
            Expr::Variable(v) if v == j => term(1, 1, None),
            Expr::Variable(v) if v == k => term(2, 1, None),
            Expr::Binary { left, op: Token::Plus, right } => {
                let mut terms = Affine::of(left, j, k, same)?.terms;
                terms.extend(Affine::of(right, j, k, same)?.terms);
                Affine { terms }
            }
            Expr::Binary { left, op: Token::Minus, right } => {
                let mut terms = Affine::of(left, j, k, same)?.terms;
                terms.extend(scaled(Affine::of(right, j, k, same)?, -1)?.terms);
                Affine { terms }
            }
            Expr::Binary { left, op: Token::Star, right } => match (CodeGen::constant(left), CodeGen::constant(right)) {
                (Some(c), _) => scaled(Affine::of(right, j, k, same)?, c)?,
                (_, Some(c)) => scaled(Affine::of(left, j, k, same)?, c)?,
                // (a side the same all through times one with the counters: each term of that
                // one times it)
                _ => {
                    let (fixed, other) = if same(left) { (left, right) } else if same(right) { (right, left) } else { return None };
                    let other = Affine::of(other, j, k, same)?;
                    Affine {
                        terms: other
                            .terms
                            .into_iter()
                            .map(|t| {
                                let factor = match t.factor {
                                    Some(f) => Expr::Binary { left: Part::new(f), op: Token::Star, right: fixed.clone() },
                                    None => (**fixed).clone(),
                                };
                                IndexTerm { factor: Some(factor), ..t }
                            })
                            .collect(),
                    }
                }
            },
            _ if same(e) => term(0, 1, Some(e.clone())),
            _ => return None,
        };
        // (small enough to work out as 64 bits)
        a.terms.iter().all(|t| t.by.abs() < 1 << 24).then_some(a)
    }

    /// What it's multiplied by for counter `counter` (1: `j`, 2: `k`): a number, if no term
    /// of it has a value the same all through.
    fn number_by(&self, counter: u8) -> Option<i64> {
        self.terms.iter().filter(|t| t.counter == counter).map(|t| if t.factor.is_none() { Some(t.by) } else { None }).sum()
    }

    /// The same with the terms of a counter as an expression: `j`'s, for the index of round `j + n`.
    fn by_expr(&self, counter: u8) -> Option<Expr> {
        self.terms.iter().filter(|t| t.counter == counter).map(|t| {
            let by = Expr::Literal(Literal::Int(t.by));
            match &t.factor {
                Some(f) => Expr::Binary { left: Part::new(by), op: Token::Star, right: Part::new(f.clone()) },
                None => by,
            }
        }).reduce(|a, b| Expr::Binary { left: Part::new(a), op: Token::Plus, right: Part::new(b) })
    }
}

/// `e` with `value` wherever it reads variable `name`.
fn put_in(e: &mut Expr, name: &str, value: &Expr) {
    if matches!(e, Expr::Variable(v) if v == name) {
        *e = value.clone();
        return;
    }
    for c in crate::frontend::optimize::children_mut(e) {
        put_in(c, name, value);
    }
}

/// `e` without the places in the code around it.
fn bare(e: &Expr) -> &Expr {
    let mut e = e;
    while let Expr::At { expr, .. } = e {
        e = expr;
    }
    e
}

fn marker(node: &IRNode) -> bool {
    matches!(node, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_)))
}

#[derive(Clone)]
struct Block {
    ins: Vec<Ins>,
    term: Term,
    /// how much what's in it counts: 8 times more for each loop around it
    weight: u64,
}

/// A function as blocks of operations.
#[derive(Clone)]
struct Func {
    /// each virtual register: whether it's 64 bits (a pointer) or 32 (an int)
    wide: Vec<bool>,
    /// each virtual register: whether it's a float (a double in a vector register)
    float: Vec<bool>,
    /// the ones made to hold a value kept in the frame for one instruction: they must get a register
    unspillable: Vec<bool>,
    blocks: Vec<Block>,
    /// the blocks in the order their code is written; the first is where the function starts
    order: Vec<B>,
    /// the bytes of each place in the frame
    slots: Vec<i64>,
    /// the most bytes of arguments one of its calls passes on the stack
    outgoing: i64,
    /// whether it calls anything
    calls: bool,
    /// the block each loop is entered through, which runs every time it is: its first, for a loop
    /// known to run at least once, else its test; outer loops before those inside them (see
    /// `hoist`)
    heads: Vec<B>,
    /// whether the shorter code is chosen where the faster is longer (`-Os`)
    small: bool,
    /// the registers a `Set` makes whose bits above the low byte may be anything (see `low_bytes`)
    low: HashSet<V>,
    /// the registers that hold two doubles (see `two_rounds`), which are never kept in the frame,
    /// each with the loop it's for
    pairs: HashMap<V, B>,
    /// the loop `two_rounds` is at
    pairing: B,
}

impl Func {
    fn fresh(&mut self, wide: bool, unspillable: bool) -> V {
        self.wide.push(wide);
        self.float.push(false);
        self.unspillable.push(unspillable);
        self.wide.len() - 1
    }

    /// A virtual register for a float.
    fn fresh_float(&mut self, unspillable: bool) -> V {
        let v = self.fresh(false, unspillable);
        self.float[v] = true;
        v
    }

    /// A virtual register for two doubles.
    fn fresh_pair(&mut self) -> V {
        let v = self.fresh_float(false);
        self.pairs.insert(v, self.pairing);
        v
    }

    /// Jumps to blocks that only jump on go straight there, and blocks nothing reaches are left
    /// out.
    fn clean(&mut self) {
        let through = |blocks: &[Block], mut b: B| {
            for _ in 0..blocks.len() {
                match blocks[b].term {
                    Term::Jmp(to) if blocks[b].ins.is_empty() && to != b => b = to,
                    _ => break,
                }
            }
            b
        };
        for b in 0..self.blocks.len() {
            let term = match self.blocks[b].term.clone() {
                Term::Jmp(to) => Term::Jmp(through(&self.blocks, to)),
                Term::Br { cc, wide, cmp, yes, no } => {
                    let (yes, no) = (through(&self.blocks, yes), through(&self.blocks, no));
                    if yes == no { Term::Jmp(yes) } else { Term::Br { cc, wide, cmp, yes, no } }
                }
                other => other,
            };
            self.blocks[b].term = term;
        }
        // (a block that jumps to one it's the only way into takes that one's code: what's worked
        // out in one block is seen there; not a loop's first block, which `hoist` knows)
        let mut into = vec![0usize; self.blocks.len()];
        for &b in &self.order {
            for to in self.blocks[b].term.targets() {
                into[to] += 1;
            }
        }
        for p in self.order.clone() {
            while let Term::Jmp(b) = self.blocks[p].term
                && b != p
                && into[b] == 1
                && b != self.order[0]
                && !self.heads.contains(&b)
            {
                let ins = std::mem::take(&mut self.blocks[b].ins);
                self.blocks[p].ins.extend(ins);
                self.blocks[p].term = std::mem::replace(&mut self.blocks[b].term, Term::Never);
                into[b] = 0;
            }
        }
        let mut reached = vec![false; self.blocks.len()];
        let mut todo = vec![self.order[0]];
        while let Some(b) = todo.pop() {
            if !std::mem::replace(&mut reached[b], true) {
                todo.extend(self.blocks[b].term.targets());
            }
        }
        self.order.retain(|b| reached[*b]);
    }
}

/// Whether `name` can be made this way: nothing in it is something only the first way makes (a
/// call through a function's value, a chain of comparisons with a float).
pub(super) fn supported(cg: &CodeGen, globals: &HashMap<&str, VarKind>, name: &str, params: &[(String, Type)], body: &[IRNode]) -> bool {
    // (the runtime's atomic and digit-run functions are written by hand, and never put in place of a call)
    if common::hand_written(name) {
        return false;
    }
    let mut vars: HashSet<String> = HashSet::default();
    for (param, _) in params {
        vars.insert(format!("{name}_{param}{VAR_NAME_EXTENSION}"));
    }
    for (local, ..) in common::locals(body) {
        vars.insert(local);
    }
    // (a very big function is made the first way: what's worked out about registers here takes
    // time that grows with the square of how many there are)
    if size(body, &|_, _| false) > LARGE {
        return false;
    }
    let check = Check { cg, globals, vars };
    params.iter().all(|(param, _)| check.var(&format!("{name}_{param}{VAR_NAME_EXTENSION}"))) && check.stmts(body)
}

struct Check<'c, 'a> {
    cg: &'c CodeGen<'a>,
    globals: &'c HashMap<&'c str, VarKind>,
    vars: HashSet<String>,
}

impl Check<'_, '_> {
    /// Whether `name` is a variable.
    fn var(&self, name: &str) -> bool {
        self.vars.contains(name) || self.globals.contains_key(name)
    }

    fn stmts(&self, nodes: &[IRNode]) -> bool {
        nodes.iter().all(|n| self.stmt(n))
    }

    fn stmt(&self, node: &IRNode) -> bool {
        match node {
            IRNode::Function { .. } | IRNode::Break(_) | IRNode::Continue(_) => true,
            IRNode::VarDecl(locals) => locals.iter().all(|l| matches!(l.ty, Type::Array(..)) || self.var(&l.name)),
            IRNode::Assign { name, value } => self.var(name) && self.expr(value),
            IRNode::Print { args, .. } => printed(args).1.iter().all(|v| self.expr(v)),
            IRNode::Loop { cond, body, step } => cond.as_ref().is_none_or(|c| self.expr(c)) && self.stmts(body) && self.stmts(step),
            IRNode::If { cond, then_branch, else_branch } => self.expr(cond) && self.stmts(then_branch) && else_branch.as_ref().is_none_or(|e| self.stmts(e)),
            IRNode::Call { name, args } => self.call(name) && args.iter().all(|a| self.expr(a)),
            IRNode::Return(value) => value.as_ref().is_none_or(|e| self.expr(e)),
            IRNode::Eval(e) => self.expr(e),
            IRNode::Store { dst, value } => {
                let address = match dst {
                    Expr::Unary { op: Token::Star, expr } => &**expr,
                    _ => dst,
                };
                self.expr(address) && self.expr(value)
            }
        }
    }

    fn call(&self, name: &str) -> bool {
        // (a call through a function value: the other generator's)
        if name == crate::frontend::lower::CALL {
            return false;
        }
        let _ = callee(self.cg, name);
        true
    }

    fn expr(&self, e: &Expr) -> bool {
        // (the address of a float is an address: only where it is is worked out)
        if let Expr::Unary { op: Token::Ampersand, expr } = e
            && let Expr::Unary { op: Token::Star, expr: address } = &**expr
        {
            return self.expr(address);
        }
        // a float: what `fexpr` makes
        if self.cg.types.of(e).resolved().is_float() {
            let fine = match e {
                Expr::Literal(_) | Expr::Variable(_) | Expr::Ternary { .. } | Expr::Cast { .. } | Expr::At { .. } => true,
                Expr::Unary { op, .. } => matches!(op, Token::Minus | Token::Star),
                Expr::Binary { op, .. } => matches!(op, Token::Plus | Token::Minus | Token::Star | Token::Slash | Token::Percent),
                Expr::Call { name, .. } => self.call(name),
                _ => false,
            };
            return fine && children(e).into_iter().all(|c| self.expr(c));
        }
        let fine = match e {
            Expr::Literal(_) | Expr::Sizeof(_) => true,
            Expr::Variable(name) => self.var(name),
            Expr::Binary { op, .. } => {
                is_comparison(op)
                    || matches!(
                        op,
                        Token::Plus | Token::Minus | Token::Star | Token::IntDiv | Token::Percent | Token::Ampersand | Token::Pipe | Token::Caret | Token::Shl | Token::Shr | Token::AndAnd | Token::OrOr
                    )
            }
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                Expr::Variable(name) => self.var(name),
                Expr::Unary { op: Token::Star, .. } => true,
                _ => false,
            },
            Expr::Unary { op: Token::Star, .. } => true,
            Expr::Unary { op, .. } => matches!(op, Token::Minus | Token::Bang | Token::Tilde),
            Expr::Call { name, .. } => self.call(name),
            Expr::Chain { operands, ops } => ops.iter().all(is_comparison) && !operands.iter().any(|o| self.cg.types.of(o).resolved().is_float()),
            Expr::At { .. } | Expr::Cast { .. } | Expr::Ternary { .. } => true,
            Expr::Field { .. } | Expr::Method { .. } | Expr::StructLit { .. } | Expr::ArrayLit { .. } | Expr::Bounds { .. } | Expr::Bind { .. } | Expr::Variant { .. } => false,
        };
        fine && children(e).into_iter().all(|c| self.expr(c))
    }
}

/// A comparison of `u32`s as `lower` writes it, each side with its top bit turned over
/// (`(a ^ MIN) < (b ^ MIN)`, a signed comparison that orders them as unsigned numbers): the
/// processor's unsigned comparison instead, of `a` and `b` themselves (a number on one side turned
/// back over).
/// `(x, y)` if test `e` is `x >= y` of two variables (or `y <= x`, `x > y`, `y < x`): what holds
/// where it does.
fn at_least_fact(e: &Expr) -> Option<(String, String)> {
    let Expr::Binary { left, op, right } = e else { return None };
    let (Expr::Variable(a), Expr::Variable(b)) = (&**left, &**right) else { return None };
    match op {
        Token::GreaterEqual | Token::Greater => Some((a.clone(), b.clone())),
        Token::LessEqual | Token::Less => Some((b.clone(), a.clone())),
        _ => None,
    }
}

fn unsigned_sides(op: &Token, left: &Expr, right: &Expr) -> Option<(Cc, Expr, Expr)> {
    const MIN: i64 = i32::MIN as i64;
    fn flipped(e: &Expr) -> Option<&Expr> {
        match e {
            Expr::Binary { left, op: Token::Caret, right } if matches!(**right, Expr::Literal(Literal::Int(MIN))) => Some(left),
            Expr::Binary { left, op: Token::Caret, right } if matches!(**left, Expr::Literal(Literal::Int(MIN))) => Some(right),
            _ => None,
        }
    }
    let cc = match op {
        Token::Less => Cc::B,
        Token::LessEqual => Cc::Be,
        Token::Greater => Cc::A,
        Token::GreaterEqual => Cc::Ae,
        _ => return None,
    };
    let back = |e: &Expr| -> Option<Expr> {
        match e {
            Expr::Literal(Literal::Int(k)) => Some(Expr::Literal(Literal::Int(i64::from((*k as i32) ^ i32::MIN)))),
            _ => None,
        }
    };
    match (flipped(left), flipped(right)) {
        (Some(a), Some(b)) => Some((cc, a.clone(), b.clone())),
        (Some(a), None) => Some((cc, a.clone(), back(right)?)),
        (None, Some(b)) => Some((cc, back(left)?, b.clone())),
        _ => None,
    }
}

/// What a `print` prints: its format, if it starts with one (a string literal), and its values.
fn printed(args: &[PrintArg]) -> (Option<&str>, Vec<Expr>) {
    let template = match args.first() {
        Some(PrintArg::Literal(Literal::String(t))) => Some(t.as_str()),
        _ => None,
    };
    let values = args[usize::from(template.is_some())..]
        .iter()
        .map(|a| match a {
            PrintArg::Literal(l) => Expr::Literal(l.clone()),
            PrintArg::Variable(v) => Expr::Variable(v.clone()),
            PrintArg::Expr(e) => e.clone(),
        })
        .collect();
    (template, values)
}

/// For a printf format (as the program writes it), which of the arguments after it are read as
/// 32-bit ints (`%d`, `%x`, `%c`, a `*` width): those needn't be passed whole. `None` if the
/// format isn't understood (a length like `%ld` or `%lld` makes an int 64 bits on some systems).
fn printf_ints(format: &str) -> Option<Vec<bool>> {
    let text = String::from_utf8_lossy(&common::string_bytes(format)).into_owned();
    let mut ints = Vec::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            continue;
        }
        loop {
            match chars.next()? {
                '%' => break,
                '-' | '+' | ' ' | '#' | '.' | '0'..='9' => {}
                '*' => ints.push(true),
                'd' | 'i' | 'u' | 'x' | 'X' | 'o' | 'c' => {
                    ints.push(true);
                    break;
                }
                's' | 'p' => {
                    ints.push(false);
                    break;
                }
                _ => return None,
            }
        }
    }
    Some(ints)
}

/// The function a call of `name` calls: the runtime's stand-in for it, or its version for ints
/// (`abs`, `min`, `max`), unless the program has its own.
fn callee<'n>(cg: &CodeGen, name: &'n str) -> &'n str {
    callee_of(cg.functions, cg.d.target, name)
}

/// `callee` for a program whose functions are `functions`.
fn callee_of<'n>(functions: &common::Functions, target: crate::backend::Target, name: &'n str) -> &'n str {
    let user = functions.contains_key(name) && !runtime::is_runtime(name);
    match runtime::stand_in(name, target) {
        Some(stand_in) if !user => stand_in,
        _ if runtime::typed_builtin(name) && !user => runtime::typed_builtin_for(name, false),
        _ => name,
    }
}

/// The type `*address` holds: what the pointer in the sum (`p + i`, `i + p`, `p - i`) points
/// to, an int if nothing is known to be one.
fn stored(types: &Types, address: &Expr) -> Ty {
    match address {
        Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => {
            let (lt, rt) = (types.of(left), types.of(right));
            if *op == Token::Plus && rt.is_ptr() && !lt.is_ptr() { rt.pointee() } else { lt.pointee() }
        }
        _ => types.of(address).pointee(),
    }
    .resolved()
}

/// Calls `f` with each expression the statements of `nodes` work out (a call that's a statement
/// is its arguments: its own value isn't used).
fn top_exprs(nodes: &[IRNode], f: &mut dyn FnMut(&Expr)) {
    for_exprs(nodes, &mut |e| f(e));
}

/// `top_exprs` for an `f` that keeps some of what it's given.
fn for_exprs<'n>(nodes: &'n [IRNode], f: &mut dyn FnMut(&'n Expr)) {
    for node in nodes {
        match node {
            IRNode::Assign { value, .. } => f(value),
            IRNode::Print { args, .. } => {
                for arg in args {
                    if let PrintArg::Expr(e) = arg {
                        f(e);
                    }
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    f(cond);
                }
                for_exprs(body, f);
                for_exprs(step, f);
            }
            IRNode::If { cond, then_branch, else_branch } => {
                f(cond);
                for_exprs(then_branch, f);
                for_exprs(else_branch.as_deref().unwrap_or_default(), f);
            }
            IRNode::Call { args, .. } | IRNode::Eval(Expr::Call { args, .. }) => args.iter().for_each(&mut *f),
            IRNode::Return(Some(e)) | IRNode::Eval(e) => f(e),
            IRNode::Store { dst, value } => {
                f(dst);
                f(value);
            }
            IRNode::Function { body, .. } => for_exprs(body, f),
            IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(None) => {}
        }
    }
}

/// The variables that only ever hold strings written in the code (or nothing), and the global
/// arrays of strings that hold only those (their first strings are data: see `frontend::lower`'s
/// `constant_globals`). Such a string is held by no one (its count is below 0): holding it once
/// more or letting it go changes nothing, so neither is done (see `Lower::call`). A variable is
/// one if each value given it is such a string, such a variable or an element of such an array,
/// and nothing else knows where it is (no `&v`; an array's address only reaches its elements); a
/// parameter isn't (its arguments aren't looked at).
pub(super) fn static_texts(nodes: &[IRNode]) -> (HashSet<String>, HashSet<String>, HashSet<String>) {
    let mut arrays: HashSet<String> = HashSet::default();
    fn walk<'n>(nodes: &'n [IRNode], assigned: &mut Vec<(&'n str, &'n Expr)>, stored: &mut Vec<(&'n Expr, &'n Expr)>, vars: &mut HashSet<String>, excluded: &mut HashSet<String>) {
        for node in nodes {
            match node {
                IRNode::Assign { name, value } => {
                    assigned.push((name, value));
                    vars.insert(name.clone());
                }
                IRNode::Store { dst, value } => stored.push((dst, value)),
                IRNode::VarDecl(locals) => {
                    for local in locals {
                        vars.insert(local.name.clone());
                        if !matches!(local.init, None | Some(Literal::Int(0))) || local.data.is_some() {
                            excluded.insert(local.name.clone());
                        }
                    }
                }
                IRNode::Function { name, params, body, .. } => {
                    excluded.extend(params.iter().map(|(p, _)| format!("{name}_{p}{VAR_NAME_EXTENSION}")));
                    walk(body, assigned, stored, vars, excluded);
                }
                IRNode::Loop { body, step, .. } => {
                    walk(body, assigned, stored, vars, excluded);
                    walk(step, assigned, stored, vars, excluded);
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    walk(then_branch, assigned, stored, vars, excluded);
                    walk(else_branch.as_deref().unwrap_or_default(), assigned, stored, vars, excluded);
                }
                _ => {}
            }
        }
    }
    for node in nodes {
        if let IRNode::VarDecl(locals) = node {
            for local in locals {
                if matches!(local.data, Some(crate::frontend::Data::Addresses(_))) {
                    arrays.insert(local.name.clone());
                }
            }
        }
    }
    // what knows where a variable or an array is, other than an array's elements and letting its
    // strings go: it may be written through that
    fn addresses(e: &Expr, out: &mut HashSet<String>) {
        if let Expr::Unary { op: Token::Star, expr } = e
            && let Some(_) = element_of(expr)
        {
            let Expr::Binary { right, .. } = &**expr else { unreachable!() };
            return addresses(right, out);
        }
        if let Expr::Call { name, args } = e
            && name == "__sf_str_release_all"
            && let [at, n] = &args[..]
            && address_of_var(at).is_some()
        {
            return addresses(n, out);
        }
        if let Some(v) = address_of_var(e) {
            out.insert(v.to_string());
            return;
        }
        for c in crate::frontend::optimize::children(e) {
            addresses(c, out);
        }
    }
    // (statements: a store to an element reads its index; letting an array's strings go reads
    // where it is only for that)
    fn scan(nodes: &[IRNode], taken: &mut HashSet<String>) {
        for node in nodes {
            match node {
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) if name == "__sf_str_release_all" && args.len() == 2 && address_of_var(&args[0]).is_some() => addresses(&args[1], taken),
                // (letting an array of strings' values go: each one let go)
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) if name.starts_with(DROP_PREFIX) && args.len() == 1 && address_of_var(&args[0]).is_some() => {}
                IRNode::Store { dst, value } => {
                    let address = match dst {
                        Expr::Unary { op: Token::Star, expr } => &**expr,
                        other => other,
                    };
                    match (element_of(address), address) {
                        (Some(_), Expr::Binary { right, .. }) => addresses(right, taken),
                        _ => addresses(dst, taken),
                    }
                    addresses(value, taken);
                }
                IRNode::Function { body, .. } => scan(body, taken),
                IRNode::Loop { cond, body, step } => {
                    if let Some(cond) = cond {
                        addresses(cond, taken);
                    }
                    scan(body, taken);
                    scan(step, taken);
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    addresses(cond, taken);
                    scan(then_branch, taken);
                    scan(else_branch.as_deref().unwrap_or_default(), taken);
                }
                other => top_exprs(std::slice::from_ref(other), &mut |e| addresses(e, taken)),
            }
        }
    }
    // (most are given another value where they are: left out by the thread that sees it)
    let found = crate::fast::parts(nodes, |part| {
        let (mut assigned, mut stored, mut vars, mut excluded, mut taken) = (Vec::new(), Vec::new(), HashSet::default(), HashSet::default(), HashSet::default());
        walk(part, &mut assigned, &mut stored, &mut vars, &mut excluded);
        scan(part, &mut taken);
        vars.retain(|v| !excluded.contains(v) && !taken.contains(v));
        for (name, value) in &assigned {
            if !may_be_text(value) {
                vars.remove(*name);
                excluded.insert(name.to_string());
            }
        }
        assigned.retain(|(name, _)| !excluded.contains(*name) && !taken.contains(*name));
        (assigned, stored, vars, excluded, taken)
    });
    // (a variable can be more than one function's: a lambda has those it uses of the function around it
    // under their names)
    let out = |v: &str| found.iter().any(|(.., excluded, taken)| excluded.contains(v) || taken.contains(v));
    arrays.retain(|a| !found.iter().any(|(.., taken)| taken.contains(a)));
    let mut vars: HashSet<String> = found.iter().flat_map(|(_, _, vars, ..)| vars).filter(|v| !out(v)).cloned().collect();
    let mut assigned: Vec<(&str, &Expr)> = Vec::new();
    let mut stored: Vec<(&Expr, &Expr)> = Vec::new();
    for (a, s, ..) in &found {
        assigned.extend(a.iter().copied());
        stored.extend(s.iter().copied());
    }
    loop {
        let before = (vars.len(), arrays.len());
        for (name, value) in &assigned {
            if vars.contains(*name) && !static_text(value, &vars, &arrays) {
                vars.remove(*name);
            }
        }
        for (dst, value) in &stored {
            let address = match dst {
                Expr::Unary { op: Token::Star, expr } => &**expr,
                other => other,
            };
            if let Some(array) = element_of(address)
                && arrays.contains(array)
                && !static_text(value, &vars, &arrays)
            {
                arrays.remove(array);
            }
        }
        if (vars.len(), arrays.len()) == before {
            break;
        }
    }
    let nonnull = never_null(nodes, &vars, &arrays);
    (vars, arrays, nonnull)
}

/// The globals of `static_texts`' variables that are never null once the program has started:
/// `GLOBALS_FUNCTION` gives each such a string (and calls none of the program's functions, which
/// could read them first), and each other value given one is such a string, or a variable given
/// one just before in the same statements (`t = __sf_str_retain(NAMES[k]); title = t`). Their
/// text is the string itself (see `__sf_str_text`).
fn never_null(nodes: &[IRNode], vars: &HashSet<String>, arrays: &HashSet<String>) -> HashSet<String> {
    fn given(e: &Expr, fresh: &HashSet<String>, nonnull: &HashSet<String>, arrays: &HashSet<String>) -> bool {
        match e {
            _ if text_literal(e) => true,
            Expr::At { expr, .. } => given(expr, fresh, nonnull, arrays),
            Expr::Variable(v) => fresh.contains(v) || nonnull.contains(v),
            Expr::Call { name, args } if matches!(name.as_str(), "__sf_str_retain" | "__sf_str_retain_mt") && args.len() == 1 => given(&args[0], fresh, nonnull, arrays),
            Expr::Unary { op: Token::Star, expr } => element_of(expr).is_some_and(|a| arrays.contains(a)),
            _ => false,
        }
    }
    let program: HashSet<&str> = nodes
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, .. } if !runtime::is_runtime(name) => Some(name.as_str()),
            _ => None,
        })
        .collect();
    let Some(IRNode::Function { body: start, .. }) = nodes.iter().find(|n| matches!(n, IRNode::Function { name, .. } if name == crate::frontend::GLOBALS_FUNCTION)) else {
        return HashSet::default();
    };
    let mut calls_program = false;
    each_call(start, &mut |called| calls_program |= program.contains(called));
    if calls_program {
        return HashSet::default();
    }
    let globals: HashSet<&str> = nodes
        .iter()
        .filter_map(|n| match n {
            IRNode::VarDecl(locals) => Some(locals.iter().map(|l| l.name.as_str())),
            _ => None,
        })
        .flatten()
        .collect();
    let mut fresh = HashSet::default();
    for node in start {
        if let IRNode::Assign { name, value } = node {
            if given(value, &fresh, &HashSet::default(), arrays) {
                fresh.insert(name.clone());
            } else {
                fresh.remove(name);
            }
        }
    }
    let mut nonnull: HashSet<String> = fresh.into_iter().filter(|g| globals.contains(g.as_str()) && vars.contains(g)).collect();
    // (each value given them elsewhere: in each list of statements, what was given such a string
    // earlier in that list)
    fn check(nodes: &[IRNode], nonnull: &HashSet<String>, arrays: &HashSet<String>, bad: &mut HashSet<String>) {
        let mut fresh = HashSet::default();
        for node in nodes {
            match node {
                IRNode::Assign { name, value } => {
                    let ok = given(value, &fresh, nonnull, arrays);
                    if nonnull.contains(name) && !ok {
                        bad.insert(name.clone());
                    }
                    if ok {
                        fresh.insert(name.clone());
                    } else {
                        fresh.remove(name);
                    }
                }
                IRNode::Loop { body, step, .. } => {
                    fresh.clear();
                    check(body, nonnull, arrays, bad);
                    check(step, nonnull, arrays, bad);
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    fresh.clear();
                    check(then_branch, nonnull, arrays, bad);
                    check(else_branch.as_deref().unwrap_or_default(), nonnull, arrays, bad);
                }
                IRNode::Function { name, body, .. } if name != crate::frontend::GLOBALS_FUNCTION => check(body, nonnull, arrays, bad),
                _ => {}
            }
        }
    }
    loop {
        let mut bad = HashSet::default();
        check(nodes, &nonnull, arrays, &mut bad);
        if bad.is_empty() {
            return nonnull;
        }
        nonnull.retain(|g| !bad.contains(g));
    }
}

/// The variable whose address `e` is (`&v`, or that as another pointer).
fn address_of_var(e: &Expr) -> Option<&str> {
    match e {
        Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
            Expr::Variable(v) => Some(v),
            _ => None,
        },
        Expr::Cast { expr, .. } => address_of_var(expr),
        _ => None,
    }
}

/// The array whose element's address `e` is: `&a + i` (the address as another pointer too).
fn element_of(e: &Expr) -> Option<&str> {
    match e {
        Expr::Binary { left, op: Token::Plus, .. } => address_of_var(left),
        _ => None,
    }
}

/// Whether `e` is a string written in the code, a variable of `vars` or an element of an array of
/// `arrays` (see `static_texts`), or one of those held once more.
fn static_text(e: &Expr, vars: &HashSet<String>, arrays: &HashSet<String>) -> bool {
    match e {
        _ if text_literal(e) => true,
        Expr::At { expr, .. } => static_text(expr, vars, arrays),
        Expr::Variable(v) => vars.contains(v),
        Expr::Call { name, args } if matches!(name.as_str(), "__sf_str_retain" | "__sf_str_retain_mt") && args.len() == 1 => static_text(&args[0], vars, arrays),
        Expr::Unary { op: Token::Star, expr } => element_of(expr).is_some_and(|a| arrays.contains(a)),
        _ => false,
    }
}

/// Whether `e` is such a string if every variable and array is one of those.
fn may_be_text(e: &Expr) -> bool {
    match e {
        _ if text_literal(e) => true,
        Expr::At { expr, .. } => may_be_text(expr),
        Expr::Variable(_) => true,
        Expr::Call { name, args } if matches!(name.as_str(), "__sf_str_retain" | "__sf_str_retain_mt") && args.len() == 1 => may_be_text(&args[0]),
        Expr::Unary { op: Token::Star, expr } => element_of(expr).is_some(),
        _ => false,
    }
}

/// Whether `e` is a string written in the code: the address of its text after its header in the
/// program's data, `(u8*)&__sf_textN + 24`, or a short string's value, read from `__sf_shortN`
/// (see `frontend::lower`'s `string_literal`).
fn text_literal(e: &Expr) -> bool {
    match e {
        Expr::At { expr, .. } => text_literal(expr),
        // (a short string written in the code: held by no one either, and never 0)
        Expr::Variable(v) => v.starts_with("__sf_short"),
        Expr::Binary { left, op: Token::Plus, right } => {
            let start = match &**left {
                Expr::Cast { expr, .. } => &**expr,
                other => other,
            };
            matches!(start, Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(v) if v.starts_with("__sf_text")))
                && matches!(**right, Expr::Literal(Literal::Int(24)))
        }
        _ => false,
    }
}

/// The variables of `body` whose address is only ever used to reach their elements (`&a + i`,
/// read or written right there, or by a function it's handed to that doesn't keep it: see
/// `unkept_params`): nothing else knows where they are, so no pointer points into them once the
/// statement that names them is done. (`&a` passed to a function that may keep it, kept in a
/// variable or worked out any other way isn't.)
fn unshared(body: &[IRNode], unkept: &HashMap<String, Vec<u8>>) -> HashSet<String> {
    // (whether argument `i` of a call of `name` is a parameter the function doesn't keep; a
    // statement's call: nor one it only returns)
    let handed = |name: &str, i: usize, statement: bool| -> bool {
        let keeps = match name {
            ZERO if i == 0 => 1,
            COPY if i == 0 => 1,
            COPY if i == 1 => 0,
            _ => unkept.get(name).and_then(|k| k.get(i)).copied().unwrap_or(2),
        };
        keeps == 0 || (keeps == 1 && statement)
    };
    // (an element's address: `&a`, or one with an int added or taken away, or as another pointer)
    fn element<'e>(e: &'e Expr) -> Option<&'e str> {
        match e {
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                Expr::Variable(name) => Some(name),
                // (`&a[i]`: `&*(&a + i)`)
                Expr::Unary { op: Token::Star, expr: address } => element(address),
                _ => None,
            },
            Expr::Binary { left, op: Token::Plus | Token::Minus, right } if element(right).is_none() => element(left),
            Expr::Binary { left, op: Token::Plus, right } => element(right).filter(|_| element(left).is_none()),
            Expr::Cast { expr, ty: Type::Pointer(_) } => element(expr),
            _ => None,
        }
    }
    // (the ints added to such an address are looked at as any other expression)
    fn offsets<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
        match e {
            Expr::Binary { left, right, .. } => {
                if element(left).is_some() {
                    offsets(left, out);
                    out.push(right);
                } else {
                    out.push(left);
                    offsets(right, out);
                }
            }
            Expr::Cast { expr, .. } => offsets(expr, out),
            Expr::Unary { op: Token::Ampersand, expr } => {
                if let Expr::Unary { op: Token::Star, expr: address } = &**expr {
                    offsets(address, out);
                }
            }
            _ => {}
        }
    }
    // (an element read or written right there)
    fn reached(address: &Expr, used: &mut HashSet<String>, shared: &mut HashSet<String>, handed: &dyn Fn(&str, usize, bool) -> bool) -> bool {
        let Some(name) = element(address) else { return false };
        used.insert(name.to_string());
        let mut parts = Vec::new();
        offsets(address, &mut parts);
        for part in parts {
            expr(part, used, shared, handed);
        }
        true
    }
    fn expr(e: &Expr, used: &mut HashSet<String>, shared: &mut HashSet<String>, handed: &dyn Fn(&str, usize, bool) -> bool) {
        // (`&*p`, as `&a[i]` is: the address itself, kept or handed on, not an element read
        // there)
        if let Expr::Unary { op: Token::Ampersand, expr: inner } = e
            && let Expr::Unary { op: Token::Star, expr: address } = &**inner
        {
            expr(address, used, shared, handed);
            return;
        }
        if let Expr::Unary { op: Token::Star, expr: address } = e
            && reached(address, used, shared, handed)
        {
            return;
        }
        if let Expr::Unary { op: Token::Ampersand, expr: inner } = e
            && let Expr::Variable(name) = &**inner
        {
            shared.insert(name.clone());
        }
        if let Expr::Call { name, args } = e {
            call(name, args, false, used, shared, handed);
            return;
        }
        for inner in children(e) {
            expr(inner, used, shared, handed);
        }
    }
    // (an address handed to a parameter that isn't kept is reached through there)
    fn call(name: &str, args: &[Expr], statement: bool, used: &mut HashSet<String>, shared: &mut HashSet<String>, handed: &dyn Fn(&str, usize, bool) -> bool) {
        for (i, arg) in args.iter().enumerate() {
            if !(handed(name, i, statement) && reached(arg, used, shared, handed)) {
                expr(arg, used, shared, handed);
            }
        }
    }
    // (a store's destination is `*p`, or the address `p` itself)
    fn nodes(list: &[IRNode], used: &mut HashSet<String>, shared: &mut HashSet<String>, handed: &dyn Fn(&str, usize, bool) -> bool) {
        for node in list {
            match node {
                IRNode::Store { dst, value } => {
                    let address = match dst {
                        Expr::Unary { op: Token::Star, expr } => &**expr,
                        _ => dst,
                    };
                    if !reached(address, used, shared, handed) {
                        expr(address, used, shared, handed);
                    }
                    expr(value, used, shared, handed);
                }
                IRNode::Loop { cond, body, step } => {
                    if let Some(cond) = cond {
                        expr(cond, used, shared, handed);
                    }
                    nodes(body, used, shared, handed);
                    nodes(step, used, shared, handed);
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    expr(cond, used, shared, handed);
                    nodes(then_branch, used, shared, handed);
                    nodes(else_branch.as_deref().unwrap_or_default(), used, shared, handed);
                }
                // (a call as a statement, its result unused: clearing a new array, copying a
                // struct, or a function that doesn't keep what it's handed)
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) => call(name, args, true, used, shared, handed),
                other => top_exprs(std::slice::from_ref(other), &mut |e| expr(e, used, shared, handed)),
            }
        }
    }
    let (mut used, mut shared) = (HashSet::default(), HashSet::default());
    nodes(body, &mut used, &mut shared, &handed);
    &used - &shared
}

/// How each of the program's functions keeps each of its parameters: 0 if it's a pointer the
/// function only reads or writes through (`*(p + i)`, `p[i]`, a check that it isn't null) or hands
/// on to a parameter that isn't kept either, and never gives a value, takes the address of or
/// compares; 1 if it also returns it (as C's `memcpy` does: a call as a statement keeps nothing
/// then); 2 if it may keep it. Worked out for all the functions at once, each assumed to keep
/// nothing until what it does says otherwise (so a function handing a pointer to itself doesn't
/// keep it for that). See `unshared`.
pub(super) fn unkept_params(nodes: &[IRNode]) -> HashMap<String, Vec<u8>> {
    let functions: Vec<(&String, Vec<String>, &[IRNode])> = nodes
        .iter()
        .filter_map(|node| match node {
            IRNode::Function { name, params, body, .. } => Some((name, params.iter().map(|(p, _)| format!("{name}_{p}{VAR_NAME_EXTENSION}")).collect(), &body[..])),
            _ => None,
        })
        .collect();
    let mut keeps: HashMap<String, Vec<u8>> = nodes
        .iter()
        .filter_map(|node| match node {
            IRNode::Function { name, params, .. } => Some((name.clone(), params.iter().map(|(_, ty)| if matches!(ty, Type::Pointer(_)) { 0 } else { 2 }).collect())),
            _ => None,
        })
        .collect();
    loop {
        // (each round from what the last one found: it only ever grows, to the same end in any order)
        let more = crate::fast::parts(&functions, |part| {
            let mut more: Vec<(&String, usize, u8)> = Vec::new();
            for (name, params, body) in part {
                for (i, p) in params.iter().enumerate() {
                    if keeps[*name][i] == 2 {
                        continue;
                    }
                    let found = Keeping { p, keeps: &keeps }.nodes(body);
                    if found > keeps[*name][i] {
                        more.push((name, i, found));
                    }
                }
            }
            more
        });
        let more: Vec<(&String, usize, u8)> = more.into_iter().flatten().collect();
        if more.is_empty() {
            return keeps;
        }
        for (name, i, found) in more {
            keeps.get_mut(name).unwrap()[i] = found;
        }
    }
}

/// How a function's code keeps its parameter `p` (see `unkept_params`).
struct Keeping<'k> {
    p: &'k str,
    keeps: &'k HashMap<String, Vec<u8>>,
}

impl Keeping<'_> {
    /// Whether `e` is `p`, or an address in what it points to (`p + i`, as another pointer,
    /// checked not to be null).
    fn on(&self, e: &Expr) -> bool {
        match e {
            Expr::Variable(v) => v == self.p,
            Expr::Unary { op: Token::Ampersand, expr } => matches!(&**expr, Expr::Unary { op: Token::Star, expr: address } if self.on(address)),
            Expr::Cast { expr, .. } | Expr::At { expr, .. } => self.on(expr),
            Expr::Binary { left, op: Token::Plus | Token::Minus, .. } if self.on(left) => true,
            Expr::Binary { op: Token::Plus, right, .. } => self.on(right),
            Expr::Call { name, args } if name == NONNULL => args.first().is_some_and(|x| self.on(x)),
            _ => false,
        }
    }

    /// Such an address, with what's added to it looked at as any other expression.
    fn address(&self, e: &Expr) -> u8 {
        match e {
            Expr::Variable(_) => 0,
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                Expr::Unary { op: Token::Star, expr: address } => self.address(address),
                _ => 2,
            },
            Expr::Cast { expr, .. } | Expr::At { expr, .. } => self.address(expr),
            Expr::Binary { left, right, .. } if self.on(left) => self.address(left).max(self.expr(right)),
            Expr::Binary { left, right, .. } => self.expr(left).max(self.address(right)),
            Expr::Call { args, .. } => self.address(&args[0]).max(args[1..].iter().map(|a| self.expr(a)).max().unwrap_or(0)),
            _ => 2,
        }
    }

    fn expr(&self, e: &Expr) -> u8 {
        match e {
            Expr::Variable(v) if v == self.p => 2,
            Expr::Unary { op: Token::Star, expr } if self.on(expr) => self.address(expr),
            Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(v) if v == self.p) => 2,
            // (`&*p`: the pointer itself, as a value)
            Expr::Unary { op: Token::Ampersand, expr } if self.on(e) => {
                let Expr::Unary { expr: address, .. } = &**expr else { unreachable!() };
                self.address(address).max(2)
            }
            Expr::Call { name, args } => self.call(name, args, false),
            _ => children(e).into_iter().map(|c| self.expr(c)).max().unwrap_or(0),
        }
    }

    /// A call: `p` handed to a parameter that keeps it as much as it says (a statement's call
    /// keeps nothing it only returns).
    fn call(&self, name: &str, args: &[Expr], statement: bool) -> u8 {
        args.iter()
            .enumerate()
            .map(|(i, arg)| {
                if !self.on(arg) {
                    return self.expr(arg);
                }
                let keeps = match name {
                    NONNULL if i == 0 => 1,
                    ZERO if i == 0 => 1,
                    COPY if i == 0 => 1,
                    COPY if i == 1 => 0,
                    _ => self.keeps.get(name).and_then(|k| k.get(i)).copied().unwrap_or(2),
                };
                let keeps = match keeps {
                    1 if statement => 0,
                    1 => 2,
                    k => k,
                };
                keeps.max(self.address(arg))
            })
            .max()
            .unwrap_or(0)
    }

    fn nodes(&self, nodes: &[IRNode]) -> u8 {
        nodes
            .iter()
            .map(|node| match node {
                IRNode::Assign { name, value } => if name == self.p { 2 } else { self.expr(value) },
                IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, value } if self.on(expr) => self.address(expr).max(self.expr(value)),
                IRNode::Store { dst, value } => self.expr(dst).max(self.expr(value)),
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) => self.call(name, args, true),
                IRNode::Return(Some(e)) if self.on(e) => self.address(e).max(1),
                IRNode::Loop { cond, body, step } => cond.as_ref().map_or(0, |c| self.expr(c)).max(self.nodes(body)).max(self.nodes(step)),
                IRNode::If { cond, then_branch, else_branch } => self.expr(cond).max(self.nodes(then_branch)).max(self.nodes(else_branch.as_deref().unwrap_or_default())),
                IRNode::Function { .. } => 0,
                other => {
                    let mut most = 0;
                    top_exprs(std::slice::from_ref(other), &mut |e| most = most.max(self.expr(e)));
                    most
                }
            })
            .max()
            .unwrap_or(0)
    }
}

/// The variables of `body` whose address is taken (`&x`): they live in memory.
fn pointed(body: &[IRNode]) -> HashSet<String> {
    fn expr(e: &Expr, out: &mut HashSet<String>) {
        if let Expr::Unary { op: Token::Ampersand, expr } = e
            && let Expr::Variable(name) = &**expr
        {
            out.insert(name.clone());
        }
        for inner in children(e) {
            expr(inner, out);
        }
    }
    let mut out = HashSet::default();
    top_exprs(body, &mut |e| expr(e, &mut out));
    out
}

/// The functions of the program whose result some call reads (a call that's a statement
/// doesn't): by the name written and by the function that's called for it.
pub(super) fn results_read(cg: &CodeGen, nodes: &[IRNode]) -> HashSet<String> {
    fn expr<'n>(e: &'n Expr, out: &mut HashSet<&'n str>) {
        if let Expr::Call { name, .. } = e {
            out.insert(name);
        }
        for inner in children(e) {
            expr(inner, out);
        }
    }
    let found = crate::fast::parts(nodes, |part| {
        let mut out = HashSet::default();
        for_exprs(part, &mut |e| expr(e, &mut out));
        out
    });
    let mut called: HashSet<&str> = HashSet::default();
    found.into_iter().for_each(|part| called.extend(part));
    called.into_iter().flat_map(|name| [name.to_string(), callee(cg, name).to_string()]).collect()
}

/// Calls `f` with the name of each function `nodes` call, once per call.
fn each_call(nodes: &[IRNode], f: &mut dyn FnMut(&str)) {
    fn expr(e: &Expr, f: &mut dyn FnMut(&str)) {
        if let Expr::Call { name, .. } = e {
            f(name);
        }
        for inner in children(e) {
            expr(inner, f);
        }
    }
    // (the calls that are statements: `top_exprs` gives only their arguments)
    each_statement_call(nodes, &mut |name, _| f(name));
    top_exprs(nodes, &mut |e| expr(e, f));
}

/// Calls `f` with the name and arguments of each call in `nodes` that is a statement.
fn each_statement_call(nodes: &[IRNode], f: &mut dyn FnMut(&str, &[Expr])) {
    for node in nodes {
        match node {
            IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) => f(name, args),
            IRNode::Loop { body, step, .. } => {
                each_statement_call(body, f);
                each_statement_call(step, f);
            }
            IRNode::If { then_branch, else_branch, .. } => {
                each_statement_call(then_branch, f);
                each_statement_call(else_branch.as_deref().unwrap_or_default(), f);
            }
            IRNode::Function { body, .. } => each_statement_call(body, f),
            _ => {}
        }
    }
}

/// Whether working out `e` can't be seen: it calls nothing, reads no memory that could be
/// missing (no `*p`, no field, no element), and doesn't divide (which can fail). Leaving it
/// out changes nothing.
fn harmless(e: &Expr) -> bool {
    match e {
        Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => true,
        // (a number divided by one that's never 0 or -1)
        Expr::Binary { left, op: Token::IntDiv | Token::Slash | Token::Percent, right } => {
            CodeGen::constant(right).is_some_and(|d| d != 0 && d != -1) && harmless(left)
        }
        // (an address worked out, not read: `&a[0]`)
        Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Unary { op: Token::Star, .. }) => {
            let Expr::Unary { expr, .. } = &**expr else { unreachable!() };
            harmless(expr)
        }
        // (an index that's always in range)
        Expr::Call { name, args } if name == INDEX => match &args[..] {
            [index, len, _] => CodeGen::constant(index).zip(CodeGen::constant(len)).is_some_and(|(i, n)| 0 <= i && i < n),
            _ => false,
        },
        Expr::Binary { left, right, .. } => harmless(left) && harmless(right),
        Expr::Unary { op: Token::Star, .. } => false,
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => harmless(expr),
        _ => false,
    }
}

/// How much there is in `nodes`: its statements and the parts of their expressions (but for
/// the arguments `unused(function, i)` says are never worked out: see `Lower::inline`).
fn size(nodes: &[IRNode], unused: &dyn Fn(&str, usize) -> bool) -> usize {
    fn expr(e: &Expr, unused: &dyn Fn(&str, usize) -> bool) -> usize {
        if let Expr::Call { name, args } = e {
            let kept = args.iter().enumerate().filter(|(i, arg)| !(unused(name, *i) && harmless(arg)));
            return 1 + kept.map(|(_, arg)| expr(arg, unused)).sum::<usize>();
        }
        1 + children(e).into_iter().map(|c| expr(c, unused)).sum::<usize>()
    }
    let mut parts = 0;
    top_exprs(nodes, &mut |e| parts += expr(e, unused));
    // (a call that is a statement: `top_exprs` gives its arguments one by one)
    let mut skipped = 0;
    each_statement_call(nodes, &mut |name, args| {
        skipped += args.iter().enumerate().filter(|(i, arg)| unused(name, *i) && harmless(arg)).map(|(_, arg)| expr(arg, unused)).sum::<usize>();
    });
    parts -= skipped.min(parts);
    fn statements(nodes: &[IRNode]) -> usize {
        nodes
            .iter()
            .map(|node| match node {
                IRNode::Loop { body, step, .. } => 1 + statements(body) + statements(step),
                IRNode::If { then_branch, else_branch, .. } => 1 + statements(then_branch) + statements(else_branch.as_deref().unwrap_or_default()),
                _ => 1,
            })
            .sum()
    }
    parts + statements(nodes)
}

/// A function this small is put in place of its calls: it takes about what a call does
/// (measured: the tests' programs and Snake are smallest, all together, around here).
const SMALL: usize = 20;
/// What a call takes (in `size`'s units), with its arguments put in place and the function's way
/// in and out: a function called `k` times is shorter put in place of its calls if `k` copies of
/// it take no more than it and `k` calls. How much is weighed this way, at `-Os`, is
/// `CodeGen::inline_call`: the program is made with each of `CALLS` and the shortest kept (see
/// `ir_translator`), since `size` counts the program as written, not the instructions made of it.
pub const CALLS: [usize; 4] = [6, 12, 24, 48];

/// A call in a loop, where the time goes, is replaced by a function up to this size: the call
/// itself, and saving registers for it, would take longer than the code, and the function's
/// code where it's called is made for the values it's given there (measured: Blocks' `fits`, 82,
/// in its loops, as C compilers do at `-O3`; and a set's or map's look for a key, `add` and
/// `place` with their keys' hash and comparison, up to 169 for a triple's, as C's look in a
/// table is put where it's used: Keys 13% faster than with 100).
const HOT: usize = 180;

/// As `HOT`, for a first stage of Surf's math (see `runtime::first_stage`): measured, tan's and
/// atan's are faster in the loop.
const FIRST_STAGE: usize = 500;

/// At `-Os`, the biggest function called from one place put in place of its call: the program is
/// made with each (and each of `CALLS`) and the shortest kept (measured: Matrix is shortest with
/// everything in place, Sorts with nothing bigger than 200 in place).
pub const ONCE_LIMITS: [usize; 2] = [usize::MAX, 200];

/// The biggest function called from one place that `-O3` puts in place of its call (measured:
/// Blocks' `rate` and `land`, 248, stay functions, and what they call is put in them).
const ONCE: usize = 200;

/// As `ONCE`, for a function that takes roots in a loop in a loop.
const ROOTED: usize = 600;

/// Whether a loop in a loop of `nodes` takes a root.
fn nested_roots(nodes: &[IRNode], depth: usize) -> bool {
    nodes.iter().any(|node| {
        let IRNode::Loop { body, .. } = node else { return false };
        let mut root = false;
        top_exprs(body, &mut |e| root |= calls_sqrt(e));
        root && (depth > 0 || nested_roots(body, depth + 1))
    })
}

/// How many virtual registers a function may have before no more code is put in place of its
/// calls or loops made once for each round: what's worked out about registers takes time and
/// room that grows with the square of their number.
const BUDGET: usize = 6000;

/// The bound above which a loop's choice between elements (`a[j] < a[k]`, see `coin_flips`) is
/// taken to go either way as by chance: where there are fewer, the same data sorted over and
/// over has choices the processor learns, which a jump it guesses right makes faster than no
/// jump.
const UNFORESEEN: i64 = 256;

/// The size (see `size`) above which a function is made the first way.
const LARGE: usize = 20000;

/// The functions whose code is put in place of their calls (in functions made this way): those
/// called from one place only and the small ones in place of every call (`true`), and the ones a
/// little bigger in place of calls in a loop (`false`). None calls itself. A function all of
/// whose calls are replaced isn't made at all (see `super::generate`). Second, at `-Os`: a small
/// function that calls nothing, put in place of its calls in a function that calls nothing else
/// (which then calls nothing: no registers saved for the calls, no arguments moved), by (the
/// function it's put in, the function).
#[allow(clippy::type_complexity)]
pub(super) fn inlined<'n>(cg: &CodeGen, nodes: &'n [IRNode]) -> (HashMap<String, (&'n IRNode, bool)>, HashMap<(String, String), &'n IRNode>) {
    let (functions, target) = (cg.functions, cg.d.target);
    let found = crate::fast::parts(nodes, |part| {
        let mut callers: HashMap<String, Vec<&str>> = HashMap::default();
        for node in part {
            // (a big number's digit-run function is written by hand: it calls none of what its Surf
            // body says, which isn't made)
            if let IRNode::Function { name, body, .. } = node
                && !common::is_limb(name)
            {
                each_call(body, &mut |called| {
                    let called = callee_of(functions, target, called);
                    match callers.get_mut(called) {
                        Some(found) => found.push(name),
                        None => drop(callers.insert(called.to_string(), vec![name])),
                    }
                });
            }
        }
        callers
    });
    let mut callers: HashMap<String, Vec<&str>> = HashMap::default();
    for (name, more) in found.into_iter().flatten() {
        callers.entry(name).or_default().extend(more);
    }
    let program_callers = &callers;
    // (the math functions made for both kinds of CPU: see `by_cpu`)
    let choices: HashSet<&str> = nodes.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { name.strip_suffix(runtime::ANY) } else { None }).collect();
    let inline = cg.parts(nodes, |cg, part| {
        let unused = |name: &str, i: usize| cg.unused_params.get(callee(cg, name)).is_some_and(|u| u.get(i) == Some(&true));
        let inline = part.iter().filter_map(|node| {
            let IRNode::Function { name, body, .. } = node else { return None };
            let callers = callers.get(name)?;
            // (a choice between two, and either of them, is called: it gives the same for the same
            // values, which a loop sees by its name)
            if choices.contains(runtime::made_from(name)) && (!runtime::fused(name) || !callers.iter().all(|c| runtime::fused(c))) {
                return None;
            }
            if name == "main" || !cg.lir.contains(name) || callers.iter().any(|c| *c == name) {
                return None;
            }
            // (an exact product's error, `math.sf`'s, goes in place of every call: it's what the
            // quick ways are made of)
            if matches!(name.as_str(), "__sf_prod_error" | "__sf_muladd" | "__sf_nmuladd") && cg.opt != Opt::Os {
                return Some((name.clone(), (node, true)));
            }
            let size = size(body, &unused);
            // (a function of the runtime named `..._slow` is the path another rarely takes: it
            // stays a function, so the other, a quick test and a call, is small enough to be put in
            // place of its calls, as `__sf_str_release`'s for a string in a block)
            // (but for the shortest code, a method of the libraries' called from one place in them
            // is put there: a set's or map's `put_slow`, in its `add` or `place`, is apart only for
            // the faster code, see `HOT`)
            let method = |f: &str| crate::frontend::structs::method_parts(f).is_some_and(|(owner, _)| crate::frontend::preprocess::library_struct(owner.split('<').next().unwrap_or(&owner)));
            let lone = cg.opt == Opt::Os && callers.len() == 1 && method(name) && method(callers[0]);
            if crate::frontend::runtime::is_runtime(name) && name.ends_with("_slow") && !lone {
                return None;
            }
            // (nor is one of the runtime's that seldom run, bigger than a call, but in another
            // such that calls it only: see `runtime::cold`)
            if cg.cold(name) && size > SMALL && !(callers.len() == 1 && cg.cold(callers[0])) {
                return None;
            }
            // (and for the shorter code, the other stays a function too: its test and call, in
            // place of each call of it, take more than the call; and so does any of the
            // runtime's that calls another, `__sf_u32_rem`'s `__sf_u32_div`: the call is made
            // where it's put, with more around it; but see `lone`)
            // (a list's index checked is a comparison and a jump in place, the call aside)
            if name == crate::frontend::list_loops::INDEX_OF {
                return Some((name.clone(), (node, true)));
            }
            if cg.opt == Opt::Os && crate::frontend::runtime::is_runtime(name) && !lone {
                let mut calls = false;
                each_call(body, &mut |called| calls |= !matches!(called, INDEX | NONNULL | ZERO | COPY));
                if calls {
                    return None;
                }
            }
            // (for the faster code, a function of Surf's runtime or libraries called only at the
            // end of another's path, `return f(...)`, stays a function, jumped to: the other's
            // quicker paths save no registers for it, as `__sf_str_appended`'s for its slow path)
            if cg.opt != Opt::Os
                && let [caller] = &callers[..]
                && (crate::frontend::runtime::is_runtime(name) || crate::frontend::preprocess::library_code(name))
                && nodes.iter().any(|n| matches!(n, IRNode::Function { name: c, body, .. } if c == caller && returns_call(cg, body, name)))
            {
                return None;
            }
            // (a function of Surf's libraries called from the program's own code is called, as a
            // C program calls its library's, unless it's no bigger than a call; their methods,
            // the operators' wrappers, are put in place of their calls as any function is, but
            // for the shortest code)
            let program_calls = callers.iter().any(|c| !crate::frontend::preprocess::library_code(c));
            let library = crate::frontend::preprocess::library_function(name) || (cg.opt == Opt::Os && crate::frontend::preprocess::library_code(name));
            if size > SMALL && program_calls && library {
                return None;
            }
            // (and for the shortest code, nor is the runtime's, as a C program's calls of its own
            // library are calls: formatting a string, freeing what's kept for reuse)
            let own_calls = callers.iter().any(|c| !crate::frontend::preprocess::library_code(c) && !crate::frontend::runtime::is_runtime(c));
            if cg.opt == Opt::Os && size > SMALL && own_calls && crate::frontend::runtime::is_runtime(name) {
                return None;
            }
            // (at -O3, a big function called once stays a function: its caller's code would grow
            // past `BUDGET`, and what's in place of calls in it gets its own)
            // (at -Os, one bigger than `CodeGen::once_limit` stays a function too: in a function
            // grown too big, values are kept in the frame for want of registers)
            // (a function of Surf's libraries bigger than `HOT` is put in place of its one call only
            // in another of their functions: not in a method, whose code is put in the program's in
            // place of its calls, as a C program calls its library's functions)
            let library = crate::frontend::preprocess::library_code(name) && size > HOT && !crate::frontend::preprocess::library_function(callers[0]);
            // (nor, for the shortest code, in a method of theirs the program calls, which may be put
            // in the program's code in place of its calls: `__coerce__`'s `big_from_i64`)
            let wrapped = cg.opt == Opt::Os
                && size > SMALL
                && crate::frontend::preprocess::library_code(name)
                && crate::frontend::preprocess::library_code(callers[0])
                && !crate::frontend::preprocess::library_function(callers[0])
                && program_callers.get(callers[0]).is_some_and(|c| c.iter().any(|c| !crate::frontend::preprocess::library_code(c)));
            // (a loop in a loop on doubles, with roots, is written out round by round, see
            // `Lower::roots`: it uses every vector register, which a call would save first)
            let rooted = cg.opt != Opt::Os && size <= ROOTED && nested_roots(body, 0);
            let once = callers.len() == 1 && cg.lir.contains(callers[0]) && ((cg.opt == Opt::Os && size <= cg.once_limit) || size <= ONCE || rooted) && !library && !wrapped;
            // (for the shorter code, no bigger function in place of calls in loops)
            // (for the shorter code: where the function's code, once for each of its `k` calls,
            // takes no more than the function and its calls do)
            if cg.opt == Opt::Os {
                let k = callers.len();
                let shorter = once || (k > 1 && (k - 1) * size <= k * cg.inline_call);
                return shorter.then(|| (name.clone(), (node, true)));
            }
            // (a first stage of Surf's math goes in place of a call in a loop up to a bigger size: saving
            // registers for the call would take a good part of its time; what's behind it doesn't)
            if crate::frontend::runtime::math(name) && size > SMALL && !once {
                return (crate::frontend::runtime::first_stage(name) && size <= FIRST_STAGE).then(|| (name.clone(), (node, false)));
            }
            (once || size <= HOT).then(|| (name.clone(), (node, once || size <= SMALL)))
        });
        inline.collect::<Vec<_>>()
    });
    let inline: HashMap<String, (&'n IRNode, bool)> = inline.into_iter().flatten().collect();
    let mut leaves = HashMap::default();
    if cg.opt == Opt::Os {
        let unused = |name: &str, i: usize| cg.unused_params.get(callee(cg, name)).is_some_and(|u| u.get(i) == Some(&true));
        // (each function's calls, but those made in place: an index checked, a pointer, ...)
        let mut calls: HashMap<&str, HashSet<String>> = HashMap::default();
        for node in nodes {
            if let IRNode::Function { name, body, .. } = node {
                let mut made = HashSet::default();
                each_call(body, &mut |called| {
                    if !matches!(called, INDEX | NONNULL | ZERO | COPY) {
                        made.insert(callee(cg, called).to_string());
                    }
                });
                calls.insert(name, made);
            }
        }
        // (the functions that call one other and no more, by that one)
        let mut only: HashMap<&str, Vec<&str>> = HashMap::default();
        for (caller, made) in &calls {
            if made.len() == 1 && cg.lir.contains(*caller) {
                made.iter().for_each(|called| only.entry(called).or_default().push(caller));
            }
        }
        for node in nodes {
            let IRNode::Function { name, body, .. } = node else { continue };
            if !only.contains_key(name.as_str()) {
                continue;
            }
            if name == "main" || !cg.lir.contains(name) || inline.contains_key(name) || !calls[name.as_str()].is_empty() || size(body, &unused) > 48 {
                continue;
            }
            for caller in &only[name.as_str()] {
                leaves.insert((caller.to_string(), name.clone()), node);
            }
        }
    }
    (inline, leaves)
}

/// The functions that call themselves: a call in one is made again and again, as in a loop.
pub(super) fn recursive(nodes: &[IRNode]) -> HashSet<String> {
    let found = crate::fast::parts(nodes, |part| {
        let mut found = Vec::new();
        for node in part {
            if let IRNode::Function { name, body, .. } = node {
                let mut itself = false;
                each_call(body, &mut |called| itself |= called == name);
                if itself {
                    found.push(name.clone());
                }
            }
        }
        found
    });
    found.into_iter().flatten().collect()
}

/// Whether `nodes` return what a call of `name` gives: `return name(...)`.
fn returns_call(cg: &CodeGen, nodes: &[IRNode], name: &str) -> bool {
    nodes.iter().any(|node| match node {
        IRNode::Return(Some(Expr::Call { name: called, .. })) => callee(cg, called) == name,
        IRNode::If { then_branch, else_branch, .. } => returns_call(cg, then_branch, name) || returns_call(cg, else_branch.as_deref().unwrap_or_default(), name),
        IRNode::Loop { body, .. } => returns_call(cg, body, name),
        _ => false,
    })
}

/// For each of the program's functions, which of its parameters its code never uses.
pub(super) fn unused_params(nodes: &[IRNode]) -> HashMap<String, Vec<bool>> {
    let found = crate::fast::parts(nodes, |part| {
        let unused = part.iter().filter_map(|node| {
            let IRNode::Function { name, params, body, .. } = node else { return None };
            let unused = params.iter().map(|(p, _)| !common::mentions(body, &format!("{name}_{p}{VAR_NAME_EXTENSION}"))).collect();
            Some((name.clone(), unused))
        });
        unused.collect::<Vec<_>>()
    });
    found.into_iter().flatten().collect()
}

/// Whether `nodes` give variable `name` a value somewhere (an assignment, or its declaration).
fn assigns(nodes: &[IRNode], name: &str) -> bool {
    nodes.iter().any(|node| match node {
        IRNode::Assign { name: assigned, .. } => assigned == name,
        IRNode::VarDecl(locals) => locals.iter().any(|l| l.name == name),
        IRNode::Loop { body, step, .. } => assigns(body, name) || assigns(step, name),
        IRNode::If { then_branch, else_branch, .. } => assigns(then_branch, name) || assigns(else_branch.as_deref().unwrap_or_default(), name),
        _ => false,
    })
}

/// Where a variable lives.
#[derive(Clone)]
enum Place {
    Reg(V),
    Slot(usize),
    Global(String),
}

/// Whether address `e` is a call that gives a 64-bit number (see `wide_result`).
fn wide_name(e: &Expr) -> bool {
    match e {
        Expr::Cast { expr, ty: Type::Pointer(_) } => wide_name(expr),
        Expr::Call { name, .. } => matches!(name.strip_prefix("__sf_wide_"), Some("add" | "sub" | "mul" | "and" | "or" | "xor" | "set" | "from_int" | "from_pointer" | "from_u32" | "neg" | "not" | "shl" | "shr" | "div")),
        _ => false,
    }
}

/// Whether a call of `name` never comes back: the runtime's way out for a list's index that's out
/// of range, and C's `exit` (not a function of the program's by that name).
fn never_returns(cg: &CodeGen, name: &str) -> bool {
    name == "__sf_list_outside_slow" || (name == "exit" && !cg.functions.contains_key(name))
}

/// Address `e` without the pointer casts around it.
fn uncast(e: &Expr) -> &Expr {
    match e {
        Expr::Cast { expr, ty: Type::Pointer(_) } => uncast(expr),
        _ => e,
    }
}

/// Whether `lower` says that address `e` is a 64-bit number's (its `wide_from`).
fn wide_marked(e: &Expr) -> bool {
    matches!(e, Expr::Cast { ty: Type::Pointer(to), .. } if **to == Type::Float)
}

/// How many of the runtime's function `name`'s first arguments are 64-bit numbers' addresses it
/// only reads the numbers from.
fn wide_reads(name: &str) -> usize {
    match name {
        "__sf_wide_text" | "__sf_wide_float" | "__sf_wide_abs" | "__sf_wide_pow" => 1,
        "__sf_wide_min" | "__sf_wide_max" | "__sf_wide_cmp" => 2,
        // (its second is; its first is no number's address)
        "__sf_fmt_wide" => 2,
        _ => 0,
    }
}

/// The variable whose address `e` is.
fn wide_variable(e: &Expr) -> Option<&String> {
    match e {
        Expr::Cast { expr, ty: Type::Pointer(_) } => wide_variable(expr),
        Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
            Expr::Variable(name) => Some(name),
            _ => None,
        },
        _ => None,
    }
}

/// The address of the 64-bit number whose low half `e` is, as an int (`lower`'s `converted`).
fn low_half(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::Unary { op: Token::Star, expr } => match &**expr {
            Expr::Cast { expr, ty: Type::Pointer(to) } if **to == Type::Int => Some(expr),
            _ => None,
        },
        _ => None,
    }
}

/// The variables of `body` that are only used as whole 64-bit numbers, by what's made here
/// (`Lower::wide_result` and the like): none of them needs a place in memory. (An array of 8 bytes
/// used only so might be one as well, and may as well be in a register.)
fn wide_locals(body: &[IRNode]) -> HashSet<String> {
    // (one also given a value as other variables are isn't one of these)
    let (all, whole) = wide_uses(body, false);
    whole.into_iter().filter(|(name, n)| all.get(name) == Some(n)).map(|(name, _)| name).collect()
}

/// How often each variable of `body` is named, and how often as a whole 64-bit number (see
/// `wide_locals`), `named` if one whose address a call is given isn't: a global, which the call
/// reads where it is.
fn wide_uses(body: &[IRNode], named: bool) -> (HashMap<String, usize>, HashMap<String, usize>) {
    #[derive(Default)]
    struct Uses {
        all: HashMap<String, usize>,
        whole: HashMap<String, usize>,
        named: bool,
    }
    impl Uses {
        /// every mention of a variable in `e`
        fn count(&mut self, e: &Expr) {
            if let Expr::Variable(name) = e {
                *self.all.entry(name.clone()).or_default() += 1;
            }
            for inner in children(e) {
                self.count(inner);
            }
        }
        /// `e`, whose value is a 64-bit number's address and is only read for the number
        fn value(&mut self, e: &Expr) {
            if let Some(name) = wide_variable(e) {
                *self.whole.entry(name.clone()).or_default() += 1;
                return;
            }
            match e {
                Expr::Cast { expr, ty: Type::Pointer(_) } => self.value(expr),
                Expr::Call { name, args } if wide_name(e) => self.operation(name, args, true),
                Expr::Ternary { cond, then, otherwise } => {
                    self.other(cond);
                    self.value(then);
                    self.value(otherwise);
                }
                _ => self.other(e),
            }
        }
        /// an operation's numbers, and where it puts its result (`whole`: that address isn't wanted)
        fn operation(&mut self, name: &str, args: &[Expr], whole: bool) {
            let out = match name.strip_prefix("__sf_wide_") {
                Some("set" | "from_int" | "from_pointer" | "from_u32") => 0,
                Some("neg" | "not") => 1,
                _ => 2,
            };
            for (i, arg) in args.iter().enumerate() {
                if i == out && whole || i < out && !(i == 1 && name.contains("_sh")) {
                    self.value(arg);
                } else {
                    self.other(arg);
                }
            }
        }
        /// any other expression
        fn other(&mut self, e: &Expr) {
            // (`&*p`: the address, not what's there: the variable needs its place)
            if let Expr::Unary { op: Token::Ampersand, expr } = e
                && let Expr::Unary { op: Token::Star, expr: address } = &**expr
            {
                return self.other(address);
            }
            if let Some(x) = low_half(e) {
                return self.value(x);
            }
            match e {
                Expr::Call { name, args } if wide_name(e) => self.operation(name, args, false),
                Expr::Call { name, args } if name == "__sf_wide_truth" => args.iter().for_each(|a| self.value(a)),
                // (`return x`: copied to where the caller wants it)
                Expr::Call { name, args } if self.named && name == COPY && matches!(args[..], [_, _, Expr::Literal(Literal::Int(8))]) => {
                    self.other(&args[0]);
                    self.value(&args[1]);
                }
                Expr::Call { name, args } if wide_reads(name) > 0 && !self.named => {
                    for (i, arg) in args.iter().enumerate() {
                        if i < wide_reads(name) && wide_variable(arg).is_some() { self.value(arg) } else { self.other(arg) }
                    }
                }
                Expr::Binary { left, op, right } if is_comparison(op) && CodeGen::constant(right) == Some(0) && matches!(&**left, Expr::Call { name, .. } if name == "__sf_wide_cmp") => {
                    let Expr::Call { args, .. } = &**left else { unreachable!() };
                    if let [a, b, sign] = &args[..]
                        && CodeGen::constant(sign).is_some()
                    {
                        self.value(a);
                        self.value(b);
                    }
                }
                _ => children(e).into_iter().for_each(|inner| self.other(inner)),
            }
        }
        fn call(&mut self, name: &str, args: &[Expr]) {
            let call = Expr::Call { name: name.to_string(), args: args.to_vec() };
            match args {
                _ if wide_name(&call) => self.operation(name, args, true),
                [to, from, Expr::Literal(Literal::Int(8))] if name == COPY => {
                    self.value(to);
                    self.value(from);
                }
                [to, Expr::Literal(Literal::Int(8))] if name == ZERO => self.value(to),
                _ => self.other(&call),
            }
        }
        fn nodes(&mut self, nodes: &[IRNode]) {
            for node in nodes {
                match node {
                    IRNode::Loop { cond, body, step } => {
                        cond.iter().for_each(|c| self.other(c));
                        self.nodes(body);
                        self.nodes(step);
                    }
                    IRNode::If { cond, then_branch, else_branch } => {
                        self.other(cond);
                        self.nodes(then_branch);
                        self.nodes(else_branch.as_deref().unwrap_or_default());
                    }
                    IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) => self.call(name, args),
                    node => top_exprs(std::slice::from_ref(node), &mut |e| self.other(e)),
                }
            }
        }
    }
    let mut uses = Uses { named, ..Uses::default() };
    top_exprs(body, &mut |e| uses.count(e));
    uses.nodes(body);
    (uses.all, uses.whole)
}

/// Whether `e` is the address of a temporary `lower` made for one result (`wide_temp`), which nothing else reads.
fn scratch(e: &Expr) -> bool {
    matches!(e, Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(name) if name.contains("_.t")))
}

fn fits(c: i64) -> bool {
    i32::try_from(c).is_ok()
}

/// The bytes a value of type `ty` takes in memory: a pointer's 8, a byte's 1, 4 for anything
/// else (ints and characters).
fn size_of(ty: &Ty) -> u8 {
    if ty.is_ptr() {
        8
    } else if ty.is_byte() {
        1
    } else if ty.is_word() {
        2
    } else {
        4
    }
}

/// Whether a value of type `ty` read from memory fills the register with its sign: every type
/// but the unsigned ones narrower than a register.
fn signed(ty: &Ty) -> bool {
    !matches!(ty, Ty::U8 | Ty::U16)
}

/// Turns a function's statements into blocks of operations.
struct Lower<'c, 'a> {
    cg: &'c mut CodeGen<'a>,
    f: Func,
    /// the block being filled
    cur: B,
    /// the virtual registers that are variables (the others each hold one value worked out)
    is_var: Vec<bool>,
    vars: HashMap<String, (Place, Ty)>,
    /// the loops around the current statement, innermost last: where `continue` and `break` go
    loops: Vec<(B, B)>,
    /// how many loops are around the current statement
    depth: u32,
    /// how many loops written out once for each round the code being made is in: it runs as
    /// often as a loop's body does, so calls in it are put in place as in one (see `call`)
    written_out: u32,
    /// the arrays of the function (and of those put in place of its calls) whose address nothing
    /// else knows (see `unshared`)
    unshared: HashSet<String>,
    /// counters of the loops around, each as 64 bits too (see `IRNode::Loop` in `stmt`)
    shadows: HashMap<String, V>,
    /// the registers of the variables never below 0 (see `list_loops::NATURAL`)
    natural: HashSet<V>,
    /// parameters of the code put in place of calls that hold a string written in the code
    text_params: HashSet<String>,
    /// the parameters of the code put in place of calls that are given text written in the code
    /// (`grep(t, "the")`, then `contains(line, n, pattern)`), with its bytes up to its 0
    param_texts: HashMap<String, Vec<u8>>,
    /// above 0 while loops as written are made, after a version without their bounds' tests
    /// (see `versioned`)
    unversioned: u32,
    /// above 0 while a loop is made as written after the version of it `jammed` makes
    unjammed: u32,
    /// above 0 while the versions of a loop `coin_flips` finds are made; and whether the one
    /// being made is that whose choices go without jumps
    unchosen: u32,
    free_choices: bool,
    /// in a loop of `free_choices` down a heap (see `heap_child`): the place in it
    heap_child: Option<String>,
    /// the number the counter of the loop about to be done several elements at a time starts
    /// from, if it's one (see `vectorized`)
    vector_start: Option<i64>,
    /// the block the function ends in, and the register its result is in there
    exit: B,
    result: V,
    /// the function's return type as written
    returns: Type,
    /// the variables that needn't be set to 0 where they're declared
    at_once: HashSet<String>,
    /// the variables that only ever hold 0 or 1 (see `flags`)
    flags: HashSet<String>,
    /// whether the function gives 0 when it has no result: some caller reads one all the same
    zeroed: bool,
    /// whether it's `main`
    /// the place in the frame where its prints put their values for the runtime's printf
    print_block: Option<usize>,
    main: bool,
    /// the function made (not one put in place of a call in it)
    function: String,
    /// the functions whose code is being put in place of a call, outermost first
    inlining: Vec<String>,
    /// the places in the frame for the text of the characters a `print` prints
    texts: Vec<usize>,
    /// and for the text of the floats
    float_texts: Vec<usize>,
    /// the counters of the loop about to be lowered, if it counts, each with the range it stays
    /// in (see `counters`)
    counted: Vec<(String, (i64, i64))>,
    /// whether the loop about to be made runs at least once (its test holds the first time)
    once: bool,
    /// the loop about to be made, if it's made once for each round instead (see `unrolled`):
    /// its counter, the counter's first number and step, the rounds, and how many of the loop's
    /// statements are its body
    unroll: Option<(String, i64, i64, i64, usize)>,
    /// whether a loop with roots was made once for each round (see `roots`)
    rooted: bool,
    /// the variables that are a number here (a counter in a round of a loop made that way)
    fixed: HashMap<String, i64>,
    /// the counters of the loops whose bodies are being lowered, each with its range
    ranges: HashMap<String, (i64, i64)>,
    /// those of the innermost one
    innermost: Vec<String>,
    /// for the next loop's test `a && b && ...`: what `a` says of the variables (and how they
    /// move), which holds where the rest of the test is worked out (see `branch`); and `a` itself
    test_ranges: Vec<(String, (i64, i64))>,
    test_first: String,
    /// int variables known to be at least others where the code being made runs, `(x, y)` for
    /// `x >= y`: the later parts of a test `x >= y && ...` (see `branch`)
    at_least: Vec<(String, String)>,
    /// what the loop about to be made counts up from, if it's one (see `counted_from`)
    counting: Option<(String, String)>,
    windows: bool,
    /// whether the function is Surf's libraries' own code (`bignum.sf`'s, `decimal.sf`'s, ...):
    /// all of it runs where the program's loops call it, so the functions it calls that are
    /// put in place of calls in loops are put in place of its calls anywhere
    library: bool,
    /// the bits of the doubles `__sf_whole` and `__sf_kept_low` were asked about: each, and the
    /// register they're in
    raw: Vec<(V, V)>,
    /// and their low halves, where they're made already
    low_halves: Vec<(V, V)>,
}

impl<'c, 'a> Lower<'c, 'a> {
    fn new(cg: &'c mut CodeGen<'a>, name: &str, params: &[(String, Type)], return_type: &Type, body: &[IRNode]) -> Self {
        let function = name.to_string();
        let windows = cg.d.target.os == Os::Windows;
        let cg_reads_result = cg.results_read.contains(name);
        let f = Func { wide: Vec::new(), float: Vec::new(), unspillable: Vec::new(), blocks: Vec::new(), order: Vec::new(), slots: Vec::new(), outgoing: 0, calls: false, heads: Vec::new(), small: cg.opt == Opt::Os || cg.cold(name), low: HashSet::default(), pairs: HashMap::default(), pairing: 0 };
        let mut lower = Lower {
            cg,
            f,
            cur: 0,
            is_var: Vec::new(),
            vars: HashMap::default(),
            loops: Vec::new(),
            depth: 0,
            written_out: 0,
            unshared: HashSet::default(),
            shadows: HashMap::default(),
            natural: HashSet::default(),
            text_params: HashSet::default(),
            param_texts: HashMap::default(),
            unversioned: 0,
            raw: Vec::new(),
            low_halves: Vec::new(),
            unjammed: 0,
            unchosen: 0,
            free_choices: false,
            heap_child: None,
            innermost: Vec::new(),
            vector_start: None,
            exit: 0,
            result: 0,
            returns: return_type.clone(),
            at_once: common::assigned_at_once(body),
            flags: flags(body),
            zeroed: name == "main" || cg_reads_result,
            print_block: None,
            main: name == "main",
            function,
            inlining: vec![name.to_string()],
            texts: Vec::new(),
            float_texts: Vec::new(),
            counted: Vec::new(),
            once: false,
            unroll: None,
            rooted: false,
            fixed: HashMap::default(),
            ranges: HashMap::default(),
            test_ranges: Vec::new(),
            test_first: String::new(),
            at_least: Vec::new(),
            counting: None,
            library: crate::frontend::preprocess::library_code(name),
            windows,
        };
        let entry = lower.block();
        lower.f.order.push(entry);
        lower.exit = lower.block();
        let returned = lower.cg.types.returns(name).resolved();
        lower.result = if returned.is_float() || matches!(return_type, Type::Float | Type::F32) { lower.float_variable() } else { lower.variable(returned.is_ptr()) };
        for global in lower.cg.globals.clone() {
            let ty = match global.kind {
                VarKind::Float => Ty::Float,
                VarKind::Str => Ty::ptr_to(Ty::U8),
                VarKind::Int => lower.cg.types.var(&global.name).resolved(),
            };
            lower.vars.insert(global.name, (Place::Global(global.symbol), ty));
        }

        // the parameters: the first ones arrive in registers, the rest on the stack (Windows
        // counts every parameter's 8 bytes there, System V only those that are)
        let in_memory = pointed(body);
        lower.unshared = unshared(body, &lower.cg.unkept);
        let mut arriving = Vec::new();
        let mut after = Vec::new();
        let param_ty = |lower: &Lower, param: &str, declared: &Type| {
            let var = format!("{name}_{param}{VAR_NAME_EXTENSION}");
            if VarKind::of(declared, None) == VarKind::Str { Ty::ptr_to(Ty::U8) } else { lower.cg.types.var(&var).resolved() }
        };
        let floats: Vec<bool> = params.iter().map(|(param, declared)| param_ty(&lower, param, declared).is_float()).collect();
        let places = arg_places(windows, &floats);
        for (i, (param, declared)) in params.iter().enumerate() {
            let var = format!("{name}_{param}{VAR_NAME_EXTENSION}");
            let ty = param_ty(&lower, param, declared);
            let memory = in_memory.contains(&var);
            if !memory && !common::mentions(body, &var) {
                continue; // (never used: it needs no place)
            }
            let (wide, size) = (ty.is_ptr(), size_of(&ty));
            // (Windows counts every parameter's 8 bytes on the stack, System V only those there)
            let stack = match places[i] {
                ArgAt::Stack(n) => Addr::at(Base::Incoming(8 * if windows { (n + WIN_ARGS.len()) as i64 } else { n as i64 }), 0),
                ArgAt::Reg(_) => Addr::at(Base::Incoming(0), 0),
            };
            let register = match places[i] {
                ArgAt::Reg(r) => Some(r),
                ArgAt::Stack(_) => None,
            };
            // a float: it arrives as a double (an `f32` too)
            if ty.is_float() {
                let single = ty == Ty::F32;
                let place = match (register, memory) {
                    (Some(r), false) => {
                        let raw = lower.float_variable();
                        arriving.push((raw, r));
                        Place::Reg(raw)
                    }
                    (Some(r), true) => {
                        let (raw, slot) = (lower.fv(), lower.slot(8));
                        arriving.push((raw, r));
                        after.push(Ins::FStore { addr: Addr::slot(slot), src: raw, single });
                        Place::Slot(slot)
                    }
                    (None, false) => {
                        let dst = lower.float_variable();
                        after.push(Ins::FLoad { dst, addr: stack, single: false });
                        Place::Reg(dst)
                    }
                    (None, true) => {
                        let (value, slot) = (lower.fv(), lower.slot(8));
                        after.push(Ins::FLoad { dst: value, addr: stack, single: false });
                        after.push(Ins::FStore { addr: Addr::slot(slot), src: value, single });
                        Place::Slot(slot)
                    }
                };
                lower.vars.insert(var, (place, ty));
                continue;
            }
            let place = match (register, memory) {
                (Some(register), false) => {
                    let raw = lower.v(wide);
                    arriving.push((raw, register));
                    if ty.is_byte() || ty.is_word() {
                        // (a byte is its low 8 bits, whatever its caller left above them)
                        let narrowed = lower.variable(false);
                        after.push(Ins::Narrow { signed: signed(&ty), size: size_of(&ty), dst: narrowed, src: raw });
                        Place::Reg(narrowed)
                    } else {
                        lower.is_var[raw] = true;
                        Place::Reg(raw)
                    }
                }
                (Some(register), true) => {
                    let raw = lower.v(wide);
                    arriving.push((raw, register));
                    let slot = lower.slot(8);
                    after.push(Ins::Store { addr: Addr::slot(slot), src: Op::R(raw), size });
                    Place::Slot(slot)
                }
                (None, false) => {
                    let dst = lower.variable(wide);
                    after.push(Ins::Load { dst, addr: stack, size, signed: signed(&ty) });
                    Place::Reg(dst)
                }
                (None, true) => {
                    let (value, slot) = (lower.v(wide), lower.slot(8));
                    after.push(Ins::Load { dst: value, addr: stack, size, signed: signed(&ty) });
                    after.push(Ins::Store { addr: Addr::slot(slot), src: Op::R(value), size });
                    Place::Slot(slot)
                }
            };
            lower.vars.insert(var, (place, ty));
        }
        if !arriving.is_empty() {
            lower.emit(Ins::Params(arriving));
        }
        for ins in after {
            lower.emit(ins);
        }
        lower.locals(body, &in_memory);
        if lower.main && lower.cg.cpu > Cpu::Sse2 {
            // the CPU has what the program was built for (see common::CPU_CHECK)
            lower.call_ins(lower.cg.d.function_symbol(common::CPU_CHECK), Vec::new(), None, false);
        }
        if lower.main && lower.cg.trapping {
            // the failed checks are traps, which this sets up to be caught (see
            // `CodeGen::trap_handler`)
            lower.call_ins(lower.cg.d.function_symbol(common::TRAPS_INSTALL), Vec::new(), None, false);
        }
        if lower.main && common::main_sets_utf8(lower.cg.d) {
            // the console reads what's printed as UTF-8 until the program ends (see
            // common::UTF8_CONSOLE): the runtime keeps its code page and puts it back however
            // the program ends
            lower.call_ins(lower.cg.d.function_symbol(common::UTF8_CONSOLE), Vec::new(), None, false);
        }

        lower
    }

    /// Places for the locals of `body`: in memory if they're a struct's or array's bytes or their
    /// address is taken (`in_memory`), else in registers.
    fn locals(&mut self, body: &[IRNode], in_memory: &HashSet<String>) {
        let mut declared = HashSet::default();
        let numbers = wide_locals(body);
        for (local, kind, area) in common::locals(body) {
            if !declared.insert(local.clone()) {
                continue;
            }
            // (a 64-bit number no address is wanted of)
            if area == Some(8) && numbers.contains(&local) {
                let place = Place::Reg(self.variable(true));
                self.vars.insert(local, (place, Ty::ptr_to(Ty::U8)));
                continue;
            }
            let ty = if kind == VarKind::Str { Ty::ptr_to(Ty::U8) } else { self.cg.types.var(&local).resolved() };
            let place = match area {
                Some(bytes) => Place::Slot(self.slot(bytes)),
                None if in_memory.contains(&local) => Place::Slot(self.slot(8)),
                None if ty.is_float() => Place::Reg(self.float_variable()),
                None => {
                    let register = self.variable(ty.is_ptr());
                    if ty == Ty::Int && local.contains(crate::frontend::list_loops::NATURAL) {
                        self.natural.insert(register);
                    }
                    Place::Reg(register)
                }
            };
            self.vars.insert(local, (place, ty));
        }
    }

    /// The code of function `name` in place of a call of it with `args` (see `inlined`): its
    /// parameters are variables given the arguments, its `return`s set its result and go on
    /// after its code. Returns the result.
    fn inline(&mut self, name: &str, node: &IRNode, args: &[Expr], used: bool) -> Op {
        let IRNode::Function { params, return_type, body, .. } = node else { unreachable!() };
        // (a parameter given a variable of the caller's in a register, or one and a number
        // (`swap(a, i, i + 1)`), that the code neither assigns nor takes the address of: the code
        // reads that in its place, as nothing it does can change the caller's variable; so
        // `a[j]` is `a[i + 1]`, an address the caller may have read already)
        let mut substituted: Option<Vec<IRNode>> = None;
        let mut stand_in = vec![false; params.len()];
        // (for the faster code: for the shorter, a variable read where the code reads its
        // parameter tends to take longer instructions than a copy of it)
        if !self.f.small {
            let addressed = pointed(body);
            for (i, (param, _)) in params.iter().enumerate() {
                let var = format!("{name}_{param}{VAR_NAME_EXTENSION}");
                let Some(arg) = args.get(i) else { continue };
                let local = |v: &str| matches!(self.vars.get(v), Some((Place::Reg(_), ty)) if !ty.is_float());
                let simple = match arg {
                    Expr::Variable(v) => local(v),
                    Expr::Binary { left, op: Token::Plus | Token::Minus, right } => {
                        matches!(&**left, Expr::Variable(v) if local(v)) && CodeGen::constant(right).is_some_and(fits) && !self.is_ptr(left)
                    }
                    _ => false,
                };
                let same_type = self.cg.types.of(arg).resolved() == self.cg.types.var(&var).resolved();
                if simple && same_type && !assigns(body, &var) && !addressed.contains(&var) {
                    let code = substituted.get_or_insert_with(|| body.clone());
                    fn replaced(e: &mut Expr, name: &str, value: &Expr) {
                        if matches!(e, Expr::Variable(v) if v == name) {
                            *e = value.clone();
                            return;
                        }
                        for c in crate::frontend::optimize::children_mut(e) {
                            replaced(c, name, value);
                        }
                    }
                    crate::frontend::cells::exprs_mut(code, &mut |e| replaced(e, &var, arg));
                    stand_in[i] = true;
                }
            }
        }
        let body: &[IRNode] = substituted.as_deref().unwrap_or(body);

        // (the arguments are worked out left to right, as always; one for a parameter the code
        // never uses isn't, if that can't be seen)
        let tys: Vec<Ty> = params
            .iter()
            .map(|(param, declared)| {
                let var = format!("{name}_{param}{VAR_NAME_EXTENSION}");
                if VarKind::of(declared, None) == VarKind::Str { Ty::ptr_to(Ty::U8) } else { self.cg.types.var(&var).resolved() }
            })
            .collect();
        // (a float parameter's argument as a float: an int converted)
        let values: Vec<Option<Op>> = args
            .iter()
            .enumerate()
            .map(|(i, arg)| {
                (!(self.unused(name, i) && harmless(arg)) && !stand_in[i]).then(|| if tys.get(i).is_some_and(Ty::is_float) { Op::R(self.fexpr(arg)) } else { self.expr(arg) })
            })
            .collect();
        let in_memory = pointed(body);
        self.unshared.extend(unshared(body, &self.cg.unkept));
        for (i, (param, _)) in params.iter().enumerate() {
            let var = format!("{name}_{param}{VAR_NAME_EXTENSION}");
            let ty = tys[i].clone();
            let memory = in_memory.contains(&var);
            if !memory && !common::mentions(body, &var) {
                continue;
            }
            let place = if memory {
                Place::Slot(self.slot(8))
            } else if ty.is_float() {
                Place::Reg(self.float_variable())
            } else {
                Place::Reg(self.variable(ty.is_ptr()))
            };
            let float = ty.is_float();
            self.vars.insert(var.clone(), (place, ty));
            match values.get(i) {
                Some(Some(Op::R(value))) if float => self.fassign(&var, *value),
                Some(Some(value)) => self.assign(&var, *value),
                _ => {}
            }
        }
        self.locals(body, &in_memory);
        self.at_once.extend(common::assigned_at_once(body));
        self.flags.extend(flags(body));

        let after = self.block();
        let returned = self.cg.types.returns(name).resolved();
        let result = if returned.is_float() || matches!(return_type, Type::Float | Type::F32) { self.float_variable() } else { self.variable(returned.is_ptr()) };
        if *return_type == Type::Void && used {
            self.emit(Ins::Mov { dst: result, src: Op::I(0) });
        }
        let caller = (self.exit, self.result, std::mem::replace(&mut self.returns, return_type.clone()), std::mem::take(&mut self.loops));
        (self.exit, self.result) = (after, result);
        // (a parameter the code never assigns stays in the range its argument is known to be in)
        // (and one given a counter that's kept as 64 bits too is that counter: see `index`)
        let mut kept_ranges = Vec::new();
        let mut kept_shadows = Vec::new();
        let mut kept_texts = Vec::new();
        for (i, (param, _)) in params.iter().enumerate() {
            let var = format!("{name}_{param}{VAR_NAME_EXTENSION}");
            if let (Some(arg), Some((Place::Reg(_), Ty::Int))) = (args.get(i), self.vars.get(&var))
                && !assigns(body, &var)
            {
                if let Some(range) = self.interval(arg) {
                    kept_ranges.push((var.clone(), self.ranges.insert(var.clone(), range)));
                }
                if let Expr::Variable(counter) = arg
                    && let Some(wide) = self.shadows.get(counter).copied()
                {
                    kept_shadows.push((var.clone(), self.shadows.insert(var.clone(), wide)));
                }
            }
            // (and one given a string written in the code holds it)
            if args.get(i).is_some_and(|arg| text_literal(arg) || matches!(arg, Expr::Variable(v) if self.text_params.contains(v)))
                && matches!(self.vars.get(&var), Some((Place::Reg(_), _)))
                && !assigns(body, &var)
                && self.text_params.insert(var.clone())
            {
                kept_texts.push(var.clone());
            }
        }
        // (and the bytes of text written in the code that a parameter is given)
        let mut kept_bytes = Vec::new();
        for (i, (param, _)) in params.iter().enumerate() {
            let var = format!("{name}_{param}{VAR_NAME_EXTENSION}");
            let Some(arg) = args.get(i) else { continue };
            if !matches!(self.vars.get(&var), Some((Place::Reg(_), _))) || assigns(body, &var) {
                continue;
            }
            let bytes = match arg {
                Expr::Literal(Literal::String(text)) => Some(common::string_bytes(text)),
                Expr::Variable(v) => self.param_texts.get(v).cloned(),
                _ => None,
            };
            if let Some(bytes) = bytes {
                let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
                kept_bytes.push((var.clone(), self.param_texts.insert(var, bytes[..end].to_vec())));
            }
        }
        self.inlining.push(name.to_string());
        self.cg.inlined.insert(name.to_string());
        let steady = self.steady_ranges(body);
        self.stmts(body);
        for (var, _) in steady {
            self.ranges.remove(&var);
        }
        self.inlining.pop();
        for (var, before) in kept_ranges {
            match before {
                Some(range) => self.ranges.insert(var, range),
                None => self.ranges.remove(&var),
            };
        }
        for (var, before) in kept_shadows {
            match before {
                Some(wide) => self.shadows.insert(var, wide),
                None => self.shadows.remove(&var),
            };
        }
        for var in kept_texts {
            self.text_params.remove(&var);
        }
        for (var, before) in kept_bytes.into_iter().rev() {
            match before {
                Some(bytes) => self.param_texts.insert(var, bytes),
                None => self.param_texts.remove(&var),
            };
        }
        (self.exit, self.result, self.returns, self.loops) = caller;
        self.start(after);
        Op::R(result)
    }

    /// The function's statements, then its end.
    fn finish(mut self, body: &[IRNode]) -> Func {
        self.steady_ranges(body);
        self.stmts(body);
        let (exit, result) = (self.exit, self.result);
        self.start(exit);
        // (a function without a result gives 0 to a caller that reads one all the same)
        let read = self.returns != Type::Void || self.zeroed;
        if self.returns == Type::Void && self.zeroed {
            self.emit(Ins::Mov { dst: result, src: Op::I(0) });
        }
        if self.main && common::main_calls_exit(self.cg.d.target) {
            // exit(result): see main_calls_exit
            let code = if self.returns == Type::Void { Op::I(0) } else { Op::R(result) };
            self.call_ins(self.cg.d.extern_symbol("exit"), vec![(code, false)], None, false);
            self.end(Term::Never);
        }
        self.end(Term::Ret(read.then_some(result)));
        self.f
    }

    fn v(&mut self, wide: bool) -> V {
        self.is_var.push(false);
        self.f.fresh(wide, false)
    }

    /// A call of `symbol` with `args` (see `Ins::Call`).
    fn call_ins(&mut self, symbol: String, args: Vec<(Op, bool)>, ret: Option<V>, variadic: bool) {
        let floats: Vec<bool> = args.iter().map(|(arg, _)| matches!(arg, Op::R(v) if self.f.float[*v])).collect();
        let on_stack = arg_places(self.windows, &floats).iter().filter(|at| matches!(at, ArgAt::Stack(_))).count();
        self.f.outgoing = self.f.outgoing.max(8 * on_stack as i64);
        self.f.calls = true;
        let kept = vec![None; args.len()];
        self.emit(Ins::Call { symbol, args, kept, ret, variadic });
    }

    /// Whether function `name` never uses its parameter `i` (see `unused_params`).
    fn unused(&self, name: &str, i: usize) -> bool {
        self.cg.unused_params.get(name).is_some_and(|u| u.get(i) == Some(&true))
    }

    fn variable(&mut self, wide: bool) -> V {
        let v = self.v(wide);
        self.is_var[v] = true;
        v
    }

    fn slot(&mut self, bytes: i64) -> usize {
        self.f.slots.push((bytes.max(1) as u64).div_ceil(8) as i64 * 8);
        self.f.slots.len() - 1
    }

    fn block(&mut self) -> B {
        self.f.blocks.push(Block { ins: Vec::new(), term: Term::Open, weight: 8u64.pow(self.depth.min(4)) });
        self.f.blocks.len() - 1
    }

    /// What a call of the runtime's function `name`, which makes floats' texts, names: the shared
    /// library's where the program has it and it's one of its functions, else the program's own.
    fn text_function(&mut self, name: &str) -> String {
        if self.cg.shared_text
            && let Some(shared) = runtime::shared_name(name)
        {
            let shared = runtime::shared_symbol(shared, self.cg.d.target, self.cg.cpu);
            if !self.cg.c_functions.contains(&shared) {
                self.cg.c_functions.push(shared.clone());
            }
            return self.cg.d.called(&shared);
        }
        self.cg.runtime.insert(name.to_string());
        self.cg.d.function_symbol(name)
    }

    /// Add an operation to the current block (what comes after its end never runs: left out).
    fn emit(&mut self, ins: Ins) {
        let block = &mut self.f.blocks[self.cur];
        if matches!(block.term, Term::Open) {
            block.ins.push(ins);
        }
    }

    fn end(&mut self, term: Term) {
        let block = &mut self.f.blocks[self.cur];
        if matches!(block.term, Term::Open) {
            block.term = term;
        }
    }

    fn jump(&mut self, to: B) {
        self.end(Term::Jmp(to));
    }

    /// Go on in block `b`, which comes next in the code (the current block runs into it unless it
    /// has ended).
    fn start(&mut self, b: B) {
        self.jump(b);
        self.cur = b;
        self.f.order.push(b);
    }

    fn is_ptr(&self, e: &Expr) -> bool {
        self.cg.types.of(e).resolved().is_ptr()
    }

    /// `op` in a register.
    fn reg(&mut self, op: Op, wide: bool) -> V {
        match op {
            Op::R(v) => v,
            Op::I(_) => {
                let dst = self.v(wide);
                self.emit(Ins::Mov { dst, src: op });
                dst
            }
        }
    }

    /// `op` as 64 bits: an int is sign-extended.
    fn wide(&mut self, op: Op) -> Op {
        match op {
            Op::R(v) if !self.f.wide[v] => {
                let dst = self.v(true);
                self.emit(match self.natural.contains(&v) {
                    true => Ins::Range { dst, src: v, len: i64::from(i32::MAX), at: String::new(), checked: false },
                    false => Ins::Ext { dst, src: v },
                });
                Op::R(dst)
            }
            other => other,
        }
    }

    fn wide_reg(&mut self, op: Op) -> V {
        let op = self.wide(op);
        self.reg(op, true)
    }

    /// `op` as a value of `size` bytes (1 or 2): its low bits, sign- or zero-extended.
    fn narrow(&mut self, op: Op, signed: bool, size: u8) -> Op {
        match op {
            Op::I(c) => Op::I(match (signed, size) {
                (true, 1) => i64::from(c as i8),
                (false, 1) => c & 255,
                (true, _) => i64::from(c as i16),
                (false, _) => c & 65535,
            }),
            Op::R(src) => {
                let dst = self.v(false);
                self.emit(Ins::Narrow { signed, size, dst, src });
                Op::R(dst)
            }
        }
    }

    /// `dst` = `src`. A value just worked out for this is worked out in `dst` itself.
    fn mov(&mut self, dst: V, src: Op) {
        let block = &mut self.f.blocks[self.cur];
        if let Op::R(value) = src
            && !self.is_var[value]
            && self.f.wide[value] == self.f.wide[dst]
            && matches!(block.term, Term::Open)
            && let Some(last) = block.ins.last_mut()
            && !matches!(last, Ins::Params(_))
            && last.defs() == [value]
        {
            for def in last.defs_mut() {
                *def = dst;
            }
            return;
        }
        self.emit(Ins::Mov { dst, src });
    }

    /// The value at `addr`, of type `ty`.
    fn load(&mut self, addr: Addr, ty: &Ty) -> Op {
        let dst = self.v(ty.is_ptr());
        self.emit(Ins::Load { dst, addr, size: size_of(ty), signed: signed(ty) });
        Op::R(dst)
    }

    fn read(&mut self, name: &str) -> Op {
        if let Some(c) = self.fixed.get(name) {
            return Op::I(*c);
        }
        let (place, ty) = self.vars[name].clone();
        match place {
            Place::Reg(v) => Op::R(v),
            Place::Slot(slot) => self.load(Addr::slot(slot), &ty),
            Place::Global(symbol) => self.load(Addr::at(Base::Symbol(symbol), 0), &ty),
        }
    }

    /// Variable `name` = `value`.
    fn assign(&mut self, name: &str, value: Op) {
        let (place, ty) = self.vars[name].clone();
        let addr = match place {
            Place::Reg(dst) => {
                if ty.is_byte() || ty.is_word() {
                    match value {
                        Op::I(_) => {
                            let src = self.narrow(value, signed(&ty), size_of(&ty));
                            self.emit(Ins::Mov { dst, src });
                        }
                        Op::R(src) => self.emit(Ins::Narrow { signed: signed(&ty), size: size_of(&ty), dst, src }),
                    }
                } else {
                    let value = if self.f.wide[dst] { self.wide(value) } else { value };
                    self.mov(dst, value);
                }
                return;
            }
            Place::Slot(slot) => Addr::slot(slot),
            Place::Global(symbol) => Addr::at(Base::Symbol(symbol), 0),
        };
        let value = if ty.is_ptr() { self.wide(value) } else { value };
        self.store(addr, value, size_of(&ty));
    }

    fn store(&mut self, addr: Addr, src: Op, size: u8) {
        // (a number is written as the instruction's own, which holds 32 bits)
        let src = match src {
            Op::I(c) if !fits(c) => Op::R(self.reg(src, true)),
            other => other,
        };
        self.emit(Ins::Store { addr, src, size });
    }

    // ---- floats ----

    /// A virtual register for a float worked out on the way.
    fn fv(&mut self) -> V {
        self.is_var.push(false);
        self.f.fresh_float(false)
    }

    /// One for a float variable.
    fn float_variable(&mut self) -> V {
        let v = self.fv();
        self.is_var[v] = true;
        v
    }

    fn is_float(&self, e: &Expr) -> bool {
        self.cg.types.of(e).resolved().is_float()
    }

    fn fconst(&mut self, x: f64) -> V {
        let dst = self.fv();
        self.emit(Ins::FConst { dst, bits: x.to_bits() });
        dst
    }

    /// `dst` = `src`, floats: the instruction that worked `src` out gives it to `dst` instead,
    /// where it can (as `mov` does).
    fn fmov(&mut self, dst: V, src: V) {
        let block = &mut self.f.blocks[self.cur];
        if !self.is_var[src]
            && matches!(block.term, Term::Open)
            && let Some(last) = block.ins.last_mut()
            && !matches!(last, Ins::Params(_))
            && last.defs() == [src]
        {
            for def in last.defs_mut() {
                *def = dst;
            }
            return;
        }
        self.emit(Ins::FMov { dst, src });
    }

    /// The float of type `ty` at `addr`, as a double.
    fn fload(&mut self, addr: Addr, ty: &Ty) -> V {
        let dst = self.fv();
        self.emit(Ins::FLoad { dst, addr, single: *ty == Ty::F32 });
        dst
    }

    fn fread(&mut self, name: &str) -> V {
        let (place, ty) = self.vars[name].clone();
        match place {
            Place::Reg(v) => v,
            Place::Slot(slot) => self.fload(Addr::slot(slot), &ty),
            Place::Global(symbol) => self.fload(Addr::at(Base::Symbol(symbol), 0), &ty),
        }
    }

    /// Float variable `name` = `value` (an `f32`'s rounded to its precision, as storing it does).
    fn fassign(&mut self, name: &str, value: V) {
        let (place, ty) = self.vars[name].clone();
        let addr = match place {
            Place::Reg(dst) if ty == Ty::F32 => {
                self.emit(Ins::FRound { dst, src: value });
                return;
            }
            Place::Reg(dst) => {
                self.fmov(dst, value);
                return;
            }
            Place::Slot(slot) => Addr::slot(slot),
            Place::Global(symbol) => Addr::at(Base::Symbol(symbol), 0),
        };
        self.emit(Ins::FStore { addr, src: value, single: ty == Ty::F32 });
    }

    /// The float `e` as a double in a register (an int converted, as the first generator does).
    fn fexpr(&mut self, e: &Expr) -> V {
        if !self.is_float(e) {
            let value = self.expr(e);
            let src = self.reg(value, false);
            let dst = self.fv();
            self.emit(Ins::FFromInt { dst, src });
            return dst;
        }
        match e {
            Expr::Literal(Literal::Float(x)) => self.fconst(*x),
            Expr::Variable(name) => self.fread(name),
            // (a negative number is a constant as it is, its sign not flipped each time)
            Expr::Unary { op: Token::Minus, expr } if matches!(**expr, Expr::Literal(Literal::Float(_))) => {
                let Expr::Literal(Literal::Float(x)) = **expr else { unreachable!() };
                self.fconst(-x)
            }
            Expr::Unary { op: Token::Minus, expr } => {
                let a = self.fexpr(expr);
                let dst = self.fv();
                self.emit(Ins::FNeg { dst, a });
                dst
            }
            Expr::Unary { op: Token::Star, expr } => {
                let (addr, ty) = self.place(expr);
                self.fload(addr, &ty)
            }
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => self.fbinary(expr, left, op, right, Some(at)),
                other => self.fexpr(other),
            },
            Expr::Binary { left, op, right } => self.fbinary(e, left, op, right, None),
            // (a choice between two values that cost nothing to have, by a comparison of floats
            // (`x >= 0.0 ? 1.0 : -1.0`): both had, and a mask of the comparison picks one, with
            // no jump to guess wrong)
            Expr::Ternary { cond, then, otherwise } if self.float_choice(cond, then, otherwise).is_some() => {
                let (left, op, right) = self.float_choice(cond, then, otherwise).unwrap();
                let (a, b) = (self.fexpr(&left), self.fexpr(&right));
                let (yes, no) = (self.fexpr(then), self.fexpr(otherwise));
                let dst = self.fv();
                self.emit(Ins::FSelect { cc: Cc::of(&op), dst, a, b, yes, no });
                dst
            }
            Expr::Ternary { cond, then, otherwise } => {
                let dst = self.fv();
                let (yes, no, end) = (self.block(), self.block(), self.block());
                self.branch(cond, yes, no);
                for (block, value) in [(yes, then), (no, otherwise)] {
                    self.start(block);
                    let value = self.fexpr(value);
                    self.fmov(dst, value);
                    self.jump(end);
                }
                self.start(end);
                dst
            }
            Expr::Call { name, args } => match self.call(name, args, true) {
                Op::R(v) if self.f.float[v] => v,
                // (a function whose result is an int, read as a float)
                other => {
                    let src = self.reg(other, false);
                    let dst = self.fv();
                    self.emit(Ins::FFromInt { dst, src });
                    dst
                }
            },
            Expr::Cast { expr, ty } => {
                let value = self.fexpr(expr);
                if *ty != Type::F32 {
                    return value;
                }
                let dst = self.fv();
                self.emit(Ins::FRound { dst, src: value });
                dst
            }
            _ => unreachable!("a float that isn't made this way: {e:?}"),
        }
    }

    /// The comparison of a float ternary that can pick its value with no jump (see `fexpr`): one
    /// of `< <= > >= == !=` with a float side, and values that are numbers written in the code
    /// or variables.
    fn float_choice(&self, cond: &Expr, then: &Expr, otherwise: &Expr) -> Option<(Expr, Token, Expr)> {
        fn plain(e: &Expr) -> bool {
            match e {
                Expr::Literal(Literal::Float(_) | Literal::Int(_)) | Expr::Variable(_) => true,
                Expr::Unary { op: Token::Minus, expr } => matches!(&**expr, Expr::Literal(Literal::Float(_) | Literal::Int(_))),
                Expr::At { expr, .. } => plain(expr),
                _ => false,
            }
        }
        let mut cond = cond;
        while let Expr::At { expr, .. } = cond {
            cond = expr;
        }
        let Expr::Binary { left, op, right } = cond else { return None };
        let compared = matches!(op, Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual);
        let floats = self.is_float(left) || self.is_float(right);
        (compared && floats && plain(then) && plain(otherwise) && self.is_float(then) && self.is_float(otherwise)).then(|| ((**left).clone(), op.clone(), (**right).clone()))
    }

    /// `left op right` for `+ - * / %` with a float side (`e` is the whole of it). `at` is where a
    /// division is written, for the error when it divides by zero.
    fn fbinary(&mut self, e: &Expr, left: &Expr, op: &Token, right: &Expr, at: Option<&String>) -> V {
        // (an `f32`'s result is rounded to its precision, as the first generator does)
        let single = self.cg.types.of(e) == Ty::F32;
        let a = self.fexpr(left);
        let b = self.fexpr(right);
        if let (Some(at), Token::Slash | Token::Percent) = (at, op) {
            self.emit(Ins::FZero { src: b, at: at.clone() });
        }
        let op = match op {
            Token::Plus => FOp::Add,
            Token::Minus => FOp::Sub,
            Token::Star => FOp::Mul,
            Token::Slash => FOp::Div,
            Token::Percent => {
                // C's fmod: the remainder has the sign of the left side
                if !self.cg.c_functions.iter().any(|f| f == "fmod") {
                    self.cg.c_functions.push("fmod".to_string());
                }
                let symbol = self.cg.d.extern_symbol("fmod");
                let dst = self.fv();
                self.call_ins(symbol, vec![(Op::R(a), true), (Op::R(b), true)], Some(dst), false);
                if !single {
                    return dst;
                }
                let rounded = self.fv();
                self.emit(Ins::FRound { dst: rounded, src: dst });
                return rounded;
            }
            _ => unreachable!("not a float operator: {op:?}"),
        };
        let dst = self.fv();
        self.emit(Ins::FBin { op, dst, a, b, single });
        dst
    }

    /// 1 if `left cc right` holds, a side being a float (the other converted), else 0.
    fn fcompare(&mut self, cc: Cc, left: &Expr, right: &Expr) -> Op {
        let a = self.fexpr(left);
        let b = self.fexpr(right);
        let dst = self.v(false);
        self.emit(Ins::FSet { cc, dst, a, b });
        Op::R(dst)
    }

    /// 1 if the float `e` isn't 0 (a NaN isn't), else 0: a float as a condition.
    fn ftruth(&mut self, e: &Expr) -> Op {
        let a = self.fexpr(e);
        let zero = self.fconst(0.0);
        let dst = self.v(false);
        self.emit(Ins::FSet { cc: Cc::Ne, dst, a, b: zero });
        Op::R(dst)
    }

    // ---- addresses ----

    /// An address that needs no code if it can be had that way: a variable in memory, a pointer
    /// in a register, either moved by constant numbers of elements and seen through pointer
    /// casts. Anything else is worked out.
    fn base(&mut self, e: &Expr) -> (Base, i64) {
        match e {
            Expr::Unary { op: Token::Ampersand, expr } if matches!(**expr, Expr::Variable(_)) => {
                let Expr::Variable(name) = &**expr else { unreachable!() };
                match self.vars[name].0.clone() {
                    Place::Slot(slot) => (Base::Slot(slot), 0),
                    Place::Global(symbol) => (Base::Symbol(symbol), 0),
                    Place::Reg(_) => unreachable!("variable `{name}`, whose address is taken, lives in memory"),
                }
            }
            Expr::Cast { expr, ty: Type::Pointer(_) | Type::String } if self.cg.types.of(expr).is_ptr() => self.base(expr),
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => {
                let (lt, rt) = (self.cg.types.of(left), self.cg.types.of(right));
                if lt.is_ptr()
                    && !rt.is_ptr()
                    && let Some(c) = CodeGen::constant(right)
                    && let Some(bytes) = c.checked_mul(CodeGen::element_size(&lt))
                {
                    let (base, at) = self.base(left);
                    return (base, if *op == Token::Plus { at + bytes } else { at - bytes });
                }
                self.computed(e)
            }
            _ => self.computed(e),
        }
    }

    fn computed(&mut self, e: &Expr) -> (Base, i64) {
        let value = self.expr(e);
        (Base::Reg(self.wide_reg(value)), 0)
    }

    /// The address `base + disp` in a register.
    fn address(&mut self, base: Base, disp: i64) -> V {
        match base {
            Base::Reg(v) if disp == 0 => v,
            base if fits(disp) => {
                let dst = self.v(true);
                self.emit(Ins::Lea { dst, addr: Addr::at(base, disp) });
                dst
            }
            base => {
                let start = self.address(base, 0);
                let by = self.reg(Op::I(disp), true);
                let dst = self.v(true);
                self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst, a: start, b: Op::R(by) });
                dst
            }
        }
    }

    /// `base + disp` as an instruction can write it (a symbol takes no index, and the bytes from
    /// it must fit in 32 bits).
    fn operand(&mut self, base: Base, disp: i64, indexed: bool) -> (Base, i64) {
        if !fits(disp) || (indexed && matches!(base, Base::Symbol(_))) {
            return (Base::Reg(self.address(base, disp)), 0);
        }
        (base, disp)
    }

    /// The memory operand of `base` moved by `index` elements of `size` bytes (back if `minus`).
    fn indexed(&mut self, (base, disp): (Base, i64), index: Op, size: i64, minus: bool) -> Addr {
        match index {
            Op::I(c) => {
                let bytes = c.wrapping_mul(size);
                let (base, disp) = self.operand(base, if minus { disp.wrapping_sub(bytes) } else { disp.wrapping_add(bytes) }, false);
                Addr::at(base, disp)
            }
            Op::R(index) if !minus && matches!(size, 1 | 2 | 4 | 8) => {
                let (base, disp) = self.operand(base, disp, true);
                Addr { base, index: Some((index, size)), disp }
            }
            Op::R(index) => {
                let scaled = self.v(true);
                self.emit(Ins::Bin { op: BinOp::Mul, wide: true, dst: scaled, a: index, b: Op::I(size) });
                if minus {
                    let from = self.address(base, disp);
                    let dst = self.v(true);
                    self.emit(Ins::Bin { op: BinOp::Sub, wide: true, dst, a: from, b: Op::R(scaled) });
                    Addr::at(Base::Reg(dst), 0)
                } else {
                    let (base, disp) = self.operand(base, disp, true);
                    Addr { base, index: Some((scaled, 1)), disp }
                }
            }
        }
    }

    /// `e` as a sum of what isn't a number and a number (`j + 3 - 1`: `j` and 2; `(y - 1) * 16 +
    /// (x + 1)`: `y * 16 + x` and -15; a variable that's a number in this round of a loop written
    /// out counts as one); `None` and the number if it's all number; `e` itself and 0 if it can't
    /// be split that way. The same number as `e` where no step of either overflows.
    fn number_part(&self, e: &Expr) -> (Option<Expr>, i64) {
        if let Some((c, c2)) = self.interval(e).filter(|(a, b)| a == b) {
            return (None, c.min(c2));
        }
        let whole = || (Some(e.clone()), 0);
        match e {
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } if !self.is_ptr(left) && !self.is_ptr(right) => {
                let (l, lk) = self.number_part(left);
                let (r, rk) = self.number_part(right);
                let rk = if *op == Token::Minus { -rk } else { rk };
                let Some(k) = lk.checked_add(rk) else { return whole() };
                match (l, r) {
                    (Some(l), None) => (Some(l), k),
                    (None, Some(r)) if *op == Token::Plus => (Some(r), k),
                    (Some(l), Some(r)) => (Some(Expr::Binary { left: Part::new(l), op: op.clone(), right: Part::new(r) }), k),
                    _ => whole(),
                }
            }
            // (`(y - 1) * 16`: `y * 16` and -16)
            Expr::Binary { left, op: Token::Star, right } if !self.is_ptr(left) && !self.is_ptr(right) => {
                let (factor, m) = match (CodeGen::constant(left), CodeGen::constant(right)) {
                    (None, Some(m)) => (&**left, m),
                    (Some(m), None) => (&**right, m),
                    _ => return whole(),
                };
                let (rest, k) = self.number_part(factor);
                match (rest, k.checked_mul(m)) {
                    (Some(rest), Some(km)) if k != 0 => (Some(Expr::Binary { left: Part::new(rest), op: Token::Star, right: Part::new(Expr::Literal(Literal::Int(m))) }), km),
                    _ => whole(),
                }
            }
            _ => whole(),
        }
    }

    /// An index as 64 bits (or a number).
    fn index(&mut self, e: &Expr) -> Op {
        if let Some(c) = CodeGen::constant(e) {
            return Op::I(c);
        }
        if let Expr::Variable(name) = e
            && let Some(wide) = self.shadows.get(name)
        {
            return Op::R(*wide);
        }
        let value = self.expr(e);
        let value = self.unsigned(e, value);
        self.wide(value)
    }

    /// `value`, which `e` gave, as 64 bits if `e` can't be negative (see `interval`): it needs no
    /// sign extension, its register's upper half being clear. Else `value` as it is.
    fn unsigned(&mut self, e: &Expr, value: Op) -> Op {
        match value {
            Op::R(v) if !self.f.wide[v] && self.interval(e).is_some_and(|(least, _)| least >= 0) => self.range(value, 1 << 31, "", false),
            other => other,
        }
    }

    /// What `*expr` refers to: its memory operand and the type stored there. A sum under the `*`
    /// is a pointer and elements from it, whatever is known of its types.
    fn place(&mut self, expr: &Expr) -> (Addr, Ty) {
        let ty = stored(self.cg.types, expr);
        let addr = match expr {
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => {
                let (lt, rt) = (self.cg.types.of(left), self.cg.types.of(right));
                if *op == Token::Plus && rt.is_ptr() && !lt.is_ptr() {
                    // index + pointer
                    let index = self.index(left);
                    let base = self.base(right);
                    self.indexed(base, index, CodeGen::element_size(&rt), false)
                } else {
                    let size = CodeGen::element_size(&lt);
                    // (`a[j + 3]`: `[a + j*4 + 12]`, the number part of the index where the element
                    // is, if `j` and `j + 3` are known not to be negative nor past the last int)
                    if *op == Token::Plus
                        && self.interval(right).is_some()
                        && let (Some(rest), k) = self.number_part(right)
                        && k != 0
                        && let Some((least, most)) = self.interval(&rest)
                        && least >= 0
                        && least + k >= 0
                        && most + k <= i64::from(i32::MAX)
                        && let Some(bytes) = k.checked_mul(size).filter(|b| fits(*b))
                    {
                        let (base, disp) = self.base(left);
                        let index = self.index(&rest);
                        return (self.indexed((base, disp + bytes), index, size, false), ty);
                    }
                    // (`a[i + gap]`, `i` a loop's counter and `gap` not: `[r + i*4]`, `r` = `a + gap*4`,
                    // which is the same all through the loop and made once before it (not for the
                    // shorter code, which makes nothing once before a loop), if neither
                    // `i`, `gap` nor their sum can be past an int, so the sum is the same as 64
                    // bits)
                    if *op == Token::Plus
                        && !self.f.small
                        && let Expr::Binary { left: p, op: Token::Plus, right: q } = bare(right)
                        && !self.is_ptr(p)
                        && !self.is_ptr(q)
                        && CodeGen::constant(p).is_none()
                        && CodeGen::constant(q).is_none()
                        && let (Some(ip), Some(iq)) = (self.interval(p), self.interval(q))
                        && ip.0 + iq.0 >= i64::from(i32::MIN)
                        && ip.1 + iq.1 <= i64::from(i32::MAX)
                    {
                        let counter = |e: &Expr| matches!(bare(e), Expr::Variable(v) if self.innermost.contains(v));
                        // (and what's added a variable of the program's: a product, `i * n + k`, or
                        // the variable made for one, is moved round to round already, see `reduced`)
                        let plain = |e: &Expr| matches!(bare(e), Expr::Variable(v) if !v.contains(".reduced"));
                        let split = match (counter(p), counter(q)) {
                            (true, false) if plain(q) => Some((p, q)),
                            (false, true) if plain(p) => Some((q, p)),
                            _ => None,
                        };
                        if let Some((moving, same)) = split {
                            let base = self.base(left);
                            let by = self.index(same);
                            let moved = self.indexed(base, by, size, false);
                            let start = self.v(true);
                            self.emit(Ins::Lea { dst: start, addr: moved });
                            let index = self.index(moving);
                            return (self.indexed((Base::Reg(start), 0), index, size, false), ty);
                        }
                    }
                    let base = self.base(left);
                    let index = self.index(right);
                    self.indexed(base, index, size, *op == Token::Minus)
                }
            }
            _ => {
                let (base, disp) = self.base(expr);
                let (base, disp) = self.operand(base, disp, false);
                Addr::at(base, disp)
            }
        };
        (addr, ty)
    }

    // ---- expressions ----

    /// `index`, checked to be an index into `len` elements (unless it's known to be one:
    /// `checked`), as 64 bits.
    fn range(&mut self, index: Op, len: i64, at: &str, checked: bool) -> Op {
        if let Op::I(c) = index
            && (0..len).contains(&c)
        {
            return index;
        }
        let src = self.reg(index, false);
        let dst = self.v(true);
        self.emit(Ins::Range { dst, src, len, at: at.to_string(), checked });
        Op::R(dst)
    }

    /// The least and the most `e` can be, if that's known: a number, a loop's counter in the
    /// loop's body (see `counters`), and sums, differences and products of those that can't wrap
    /// around.
    fn interval(&self, e: &Expr) -> Option<(i64, i64)> {
        if let Some(c) = CodeGen::constant(e) {
            return Some((c, c));
        }
        match e {
            Expr::Variable(name) => {
                let known = self.fixed.get(name).map(|c| (*c, *c)).or_else(|| self.ranges.get(name).copied());
                // (at least another that's known to be at least some number: at least that)
                let floor = self.at_least.iter().filter(|(x, _)| x == name).filter_map(|(_, y)| self.fixed.get(y).copied().or_else(|| self.ranges.get(y).map(|r| r.0))).max();
                match (known, floor) {
                    (Some((least, most)), Some(f)) => Some((least.max(f), most)).filter(|(l, m)| l <= m),
                    (None, Some(f)) => Some((f, i64::from(i32::MAX))),
                    (known, None) => known,
                }
            }
            // (a list's index, checked: see `strings.sf`)
            Expr::Call { name, .. } if name == crate::frontend::list_loops::INDEX_OF => Some((0, i64::from(i32::MAX))),
            // (`x - y` where `x >= y` is known and `y` isn't negative: from 0 up to what `x` can be)
            Expr::Binary { left, op: Token::Minus, right }
                if matches!((&**left, &**right), (Expr::Variable(x), Expr::Variable(y)) if self.at_least.iter().any(|(a, b)| a == x && b == y))
                    && self.interval(right).is_some_and(|(least, _)| least >= 0) =>
            {
                let most = self.interval(left).map_or(i64::from(i32::MAX), |(_, most)| most);
                Some((0, most.max(0)))
            }
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus | Token::Star), right } if !self.is_ptr(left) && !self.is_ptr(right) => {
                let (a, b) = (self.interval(left)?, self.interval(right)?);
                let (least, most) = match op {
                    Token::Plus => (a.0 + b.0, a.1 + b.1),
                    Token::Minus => (a.0 - b.1, a.1 - b.0),
                    _ => {
                        let products = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1];
                        (*products.iter().min()?, *products.iter().max()?)
                    }
                };
                (least >= i64::from(i32::MIN) && most <= i64::from(i32::MAX)).then_some((least, most))
            }
            // (a call of a function put in place of its calls, each of whose `return`s gives a value
            // in a range known of itself: `next()`, whose is `(seed >> 8) & 0xFFFFFF`)
            Expr::Call { name, .. } if !matches!(callee(self.cg, name), "max" | "min" | "__sf_max_int" | "__sf_min_int") => {
                let Some(IRNode::Function { body, .. }) = self.cg.inline.get(name.as_str()).map(|(node, _)| *node) else { return None };
                fn returned<'b>(nodes: &'b [IRNode], out: &mut Vec<Option<&'b Expr>>) {
                    for node in nodes {
                        match node {
                            IRNode::Return(e) => out.push(e.as_ref()),
                            IRNode::If { then_branch, else_branch, .. } => {
                                returned(then_branch, out);
                                returned(else_branch.as_deref().unwrap_or_default(), out);
                            }
                            IRNode::Loop { body, .. } => returned(body, out),
                            _ => {}
                        }
                    }
                }
                let mut values = Vec::new();
                returned(body, &mut values);
                let mut range: Option<(i64, i64)> = None;
                for value in values {
                    let value = value.filter(|e| !calls_anything(e))?;
                    let (least, most) = self.interval(value)?;
                    range = Some(range.map_or((least, most), |(l, m)| (l.min(least), m.max(most))));
                }
                range
            }
            // (what a byte or a 16-bit int read from memory can be)
            Expr::Unary { op: Token::Star, expr } => match stored(self.cg.types, expr).resolved() {
                Ty::U8 | Ty::Bool => Some((0, 255)),
                Ty::I8 => Some((-128, 127)),
                Ty::U16 => Some((0, 65535)),
                Ty::I16 => Some((-32768, 32767)),
                _ => None,
            },
            // (a remainder is nearer 0 than what it's of, and the sign of that: `% m` of what isn't
            // negative is 0 to m - 1)
            Expr::Binary { left, op: Token::Percent, right } if !self.is_ptr(left) => {
                let m = CodeGen::constant(right).filter(|m| *m > 0 && fits(*m))?;
                Some(match self.interval(left) {
                    Some((least, most)) if least >= 0 => (0, most.min(m - 1)),
                    Some((least, most)) if most <= 0 => (least.max(1 - m), 0),
                    _ => (1 - m, m - 1),
                })
            }
            // (an index is what it is, checked or not; and a value with where it's written)
            Expr::Bounds { index, .. } => self.interval(index),
            Expr::At { expr, .. } => self.interval(expr),
            // (`x div d`, d a number above 0, is between what the ends are divided by it)
            Expr::Binary { left, op: Token::IntDiv, right } if !self.is_ptr(left) => {
                let d = CodeGen::constant(right).filter(|d| *d > 0 && fits(*d))?;
                let (least, most) = self.interval(left)?;
                Some((least / d, most / d))
            }
            // (`max(a, b)`: at least the greater of their least, and at most the greater of their
            // most, an int's most where one isn't known; `min` the other way round)
            Expr::Call { name, args } if args.len() == 2 && matches!(callee(self.cg, name), "max" | "min" | "__sf_max_int" | "__sf_min_int") => {
                if args.iter().any(|a| self.cg.types.of(a).resolved() != Ty::Int) {
                    return None;
                }
                let (a, b) = (self.interval(&args[0]), self.interval(&args[1]));
                let (int_min, int_max) = (i64::from(i32::MIN), i64::from(i32::MAX));
                if callee(self.cg, name).contains("max") {
                    match (a, b) {
                        (Some(a), Some(b)) => Some((a.0.max(b.0), a.1.max(b.1))),
                        (Some(k), None) | (None, Some(k)) => Some((k.0, int_max)),
                        (None, None) => None,
                    }
                } else {
                    match (a, b) {
                        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1))),
                        (Some(k), None) | (None, Some(k)) => Some((int_min, k.1)),
                        (None, None) => None,
                    }
                }
            }
            // (`c ? a : b` is what either can be)
            Expr::Ternary { then, otherwise, .. } if !self.is_ptr(then) => {
                let (a, b) = (self.interval(then)?, self.interval(otherwise)?);
                Some((a.0.min(b.0), a.1.max(b.1)))
            }
            // (`x & mask` is 0 to the mask, if it isn't negative)
            Expr::Binary { left, op: Token::Ampersand, right } if !self.is_ptr(left) => {
                let mask = CodeGen::constant(right).or_else(|| CodeGen::constant(left)).filter(|m| *m >= 0 && fits(*m))?;
                Some((0, mask))
            }
            _ => None,
        }
    }

    /// The int variables `body` declares (in registers) that stay in one range all through it,
    /// whatever runs when: each value given one is in that range, worked out with the variable
    /// itself in it where it reads itself (Rust's comb sort: `gap` given `n`, 2000, then
    /// `max(gap * 10 div 13, 1)`, stays 0 to 2000, a declaration's 0 among them). Each, with its
    /// range. A loop's counter has a narrower one in the loop's body (see `counters`).
    fn steady_ranges(&mut self, body: &[IRNode]) -> Vec<(String, (i64, i64))> {
        // (what's given: a value, or a declaration's number, 0 if it has none; None for another)
        enum Given<'n> {
            Value(&'n Expr),
            Declared(Option<i64>),
        }
        fn gather<'n>(nodes: &'n [IRNode], values: &mut HashMap<&'n str, Vec<Given<'n>>>, declared: &mut HashSet<&'n str>) {
            for node in nodes {
                match node {
                    IRNode::Assign { name, value } => values.entry(name.as_str()).or_default().push(Given::Value(value)),
                    IRNode::VarDecl(locals) => {
                        for l in locals {
                            declared.insert(l.name.as_str());
                            let number = match &l.init {
                                None => Some(0),
                                Some(Literal::Int(i)) => Some(CodeGen::int(*i)),
                                Some(Literal::Char(c)) => Some(i64::from(*c)),
                                Some(_) => None,
                            };
                            values.entry(l.name.as_str()).or_default().push(Given::Declared(number));
                        }
                    }
                    IRNode::Loop { body, step, .. } => {
                        gather(body, values, declared);
                        gather(step, values, declared);
                    }
                    IRNode::If { then_branch, else_branch, .. } => {
                        gather(then_branch, values, declared);
                        gather(else_branch.as_deref().unwrap_or_default(), values, declared);
                    }
                    _ => {}
                }
            }
        }
        let (mut values, mut declared) = (HashMap::default(), HashSet::default());
        gather(body, &mut values, &mut declared);
        let mut names: Vec<&str> = declared
            .into_iter()
            .filter(|n| matches!(self.vars.get(*n), Some((Place::Reg(_), Ty::Int))) && !self.ranges.contains_key(*n) && !self.fixed.contains_key(*n))
            .collect();
        names.sort();
        let mut found = Vec::new();
        // (again while more are found: one's range may need another's, `stop = n - gap`)
        for _ in 0..4 {
        let before = found.len();
        for &name in &names {
            if found.iter().any(|(known, _)| known == name) {
                continue;
            }
            let given = &values[name];
            // (each in an int's range: a number written that an int can't hold isn't that number)
            let int = |r: (i64, i64)| (r.0 >= i64::from(i32::MIN) && r.1 <= i64::from(i32::MAX)).then_some(r);
            let decl = |this: &Self, v: &Given| -> Option<(i64, i64)> {
                match v {
                    Given::Declared(n) => n.map(|n| (n, n)),
                    Given::Value(e) => this.interval(e).and_then(int),
                }
            };
            let own = |v: &Given| matches!(v, Given::Value(e) if reads_var(e, name));
            // the range of the values that don't read the variable, then those that do, read
            // with it in that range, widened twice at most
            let mut range: Option<(i64, i64)> = None;
            let mut fine = true;
            for v in given.iter().filter(|v| !own(v)) {
                match decl(self, v) {
                    Some((a, b)) => range = Some(range.map_or((a, b), |(x, y)| (x.min(a), y.max(b)))),
                    None => fine = false,
                }
            }
            let (Some(mut range), true) = (range, fine) else { continue };
            let mut steady = false;
            for _ in 0..3 {
                let before = self.ranges.insert(name.to_string(), range);
                let reads: Vec<Option<(i64, i64)>> = given.iter().filter(|v| own(v)).map(|v| decl(self, v)).collect();
                match before {
                    Some(r) => self.ranges.insert(name.to_string(), r),
                    None => self.ranges.remove(name),
                };
                if reads.iter().any(Option::is_none) {
                    break;
                }
                let wider = reads.iter().flatten().fold(range, |(x, y), (a, b)| (x.min(*a), y.max(*b)));
                if wider == range {
                    steady = true;
                    break;
                }
                range = wider;
            }
            // (one only ever given remainders by `m` of itself, `h = (h * 31 + c) % m`, from 0 or
            // more: 0 to m - 1 if that holds, as widening a step at a time never gets there)
            if !steady {
                let unmarked = |e: &'_ Expr| -> Option<i64> {
                    let mut e = e;
                    while let Expr::At { expr, .. } = e {
                        e = expr;
                    }
                    match e {
                        Expr::Binary { op: Token::Percent, right, .. } => CodeGen::constant(right).filter(|m| *m > 0 && fits(*m)),
                        _ => None,
                    }
                };
                let ms: Vec<Option<i64>> = given.iter().filter(|v| own(v)).map(|v| match v {
                    Given::Value(e) => unmarked(e),
                    Given::Declared(_) => None,
                }).collect();
                if let Some(Some(m)) = ms.first().copied()
                    && ms.iter().all(|x| *x == Some(m))
                    && range.0 >= 0
                {
                    let candidate = (0, range.1.max(m - 1));
                    let before = self.ranges.insert(name.to_string(), candidate);
                    let reads: Vec<Option<(i64, i64)>> = given.iter().filter(|v| own(v)).map(|v| decl(self, v)).collect();
                    match before {
                        Some(r) => self.ranges.insert(name.to_string(), r),
                        None => self.ranges.remove(name),
                    };
                    if reads.iter().all(|r| r.is_some_and(|(a, b)| a >= candidate.0 && b <= candidate.1)) {
                        range = candidate;
                        steady = true;
                    }
                }
            }
            if steady {
                self.ranges.insert(name.to_string(), range);
                found.push((name.to_string(), range));
            }
        }
        if found.len() == before {
            break;
        }
        }
        found
    }

    /// For loop `nodes[i]`, `while (p[n] != 0) n++` (C's way to find a string's length), where `p`
    /// holds text written in the code (see `param_texts`) and `n` starts from a number within it:
    /// `n` and where it ends, the text's 0.
    fn text_length(&self, nodes: &[IRNode], i: usize) -> Option<(String, i64)> {
        let IRNode::Loop { cond: Some(Expr::Binary { left, op: Token::BangEqual, right }), body, step } = &nodes[i] else { return None };
        if CodeGen::constant(right) != Some(0) {
            return None;
        }
        let Expr::Unary { op: Token::Star, expr } = &**left else { return None };
        let Expr::Binary { left: base, op: Token::Plus, right: index } = &**expr else { return None };
        let index = match &**index {
            Expr::Bounds { index, .. } => &**index,
            other => other,
        };
        let (Expr::Variable(p), Expr::Variable(n)) = (&**base, index) else { return None };
        let bytes = self.param_texts.get(p)?;
        // (the body, or the step, only counts: `n++`, beside checks of `p` and the marks of
        // where statements are)
        let counts = |nodes: &[IRNode]| {
            let mut steps = 0;
            for node in nodes {
                match node {
                    IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } }
                        if name == n && matches!(&**left, Expr::Variable(v) if v == n) && CodeGen::constant(right) == Some(1) =>
                    {
                        steps += 1
                    }
                    IRNode::Eval(Expr::Call { name, args }) if name == NONNULL && matches!(args.first(), Some(Expr::Variable(v)) if v == p) => {}
                    other if marker(other) => {}
                    _ => return None,
                }
            }
            Some(steps)
        };
        if counts(body)? + counts(step)? != 1 || !matches!(self.vars.get(n), Some((Place::Reg(_), Ty::Int))) {
            return None;
        }
        let start = *self.starts(nodes, i).get(n)?;
        usize::try_from(start).ok().filter(|s| *s <= bytes.len())?;
        Some((n.clone(), bytes.len() as i64))
    }

    /// From `nodes[i]`: `if`s that each return a number when an int variable is one of some
    /// numbers (`if (c == 'a' || c == 'A' || c == 'h') return LEFT;`), then a `return` of a number
    /// for any other: the last statement's place, the variable, the least of the numbers tested,
    /// the number returned for each from there (each a byte) and the one for the rest. Only
    /// where there are four or more, no more than 256 apart; the first `if` that tests one is the
    /// one that counts, as when they run in turn.
    fn lookup<'n>(&self, nodes: &'n [IRNode], i: usize) -> Option<(usize, &'n str, i64, Vec<i64>, i64)> {
        fn tested<'e>(cond: &'e Expr, out: &mut Vec<(&'e str, i64)>) -> bool {
            match cond {
                Expr::Binary { left, op: Token::OrOr, right } => tested(left, out) && tested(right, out),
                Expr::Binary { left, op: Token::EqualEqual, right } => match (&**left, &**right, CodeGen::constant(right), CodeGen::constant(left)) {
                    (Expr::Variable(v), _, Some(c), _) | (_, Expr::Variable(v), _, Some(c)) => {
                        out.push((v.as_str(), c));
                        true
                    }
                    _ => false,
                },
                _ => false,
            }
        }
        let returned = |nodes: &[IRNode]| -> Option<i64> {
            let mut rest = nodes.iter().filter(|n| !marker(n));
            match (rest.next(), rest.next()) {
                (Some(IRNode::Return(Some(e))), None) => CodeGen::constant(e),
                _ => None,
            }
        };
        let mut x: Option<&str> = None;
        let mut pairs: Vec<(i64, i64)> = Vec::new();
        let mut k = i;
        while k < nodes.len() {
            let node = &nodes[k];
            if marker(node) {
                k += 1;
                continue;
            }
            match node {
                IRNode::If { cond, then_branch, else_branch: None } => {
                    let mut tests = Vec::new();
                    if !tested(cond, &mut tests) {
                        return None;
                    }
                    let value = returned(then_branch)?;
                    for (v, c) in tests {
                        if *x.get_or_insert(v) != v {
                            return None;
                        }
                        if !pairs.iter().any(|(known, _)| *known == c) {
                            pairs.push((c, value));
                        }
                    }
                }
                IRNode::Return(Some(e)) => {
                    let otherwise = CodeGen::constant(e)?;
                    let x = x?;
                    let (first, last) = (pairs.iter().map(|p| p.0).min()?, pairs.iter().map(|p| p.0).max()?);
                    let byte = |v: i64| (-128..=127).contains(&v);
                    if pairs.len() < 4 || last - first >= 256 || !byte(otherwise) || !pairs.iter().all(|(_, v)| byte(*v)) {
                        return None;
                    }
                    if !matches!(self.vars.get(x), Some((Place::Reg(_), Ty::Int))) || self.f.float[self.result] || !matches!(self.returns, Type::Int) {
                        return None;
                    }
                    let mut table = vec![otherwise; (last - first + 1) as usize];
                    for (c, v) in &pairs {
                        table[(c - first) as usize] = *v;
                    }
                    return Some((k, x, first, table, otherwise));
                }
                _ => return None,
            }
            k += 1;
        }
        None
    }

    /// Returns what `lookup` found: `x - first`, unsigned, past the table's end gives `otherwise`,
    /// else the table's byte there (a global's data, the same bytes made once).
    fn looked_up(&mut self, x: &str, first: i64, table: Vec<i64>, otherwise: i64) {
        let bytes: Vec<u8> = table.iter().map(|v| *v as i8 as u8).collect();
        let signed = table.iter().any(|v| *v < 0);
        let symbol = self.cg.table(bytes.clone());
        let value = self.read(x);
        let value = self.reg(value, false);
        let at = self.v(false);
        self.emit(Ins::Bin { op: BinOp::Sub, wide: false, dst: at, a: value, b: Op::I(first) });
        let (inside, outside) = (self.block(), self.block());
        self.compare_branch(Cc::A, false, Op::R(at), Op::I(bytes.len() as i64 - 1), outside, inside);
        self.start(inside);
        let index = self.range(Op::R(at), bytes.len() as i64, "", false);
        let Op::R(index) = index else { unreachable!("an index in a register") };
        let base = self.v(true);
        self.emit(Ins::Lea { dst: base, addr: Addr::at(Base::Symbol(symbol), 0) });
        let byte = self.v(false);
        self.emit(Ins::Load { dst: byte, addr: Addr { base: Base::Reg(base), index: Some((index, 1)), disp: 0 }, size: 1, signed });
        let result = self.result;
        self.mov(result, Op::R(byte));
        let exit = self.exit;
        self.jump(exit);
        self.start(outside);
        self.mov(result, Op::I(otherwise));
        self.jump(exit);
        // (what follows can't be reached)
        let after = self.block();
        self.start(after);
    }

    /// Whether `e`, `cond ? then : otherwise`, is the less or the greater of two ints, the very two
    /// compared, neither of which calls anything (see `expr`).
    fn min_max(&self, e: &Expr, cond: &Expr, then: &Expr, otherwise: &Expr) -> bool {
        let Expr::Binary { left, op, right } = cond else { return false };
        if self.is_float(e) || !is_comparison(op) || self.is_float(left) || self.is_float(right) || calls_anything(left) || calls_anything(right) {
            return false;
        }
        let key = |e: &Expr| without_places(&format!("{e:?}"));
        let (l, r, t, o) = (key(left), key(right), key(then), key(otherwise));
        (t == l && o == r) || (t == r && o == l)
    }

    /// Loop `nodes[i]`, if it and a loop in it count over a few numbers each (from a number up to
    /// a number, by 1), and the inner one's body skips a round when a variable that's another
    /// one plus a counter is out of a range (Mines' `nx = x + dx; ny = y + dy; if (nx < 0 ||
    /// nx >= SIZE || ny < 0 || ny >= SIZE) continue;`): where the others are such that the test
    /// can't hold for any counter (`x` 1 to SIZE - 2, and `y`), the loops without the test. The
    /// condition for that, the counters' first values given again, and those loops. The others
    /// must be ints in registers the loops don't change.
    fn versioned(&self, nodes: &[IRNode], i: usize) -> Option<(Expr, Vec<IRNode>, IRNode, Vec<(String, (i64, i64))>)> {
        // (a loop counting by 1 from a number to a number, a few rounds: its counter, the least
        // and the most it is in the body)
        let counted = |nodes: &[IRNode], i: usize| -> Option<(String, i64, i64)> {
            let IRNode::Loop { cond: Some(Expr::Binary { left, op, right }), body, step } = &nodes[i] else { return None };
            let Expr::Variable(c) = &**left else { return None };
            let limit = CodeGen::constant(right)?;
            let most = match op {
                Token::Less => limit - 1,
                Token::LessEqual => limit,
                _ => return None,
            };
            let steps = matches!(&step[..], [IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } }]
                if name == c && matches!(&**left, Expr::Variable(v) if v == c) && CodeGen::constant(right) == Some(1));
            let least = *self.starts(nodes, i).get(c)?;
            (steps && !assigns(body, c) && least <= most && most - least <= 8 && matches!(self.vars.get(c), Some((Place::Reg(_), Ty::Int)))).then(|| (c.clone(), least, most))
        };
        let outer = counted(nodes, i)?;
        let IRNode::Loop { body: outer_body, .. } = &nodes[i] else { return None };
        // the inner loop: the outer body's one loop, after what gives its counter its first value
        let loops: Vec<usize> = (0..outer_body.len()).filter(|k| matches!(outer_body[*k], IRNode::Loop { .. })).collect();
        let [inner_at] = loops[..] else { return None };
        let inner = counted(outer_body, inner_at)?;
        let IRNode::Loop { body: inner_body, .. } = &outer_body[inner_at] else { return None };
        let counters = [outer.clone(), inner.clone()];
        let range_of = |c: &str| counters.iter().find(|(n, ..)| n == c).map(|(_, a, b)| (*a, *b));
        // the variables the body gives `other + counter` before the test
        let mut sums: HashMap<&str, (&str, &str)> = HashMap::default();
        let mut test = None;
        for (k, node) in inner_body.iter().enumerate() {
            match node {
                _ if marker(node) => {}
                IRNode::VarDecl(_) => {}
                IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } } => {
                    let (Expr::Variable(a), Expr::Variable(b)) = (&**left, &**right) else { return None };
                    let (other, counter) = if range_of(b).is_some() { (a, b) } else if range_of(a).is_some() { (b, a) } else { return None };
                    sums.insert(name.as_str(), (other.as_str(), counter.as_str()));
                }
                IRNode::If { cond, then_branch, else_branch: None }
                    if matches!(then_branch.iter().filter(|n| !marker(n)).collect::<Vec<_>>()[..], [IRNode::Continue(0)]) =>
                {
                    test = Some((k, cond));
                    break;
                }
                _ => return None,
            }
        }
        let (at, cond) = test?;
        // each part of the test: a sum below or above a number; the least or the most the other
        // can be for it never to hold, for each other (in the order they come)
        let mut bounds: Vec<(&str, Option<i64>, Option<i64>)> = Vec::new();
        let mut todo = vec![cond];
        while let Some(e) = todo.pop() {
            match e {
                Expr::Binary { left, op: Token::OrOr, right } => todo.extend([&**right, &**left]),
                Expr::Binary { left, op, right } => {
                    let (Expr::Variable(t), Some(n)) = (&**left, CodeGen::constant(right)) else { return None };
                    let (other, counter) = *sums.get(t.as_str())?;
                    let (least, most) = range_of(counter)?;
                    let fine = matches!(self.vars.get(other), Some((Place::Reg(_), Ty::Int))) && !assigns(outer_body, other) && range_of(other).is_none();
                    if !fine {
                        return None;
                    }
                    // (`t < n` never: other + least >= n; `t <= n`: other + least > n; `t >= n`
                    // never: other + most < n; `t > n`: other + most <= n)
                    let (low, high) = match op {
                        Token::Less => (Some(n - least), None),
                        Token::LessEqual => (Some(n - least + 1), None),
                        Token::GreaterEqual => (None, Some(n - most - 1)),
                        Token::Greater => (None, Some(n - most)),
                        _ => return None,
                    };
                    if !low.into_iter().chain(high).all(fits) {
                        return None;
                    }
                    let k = match bounds.iter().position(|(o, ..)| *o == other) {
                        Some(k) => k,
                        None => {
                            bounds.push((other, None, None));
                            bounds.len() - 1
                        }
                    };
                    let b = &mut bounds[k];
                    b.1 = b.1.max(low);
                    b.2 = match (b.2, high) {
                        (Some(x), Some(y)) => Some(x.min(y)),
                        (x, y) => x.or(y),
                    };
                }
                _ => return None,
            }
        }
        // (`x >= 1 && x <= 14`, each other's two together, the least first: one unsigned compare)
        let mut parts = Vec::new();
        let mut known = Vec::new();
        for (other, low, high) in &bounds {
            let had = self.ranges.get(*other).copied().unwrap_or((i64::from(i32::MIN), i64::from(i32::MAX)));
            let range = (low.map_or(had.0, |l| l.max(had.0)), high.map_or(had.1, |h| h.min(had.1)));
            if range.0 > range.1 {
                return None;
            }
            known.push((other.to_string(), range));
            for (op, bound) in [(Token::GreaterEqual, *low), (Token::LessEqual, *high)] {
                if let Some(bound) = bound {
                    parts.push(Expr::Binary { left: Part::new(Expr::Variable(other.to_string())), op, right: Part::new(Expr::Literal(Literal::Int(bound))) });
                }
            }
        }
        let guard = parts.into_iter().reduce(|a, b| Expr::Binary { left: Part::new(a), op: Token::AndAnd, right: Part::new(b) })?;
        // the loops without the test; and where they read a sum, `other + counter` (an address
        // like `(y + dy) * SIZE + x + dx` is the row's, worked out once, and a number, and in
        // range where the others are) if nothing else gives it a value or takes its address
        let mut fast = nodes[i].clone();
        let IRNode::Loop { body: ref mut fast_outer, .. } = fast else { unreachable!() };
        let IRNode::Loop { body: ref mut fast_inner, .. } = fast_outer[inner_at] else { unreachable!() };
        fast_inner.remove(at);
        let addressed = pointed(inner_body);
        let mut rest: Vec<IRNode> = fast_inner.split_off(at);
        for (sum, (other, counter)) in &sums {
            if assigns(&rest, sum) || addressed.contains(*sum) || assigns(outer_body, other) {
                continue;
            }
            let value = Expr::Binary { left: Part::new(Expr::Variable(other.to_string())), op: Token::Plus, right: Part::new(Expr::Variable(counter.to_string())) };
            fn replaced(e: &mut Expr, name: &str, value: &Expr) {
                if matches!(e, Expr::Variable(v) if v == name) {
                    *e = value.clone();
                    return;
                }
                for c in crate::frontend::optimize::children_mut(e) {
                    replaced(c, name, value);
                }
            }
            crate::frontend::cells::exprs_mut(&mut rest, &mut |e| replaced(e, sum, &value));
        }
        fast_inner.extend(rest);
        let starts = vec![IRNode::Assign { name: outer.0.clone(), value: Expr::Literal(Literal::Int(outer.1)) }];
        Some((guard, starts, fast, known))
    }

    /// Whether a loop only counts: `while i < n {} i += 1` (`for i in 0..n` with nothing left in
    /// it, a drop's of values that have nothing to let go of: see `__sf_forget`), `i` an int
    /// and `n` an int variable the loop leaves as it is or a number. It ends, with `i` at `n` if
    /// it was below: see `stmt`.
    fn idle(&self, cond: &Expr, body: &[IRNode], step: &[IRNode]) -> bool {
        let Expr::Binary { left, op: Token::Less, right } = cond else { return false };
        let Expr::Variable(counter) = &**left else { return false };
        let int = |name: &str| matches!(self.vars.get(name), Some((_, Ty::Int)));
        let limit = match &**right {
            Expr::Literal(Literal::Int(n)) => i32::try_from(*n).is_ok(),
            Expr::Variable(n) => n != counter && int(n),
            _ => false,
        };
        let [IRNode::Assign { name, value: Expr::Binary { left: stepped, op: Token::Plus, right: by } }] = step else { return false };
        limit
            && int(counter)
            && name == counter
            && matches!(&**stepped, Expr::Variable(v) if v == counter)
            && CodeGen::constant(by) == Some(1)
            && body.iter().all(|node| matches!(node, IRNode::Eval(e) if matches!(bare(e), Expr::Literal(_))))
    }

    /// A loop that halves an even number and does something that leaves it even to an odd one,
    /// counting the rounds, until it's an odd number (Collatz's `while (n != 1) { if (n % 2 == 0)
    /// n = n div 2; else n = 3 * n + 1; steps++; }`): see `halving_loop`. The number and the
    /// counters must be ints in registers; what's done to an odd number `a * n + b`, `a` and `b`
    /// odd numbers.
    fn halving<'h>(&self, cond: &Expr, body: &'h [IRNode]) -> Option<Halving<'h>> {
        let int_reg = |v: &str| matches!(self.vars.get(v), Some((Place::Reg(_), Ty::Int))) && !self.fixed.contains_key(v);
        let (n, c) = match cond {
            Expr::Binary { left, op: Token::BangEqual, right } => match (bare(left), bare(right)) {
                (Expr::Variable(n), r) => (n, CodeGen::constant(r)?),
                (l, Expr::Variable(n)) => (n, CodeGen::constant(l)?),
                _ => return None,
            },
            _ => return None,
        };
        if c % 2 == 0 || !int_reg(n) {
            return None;
        }
        let is_n = |e: &Expr| matches!(bare(e), Expr::Variable(v) if v == n);
        let mut test = None;
        let mut counters: Vec<String> = Vec::new();
        for node in body.iter().filter(|node| !marker(node)) {
            match node {
                IRNode::If { cond, then_branch, else_branch: Some(else_branch) } if test.is_none() => test = Some((cond, &then_branch[..], &else_branch[..])),
                IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } }
                    if name != n
                        && int_reg(name)
                        && !counters.contains(name)
                        && matches!((bare(left), bare(right)), (Expr::Variable(v), Expr::Literal(Literal::Int(1))) | (Expr::Literal(Literal::Int(1)), Expr::Variable(v)) if v == name) =>
                {
                    counters.push(name.clone())
                }
                _ => return None,
            }
        }
        let (parity, then_branch, else_branch) = test?;
        // (whether the test holds for the even numbers: `n % 2 == 0`, `(n & 1) == 0`; for the odd
        // ones, `n % 2 != 0`, `(n & 1) == 1`; not `n % 2 == 1`, which a negative one isn't)
        let Expr::Binary { left, op, right } = bare(parity) else { return None };
        let rem = match bare(left) {
            Expr::Binary { left: x, op: Token::Percent, right: m } if is_n(x) && CodeGen::constant(m) == Some(2) => true,
            Expr::Binary { left: x, op: Token::Ampersand, right: m } if is_n(x) && CodeGen::constant(m) == Some(1) => false,
            _ => return None,
        };
        let even = match (op, CodeGen::constant(right)?) {
            (Token::EqualEqual, 0) => true,
            (Token::BangEqual, 0) => false,
            (Token::EqualEqual, 1) if !rem => false,
            (Token::BangEqual, 1) if !rem => true,
            _ => return None,
        };
        let (halves, odd) = if even { (then_branch, else_branch) } else { (else_branch, then_branch) };
        let only = |nodes: &'h [IRNode]| -> Option<&'h Expr> {
            let real: Vec<&IRNode> = nodes.iter().filter(|node| !marker(node)).collect();
            match real[..] {
                [IRNode::Assign { name, value }] if name == n => Some(bare(value)),
                _ => None,
            }
        };
        // the even one halved: `n div 2`, `n >> 1`
        let half = match only(halves)? {
            Expr::Binary { left, op: Token::IntDiv, right } => is_n(left) && CodeGen::constant(right) == Some(2),
            Expr::Binary { left, op: Token::Shr, right } => is_n(left) && CodeGen::constant(right) == Some(1),
            _ => false,
        };
        // the odd one `a * n + b`: even (an odd number times an odd one is odd, and so it is as 32
        // bits)
        let odd_number = |e: &Expr| CodeGen::constant(e).is_some_and(|c| c % 2 != 0);
        let product = |e: &Expr| match bare(e) {
            Expr::Binary { left, op: Token::Star, right } => (odd_number(left) && is_n(right)) || (is_n(left) && odd_number(right)),
            _ => false,
        };
        let stepped = match only(odd)? {
            Expr::Binary { left, op: Token::Plus, right } => (product(left) && odd_number(right)) || (odd_number(left) && product(right)),
            Expr::Binary { left, op: Token::Minus, right } => product(left) && odd_number(right),
            _ => false,
        };
        (half && stepped).then(|| Halving { n: n.clone(), parity, even, odd, counters })
    }

    /// The loop `halving` finds, with each run of halvings at once: an even number is that
    /// number's 0 bits at its end shifted out (`tzcnt`, `sar`), the counters given as many; and
    /// after an odd number's step, which leaves it even, that follows. What it gives each variable
    /// is what the rounds one at a time do: those in a run see an even number, never the odd one
    /// the loop ends at, nor an odd number's step; and the shifts are exact. (A 0 is halved
    /// forever, as before: what `tzcnt` gives for 0 shifts nothing out of it.) No branch for
    /// each halving, which a processor can't foresee.
    fn halving_loop(&mut self, cond: &Expr, halving: Halving) {
        let exit = self.block();
        self.depth += 1;
        let (test, odd, run) = (self.block(), self.block(), self.block());
        self.counted.clear();
        self.once = false;
        self.test_ranges.clear();
        self.test_first.clear();
        self.branch(cond, test, exit);
        self.start(test);
        if halving.even {
            self.branch(halving.parity, run, odd);
        } else {
            self.branch(halving.parity, odd, run);
        }
        self.start(odd);
        self.stmts(halving.odd);
        for counter in &halving.counters {
            let value = self.read(counter);
            let a = self.reg(value, false);
            let sum = self.v(false);
            self.emit(Ins::Bin { op: BinOp::Add, wide: false, dst: sum, a, b: Op::I(1) });
            self.assign(counter, Op::R(sum));
        }
        self.jump(run);
        self.start(run);
        let value = self.read(&halving.n);
        let a = self.reg(value, false);
        let zeros = self.v(false);
        self.emit(Ins::Ctz { wide: false, dst: zeros, a });
        let shifted = self.v(false);
        self.emit(Ins::Shift { left: false, wide: false, dst: shifted, a, count: Op::R(zeros) });
        self.assign(&halving.n, Op::R(shifted));
        for counter in &halving.counters {
            let value = self.read(counter);
            let a = self.reg(value, false);
            let sum = self.v(false);
            self.emit(Ins::Bin { op: BinOp::Add, wide: false, dst: sum, a, b: Op::R(zeros) });
            self.assign(counter, Op::R(sum));
        }
        self.branch(cond, test, exit);
        self.depth -= 1;
        self.start(exit);
    }

    /// Loop `nodes[i]`, if it's `for (j = ...; j < L; j++) { sum = s; for (k = k0; k < K; k++)
    /// sum += e; c[x] = sum; }` (`L`, `s`, `k0` and `K` the same all through, `e` reading
    /// elements of arrays at indexes made of `j`, `k`, numbers and ints the same all through,
    /// with `+`, `-` and `*`, `x` such an index without `k`; ints or doubles): `JAM` rounds of it
    /// at once (see `jam`).
    fn jammed(&self, nodes: &[IRNode], i: usize) -> Option<Jam> {
        let IRNode::Loop { cond: Some(Expr::Binary { left, op: Token::Less, right: limit }), body, step } = &nodes[i] else { return None };
        let Expr::Variable(j) = &**left else { return None };
        let steps = |step: &[IRNode], c: &str| {
            matches!(step, [IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } }]
                if name == c && matches!(&**left, Expr::Variable(v) if v == c) && CodeGen::constant(right) == Some(1))
        };
        if !steps(step, j) || !matches!(self.vars.get(j), Some((Place::Reg(_), Ty::Int))) || self.fixed.contains_key(j) {
            return None;
        }
        let mut changed = HashSet::default();
        assigned_names(body, &mut changed);
        changed.insert(j.clone());
        if self.is_ptr(limit) || !self.invariant(limit, &changed) {
            return None;
        }
        // (the limit less JAM - 1, which mustn't go past the least int: see `jam`)
        let jam_limit = match CodeGen::constant(limit) {
            Some(l) => Expr::Literal(Literal::Int(l - (JAM - 1))),
            None => Expr::Binary { left: limit.clone(), op: Token::Minus, right: Part::new(Expr::Literal(Literal::Int(JAM - 1))) },
        };
        let real: Vec<&IRNode> = body.iter().filter(|n| !marker(n)).collect();
        // the sum and the inner counter, declared (and given a value) before the inner loop
        let at = real.iter().position(|n| matches!(n, IRNode::Loop { .. }))?;
        let IRNode::Loop { cond: Some(Expr::Binary { left: k_left, op: k_op @ (Token::Less | Token::LessEqual), right: k_limit }), body: inner, step: k_step } = real[at] else { return None };
        let Expr::Variable(k) = &**k_left else { return None };
        if !steps(k_step, k) || !matches!(self.vars.get(k), Some((Place::Reg(_), Ty::Int))) || self.is_ptr(k_limit) || !self.invariant(k_limit, &changed) {
            return None;
        }
        let inner_real: Vec<&IRNode> = inner.iter().filter(|n| !marker(n)).collect();
        let nonnull = |n: &IRNode| matches!(n, IRNode::Eval(Expr::Call { name, args }) if name == NONNULL && matches!(&args[..], [p, _] if self.invariant(p, &changed)));
        let sums: Vec<&IRNode> = inner_real.iter().copied().filter(|n| !nonnull(n)).collect();
        let [IRNode::Assign { name: sum, value: Expr::Binary { left: l, op: Token::Plus, right: r } }] = sums[..] else { return None };
        let e: &Expr = match (&**l, &**r) {
            (Expr::Variable(v), e) if v == sum => e,
            (e, Expr::Variable(v)) if v == sum => e,
            _ => return None,
        };
        let ty = match self.vars.get(sum) {
            Some((Place::Reg(_), ty)) if matches!(ty, Ty::Int | Ty::Float) => ty.clone(),
            _ => return None,
        };
        // what the sum and the counter start from
        let mut sum_first: Option<Expr> = None;
        let mut k_first: Option<Expr> = None;
        for n in &real[..at] {
            match n {
                IRNode::VarDecl(locals) => {
                    for l in locals {
                        let given = l.init.clone().map(Expr::Literal);
                        if l.name == *sum {
                            sum_first = given.or(Some(Expr::Literal(if ty == Ty::Float { Literal::Float(0.0) } else { Literal::Int(0) })));
                        } else if l.name == *k {
                            k_first = given.or(Some(Expr::Literal(Literal::Int(0))));
                        } else {
                            return None;
                        }
                    }
                }
                IRNode::Assign { name, value } if name == sum && self.invariant(value, &changed) => sum_first = Some(value.clone()),
                IRNode::Assign { name, value } if name == k && self.invariant(value, &changed) => k_first = Some(value.clone()),
                _ => return None,
            }
        }
        let (sum_first, k_first) = (sum_first?, k_first?);
        if self.is_ptr(&k_first) {
            return None;
        }
        // after the inner loop: checks, and the store of the sum
        let mut store = None;
        for n in &real[at + 1..] {
            match n {
                _ if nonnull(n) => {}
                IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, value: Expr::Variable(v) } if v == sum && store.is_none() => store = Some(&**expr),
                _ => return None,
            }
        }
        let store = store?;
        // every element read and the one written: a pointer the same all through, and an index
        // made of `j`, `k` and what's the same
        let mut reads = Vec::new();
        if !self.jam_sum(e, j, k, &changed, &ty, &mut reads) {
            return None;
        }
        let written = self.jam_element(store, j, k, &changed)?;
        if written.1.terms.iter().any(|t| t.counter == 2) {
            return None;
        }
        Some(Jam {
            j: j.clone(),
            k: k.clone(),
            sum: sum.clone(),
            ty,
            limit: (**limit).clone(),
            jam_limit,
            k_first,
            k_limit: (**k_limit).clone(),
            k_inclusive: *k_op == Token::LessEqual,
            sum_first,
            node: nodes[i].clone(),
            reads,
            written,
        })
    }

    /// Whether `e` is a sum's term `jammed` takes: elements read (each put in `reads`), numbers,
    /// and values the same all through, with `+`, `-` and `*`, of the sum's type.
    fn jam_sum(&self, e: &Expr, j: &str, k: &str, changed: &HashSet<String>, ty: &Ty, reads: &mut Vec<(Expr, Affine, Option<i64>)>) -> bool {
        if self.cg.types.of(e).resolved() != *ty {
            return false;
        }
        match e {
            Expr::At { expr, .. } => self.jam_sum(expr, j, k, changed, ty, reads),
            Expr::Unary { op: Token::Star, expr } => match self.jam_element(expr, j, k, changed) {
                Some(read) => {
                    reads.push(read);
                    true
                }
                None => false,
            },
            Expr::Binary { left, op: Token::Plus | Token::Minus | Token::Star, right } => {
                self.jam_sum(left, j, k, changed, ty, reads) && self.jam_sum(right, j, k, changed, ty, reads)
            }
            Expr::Literal(_) => true,
            _ => !self.is_ptr(e) && self.invariant(e, changed),
        }
    }

    /// The pointer and the index of element `*address`, if `jammed` takes it: a pointer
    /// variable, or a variable of the function's own in its frame, and an index made of `j`, `k`,
    /// numbers and ints the same all through.
    fn jam_element(&self, address: &Expr, j: &str, k: &str, changed: &HashSet<String>) -> Option<(Expr, Affine, Option<i64>)> {
        let Expr::Binary { left, op: Token::Plus, right } = address else { return None };
        let (pointer, index) = if self.is_ptr(left) { (&**left, &**right) } else { (&**right, &**left) };
        let pointer = match pointer {
            Expr::Variable(v) if matches!(self.vars.get(v), Some((Place::Reg(_), _))) && !changed.contains(v) => pointer,
            Expr::Cast { expr, .. } if matches!(&**expr, Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(v) if matches!(self.vars.get(v), Some((Place::Slot(_), _))) && self.unshared.contains(v))) => pointer,
            _ => return None,
        };
        // (an index checked against the array's length: in range all through, as `jam` makes sure)
        let (index, len) = match index {
            Expr::Call { name, args } if name == INDEX => match &args[..] {
                [index, len, Expr::Literal(Literal::String(_))] => (index, Some(CodeGen::constant(len)?)),
                _ => return None,
            },
            other => (other, None),
        };
        let affine = Affine::of(index, j, k, &|e| !self.is_ptr(e) && self.invariant(e, changed))?;
        Some((pointer.clone(), affine, len))
    }

    /// `jammed`'s loop: the rounds of `JAM` at a time while that many are left, if nothing written
    /// overlaps anything read (each element's address checked, its first and last, `j` from where
    /// it is to `L - 1` and `k` from `k0` to `K - 1`; or apart for good: an array of the function's
    /// own that nothing else knows the address of and a pointer, or two such arrays). Each round's
    /// sum is its own variable, worked out in the order the loop works it out, so it's the same;
    /// the elements are read in another order, which, with nothing stored among them, makes no
    /// difference.
    fn jam(&mut self, jam: Jam) {
        let skip = self.block();
        // the ends of `j` and `k`, as 64 bits
        let j_now = {
            let value = self.read(&jam.j);
            self.wide(value)
        };
        let limit = self.expr(&jam.limit);
        // (a limit taken JAM - 1 from in the jammed loop's test: the least int plus that, or more)
        if let Op::R(_) = limit {
            let next = self.block();
            self.compare_branch(Cc::Ge, false, limit, Op::I(i64::from(i32::MIN) + JAM - 1), next, skip);
            self.start(next);
        }
        let j_last = self.wide_plus(limit, -1);
        let k_first = {
            let value = self.expr(&jam.k_first);
            self.wide(value)
        };
        let k_limit = self.expr(&jam.k_limit);
        let k_last = self.wide_plus(k_limit, if jam.k_inclusive { 0 } else { -1 });
        let size = if jam.ty == Ty::Float { 8 } else { 4 };
        let own = |this: &Self, p: &Expr| matches!(p, Expr::Cast { .. }) && !this.is_ptr_var(p);
        let mut ranges: Vec<(V, V)> = Vec::new();
        let range_of = |this: &mut Self, (pointer, affine, len): &(Expr, Affine, Option<i64>)| -> (V, V) {
            // (the least and the greatest index: each term's least and greatest, at the ends of its
            // counter; in an int's range, so the loop's 32-bit index is the same)
            let (mut least, mut most) = {
                let (a, b) = (this.v(true), this.v(true));
                this.emit(Ins::Mov { dst: a, src: Op::I(0) });
                this.emit(Ins::Mov { dst: b, src: Op::I(0) });
                (a, b)
            };
            for t in &affine.terms {
                // (the term with its counter 1: its number times its value)
                let mut value = this.v(true);
                this.emit(Ins::Mov { dst: value, src: Op::I(t.by) });
                if let Some(f) = &t.factor {
                    let f = this.expr(f);
                    let f = this.wide(f);
                    let f = this.reg(f, true);
                    let times = this.v(true);
                    this.emit(Ins::Bin { op: BinOp::Mul, wide: true, dst: times, a: value, b: Op::R(f) });
                    value = times;
                }
                let (low, high) = match t.counter {
                    1 => (this.wide(j_now), j_last),
                    2 => (k_first, k_last),
                    _ => {
                        for end in [&mut least, &mut most] {
                            let sum = this.v(true);
                            this.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: sum, a: *end, b: Op::R(value) });
                            *end = sum;
                        }
                        continue;
                    }
                };
                let at_low = this.v(true);
                let low = this.reg(low, true);
                this.emit(Ins::Bin { op: BinOp::Mul, wide: true, dst: at_low, a: value, b: Op::R(low) });
                let at_high = this.v(true);
                let high = this.reg(high, true);
                this.emit(Ins::Bin { op: BinOp::Mul, wide: true, dst: at_high, a: value, b: Op::R(high) });
                // (the less and the greater of the two)
                let (less, greater) = (this.v(true), this.v(true));
                this.emit(Ins::Mov { dst: less, src: Op::R(at_low) });
                this.emit(Ins::Cmov { cc: Cc::G, wide: true, cmp: Cmp::Regs(at_low, Op::R(at_high)), dst: less, yes: at_high, no: less, long: false });
                this.emit(Ins::Mov { dst: greater, src: Op::R(at_low) });
                this.emit(Ins::Cmov { cc: Cc::L, wide: true, cmp: Cmp::Regs(at_low, Op::R(at_high)), dst: greater, yes: at_high, no: greater, long: false });
                let (l, m) = (this.v(true), this.v(true));
                this.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: l, a: least, b: Op::R(less) });
                this.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: m, a: most, b: Op::R(greater) });
                least = l;
                most = m;
            }
            // (and, for an index checked, in the array: no check fails then)
            let (low, high) = match len {
                Some(len) => (0, len - 1),
                None => (i64::from(i32::MIN), i64::from(i32::MAX)),
            };
            for (end, bound, cc) in [(least, low, Cc::Ge), (most, high, Cc::Le)] {
                let next = this.block();
                this.compare_branch(cc, true, Op::R(end), Op::I(bound), next, skip);
                this.start(next);
            }
            // the bytes: from the pointer plus the least times the size, to the greatest's end
            let base = {
                let value = this.expr(pointer);
                this.reg(value, true)
            };
            let from = this.v(true);
            this.emit(Ins::Lea { dst: from, addr: Addr { base: Base::Reg(base), index: Some((least, size)), disp: 0 } });
            let to = this.v(true);
            this.emit(Ins::Lea { dst: to, addr: Addr { base: Base::Reg(base), index: Some((most, size)), disp: size } });
            (from, to)
        };
        let written = range_of(self, &jam.written);
        for read in &jam.reads {
            let apart = !own(self, &read.0) ^ !own(self, &jam.written.0) && format!("{:?}", read.0) != format!("{:?}", jam.written.0);
            let both_own = own(self, &read.0) && own(self, &jam.written.0) && format!("{:?}", read.0) != format!("{:?}", jam.written.0);
            if apart || both_own {
                continue;
            }
            let read = range_of(self, read);
            ranges.push(read);
        }
        // (apart: the written bytes end before the read ones start, or start after they end)
        for (from, to) in ranges {
            let (before, next) = (self.block(), self.block());
            self.compare_branch(Cc::Be, true, Op::R(written.1), Op::R(from), next, before);
            self.start(before);
            self.compare_branch(Cc::Be, true, Op::R(to), Op::R(written.0), next, skip);
            self.start(next);
        }
        // the loop, JAM rounds at a time: a sum for each, the first round's index `j`, the next
        // ones' `j + 1`, ...
        let sums: Vec<String> = (0..JAM).map(|n| format!("{}.jam{n}", jam.sum)).collect();
        for name in &sums {
            let place = if jam.ty == Ty::Float { Place::Reg(self.float_variable()) } else { Place::Reg(self.variable(false)) };
            self.vars.insert(name.clone(), (place, jam.ty.clone()));
            self.cg.types.made_var(name, jam.ty.clone());
        }
        let IRNode::Loop { body, .. } = &jam.node else { unreachable!() };
        // (round `j + n`'s: each element's index that index and `n` times what `j` is multiplied
        // by in it, so the rounds' elements are from one index and a number apart; the sum its own)
        let pointer = |e: &Expr| self.is_ptr(e);
        let moved = |e: &Expr, n: i64, sum: &str| -> Expr {
            let mut e = e.clone();
            fn walk(e: &mut Expr, j: &str, k: &str, n: i64, old: &str, sum: &str, pointer: &dyn Fn(&Expr) -> bool) {
                match e {
                    Expr::Unary { op: Token::Star, expr } if n != 0 => {
                        if let Expr::Binary { left, op: Token::Plus, right } = &mut **expr {
                            let at_left = pointer(left);
                            // (an index not checked, moved by a number: the pointer moved instead,
                            // so the rounds' elements are at one index, a number of bytes apart,
                            // `[b + r*4 + 12]`; the index is in an int's range in every round, as
                            // `jam` makes sure, so that's the same element)
                            {
                                let (pointer_side, index_side): (&mut Part<Expr>, &mut Part<Expr>) = if at_left { (left, right) } else { (right, left) };
                                let checked = matches!(&**index_side, Expr::Call { name, .. } if name == INDEX);
                                let by = Affine::of(index_side, j, k, &|e| !names_in(e, j) && !names_in(e, k)).and_then(|a| a.number_by(1));
                                if !checked && let Some(by) = by.filter(|b| *b != 0) {
                                    let old = std::mem::replace(pointer_side, Part::new(Expr::Literal(Literal::Int(0))));
                                    *pointer_side = Part::new(Expr::Binary { left: old, op: Token::Plus, right: Part::new(Expr::Literal(Literal::Int(n * by))) });
                                    return;
                                }
                            }
                            let index: &mut Part<Expr> = if at_left { right } else { left };
                            let index: &mut Expr = match &mut **index {
                                Expr::Call { name, args } if name == INDEX && !args.is_empty() => &mut args[0],
                                other => other,
                            };
                            // (anything without the counters in it is the same from round to round)
                            fn names(e: &Expr, v: &str) -> bool {
                                matches!(e, Expr::Variable(x) if x == v) || crate::frontend::optimize::children(e).into_iter().any(|c| names(c, v))
                            }
                            let affine = Affine::of(index, j, k, &|e| !names(e, j) && !names(e, k));
                            let offset = match affine.as_ref().map(|a| (a.number_by(1), a.by_expr(1))) {
                                Some((Some(0), _)) | Some((None, None)) | None => None,
                                Some((Some(by), _)) => Some(Expr::Literal(Literal::Int(n * by))),
                                Some((None, Some(by))) => Some(Expr::Binary { left: Part::new(Expr::Literal(Literal::Int(n))), op: Token::Star, right: Part::new(by) }),
                            };
                            if let Some(offset) = offset {
                                let old_index = std::mem::replace(index, Expr::Literal(Literal::Int(0)));
                                *index = Expr::Binary { left: Part::new(old_index), op: Token::Plus, right: Part::new(offset) };
                            }
                        }
                    }
                    Expr::Variable(v) if v == old => *v = sum.to_string(),
                    _ => {
                        for c in crate::frontend::optimize::children_mut(e) {
                            walk(c, j, k, n, old, sum, pointer);
                        }
                    }
                }
            }
            walk(&mut e, &jam.j, &jam.k, n, &jam.sum, sum, &pointer);
            e
        };
        let mut new_body = Vec::new();
        let mut checks_after = Vec::new();
        let mut inner_loop = None;
        let mut after = false;
        for n in body.iter().filter(|n| !marker(n)) {
            match n {
                IRNode::Loop { cond, body: inner, step } => {
                    let mut new_inner = Vec::new();
                    for m in inner {
                        match m {
                            IRNode::Assign { name, value } if *name == jam.sum => {
                                for (u, s) in sums.iter().enumerate() {
                                    new_inner.push(IRNode::Assign { name: s.clone(), value: moved(value, u as i64, s) });
                                }
                            }
                            other => new_inner.push(other.clone()),
                        }
                    }
                    inner_loop = Some(IRNode::Loop { cond: cond.clone(), body: new_inner, step: step.clone() });
                    after = true;
                }
                IRNode::Store { dst, .. } if after => {
                    for (u, s) in sums.iter().enumerate() {
                        checks_after.push(IRNode::Store { dst: moved(dst, u as i64, s), value: Expr::Variable(s.clone()) });
                    }
                }
                other if after => checks_after.push(other.clone()),
                _ => {}
            }
        }
        for s in &sums {
            new_body.push(IRNode::Assign { name: s.clone(), value: jam.sum_first.clone() });
        }
        new_body.push(IRNode::Assign { name: jam.k.clone(), value: jam.k_first.clone() });
        new_body.extend(inner_loop);
        new_body.extend(checks_after);
        let jammed = IRNode::Loop {
            cond: Some(Expr::Binary { left: Part::new(Expr::Variable(jam.j.clone())), op: Token::Less, right: Part::new(jam.jam_limit.clone()) }),
            body: new_body,
            step: vec![IRNode::Assign { name: jam.j.clone(), value: Expr::Binary { left: Part::new(Expr::Variable(jam.j.clone())), op: Token::Plus, right: Part::new(Expr::Literal(Literal::Int(JAM))) } }],
        };
        self.unjammed += 1;
        self.stmts(std::slice::from_ref(&jammed));
        self.unjammed -= 1;
        self.jump(skip);
        self.start(skip);
    }

    /// Whether `p` is a pointer variable (not an array of the function's own).
    fn is_ptr_var(&self, p: &Expr) -> bool {
        matches!(p, Expr::Variable(_))
    }

    /// Variables a loop only ever sets to `e % m` (`m` a number above 0), each starting in 0 to
    /// m - 1, where `e` can't be negative while the variable is there: they stay there all through
    /// the loop's body (Words' hash `h = (h * 31 + c) % 1000003`, `c` a byte). Their remainders
    /// then need no rounding toward 0 (see `division`).
    fn kept_in_range(&mut self, starts: &HashMap<String, (i64, i64)>, body: &[IRNode], step: &[IRNode]) -> Vec<(String, (i64, i64))> {
        fn values<'n>(nodes: &'n [IRNode], name: &str, out: &mut Vec<&'n Expr>, declared: &mut bool) {
            for node in nodes {
                match node {
                    IRNode::Assign { name: n, value } if n == name => out.push(value),
                    IRNode::VarDecl(locals) if locals.iter().any(|l| l.name == name) => *declared = true,
                    IRNode::Loop { body, step, .. } => {
                        values(body, name, out, declared);
                        values(step, name, out, declared);
                    }
                    IRNode::If { then_branch, else_branch, .. } => {
                        values(then_branch, name, out, declared);
                        values(else_branch.as_deref().unwrap_or_default(), name, out, declared);
                    }
                    _ => {}
                }
            }
        }
        let mut names = HashSet::default();
        assigned_names(body, &mut names);
        assigned_names(step, &mut names);
        let mut names: Vec<String> = names.into_iter().collect();
        names.sort();
        let mut kept = Vec::new();
        for name in names {
            if !matches!(self.vars.get(&name), Some((Place::Reg(_), Ty::Int))) || self.counted.iter().any(|(c, _)| *c == name) {
                continue;
            }
            let (mut found, mut declared) = (Vec::new(), false);
            values(body, &name, &mut found, &mut declared);
            values(step, &name, &mut found, &mut declared);
            let Some(m) = found.first().and_then(|v| match v {
                Expr::Binary { op: Token::Percent, right, .. } => CodeGen::constant(right),
                _ => None,
            }) else {
                continue;
            };
            if declared || m <= 0 || !fits(m) {
                continue;
            }
            let range = (0, m - 1);
            let start = starts.get(&name).copied().or_else(|| self.ranges.get(&name).copied());
            if !start.is_some_and(|(least, most)| least >= 0 && most < m) {
                continue;
            }
            // (each value worked out with the variable there, and the loop's counters in their ranges)
            let mut before = vec![(name.clone(), self.ranges.insert(name.clone(), range))];
            for (counter, r) in self.counted.clone() {
                before.push((counter.clone(), self.ranges.insert(counter, r)));
            }
            let holds = found.iter().all(|v| match v {
                Expr::Binary { left, op: Token::Percent, right } => CodeGen::constant(right) == Some(m) && self.interval(left).is_some_and(|(least, _)| least >= 0),
                _ => false,
            });
            for (n, b) in before.into_iter().rev() {
                match b {
                    Some(r) => self.ranges.insert(n, r),
                    None => self.ranges.remove(&n),
                };
            }
            if holds {
                kept.push((name, range));
            }
        }
        kept
    }

    /// The counters of a loop that counts, each with the range it stays in while the loop's body
    /// runs. Such a loop goes on while an int variable is below (or above) a number; its step
    /// only adds numbers to variables, that one among them; each of those starts from a number
    /// (`starts`: what the statements right before the loop set) and lives in a register, and
    /// the body assigns none of them. So the rounds are counted, and with them where each
    /// variable gets to: Rust's `for i in 0..10` counts its rounds down while `i` goes up.
    fn counters(&self, starts: &HashMap<String, i64>, ranges: &HashMap<String, (i64, i64)>, cond: &Option<Expr>, body: &[IRNode], step: &[IRNode]) -> Vec<(String, (i64, i64))> {
        let mut counted = self.counted_loop(starts, cond, body, step).unwrap_or_default();
        // (and what the loop's condition alone says of the variables it tests)
        for (name, (least, most)) in self.bounded(ranges, cond, body, step) {
            match counted.iter_mut().find(|(known, _)| *known == name) {
                Some((_, range)) => *range = (range.0.max(least), range.1.min(most)),
                None => counted.push((name, (least, most))),
            }
        }
        counted.retain(|(_, (least, most))| least <= most);
        counted
    }

    /// What a loop's condition says of the int variables it tests while the loop's body runs,
    /// whatever the loop's other bound is: in `while i > 0`, `i` is at least 1 there, and in
    /// `while i < n` it's below the greatest int (each part of an `&&` holds). A variable that
    /// starts from a number and that the step moves one way only also stays on that side of
    /// where it started, if the step can't take it past the last int and around: with
    /// `for (i = 0; i < n; i++)`, `i` is never negative. As always the variable lives in a
    /// register and the body doesn't assign it.
    fn bounded(&self, starts: &HashMap<String, (i64, i64)>, cond: &Option<Expr>, body: &[IRNode], step: &[IRNode]) -> Vec<(String, (i64, i64))> {
        fn parts<'e>(e: &'e Expr, out: &mut Vec<&'e Expr>) {
            match e {
                Expr::Binary { left, op: Token::AndAnd, right } => {
                    parts(left, out);
                    parts(right, out);
                }
                _ => out.push(e),
            }
        }
        let mut tests = Vec::new();
        if let Some(cond) = cond {
            parts(cond, &mut tests);
        }
        let (min, max) = (i64::from(i32::MIN), i64::from(i32::MAX));
        let mut found: Vec<(String, (i64, i64))> = Vec::new();
        // (a limit the loop doesn't change is in its range all through: `i < n - gap`)
        let mut changed = HashSet::default();
        assigned_names(body, &mut changed);
        assigned_names(step, &mut changed);
        frames_touched(body, &mut changed);
        frames_touched(step, &mut changed);
        for test in tests {
            let Expr::Binary { left, op, right } = test else { continue };
            let Expr::Variable(name) = &**left else { continue };
            if !matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int))) || self.is_ptr(right) || assigns(body, name) {
                continue;
            }
            let limit = CodeGen::constant(right).map(|c| (c, c)).or_else(|| if self.invariant(right, &changed) { self.interval(right) } else { None });
            // (below anything is below the greatest int, above anything above the least)
            let (least, most) = match (op, limit) {
                (Token::Less, Some((_, most))) => (min, most - 1),
                (Token::LessEqual, Some((_, most))) => (min, most),
                (Token::Greater, Some((least, _))) => (least + 1, max),
                (Token::GreaterEqual, Some((least, _))) => (least, max),
                (Token::Less, None) => (min, max - 1),
                (Token::Greater, None) => (min + 1, max),
                _ => continue,
            };
            match found.iter_mut().find(|(known, _)| known == name) {
                Some((_, range)) => *range = (range.0.max(least), range.1.min(most)),
                None => found.push((name.clone(), (least, most))),
            }
        }
        for (name, (least, most)) in &mut found {
            let Some(first) = starts.get(name) else { continue };
            // the step's one change of it: a number added or taken away, or a variable the loop
            // doesn't change whose range is known (`j += i`, `i` from 2 up)
            let amount_range = |amount: &Expr| match amount {
                Expr::Variable(v) if !assigns(body, v) && !assigns(step, v) => self.interval(amount),
                _ => CodeGen::constant(amount).map(|c| (c, c)),
            };
            let mut by = None;
            let mut changes = 0;
            for node in step {
                match node {
                    IRNode::Assign { name: stepped, value } if stepped == name => {
                        changes += 1;
                        if let Expr::Binary { left: from, op: direction, right: amount } = value
                            && matches!(&**from, Expr::Variable(v) if v == name)
                        {
                            by = match direction {
                                Token::Plus => amount_range(amount),
                                Token::Minus => amount_range(amount).map(|(lo, hi)| (-hi, -lo)),
                                _ => None,
                            };
                        }
                    }
                    other => changes += usize::from(assigns(std::slice::from_ref(other), name)),
                }
            }
            match by {
                Some((lo, hi)) if changes == 1 && lo > 0 && *most + hi <= max => *least = (*least).max(first.0),
                Some((lo, hi)) if changes == 1 && hi < 0 && *least + lo >= min => *most = (*most).min(first.1),
                _ => {}
            }
        }
        found.retain(|(_, (least, most))| *least > min || *most < max);
        found
    }

    /// A loop that counts a few rounds with a small body is made once for each round instead (at
    /// most `ROUNDS`, and `UNROLLED` in all): no counting, no jumps back, and its counter a number
    /// in each. Its counter, first number, step, rounds, and the statements of its body.
    fn unrolled(&self, starts: &HashMap<String, i64>, cond: &Option<Expr>, body: &[IRNode], step: &[IRNode]) -> Option<(String, i64, i64, i64, usize)> {
        // (measured: a 3 x 3 loop over a square's neighbours fits, a 4 x 4 one doesn't; four
        // rounds of Blocks' `fits` do, and the ten squares of one of its rows, as gcc -O3 does)
        const ROUNDS: i64 = 16;
        const UNROLLED: usize = 300;
        let Some(Expr::Binary { left, .. }) = cond else { return None };
        let Expr::Variable(counter) = &**left else { return None };
        let [IRNode::Assign { name, value: Expr::Binary { op, right: by, .. } }] = step else { return None };
        if name != counter {
            return None;
        }
        let by = match op {
            Token::Plus => CodeGen::constant(by)?,
            _ => -CodeGen::constant(by)?,
        };
        let (_, (least, most)) = self.counted_loop(starts, cond, body, step)?.into_iter().find(|(name, _)| name == counter)?;
        let rounds = (most - least) / by.abs() + 1;
        let first = starts[counter];
        // (a loop's own code is left alone: the counter would be changed under it; a loop that
        // runs once is its body, however long)
        // (measured: the ten pairs of n-body's five bodies, a root and a division in each)
        const ROOTS: usize = 1300;
        let most = if self.roots(body, 0) { ROOTS } else { UNROLLED };
        if rounds > ROUNDS || (rounds > 1 && rounds as usize * size(body, &|_, _| false) > most) || assigns(body, counter) {
            return None;
        }
        // (the statements of the body: in a `while`, the last is the step, see `stmts`)
        Some((counter.clone(), first, by, rounds, body.len()))
    }

    /// Whether `nodes` only work on floats, with a root among it, and choose nothing: once for each
    /// round they're one long run of code, of which much can be done two at a time (see `in_twos`).
    /// Loops in them (up to two deep) count. After such a loop, one with no root does too: what
    /// it works on was just worked out two at a time.
    fn roots(&self, nodes: &[IRNode], depth: usize) -> bool {
        fn plain(e: &Expr) -> bool {
            match e {
                Expr::Call { name, args } => (name == "sqrt" || name == INDEX) && args.iter().all(plain),
                Expr::Ternary { .. } => false,
                e => children(e).into_iter().all(plain),
            }
        }
        let straight = |node: &IRNode| match node {
            IRNode::Assign { value, .. } => plain(value),
            IRNode::Store { dst, value } => plain(dst) && plain(value),
            IRNode::VarDecl(_) => true,
            IRNode::Eval(Expr::Call { name, .. }) => name == "__sf_nonnull",
            IRNode::Loop { body, .. } => depth < 2 && self.roots(body, depth + 1),
            _ => false,
        };
        let mut root = false;
        top_exprs(nodes, &mut |e| root |= calls_sqrt(e));
        (root || self.rooted) && nodes.iter().all(straight)
    }

    fn counted_loop(&self, starts: &HashMap<String, i64>, cond: &Option<Expr>, body: &[IRNode], step: &[IRNode]) -> Option<Vec<(String, (i64, i64))>> {
        let Some(Expr::Binary { left, op, right }) = cond else { return None };
        let Expr::Variable(tested) = &**left else { return None };
        let limit = CodeGen::constant(right)?;
        // what the step adds to each variable
        let mut steps: Vec<(&String, i64)> = Vec::new();
        for node in step {
            let IRNode::Assign { name, value: Expr::Binary { left: from, op: direction, right: by } } = node else { return None };
            if !matches!(&**from, Expr::Variable(v) if v == name) || steps.iter().any(|(stepped, _)| *stepped == name) {
                return None;
            }
            steps.push((name, match direction {
                Token::Plus => CodeGen::constant(by)?,
                Token::Minus => -CodeGen::constant(by)?,
                _ => return None,
            }));
        }
        if steps.iter().any(|(name, _)| !matches!(self.vars.get(*name), Some((Place::Reg(_), Ty::Int))) || assigns(body, name)) {
            return None;
        }
        // the rounds: how often the tested variable can be stepped from where it starts before
        // the condition fails
        let by = steps.iter().find(|(name, _)| *name == tested)?.1;
        let first = *starts.get(tested)?;
        let rounds = match (op, by > 0, by < 0) {
            (Token::Less, true, _) => (limit - first + by - 1).div_euclid(by),
            (Token::LessEqual, true, _) => (limit - first).div_euclid(by) + 1,
            (Token::Greater, _, true) => (first - limit - by - 1).div_euclid(-by),
            (Token::GreaterEqual, _, true) => (first - limit).div_euclid(-by) + 1,
            _ => return None,
        };
        // (the step after the last round mustn't wrap around: the condition could hold again)
        let fits = |n: i64| n >= i64::from(i32::MIN) && n <= i64::from(i32::MAX);
        if rounds <= 0 || !fits(rounds) || !fits(first + by * rounds) {
            return None;
        }
        let mut counted = Vec::new();
        for (name, by) in &steps {
            let Some(first) = starts.get(*name) else { continue };
            let last = first + by * (rounds - 1);
            if fits(last) {
                counted.push(((*name).clone(), (last.min(*first), last.max(*first))));
            }
        }
        // (and a variable the body moves by a number, in one statement that isn't in a loop of
        // its own, from a number: in a round it moves at most once, so all through the body,
        // before that statement or after it, it's from where it starts to where that many moves
        // take it: `line[n] = ' '; line[n + 1] = c; n += 2;`)
        fn moves(nodes: &[IRNode], name: &str, found: &mut Vec<i64>, other: &mut bool) {
            for node in nodes {
                match node {
                    IRNode::Assign { name: assigned, value } if assigned == name => match value {
                        Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } if matches!(&**left, Expr::Variable(v) if v == name) => match CodeGen::constant(right) {
                            Some(c) => found.push(if *op == Token::Minus { -c } else { c }),
                            None => *other = true,
                        },
                        _ => *other = true,
                    },
                    IRNode::VarDecl(locals) if locals.iter().any(|l| l.name == name) => *other = true,
                    IRNode::If { then_branch, else_branch, .. } => {
                        moves(then_branch, name, found, other);
                        moves(else_branch.as_deref().unwrap_or_default(), name, found, other);
                    }
                    IRNode::Loop { body, step, .. } => *other |= assigns(body, name) || assigns(step, name),
                    _ => {}
                }
            }
        }
        let mut names = HashSet::default();
        assigned_names(body, &mut names);
        let mut names: Vec<String> = names.into_iter().collect();
        names.sort();
        for name in names {
            if steps.iter().any(|(stepped, _)| **stepped == name) || !matches!(self.vars.get(&name), Some((Place::Reg(_), Ty::Int))) {
                continue;
            }
            let Some(first) = starts.get(&name).copied() else { continue };
            let (mut found, mut other) = (Vec::new(), false);
            moves(body, &name, &mut found, &mut other);
            let ([by], false) = (&found[..], other) else { continue };
            let last = first + by * rounds;
            if fits(last) {
                counted.push((name, (last.min(first), last.max(first))));
            }
        }
        Some(counted)
    }

    /// The numbers the statements right before `nodes[at]` give variables: each assigns a number
    /// or declares variables (which start as their number, or 0).
    fn starts(&self, nodes: &[IRNode], at: usize) -> HashMap<String, i64> {
        let mut starts = HashMap::default();
        // (in a loop made once for each round, its counter is a number: `j = i + 1`)
        let number = |e: &Expr| {
            CodeGen::constant(e).or_else(|| match e {
                Expr::Variable(v) => self.fixed.get(v).copied(),
                Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => {
                    let (Expr::Variable(v), Some(c)) = (&**left, CodeGen::constant(right)) else { return None };
                    let sum = self.fixed.get(v)? + if *op == Token::Plus { c } else { -c };
                    i32::try_from(sum).is_ok().then_some(sum)
                }
                _ => None,
            })
        };
        // (`j = start`, with `start` given its number before that)
        let mut same: Vec<(&String, &String)> = Vec::new();
        for node in nodes[..at].iter().rev() {
            match node {
                IRNode::Assign { name, value } => match (number(value), value) {
                    (Some(c), _) => {
                        if !starts.contains_key(name) && !same.iter().any(|(to, _)| *to == name) {
                            starts.insert(name.clone(), c);
                        }
                        for (to, _) in same.iter().filter(|(_, from)| *from == name) {
                            starts.insert((*to).clone(), c);
                        }
                        same.retain(|(_, from)| *from != name);
                    }
                    (None, Expr::Variable(from)) if !self.fixed.is_empty() && !starts.contains_key(name) && !same.iter().any(|(to, from)| *to == name || *from == name) => same.push((name, from)),
                    _ => break,
                },
                IRNode::VarDecl(locals) => {
                    for local in locals {
                        let first = match &local.init {
                            Some(Literal::Int(i)) => CodeGen::int(*i),
                            Some(Literal::Char(c)) => i64::from(*c),
                            None if !matches!(local.ty, Type::Array(..)) => 0,
                            _ => continue,
                        };
                        // (one assigned right after isn't set where it's declared: that
                        // assignment was seen first, or isn't a number)
                        if !self.at_once.contains(&local.name) {
                            starts.entry(local.name.clone()).or_insert(first);
                        }
                    }
                }
                _ => break,
            }
        }
        starts
    }

    fn arith(&mut self, op: BinOp, wide: bool, left: Op, right: Op) -> Op {
        match (left, right) {
            (Op::I(a), Op::I(b)) if !wide => {
                let value = match op {
                    BinOp::Add => a.wrapping_add(b),
                    BinOp::Sub => a.wrapping_sub(b),
                    BinOp::Mul => a.wrapping_mul(b),
                    BinOp::And => a & b,
                    BinOp::Or => a | b,
                    BinOp::Xor => a ^ b,
                };
                Op::I(CodeGen::int(value))
            }
            (Op::I(_), Op::R(_)) if op != BinOp::Sub => self.arith(op, wide, right, left),
            _ => {
                let a = self.reg(left, wide);
                // (nothing to do: the value itself)
                if let Op::I(c) = right
                    && ((c == 0 && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Or | BinOp::Xor)) || (c == 1 && op == BinOp::Mul))
                {
                    return Op::R(a);
                }
                let b = match right {
                    Op::I(c) if !fits(c) => Op::R(self.reg(right, true)),
                    other => other,
                };
                let dst = self.v(wide);
                self.emit(Ins::Bin { op, wide, dst, a, b });
                Op::R(dst)
            }
        }
    }

    /// `base` moved by `index` elements of `size` bytes (back if `minus`): a pointer.
    fn offset(&mut self, base: Op, index: Op, size: i64, minus: bool) -> Op {
        let base = self.wide(base);
        if let Op::I(c) = index {
            let bytes = c.wrapping_mul(size);
            return self.arith(BinOp::Add, true, base, Op::I(if minus { bytes.wrapping_neg() } else { bytes }));
        }
        let index = self.wide_reg(index);
        let base = self.reg(base, true);
        if !minus && matches!(size, 1 | 2 | 4 | 8) {
            let dst = self.v(true);
            self.emit(Ins::Lea { dst, addr: Addr { base: Base::Reg(base), index: Some((index, size)), disp: 0 } });
            return Op::R(dst);
        }
        let scaled = self.arith(BinOp::Mul, true, Op::R(index), Op::I(size));
        self.arith(if minus { BinOp::Sub } else { BinOp::Add }, true, Op::R(base), scaled)
    }

    /// 1 if `left cc right`, else 0.
    /// The register double `x`'s bits are in, if they were asked for (see `raw`).
    fn raw_of(&self, x: V) -> Option<V> {
        self.raw.iter().rev().find(|(of, _)| *of == x).map(|(_, raw)| *raw)
    }

    fn compare(&mut self, cc: Cc, wide: bool, left: Op, right: Op) -> Op {
        let (left, right) = if wide { (self.wide(left), self.wide(right)) } else { (left, right) };
        let (cc, a, b) = match (left, right) {
            (Op::I(a), Op::I(b)) => return Op::I(i64::from(cc.holds(wide, a, b))),
            (Op::I(_), Op::R(b)) => (cc.swapped(), b, left),
            (Op::R(a), b) => (cc, a, b),
        };
        let dst = self.v(false);
        self.emit(Ins::Set { cc, wide, dst, cmp: Cmp::Regs(a, b) });
        Op::R(dst)
    }

    /// A value that's one of two numbers, by where the code got to: `yes` and `no` are blocks
    /// already jumped to.
    fn either(&mut self, yes: B, no: B) -> Op {
        let (dst, end) = (self.v(false), self.block());
        self.start(yes);
        self.emit(Ins::Mov { dst, src: Op::I(1) });
        self.jump(end);
        self.start(no);
        self.emit(Ins::Mov { dst, src: Op::I(0) });
        self.start(end);
        Op::R(dst)
    }

    fn expr(&mut self, e: &Expr) -> Op {
        // a float where an int is wanted: without its fraction (`int(x)`, `x as int`)
        if self.is_float(e) {
            let src = self.fexpr(e);
            let dst = self.v(false);
            self.emit(Ins::FToInt { dst, src });
            return Op::R(dst);
        }
        match e {
            Expr::Literal(Literal::Int(i)) => Op::I(CodeGen::int(*i)),
            Expr::Literal(Literal::Char(c)) => Op::I(i64::from(*c)),
            Expr::Literal(Literal::String(s)) => {
                let label = self.cg.string_literal(s);
                let dst = self.v(true);
                self.emit(Ins::Lea { dst, addr: Addr::at(Base::Symbol(label), 0) });
                Op::R(dst)
            }
            Expr::Literal(Literal::Float(_)) => unreachable!("floats aren't made this way"),
            Expr::Variable(name) => self.read(name),
            Expr::Sizeof(t) => Op::I(common::type_size(t, 8)),
            Expr::Cast { expr, ty } => {
                let from_pointer = self.is_ptr(expr);
                let value = self.expr(expr);
                match ty {
                    Type::U8 => self.narrow(value, false, 1),
                    Type::I8 => self.narrow(value, true, 1),
                    Type::U16 => self.narrow(value, false, 2),
                    Type::I16 => self.narrow(value, true, 2),
                    Type::Pointer(_) | Type::String => value,
                    // a pointer as an int: its low 32 bits
                    _ if from_pointer && matches!(value, Op::R(v) if self.f.wide[v]) => {
                        let dst = self.v(false);
                        self.emit(Ins::Mov { dst, src: value });
                        Op::R(dst)
                    }
                    _ => value,
                }
            }
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => self.binary(left, op, right, Some(at)),
                other => self.expr(other),
            },
            Expr::Unary { op: Token::Minus, expr } => match self.expr(expr) {
                Op::I(c) => Op::I(CodeGen::int(c.wrapping_neg())),
                Op::R(a) => {
                    let dst = self.v(false);
                    self.emit(Ins::Un { neg: true, dst, a });
                    Op::R(dst)
                }
            },
            Expr::Unary { op: Token::Tilde, expr } => match self.expr(expr) {
                Op::I(c) => Op::I(CodeGen::int(!c)),
                Op::R(a) => {
                    let dst = self.v(false);
                    self.emit(Ins::Un { neg: false, dst, a });
                    Op::R(dst)
                }
            },
            Expr::Unary { op: Token::Bang, expr } if self.is_float(expr) => {
                let a = self.fexpr(expr);
                let zero = self.fconst(0.0);
                let dst = self.v(false);
                self.emit(Ins::FSet { cc: Cc::E, dst, a, b: zero });
                Op::R(dst)
            }
            Expr::Unary { op: Token::Bang, expr } => {
                let wide = self.is_ptr(expr);
                let value = self.expr(expr);
                self.compare(Cc::E, wide, value, Op::I(0))
            }
            // (a 64-bit number just worked out, as an int: its low half)
            Expr::Unary { op: Token::Star, .. } if low_half(e).is_some_and(|x| self.held_whole(x)) => {
                let value = self.wide_value(low_half(e).expect("checked"));
                let (src, dst) = (self.reg(value, true), self.v(false));
                self.emit(Ins::Mov { dst, src: Op::R(src) });
                Op::R(dst)
            }
            Expr::Unary { op: Token::Star, expr } => {
                let (addr, ty) = self.place(expr);
                self.load(addr, &ty)
            }
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                Expr::Variable(_) => {
                    let (base, disp) = self.base(e);
                    Op::R(self.address(base, disp))
                }
                // &*p and &*(p ± i): the address itself
                Expr::Unary { op: Token::Star, expr: inner } => {
                    let (addr, _) = self.place(inner);
                    match addr {
                        Addr { base: Base::Reg(v), index: None, disp: 0 } => Op::R(v),
                        addr => {
                            let dst = self.v(true);
                            self.emit(Ins::Lea { dst, addr });
                            Op::R(dst)
                        }
                    }
                }
                _ => unreachable!("an address of something else isn't made this way"),
            },
            Expr::Unary { .. } => unreachable!("an operator that isn't made this way"),
            Expr::Binary { op: Token::AndAnd | Token::OrOr, .. } => {
                let (yes, no) = (self.block(), self.block());
                self.branch(e, yes, no);
                self.either(yes, no)
            }
            Expr::Binary { left, op, right } => self.binary(left, op, right, None),
            // (for the shorter code, a choice by a comparison of ints between two values neither of
            // which can fail or change anything (`n == 200 ? 9 : n % 9`): both worked out, and a
            // `cmov` picks one, with no jumps)
            Expr::Ternary { cond, then, otherwise }
                if self.f.small
                    && harmless(then)
                    && harmless(otherwise)
                    && !self.is_float(e)
                    && matches!(&**cond, Expr::Binary { left, op, right } if is_comparison(op) && !self.is_float(left) && !self.is_float(right)) =>
            {
                let Expr::Binary { left, op, right } = &**cond else { unreachable!() };
                // (`u32`s: compared as unsigned numbers, see `unsigned_sides`)
                let wide = self.is_ptr(e);
                let (cc, l, r, compared_wide) = match self.wide_comparison(left, op, right) {
                    Some((cc, l, r)) => (cc, l, r, true),
                    None => {
                        let (cc, left, right) = match unsigned_sides(op, left, right) {
                            Some(sides) => sides,
                            None => (Cc::of(op), (**left).clone(), (**right).clone()),
                        };
                        let compared_wide = self.is_ptr(&left) || self.is_ptr(&right);
                        let (l, r) = (self.expr(&left), self.expr(&right));
                        if compared_wide { (cc, self.wide(l), self.wide(r), true) } else { (cc, l, r, false) }
                    }
                };
                let a = self.reg(l, compared_wide);
                let (yes, no) = (self.expr(then), self.expr(otherwise));
                let (yes, no) = if wide { (self.wide(yes), self.wide(no)) } else { (yes, no) };
                let (yes, no) = (self.reg(yes, wide), self.reg(no, wide));
                let dst = self.v(wide);
                self.emit(Ins::Cmov { cc, wide: compared_wide, cmp: Cmp::Regs(a, r), dst, yes, no, long: wide });
                Op::R(dst)
            }
            // (the less or the greater of two values, the very two compared (`a < b ? a : b`):
            // each worked out once, as the comparison works them out, and a `cmov` picks one;
            // neither calls anything, so working one out once more changes nothing)
            Expr::Ternary { cond, then, otherwise } if self.min_max(e, cond, then, otherwise) => {
                let Expr::Binary { left, op, right } = &**cond else { unreachable!() };
                let key = |e: &Expr| without_places(&format!("{e:?}"));
                let wide = self.is_ptr(e);
                let compared_wide = self.is_ptr(left) || self.is_ptr(right);
                let (l, r) = (self.expr(left), self.expr(right));
                let (l, r) = if compared_wide { (self.wide(l), self.wide(r)) } else { (l, r) };
                let a = self.reg(l, compared_wide);
                let b = self.reg(r, compared_wide);
                let (yes, no) = if key(then) == key(left) { (a, b) } else { (b, a) };
                let (yes, no) = if wide && !compared_wide { (self.wide(Op::R(yes)), self.wide(Op::R(no))) } else { (Op::R(yes), Op::R(no)) };
                let (yes, no) = (self.reg(yes, wide), self.reg(no, wide));
                let dst = self.v(wide);
                self.emit(Ins::Cmov { cc: Cc::of(op), wide: compared_wide, cmp: Cmp::Regs(a, Op::R(b)), dst, yes, no, long: wide });
                Op::R(dst)
            }
            Expr::Ternary { cond, then, otherwise } => {
                let wide = self.is_ptr(e);
                let dst = self.v(wide);
                let (yes, no, end) = (self.block(), self.block(), self.block());
                self.branch(cond, yes, no);
                for (block, value) in [(yes, then), (no, otherwise)] {
                    self.start(block);
                    let value = self.expr(value);
                    let value = if wide { self.wide(value) } else { value };
                    self.mov(dst, value);
                    self.jump(end);
                }
                self.start(end);
                Op::R(dst)
            }
            Expr::Chain { operands, ops } => {
                // each comparison in turn; the first that fails decides
                let wide = operands.iter().any(|o| self.is_ptr(o));
                let (yes, no) = (self.block(), self.block());
                let mut left = self.expr(&operands[0]);
                for (i, op) in ops.iter().enumerate() {
                    let right = self.expr(&operands[i + 1]);
                    let next = if i + 1 == ops.len() { yes } else { self.block() };
                    self.compare_branch(Cc::of(op), wide, left, right, next, no);
                    if next != yes {
                        self.start(next);
                    }
                    left = right;
                }
                self.either(yes, no)
            }
            Expr::Call { name, args } => self.call(name, args, true),
            Expr::Field { .. } | Expr::Method { .. } | Expr::StructLit { .. } | Expr::ArrayLit { .. } | Expr::Bounds { .. } | Expr::Bind { .. } | Expr::Variant { .. } => {
                unreachable!("`lower` leaves none of these")
            }
        }
    }

    /// `left op right` on ints and pointers. `at` is where a division is written, for the error
    /// when it divides by zero.
    fn binary(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&String>) -> Op {
        if let Some((cc, a, b)) = self.wide_comparison(left, op, right) {
            return self.compare(cc, true, a, b);
        }
        let (lt, rt) = (self.cg.types.of(left).resolved(), self.cg.types.of(right).resolved());
        // (ints divided by a number above 0: a quotient by another such number is one quotient,
        // by the product of the two if that fits, rounded toward 0 the same (`(x div 10) div 24`
        // is `x div 240`); and a product by a multiple of the number, which can't wrap around, is
        // the product by the multiple's other factor (`(col * 12288) div 64` is `col * 192`))
        if *op == Token::IntDiv
            && lt == Ty::Int
            && let Some(by) = CodeGen::constant(right).filter(|by| *by > 0)
        {
            if let Expr::Binary { left: x, op: Token::IntDiv, right: first } = left
                && self.cg.types.of(x).resolved() == Ty::Int
                && let Some(both) = CodeGen::constant(first).filter(|a| *a > 0).and_then(|a| a.checked_mul(by)).filter(|both| fits(*both))
            {
                return self.binary(x, op, &Expr::Literal(Literal::Int(both)), at);
            }
            if let Expr::Binary { left: a, op: Token::Star, right: b } = left
                && self.interval(left).is_some()
            {
                let factor = match (CodeGen::constant(a), CodeGen::constant(b)) {
                    (_, Some(c)) if c % by == 0 => Some((a, c / by)),
                    (Some(c), _) if c % by == 0 => Some((b, c / by)),
                    _ => None,
                };
                if let Some((x, c)) = factor
                    && self.cg.types.of(x).resolved() == Ty::Int
                {
                    return self.binary(x, &Token::Star, &Expr::Literal(Literal::Int(c)), at);
                }
            }
        }
        // (a comparison with a float side compares floats)
        if is_comparison(op) && (lt.is_float() || rt.is_float()) {
            return self.fcompare(Cc::of(op), left, right);
        }
        // (`u32`s: compared as unsigned numbers, see `unsigned_sides`)
        if let Some((cc, a, b)) = unsigned_sides(op, left, right) {
            let (l, r) = (self.expr(&a), self.expr(&b));
            return self.compare(cc, false, l, r);
        }
        let (l, r) = (self.expr(left), self.expr(right));
        match op {
            // pointer ± int: by elements
            Token::Plus | Token::Minus if lt.is_ptr() && !rt.is_ptr() => {
                let r = self.unsigned(right, r);
                self.offset(l, r, CodeGen::element_size(&lt), *op == Token::Minus)
            }
            Token::Plus if rt.is_ptr() && !lt.is_ptr() => {
                let l = self.unsigned(left, l);
                self.offset(r, l, CodeGen::element_size(&rt), false)
            }
            // pointer - pointer: the number of elements between them (an exact multiple of their
            // size: shifted, then multiplied by the inverse of the size's odd part)
            Token::Minus if lt.is_ptr() && rt.is_ptr() => {
                let bytes = self.arith(BinOp::Sub, true, l, r);
                let (shift, inverse) = common::exact_division(CodeGen::element_size(&lt));
                let mut value = self.reg(bytes, true);
                if shift > 0 {
                    let dst = self.v(true);
                    self.emit(Ins::Shift { left: false, wide: true, dst, a: value, count: Op::I(i64::from(shift)) });
                    value = dst;
                }
                if inverse != 1 {
                    let by = self.reg(Op::I(inverse as i64), true);
                    let dst = self.v(true);
                    self.emit(Ins::Bin { op: BinOp::Mul, wide: true, dst, a: value, b: Op::R(by) });
                    value = dst;
                }
                // (an int: the low 32 bits)
                let dst = self.v(false);
                self.emit(Ins::Mov { dst, src: Op::R(value) });
                Op::R(dst)
            }
            Token::Plus | Token::Minus if lt.is_ptr() || rt.is_ptr() => {
                let (l, r) = (self.wide(l), self.wide(r));
                self.arith(if *op == Token::Plus { BinOp::Add } else { BinOp::Sub }, true, l, r)
            }
            Token::Plus => self.arith(BinOp::Add, false, l, r),
            Token::Minus => self.arith(BinOp::Sub, false, l, r),
            Token::Star => self.arith(BinOp::Mul, false, l, r),
            Token::Ampersand | Token::Pipe | Token::Caret => {
                let wide = lt.is_ptr() || rt.is_ptr();
                let (l, r) = if wide { (self.wide(l), self.wide(r)) } else { (l, r) };
                let op = match op {
                    Token::Ampersand => BinOp::And,
                    Token::Pipe => BinOp::Or,
                    _ => BinOp::Xor,
                };
                self.arith(op, wide, l, r)
            }
            Token::Shl | Token::Shr => {
                let a = self.reg(l, false);
                let count = match r {
                    Op::I(c) => Op::I(c & 31),
                    other => other,
                };
                let dst = self.v(false);
                self.emit(Ins::Shift { left: *op == Token::Shl, wide: false, dst, a, count });
                Op::R(dst)
            }
            Token::IntDiv | Token::Percent => {
                let divisor = self.interval(right);
                let positive = self.interval(left).is_some_and(|(least, _)| least >= 0);
                // (`idiv` fails dividing the least int by -1 only: by -1 any other is divided right)
                let not_least = self.interval(left).is_some_and(|(least, _)| least > i64::from(i32::MIN));
                // (0 to 2^25 - 1: see `small_magic`)
                let small = self.interval(left).is_some_and(|(least, most)| least >= 0 && most < 1 << SMALL_DIVIDEND);
                self.division(l, r, *op == Token::Percent, at, divisor, positive, small, not_least)
            }
            op if is_comparison(op) => self.compare(Cc::of(op), lt.is_ptr() || rt.is_ptr(), l, r),
            _ => unreachable!("an operator that isn't made this way: {op:?}"),
        }
    }

    /// `left / right` (or the remainder). `divisor`: the least and the most `right` can be, if
    /// that's known.
    #[allow(clippy::too_many_arguments)]
    fn division(&mut self, left: Op, right: Op, rem: bool, at: Option<&String>, divisor: Option<(i64, i64)>, positive: bool, small: bool, not_least: bool) -> Op {
        // (a divisor known to be one number is that number: a parameter given it)
        let right = match (right, divisor) {
            (Op::R(_), Some((least, most))) if least == most => Op::I(least),
            (right, _) => right,
        };
        // (dividing by a number other than 0 can't fail: see `worth_dividing_by`)
        if let Op::I(by) = right
            && worth_dividing_by(by, self.f.small, positive)
        {
            let a = self.reg(left, false);
            let dst = self.v(false);
            self.emit(Ins::DivBy { rem, dst, a, by, positive, small });
            return Op::R(dst);
        }
        let a = self.reg(left, false);
        let b = self.reg(right, false);
        let dst = self.v(false);
        // dividing by a number that can be neither 0 nor -1 needs neither check
        let never = |n: i64| divisor.is_some_and(|(least, most)| n < least || n > most);
        // (-1 needs no check where what's divided can't be the least int: `idiv` divides it right)
        let harmless = |n: i64| never(n) || (n == -1 && not_least);
        if never(0) && harmless(-1) {
            self.emit(Ins::Div { rem, dst, a, b });
            return Op::R(dst);
        }
        if let Some(at) = at
            && !never(0)
        {
            self.emit(Ins::Zero { src: b, at: at.clone() });
        }
        if harmless(-1) {
            self.emit(Ins::Div { rem, dst, a, b });
            return Op::R(dst);
        }
        // dividing by -1 negates (wrapping, as in Java and Go: `idiv` would trap on the smallest
        // int)
        let (negate, divide, end) = (self.block(), self.block(), self.block());
        self.end(Term::Br { cc: Cc::E, wide: false, cmp: Cmp::Regs(b, Op::I(-1)), yes: negate, no: divide });
        self.start(negate);
        if rem {
            self.emit(Ins::Mov { dst, src: Op::I(0) });
        } else {
            self.emit(Ins::Un { neg: true, dst, a });
        }
        self.jump(end);
        self.start(divide);
        self.emit(Ins::Div { rem, dst, a, b });
        self.start(end);
        Op::R(dst)
    }

    /// `n` bytes at `to` set to 0 or (`from`) copied from there, 16 at a time: three moves at
    /// most one after the other, else a loop. Gives `to`, if that's `used`.
    fn block_bytes(&mut self, n: i64, to: &Expr, from: Option<&Expr>, used: bool) -> Op {
        // (for the shorter code, more than 32 bytes with `rep stos` / `rep movsb`: 12 to 15 bytes
        // of code, whatever their number)
        if self.f.small && n > 32 {
            let (base, disp) = self.base(to);
            let at = self.address(base, disp);
            let from = from.map(|from| {
                let (base, disp) = self.base(from);
                self.address(base, disp)
            });
            self.emit(Ins::Fill { to: at, from, bytes: n });
            return if used { Op::R(at) } else { Op::I(0) };
        }
        let (to, to_disp) = self.base(to);
        let (to, to_disp) = self.operand(to, to_disp, true);
        let from = from.map(|from| {
            let (from, disp) = self.base(from);
            self.operand(from, disp, true)
        });
        let whole = n / 16 * 16;
        if whole <= 48 {
            for at in (0..whole).step_by(16) {
                let from = from.as_ref().map(|(base, disp)| Addr::at(base.clone(), disp + at));
                self.emit(Ins::Move16 { to: Addr::at(to.clone(), to_disp + at), from });
            }
        } else {
            let i = self.variable(true);
            self.emit(Ins::Mov { dst: i, src: Op::I(0) });
            self.depth += 1;
            let (top, next) = (self.block(), self.block());
            self.start(top);
            let from_i = from.as_ref().map(|(base, disp)| Addr { base: base.clone(), index: Some((i, 1)), disp: *disp });
            self.emit(Ins::Move16 { to: Addr { base: to.clone(), index: Some((i, 1)), disp: to_disp }, from: from_i });
            self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: i, a: i, b: Op::I(16) });
            self.compare_branch(Cc::L, true, Op::R(i), Op::I(whole), top, next);
            self.depth -= 1;
            self.start(next);
        }
        let rest = n - whole;
        if rest > 0 && from.is_none() {
            // (the last 16 bytes, some of them zeroed already)
            self.emit(Ins::Move16 { to: Addr::at(to.clone(), to_disp + n - 16), from: None });
        } else if let Some((from, from_disp)) = &from {
            let mut at = whole;
            for size in [8, 4, 2, 1] {
                while n - at >= size {
                    let value = self.v(size == 8);
                    self.emit(Ins::Load { dst: value, addr: Addr::at(from.clone(), from_disp + at), size: size as u8, signed: false });
                    self.emit(Ins::Store { addr: Addr::at(to.clone(), to_disp + at), src: Op::R(value), size: size as u8 });
                    at += size;
                }
            }
        }
        if used { Op::R(self.address(to, to_disp)) } else { Op::I(0) }
    }

    /// A call of `name`; its value, if that's `used`.
    // ---- 64-bit numbers ----
    //
    // `lower` keeps an `i64` or `u64` in memory and works on it with calls of the runtime that are
    // given addresses (`__sf_wide_add(a, b, out)`, whose value is `out`), as a 32-bit processor
    // needs. Here each of those calls is the instruction that does it, on registers: its result
    // goes to `out` only where that's a place of the program's, or its address is wanted.

    /// What a call of the runtime's 64-bit function `name` works out, if it's one made here, and
    /// where the call would put it.
    fn wide_result<'e>(&mut self, name: &str, args: &'e [Expr]) -> Option<(Op, &'e Expr)> {
        let op = name.strip_prefix("__sf_wide_")?;
        let bin = match op {
            "add" => Some(BinOp::Add),
            "sub" => Some(BinOp::Sub),
            "mul" => Some(BinOp::Mul),
            "and" => Some(BinOp::And),
            "or" => Some(BinOp::Or),
            "xor" => Some(BinOp::Xor),
            _ => None,
        };
        let number = |e: &Expr| CodeGen::constant(e);
        Some(match (op, args) {
            (_, [a, b, out]) if bin.is_some() => {
                let (a, b) = (self.wide_value(a), self.wide_value(b));
                (self.wide_arith(bin?, a, b), out)
            }
            ("set", [out, low, high]) if number(low).is_some() && number(high).is_some() => {
                let (low, high) = (number(low)?, number(high)?);
                (Op::I((high << 32) | i64::from(low as u32)), out)
            }
            ("set", [out, low, high]) => {
                let (low, high) = (self.expr(low), self.expr(high));
                let low = self.zeros_above(low);
                let (high, up) = (self.wide_reg(high), self.v(true));
                self.emit(Ins::Shift { left: true, wide: true, dst: up, a: high, count: Op::I(32) });
                (self.wide_arith(BinOp::Or, Op::R(up), low), out)
            }
            ("from_int" | "from_pointer", [out, value]) => {
                let value = self.expr(value);
                (self.wide(value), out)
            }
            ("from_u32", [out, value]) => {
                let value = self.expr(value);
                (self.zeros_above(value), out)
            }
            ("neg", [a, out]) => {
                let a = self.wide_value(a);
                (self.wide_arith(BinOp::Sub, Op::I(0), a), out)
            }
            ("not", [a, out]) => {
                let a = self.wide_value(a);
                (self.wide_arith(BinOp::Xor, a, Op::I(-1)), out)
            }
            ("shl", [a, n, out]) | ("shr", [a, n, out, _]) => {
                let sign = args.get(3).is_some_and(|s| number(s) != Some(0));
                let (a, n) = (self.wide_value(a), self.expr(n));
                let a = self.reg(a, true);
                let count = match n {
                    Op::I(c) => Op::I(c & 63),
                    other => other,
                };
                let dst = self.v(true);
                self.emit(if op == "shl" || sign { Ins::Shift { left: op == "shl", wide: true, dst, a, count } } else { Ins::ShiftZeros { dst, a, count } });
                (Op::R(dst), out)
            }
            ("div", [a, b, out, sign, rest, message]) if number(sign).is_some() && number(rest).is_some() => {
                let (signed, rem) = (number(sign)? != 0, number(rest)? != 0);
                (self.wide_division(a, b, signed, rem, message), out)
            }
            _ => return None,
        })
    }

    /// `a op b`, 64 bits (a number that an instruction can't hold in a register first).
    fn wide_arith(&mut self, op: BinOp, a: Op, b: Op) -> Op {
        if let (Op::I(a), Op::I(b)) = (a, b) {
            return Op::I(match op {
                BinOp::Add => a.wrapping_add(b),
                BinOp::Sub => a.wrapping_sub(b),
                BinOp::Mul => a.wrapping_mul(b),
                BinOp::And => a & b,
                BinOp::Or => a | b,
                BinOp::Xor => a ^ b,
            });
        }
        let (a, b) = if matches!(a, Op::I(_)) && op != BinOp::Sub { (b, a) } else { (a, b) };
        let a = self.reg(a, true);
        let b = match b {
            Op::I(c) if !fits(c) => Op::R(self.reg(b, true)),
            other => other,
        };
        let dst = self.v(true);
        self.emit(Ins::Bin { op, wide: true, dst, a, b });
        Op::R(dst)
    }

    /// The 32 bits of `op` as 64, zeros above them.
    fn zeros_above(&mut self, op: Op) -> Op {
        match op {
            Op::I(c) => Op::I(i64::from(c as u32)),
            Op::R(_) => {
                let (a, up, dst) = (self.wide_reg(op), self.v(true), self.v(true));
                self.emit(Ins::Shift { left: true, wide: true, dst: up, a, count: Op::I(32) });
                self.emit(Ins::ShiftZeros { dst, a: up, count: Op::I(32) });
                Op::R(dst)
            }
        }
    }

    /// The register of the 64-bit variable whose address `e` is, if it's in one (see `wide_locals`).
    fn wide_home(&self, e: &Expr) -> Option<V> {
        match &self.vars.get(wide_variable(e)?)?.0 {
            Place::Reg(v) => Some(*v),
            _ => None,
        }
    }

    /// The 64-bit `value` put at address `to`, which is given back as (base, disp) if it's in memory.
    fn wide_store(&mut self, to: &Expr, value: Op) -> Option<(Base, i64)> {
        if let Some(home) = self.wide_home(to) {
            self.mov(home, value);
            return None;
        }
        let (base, disp) = self.base(to);
        let (base, disp) = self.operand(base, disp, false);
        self.store(Addr::at(base.clone(), disp), value, 8);
        Some((base, disp))
    }

    /// Whether the 64-bit number at address `e` is in a register, or is worked out into one here
    /// (`wide_value`), a choice's either way: it may have no place in memory.
    fn held_whole(&self, e: &Expr) -> bool {
        match uncast(e) {
            Expr::Ternary { then, otherwise, .. } => self.held_whole(then) || self.held_whole(otherwise),
            inner => wide_name(e) || wide_name(inner) || self.wide_home(e).is_some(),
        }
    }

    /// The 64-bit number at address `e`: read from there, or worked out if a call made here gives it.
    fn wide_value(&mut self, e: &Expr) -> Op {
        if let Some(home) = self.wide_home(e) {
            return Op::R(home);
        }
        if let Some((value, out)) = self.wide_call(e) {
            if !scratch(out) {
                self.wide_store(out, value);
                if let Some(home) = self.wide_home(out) {
                    return Op::R(home);
                }
            }
            return value;
        }
        // (a choice between two)
        if let Expr::Ternary { cond, then, otherwise } = uncast(e) {
            let dst = self.variable(true);
            let (yes, no, end) = (self.block(), self.block(), self.block());
            self.branch(cond, yes, no);
            for (block, value) in [(yes, then), (no, otherwise)] {
                self.start(block);
                let value = self.wide_value(value);
                self.mov(dst, value);
                self.jump(end);
            }
            self.start(end);
            return Op::R(dst);
        }
        let (base, disp) = self.base(e);
        let (base, disp) = self.operand(base, disp, false);
        let dst = self.v(true);
        self.emit(Ins::Load { dst, addr: Addr::at(base, disp), size: 8, signed: false });
        Op::R(dst)
    }

    /// `e`'s value and where its call puts it, if it's a call made here (see `wide_result`).
    fn wide_call<'e>(&mut self, e: &'e Expr) -> Option<(Op, &'e Expr)> {
        match e {
            Expr::Cast { expr, ty: Type::Pointer(_) } => self.wide_call(expr),
            Expr::Call { name, args } => self.wide_result(name, args),
            _ => None,
        }
    }

    /// A comparison of two 64-bit numbers (`__sf_wide_cmp(a, b, signed) < 0`).
    fn wide_comparison(&mut self, left: &Expr, op: &Token, right: &Expr) -> Option<(Cc, Op, Op)> {
        let Expr::Call { name, args } = left else { return None };
        let [a, b, sign] = &args[..] else { return None };
        if name != "__sf_wide_cmp" || !is_comparison(op) || CodeGen::constant(right) != Some(0) {
            return None;
        }
        let signed = CodeGen::constant(sign)? != 0;
        let (a, b) = (self.wide_value(a), self.wide_value(b));
        let a = self.reg(a, true);
        let b = match b {
            Op::I(c) if !fits(c) => Op::R(self.reg(b, true)),
            other => other,
        };
        let cc = match Cc::of(op) {
            Cc::L if !signed => Cc::B,
            Cc::Le if !signed => Cc::Be,
            Cc::G if !signed => Cc::A,
            Cc::Ge if !signed => Cc::Ae,
            cc => cc,
        };
        Some((cc, Op::R(a), b))
    }

    /// `a / d`, unsigned, for `d` not a power of 2 (Granlund and Montgomery): the high half of `a`
    /// times a multiplier, 2^(64 + k) / d rounded up, exact where that's at most 2^k / d above it.
    fn unsigned_quotient(&mut self, a: V, d: u64) -> Op {
        let zeros = d.trailing_zeros();
        let multiplier = |odd: u64, bits: u32| (0..=64 - (odd - 1).leading_zeros()).find_map(|k| {
            // (2^(64 + k) can be 2^128: worked out from one less)
            let below = if k == 64 { u128::MAX } else { (1u128 << (64 + k)) - 1 };
            let m = below / u128::from(odd) + 1;
            let above = m.wrapping_mul(u128::from(odd)).wrapping_sub(below.wrapping_add(1));
            (m <= u128::from(u64::MAX) && above <= 1u128 << (k + 64 - bits)).then_some((m as u64, k))
        });
        let shifted = |this: &mut Self, a: V, count: u32| {
            if count == 0 {
                return a;
            }
            let dst = this.v(true);
            this.emit(Ins::ShiftZeros { dst, a, count: Op::I(i64::from(count)) });
            dst
        };
        // (as it is, or with `d`'s factors of 2 taken off both first)
        let way = multiplier(d, 64).map(|(m, k)| (0, m, k)).or_else(|| (zeros > 0).then(|| multiplier(d >> zeros, 64 - zeros)).flatten().map(|(m, k)| (zeros, m, k)));
        if let Some((first, m, k)) = way {
            let a = shifted(self, a, first);
            let m = self.reg(Op::I(m as i64), true);
            let high = self.v(true);
            self.emit(Ins::MulHigh { signed: false, dst: high, a: m, b: a });
            return Op::R(shifted(self, high, k));
        }
        // (a multiplier of 65 bits, its top one added apart: (((a - high) >> 1) + high) >> (k - 1))
        let k = 64 - (d - 1).leading_zeros();
        let below = if k == 64 { u128::MAX } else { (1u128 << (64 + k)) - 1 };
        let m = self.reg(Op::I((below / u128::from(d) + 1) as u64 as i64), true);
        let high = self.v(true);
        self.emit(Ins::MulHigh { signed: false, dst: high, a: m, b: a });
        let rest = self.wide_arith(BinOp::Sub, Op::R(a), Op::R(high));
        let rest = self.reg(rest, true);
        let half = shifted(self, rest, 1);
        let sum = self.wide_arith(BinOp::Add, Op::R(half), Op::R(high));
        let sum = self.reg(sum, true);
        Op::R(shifted(self, sum, k - 1))
    }

    /// `a / d`, signed and toward zero, for `d` other than 0, 1 and -1 (Granlund and Montgomery's
    /// signed way, whose multiplier is 2^63 to 2^64: as a signed one 2^64 less, so `a` is added).
    fn signed_quotient(&mut self, a: V, d: i64) -> Op {
        let size = d.unsigned_abs();
        let bits = 64 - (size - 1).leading_zeros();
        let m = self.reg(Op::I(((1u128 << (63 + bits)) / u128::from(size) + 1) as u64 as i64), true);
        let high = self.v(true);
        self.emit(Ins::MulHigh { signed: true, dst: high, a: m, b: a });
        let sum = self.wide_arith(BinOp::Add, Op::R(high), Op::R(a));
        let sum = self.reg(sum, true);
        let (quotient, sign) = (self.v(true), self.v(true));
        self.emit(Ins::Shift { left: false, wide: true, dst: quotient, a: sum, count: Op::I(i64::from(bits) - 1) });
        self.emit(Ins::Shift { left: false, wide: true, dst: sign, a, count: Op::I(63) });
        // (1 more for an `a` below 0; for a `d` below 0 the other way about)
        let (from, less) = if d < 0 { (sign, quotient) } else { (quotient, sign) };
        self.wide_arith(BinOp::Sub, Op::R(from), Op::R(less))
    }

    /// `a / b` or (`rem`) `a % b`, 64 bits; `message` is what a division by zero says.
    fn wide_division(&mut self, a: &Expr, b: &Expr, signed: bool, rem: bool, message: &Expr) -> Op {
        let (a, b) = (self.wide_value(a), self.wide_value(b));
        // (an unsigned one by a power of 2: a shift, or its low bits)
        if let Op::I(c) = b
            && !signed
            && (c as u64).is_power_of_two()
        {
            if rem {
                return self.wide_arith(BinOp::And, a, Op::I(c.wrapping_sub(1)));
            }
            let (a, dst) = (self.reg(a, true), self.v(true));
            self.emit(Ins::ShiftZeros { dst, a, count: Op::I(i64::from((c as u64).trailing_zeros())) });
            return Op::R(dst);
        }
        let known = match b {
            Op::I(c) => Some(c),
            Op::R(_) => None,
        };
        // (by any other number, for speed: a multiplication, 3 cycles or 4 where `div` takes 7 to 18)
        if let Some(c) = known
            && !self.f.small
            && c != 0
            && !(signed && matches!(c, 1 | -1))
        {
            let a = self.reg(a, true);
            let quotient = if signed { self.signed_quotient(a, c) } else { self.unsigned_quotient(a, c as u64) };
            if !rem {
                return quotient;
            }
            let times = self.wide_arith(BinOp::Mul, quotient, Op::I(c));
            return self.wide_arith(BinOp::Sub, Op::R(a), times);
        }
        let (a, b, dst) = (self.reg(a, true), self.reg(b, true), self.v(true));
        if known.is_none_or(|c| c == 0) {
            let (fails, goes_on) = (self.block(), self.block());
            self.end(Term::Br { cc: Cc::E, wide: true, cmp: Cmp::Regs(b, Op::I(0)), yes: fails, no: goes_on });
            self.start(fails);
            self.call(runtime::DIVISION_BY_ZERO, std::slice::from_ref(message), false);
            self.jump(goes_on);
            self.start(goes_on);
        }
        if !signed || known.is_some_and(|c| c != -1) {
            self.emit(Ins::DivWide { rem, signed, dst, a, b });
            return Op::R(dst);
        }
        // (by -1: the number negated, as the least one divided by it would be a trap)
        let (negate, divide, end) = (self.block(), self.block(), self.block());
        self.end(Term::Br { cc: Cc::E, wide: true, cmp: Cmp::Regs(b, Op::I(-1)), yes: negate, no: divide });
        self.start(negate);
        if rem {
            self.emit(Ins::Mov { dst, src: Op::I(0) });
        } else {
            let zero = self.reg(Op::I(0), true);
            self.emit(Ins::Bin { op: BinOp::Sub, wide: true, dst, a: zero, b: Op::R(a) });
        }
        self.jump(end);
        self.start(divide);
        self.emit(Ins::DivWide { rem, signed, dst, a, b });
        self.start(end);
        Op::R(dst)
    }

    fn call(&mut self, name: &str, args: &[Expr], used: bool) -> Op {
        // (a 64-bit number's operation, its result put where the call says)
        if let Some((value, out)) = self.wide_result(name, args) {
            return match self.wide_store(out, value) {
                Some((base, disp)) if used => Op::R(self.address(base, disp)),
                _ => Op::I(0),
            };
        }
        // (a function that only reads a number in a register is given the address of a copy)
        if args.iter().take(wide_reads(name)).any(|a| self.wide_home(a).is_some()) {
            let mut args = args.to_vec();
            for (i, arg) in args.iter_mut().enumerate().take(wide_reads(name)) {
                if let Some(home) = self.wide_home(arg) {
                    let copy = format!("{}.read{i}", wide_variable(arg).expect("checked"));
                    let slot = match self.vars.get(&copy) {
                        Some((Place::Slot(slot), _)) => *slot,
                        _ => self.slot(8),
                    };
                    self.vars.insert(copy.clone(), (Place::Slot(slot), Ty::ptr_to(Ty::U8)));
                    self.emit(Ins::Store { addr: Addr::slot(slot), src: Op::R(home), size: 8 });
                    *arg = Expr::Cast { expr: Part::new(Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(copy)) }), ty: Type::Pointer(Box::new(Type::Int)) };
                }
            }
            return self.call(name, &args, used);
        }
        if name == "__sf_wide_truth"
            && let [a] = args
        {
            let a = self.wide_value(a);
            let a = self.reg(a, true);
            return self.compare(Cc::Ne, true, Op::R(a), Op::I(0));
        }
        if name == COPY
            && let [to, from, Expr::Literal(Literal::Int(8))] = args
            && (self.held_whole(from) || self.wide_home(to).is_some() || wide_marked(from))
        {
            let value = self.wide_value(from);
            return match self.wide_store(to, value) {
                Some((base, disp)) if used => Op::R(self.address(base, disp)),
                _ => Op::I(0),
            };
        }
        if name == ZERO
            && let [to, Expr::Literal(Literal::Int(8))] = args
            && let Some(home) = self.wide_home(to)
        {
            self.emit(Ins::Mov { dst: home, src: Op::I(0) });
            return Op::I(0);
        }
        // a function's address: where its code is (the function made, as one that's called)
        if name == crate::frontend::lower::FN_ADDRESS
            && let [Expr::Literal(Literal::String(function))] = args
        {
            if runtime::is_runtime(function) {
                self.cg.runtime.insert(function.clone());
            } else {
                self.cg.called.insert(function.clone());
            }
            let dst = self.v(true);
            let symbol = self.cg.d.function_symbol(function);
            self.emit(Ins::Lea { dst, addr: Addr::at(Base::Symbol(symbol), 0) });
            return Op::R(dst);
        }
        // (the numbers of the engine of Surf's math: it writes them before it reads them, so they're not
        // cleared first. Tried with other values there: every result the same)
        if name == ZERO && !used && runtime::engine(&self.function) {
            return Op::I(0);
        }
        // `memset(at, 0, n)` of a few bytes (`sizeof` a value): cleared here as `ZERO` clears
        // them, where that's done with no call (see below)
        // (the numbers maybe made the width C takes them at: `(u64)4`)
        let number = |e: &Expr| {
            let mut e = e;
            while let Expr::Cast { expr, .. } = e {
                e = expr;
            }
            match e {
                Expr::Literal(Literal::Int(n)) => Some(*n),
                Expr::Sizeof(t) => Some(common::type_size(t, 8)),
                _ => None,
            }
        };
        if name == "memset"
            && !self.cg.functions.contains_key(name)
            && let [at, zero, size] = args
            && number(zero) == Some(0)
            && let Some(n) = number(size)
            && (1..=32).contains(&n)
            && (n >= 16 || n / 8 + n % 8 / 4 + n % 4 / 2 + n % 2 <= 2)
        {
            return self.call(ZERO, &[at.clone(), Expr::Literal(Literal::Int(n))], used);
        }
        // (a `printf` of text alone: `putchar` or `puts`, see `common::plain_print`)
        if !used && !self.cg.functions.contains_key(name) {
            match common::plain_print(name, args) {
                Some(common::PlainPrint::Char(c)) => {
                    let symbol = self.cg.d.extern_symbol("putchar");
                    self.call_ins(symbol, vec![(Op::I(i64::from(c)), false)], None, false);
                    return Op::I(0);
                }
                Some(common::PlainPrint::Line(text)) => {
                    let line = self.expr(&Expr::Literal(Literal::String(text)));
                    let symbol = self.cg.d.extern_symbol("puts");
                    self.call_ins(symbol, vec![(line, true)], None, false);
                    return Op::I(0);
                }
                None => {}
            }
        }
        // a small struct copied (5 to 32 bytes, in 4s): 4 bytes at a time, for the speed; a
        // struct just made was written a field at a time, 4 bytes or fewer each (see `lower`'s
        // literals), and a bigger read of what's just been written in smaller pieces waits for
        // them to reach the cache, where reads the size of the writes are given them at once
        if name == COPY
            && !self.f.small
            && let [to, from, Expr::Literal(Literal::Int(n))] = args
            && (5..=32).contains(n)
            && n % 4 == 0
        {
            let (to, to_disp) = self.base(to);
            let (to, to_disp) = self.operand(to, to_disp, false);
            let (from, from_disp) = self.base(from);
            let (from, from_disp) = self.operand(from, from_disp, false);
            for offset in (0..*n).step_by(4) {
                let value = self.v(false);
                self.emit(Ins::Load { dst: value, addr: Addr::at(from.clone(), from_disp + offset), size: 4, signed: false });
                self.emit(Ins::Store { addr: Addr::at(to.clone(), to_disp + offset), src: Op::R(value), size: 4 });
            }
            return if used { Op::R(self.address(to, to_disp)) } else { Op::I(0) };
        }
        // a few bytes zeroed or copied: done here, up to 8 bytes at a time (only where it's
        // shorter than the call: one or two pieces)
        if (name == ZERO || name == COPY)
            && let Some(Expr::Literal(Literal::Int(n))) = args.last()
            && (1..=32).contains(n)
        {
            let mut pieces = Vec::new();
            let mut at = 0;
            for size in [8, 4, 2, 1] {
                while n - at >= size {
                    pieces.push((at, size as u8));
                    at += size;
                }
            }
            if pieces.len() <= 2 && name == ZERO && args.len() == 2 {
                let (base, disp) = self.base(&args[0]);
                let (base, disp) = self.operand(base, disp, false);
                let zero = if *n > 8 { Op::R(self.reg(Op::I(0), true)) } else { Op::I(0) };
                for (offset, size) in pieces {
                    self.emit(Ins::Store { addr: Addr::at(base.clone(), disp + offset), src: zero, size });
                }
                return if used { Op::R(self.address(base, disp)) } else { Op::I(0) };
            }
            if pieces.len() <= 2 && name == COPY && args.len() == 3 {
                let (to, to_disp) = self.base(&args[0]);
                let (to, to_disp) = self.operand(to, to_disp, false);
                let (from, from_disp) = self.base(&args[1]);
                let (from, from_disp) = self.operand(from, from_disp, false);
                for (offset, size) in pieces {
                    let value = self.v(size == 8);
                    self.emit(Ins::Load { dst: value, addr: Addr::at(from.clone(), from_disp + offset), size, signed: false });
                    self.emit(Ins::Store { addr: Addr::at(to.clone(), to_disp + offset), src: Op::R(value), size });
                }
                return if used { Op::R(self.address(to, to_disp)) } else { Op::I(0) };
            }
        }
        // more bytes: 16 at a time (SSE2, which every 64-bit processor has), in a loop if there
        // are many, then what's left
        if (name == ZERO && args.len() == 2 || name == COPY && args.len() == 3)
            && let Some(Expr::Literal(Literal::Int(n))) = args.last()
            && *n >= 16
        {
            return self.block_bytes(*n, &args[0], (name == COPY).then(|| &args[1]), used);
        }
        // a pointer checked not to be null: tested here, and the error left for after the function
        if name == NONNULL
            && let [pointer, Expr::Literal(Literal::String(at))] = args
        {
            let pointer = self.expr(pointer);
            let src = self.reg(pointer, true);
            self.emit(Ins::Null { src, at: at.clone() });
            return Op::R(src);
        }
        // an index checked to be in range: compared here, and the error left for after the
        // function
        if name == INDEX
            && let [index, len, Expr::Literal(Literal::String(at))] = args
            && let Some(n) = CodeGen::constant(len)
        {
            // (an index that's always in range needs no check)
            let checked = !self.interval(index).is_some_and(|(least, most)| least >= 0 && most < n);
            let index = self.expr(index);
            return self.range(index, n, at, checked);
        }
        // (a string written in the code is held by no one, its count below 0: holding it once more
        // or letting it go changes nothing, and `__sf_str_retain` gives it back as it is; and so
        // for a variable or an array that only ever holds those, see `static_texts`; and so for
        // their atomic versions in a program with threads, see `threads`)
        if matches!(name, "__sf_str_retain" | "__sf_str_release" | "__sf_str_retain_mt" | "__sf_str_release_mt")
            && let [text] = args
            && (text_literal(text) || matches!(text, Expr::Variable(v) if self.text_params.contains(v)) || static_text(text, &self.cg.static_texts.0, &self.cg.static_texts.1))
        {
            return if name.starts_with("__sf_str_retain") { self.expr(text) } else { Op::I(0) };
        }
        if (name == "__sf_str_release_all" && args.len() == 2 || name.starts_with(DROP_PREFIX) && args.len() == 1)
            && address_of_var(&args[0]).is_some_and(|a| self.cg.static_texts.1.contains(a))
        {
            return Op::I(0);
        }
        // (the text of a string that's never null is the string: see `__sf_str_text`; a global
        // not while the globals are being set)
        let setting = self.function == crate::frontend::GLOBALS_FUNCTION || self.inlining.iter().any(|f| f == crate::frontend::GLOBALS_FUNCTION);
        if name == "__sf_str_text"
            && let [text] = args
            && (text_literal(text)
                || matches!(text, Expr::Unary { op: Token::Star, expr } if element_of(expr).is_some_and(|a| self.cg.static_texts.1.contains(a)))
                || matches!(text, Expr::Variable(g) if !setting && self.cg.static_texts.2.contains(g)))
        {
            return self.expr(text);
        }
        // (`abs`, `min`, `max` of floats: the runtime's version for floats)
        let user = self.cg.functions.contains_key(name) && !runtime::is_runtime(name);
        let float_builtin = runtime::typed_builtin(name) && !user && self.cg.types.of(&Expr::Call { name: name.to_string(), args: args.to_vec() }).resolved().is_float();
        let name = if float_builtin { runtime::typed_builtin_for(name, true) } else { callee(self.cg, name) };
        // (two short strings, neither empty, one after the other: `strings.sf`'s
        // `__sf_short_pair`, with their values as 64-bit numbers. The second's bytes, its value
        // shifted right by 8, go 8 bits past the first's size in bytes (its first byte is 2 *
        // size + 1, so 4 * that + 4 bits up); its first byte, 2 * size + 1, added to the first's,
        // less 1, makes the first byte 2 * (both sizes) + 1.)
        if name == "__sf_short_pair"
            && let [x, y] = args
        {
            let a = self.expr(x);
            let a = self.reg(a, true);
            let b = self.expr(y);
            let b = self.reg(b, true);
            let (low_a, size_a, count) = (self.v(false), self.v(false), self.v(false));
            self.emit(Ins::Mov { dst: low_a, src: Op::R(a) });
            self.emit(Ins::Bin { op: BinOp::And, wide: false, dst: size_a, a: low_a, b: Op::I(255) });
            let times = self.v(false);
            self.emit(Ins::Shift { left: true, wide: false, dst: times, a: size_a, count: Op::I(2) });
            self.emit(Ins::Bin { op: BinOp::Add, wide: false, dst: count, a: times, b: Op::I(4) });
            let (bytes, moved) = (self.v(true), self.v(true));
            self.emit(Ins::ShiftZeros { dst: bytes, a: b, count: Op::I(8) });
            self.emit(Ins::Shift { left: true, wide: true, dst: moved, a: bytes, count: Op::R(count) });
            let (low_b, first_b, less) = (self.v(false), self.v(false), self.v(false));
            self.emit(Ins::Mov { dst: low_b, src: Op::R(b) });
            self.emit(Ins::Bin { op: BinOp::And, wide: false, dst: first_b, a: low_b, b: Op::I(255) });
            self.emit(Ins::Bin { op: BinOp::Sub, wide: false, dst: less, a: first_b, b: Op::I(1) });
            let Op::R(added) = self.wide(Op::R(less)) else { unreachable!() };
            let (with_bytes, joined) = (self.v(true), self.v(true));
            self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: with_bytes, a, b: Op::R(moved) });
            self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: joined, a: with_bytes, b: Op::R(added) });
            return Op::R(joined);
        }
        // (the 0s a 64-bit number ends with: `strings.sf`'s `__sf_low_zeros`)
        if name == "__sf_low_zeros"
            && let [x] = args
        {
            let v = self.wide_value(x);
            let a = self.reg(v, true);
            let dst = self.v(false);
            self.emit(Ins::Ctz { wide: true, dst, a });
            return Op::R(dst);
        }
        // (a short string's hash, `strings.sf`'s `__sf_short_hash`, with its value as a 64-bit
        // number: its halves, the high one the value shifted right by 32, each multiplied, added, and the high half of that folded into the low)
        if name == "__sf_short_hash"
            && let [x] = args
        {
            let v = self.expr(x);
            let v = self.reg(v, true);
            let (low, high_wide, high) = (self.v(false), self.v(true), self.v(false));
            self.emit(Ins::Mov { dst: low, src: Op::R(v) });
            self.emit(Ins::Shift { left: false, wide: true, dst: high_wide, a: v, count: Op::I(32) });
            self.emit(Ins::Mov { dst: high, src: Op::R(high_wide) });
            let (a, b, sum) = (self.v(false), self.v(false), self.v(false));
            self.emit(Ins::Bin { op: BinOp::Mul, wide: false, dst: a, a: low, b: Op::I(i64::from(0x9E37_79B9_u32 as i32)) });
            self.emit(Ins::Bin { op: BinOp::Mul, wide: false, dst: b, a: high, b: Op::I(i64::from(0x85EB_CA6B_u32 as i32)) });
            self.emit(Ins::Bin { op: BinOp::Add, wide: false, dst: sum, a, b: Op::R(b) });
            let (shifted, top, hash) = (self.v(false), self.v(false), self.v(false));
            self.emit(Ins::Shift { left: false, wide: false, dst: shifted, a: sum, count: Op::I(16) });
            self.emit(Ins::Bin { op: BinOp::And, wide: false, dst: top, a: shifted, b: Op::I(0xFFFF) });
            self.emit(Ins::Bin { op: BinOp::Xor, wide: false, dst: hash, a: sum, b: Op::R(top) });
            return Op::R(hash);
        }
        // (a 64-bit number's hash, `strings.sf`'s `__sf_hash_wide`: the two halves of its product with
        // 2^64 over the golden ratio, one folded into the other)
        if name == "__sf_hash_wide"
            && let [x] = args
        {
            let k = self.wide_value(x);
            let k = self.reg(k, true);
            let (golden, low, high, both, hash) = (self.v(true), self.v(true), self.v(true), self.v(true), self.v(false));
            self.emit(Ins::Mov { dst: golden, src: Op::I(0x9E37_79B9_7F4A_7C15_u64 as i64) });
            self.emit(Ins::Bin { op: BinOp::Mul, wide: true, dst: low, a: k, b: Op::R(golden) });
            self.emit(Ins::MulHigh { signed: false, dst: high, a: golden, b: k });
            self.emit(Ins::Bin { op: BinOp::Xor, wide: true, dst: both, a: low, b: Op::R(high) });
            self.emit(Ins::Mov { dst: hash, src: Op::R(both) });
            return Op::R(hash);
        }
        // (two ints' hash, `strings.sf`'s `__sf_hash_fib`: the 64-bit number `hi * 2^32 + lo`
        // (each sign-extended) times 2^64 over the golden ratio, the high half of that)
        if name == "__sf_hash_fib"
            && let [hi, lo] = args
        {
            let (a, b) = (self.expr(hi), self.expr(lo));
            let (high, low) = (self.wide_reg(a), self.wide_reg(b));
            let (shifted, k, golden, product, top, hash) = (self.v(true), self.v(true), self.v(true), self.v(true), self.v(true), self.v(false));
            self.emit(Ins::Shift { left: true, wide: true, dst: shifted, a: high, count: Op::I(32) });
            self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: k, a: shifted, b: Op::R(low) });
            self.emit(Ins::Mov { dst: golden, src: Op::I(0x9E37_79B9_7F4A_7C15_u64 as i64) });
            self.emit(Ins::Bin { op: BinOp::Mul, wide: true, dst: product, a: k, b: Op::R(golden) });
            self.emit(Ins::Shift { left: false, wide: true, dst: top, a: product, count: Op::I(32) });
            self.emit(Ins::Mov { dst: hash, src: Op::R(top) });
            return Op::R(hash);
        }
        // (a float without its sign: one instruction, no call; a NaN's sign, which nothing
        // prints, is cleared as C's `fabs` does)
        if matches!(name, "__sf_fabs" | "fabs")
            && let [x] = args
            && self.is_float(x)
        {
            let a = self.fexpr(x);
            let dst = self.fv();
            self.emit(Ins::FAbs { dst, a });
            return Op::R(dst);
        }
        // (a double's bits as ints and back, `math.sf`'s `__sf_high`, `__sf_low` and `__sf_double`:
        // in registers, see `Ins::FBits`)
        if !user
            && matches!(name, "__sf_high" | "__sf_low")
            && let [x] = args
        {
            let src = self.fexpr(x);
            let dst = self.v(false);
            // (its bits are in a register already: see `__sf_whole` below)
            if name == "__sf_low"
                && let Some(raw) = self.raw_of(src)
            {
                self.emit(Ins::Mov { dst, src: Op::R(raw) });
                return Op::R(dst);
            }
            self.emit(Ins::FBits { dst, src, high: name == "__sf_high" });
            return Op::R(dst);
        }
        if !user
            && name == "__sf_head"
            && let [x] = args
        {
            let a = self.fexpr(x);
            let dst = self.fv();
            self.emit(Ins::FHead { dst, a });
            return Op::R(dst);
        }
        // (the low half of a double's bits, all of them kept for what follows: only math.sf's, of
        // a value set once)
        if !user
            && name == "__sf_kept_low"
            && let [x] = args
        {
            let src = self.fexpr(x);
            if let Some((_, low)) = self.low_halves.iter().rev().find(|(of, _)| *of == src) {
                return Op::R(*low);
            }
            let raw = self.raw_of(src).unwrap_or_else(|| {
                let raw = self.v(true);
                self.emit(Ins::FRaw { dst: raw, src });
                self.raw.push((src, raw));
                raw
            });
            let dst = self.v(false);
            self.emit(Ins::Mov { dst, src: Op::R(raw) });
            return Op::R(dst);
        }
        // (the exponentials' last step, in whole numbers: z's bits without the 8 that said it's
        // decided are the sum's last ones, rounded; the row's third number is the rest of it, less
        // what kk's low 9 bits add at 2^43, whose higher ones are the power of 2)
        if !user
            && name == "__sf_rounded"
            && let [z, kk, row, _] = args
        {
            let (z, kk) = (self.fexpr(z), self.fexpr(kk));
            if let (Some(z), Some(kk)) = (self.raw_of(z), self.raw_of(kk)) {
                let row = self.expr(row);
                let row = self.reg(row, true);
                let (last, own, up, rest, sum, whole, dst) = (self.v(true), self.v(true), self.v(true), self.v(true), self.v(true), self.v(true), self.fv());
                self.emit(Ins::Shift { left: true, wide: true, dst: up, a: kk, count: Op::I(42) });
                self.emit(Ins::Load { dst: rest, addr: Addr::at(Base::Reg(row), 16384), size: 8, signed: false });
                self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: sum, a: up, b: Op::R(rest) });
                self.emit(Ins::Shift { left: false, wide: true, dst: last, a: z, count: Op::I(9) });
                self.emit(Ins::AddWide { dst: own, a: last, number: ((STEPS_OFF as u64) << 42).wrapping_add(1).wrapping_sub(0.0029296875f64.to_bits() >> 9) });
                self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: whole, a: sum, b: Op::R(own) });
                self.emit(Ins::FOfRaw { dst, src: whole });
                return Op::R(dst);
            }
        }
        // (an exponential's power of 2 with its fraction: in vector registers, where kk and what it's for are)
        if !user
            && name == "__sf_fine_power"
            && let [kk, row] = args
        {
            let kk = self.fexpr(kk);
            let row = self.expr(row);
            let row = self.reg(row, true);
            let (steps, bits, dst) = (self.fv(), self.fv(), self.fv());
            self.emit(Ins::FSteps { dst: steps, a: kk });
            self.emit(Ins::FLoad { dst: bits, addr: Addr::at(Base::Reg(row), 16384), single: false });
            self.emit(Ins::FBin { op: FOp::Bits, dst, a: steps, b: bits, single: false });
            return Op::R(dst);
        }
        if !user
            && name == "__sf_fine_test"
            && let [t] = args
        {
            let a = self.fexpr(t);
            let (power, dst) = (self.fv(), self.fv());
            self.emit(Ins::FPower { dst: power, a });
            self.emit(Ins::FBinMem { op: FOp::Bits, dst, a: power, b: FMem::Bits(FINE_TEST.wrapping_sub(1.0f64.to_bits())), single: false });
            return Op::R(dst);
        }
        if !user
            && name == "__sf_power"
            && let [x, power] = args
        {
            let src = self.fexpr(x);
            // (only its low 12 bits count: no sign extended; and `n >> c`'s are n's, c higher, for a
            // c that leaves 12 of 32)
            let (from, by) = match power {
                Expr::Binary { left, op: Token::Shr, right } if matches!(**right, Expr::Literal(Literal::Int(0..=20))) => (&**left, if let Expr::Literal(Literal::Int(c)) = **right { c } else { 0 }),
                other => (other, 0),
            };
            let n = self.expr(from);
            let n = self.reg(n, false);
            // (n's register as 64 bits: what its upper half holds is shifted out)
            let power = self.v(true);
            self.emit(Ins::Shift { left: false, wide: true, dst: power, a: n, count: Op::I(by) });
            let (raw, up, sum, dst) = (self.v(true), self.v(true), self.v(true), self.fv());
            self.emit(Ins::FRaw { dst: raw, src });
            self.emit(Ins::Shift { left: true, wide: true, dst: up, a: power, count: Op::I(52) });
            self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: sum, a: up, b: Op::R(raw) });
            self.emit(Ins::FOfRaw { dst, src: sum });
            return Op::R(dst);
        }
        // (whether a double holds a whole number k + 1.5 2^52 with -limit <= k < limit: its bits are
        // that sum's own, k more than 1.5 2^52's; kept for the `__sf_low` of it that follows, which
        // `math.sf` asks for only then and of a value set once)
        if !user
            && let Some(one) = match name {
                "__sf_whole" => Some(6755399441055744.0f64),
                "__sf_whole_part" => Some(6597069767650.0),
                _ => None,
            }
            && let [x, Expr::Literal(Literal::Int(limit))] = args
        {
            let src = self.fexpr(x);
            let (raw, off, dst) = (self.v(true), self.v(true), self.v(false));
            self.emit(Ins::FRaw { dst: raw, src });
            // (the low half first: what's made of it doesn't wait for the sum, which can then be where `raw` was)
            let low = self.v(false);
            self.emit(Ins::Mov { dst: low, src: Op::R(raw) });
            self.low_halves.push((src, low));
            self.emit(Ins::AddWide { dst: off, a: raw, number: (*limit as u64).wrapping_sub(one.to_bits()) });
            self.emit(Ins::Set { cc: Cc::B, wide: true, dst, cmp: Cmp::Regs(off, Op::I(2 * limit)) });
            self.raw.push((src, raw));
            return Op::R(dst);
        }
        if !user
            && let Some(bits) = match name {
                "__sf_mantissa" => Some(52),
                "__sf_fraction" => Some(45),
                _ => None,
            }
            && let [x] = args
        {
            let a = self.fexpr(x);
            let dst = self.fv();
            self.emit(Ins::FMantissa { dst, a, bits });
            return Op::R(dst);
        }
        if !user
            && name == "__sf_exponent"
            && let [x] = args
        {
            let a = self.fexpr(x);
            let dst = self.fv();
            self.emit(Ins::FExponent { dst, a });
            return Op::R(dst);
        }
        // (what rounding left out of a product: exactly, as `math.sf`'s Surf code finds it)
        if !user
            && name == "__sf_prod_error"
            && self.cg.cpu >= Cpu::Avx2
            && let [a, b, p] = args
        {
            let (a, b, c) = (self.fexpr(a), self.fexpr(b), self.fexpr(p));
            let dst = self.fv();
            self.emit(Ins::FMulSub { op: "msub", dst, a, b, c });
            return Op::R(dst);
        }
        // (`math.sf`'s two results of one function, in one register)
        if !user
            && name == "__sf_both"
            && let [a, b] = args
        {
            let (first, second) = (self.fexpr(a), self.fexpr(b));
            let dst = self.f.fresh_float(true);
            self.is_var.push(false);
            self.emit(Ins::PairOf { dst, first, second });
            return Op::R(dst);
        }
        // (a result's sign, its argument's)
        if !user
            && name == "__sf_signed"
            && let [a, of] = args
        {
            let (a, of) = (self.fexpr(a), self.fexpr(of));
            let dst = self.fv();
            self.emit(Ins::FSigned { dst, a, of });
            return Op::R(dst);
        }
        // (its number near 1 less 1, exactly: `a b - 1`, rounded once)
        if !user
            && name == "__sf_off_one"
            && self.cg.cpu >= Cpu::Avx2
            && let [a, b, _, _] = args
        {
            let (a, b, c) = (self.fexpr(a), self.fexpr(b), self.fconst(1.0));
            let dst = self.fv();
            self.emit(Ins::FMulSub { op: "msub", dst, a, b, c });
            return Op::R(dst);
        }
        // (its first stages' multiply-adds)
        if !user
            && let Some(op) = match name {
                "__sf_muladd" => Some("madd"),
                "__sf_nmuladd" => Some("nmadd"),
                _ => None,
            }
            && self.cg.cpu >= Cpu::Avx2
            && let [a, b, c] = args
        {
            let (a, b, c) = (self.fexpr(a), self.fexpr(b), self.fexpr(c));
            let dst = self.fv();
            self.emit(Ins::FMulSub { op, dst, a, b, c });
            return Op::R(dst);
        }
        if !user
            && name == "__sf_double"
            && let [hi, lo] = args
        {
            let h = self.expr(hi);
            let hi = self.reg(h, false);
            let lo = if matches!(lo, Expr::Literal(Literal::Int(0))) {
                None
            } else {
                let l = self.expr(lo);
                Some(self.reg(l, false))
            };
            let dst = self.fv();
            self.emit(Ins::FWords { dst, hi, lo });
            return Op::R(dst);
        }
        // (C's `sqrt`: one instruction, the same correctly rounded root, no call)
        if name == "sqrt"
            && !user
            && let [x] = args
            && self.cg.types.of(&Expr::Call { name: name.to_string(), args: args.to_vec() }).resolved() == Ty::Float
        {
            let a = self.fexpr(x);
            let dst = self.fv();
            self.emit(Ins::FSqrt { dst, a });
            return Op::R(dst);
        }
        let leaf = self.cg.leaf_inline.get(&(self.function.clone(), name.to_string())).map(|node| (*node, true));
        // (in a function of the runtime's that seldom runs, only what's no bigger than a call, or
        // called from there only: see `runtime::cold`)
        if let Some((node, always)) = self.cg.inline.get(name).copied().or(leaf)
            && (always || (!self.cg.cold(&self.function) && (self.depth > 0 || self.written_out > 0 || self.library || self.cg.recursive.contains(&self.function))))
            && self.f.wide.len() < BUDGET
            && self.inlining.len() < 12
            && !self.inlining.iter().any(|f| f == name)
        {
            return self.inline(name, node, args, used);
        }
        let surf = self.cg.functions.contains_key(name);
        if runtime::is_runtime(name) {
            self.cg.runtime.insert(name.to_string());
        } else if surf {
            self.cg.called.insert(name.to_string());
        }
        let symbol = if surf { self.cg.d.function_symbol(name) } else { self.cg.d.called(common::c_function(name, self.cg.d.target)) };
        // a function made this way takes its ints as 32-bit values; any other gets every
        // argument whole
        let halves = surf && self.cg.lir.contains(name);
        let params = self.cg.types.param_types(name);
        // which arguments are floats: as the parameters are, or C's function of doubles says, or
        // as the argument is (as the first generator decides it)
        let signature = c_double_function(name);
        let float_param = |i: usize, arg: &Expr| match (&params, signature) {
            (Some(params), _) => params.get(i).is_some_and(Ty::is_float),
            (None, Some(signature)) => signature.as_bytes().get(i) == Some(&b'd'),
            _ => self.cg.types.of(arg).resolved().is_float(),
        };
        let floats: Vec<bool> = args.iter().enumerate().map(|(i, arg)| float_param(i, arg)).collect();
        let mut passed = vec![(Op::I(0), true); args.len()];
        // (worked out left to right, as always)
        for (i, arg) in args.iter().enumerate() {
            // (a parameter the function never uses gets 0 for a harmless argument)
            if surf && self.unused(name, i) && harmless(arg) {
                if floats[i] {
                    passed[i] = (Op::R(self.fconst(0.0)), true);
                }
                continue;
            }
            if floats[i] {
                passed[i] = (Op::R(self.fexpr(arg)), true);
                continue;
            }
            let value = self.expr(arg);
            let pointer = self.is_ptr(arg) || params.as_ref().is_some_and(|p| p.get(i).is_some_and(Ty::is_ptr));
            // (a C function known to take a 32-bit int there reads just that: not widened)
            let int_param = !surf && crate::frontend::types::c_int_params(name).is_some_and(|sig| sig.as_bytes().get(i) == Some(&b'i'));
            passed[i] = match (halves, pointer) {
                (true, true) => (self.wide(value), true),
                (true, false) => (value, false),
                (false, false) if int_param && !matches!(value, Op::R(v) if self.f.wide[v]) => (value, false),
                (false, _) => (value, true),
            };
        }
        // (printf reads only 32 bits of an int its format says is one: an int's register, or a
        // number of 32 bits)
        if name == "printf"
            && !surf
            && let Some(Expr::Literal(Literal::String(format))) = args.first()
            && let Some(ints) = printf_ints(format)
        {
            for ((op, whole), int) in passed.iter_mut().skip(1).zip(ints) {
                if int && (matches!(op, Op::R(v) if !self.f.wide[*v]) || matches!(op, Op::I(c) if fits(*c))) {
                    *whole = false;
                }
            }
        }
        let returns_float = self.cg.types.returns(name).resolved().is_float() || (!surf && signature.is_some());
        let ret = used.then(|| if returns_float { self.fv() } else { self.v(self.cg.types.returns(name).resolved().is_ptr()) });
        // (a C function whose signature is known, `sqrt` say, takes no more than it says: no
        // float passed in an int register too, as a variadic one's is on Windows)
        self.call_ins(symbol, passed, ret, !surf && signature.is_none());
        ret.map_or(Op::I(0), Op::R)
    }

    // ---- conditions ----

    /// Go to `yes` if `left cc right`, else to `no`.
    fn compare_branch(&mut self, cc: Cc, wide: bool, left: Op, right: Op, yes: B, no: B) {
        let (left, right) = if wide { (self.wide(left), self.wide(right)) } else { (left, right) };
        let (cc, a, b) = match (left, right) {
            (Op::I(a), Op::I(b)) => return self.jump(if cc.holds(wide, a, b) { yes } else { no }),
            (Op::I(_), Op::R(b)) => (cc.swapped(), b, left),
            (Op::R(a), b) => (cc, a, b),
        };
        self.end(Term::Br { cc, wide, cmp: Cmp::Regs(a, b), yes, no });
    }

    /// `a op b` as one test of a range: `x >= lo && x < hi` (in an `&&` chain) or `x < lo || x >= hi`
    /// (in an `||` one), for an int variable `x` and numbers `lo` and `hi` (or `x <= hi`, `x > hi`
    /// for the last one in). As unsigned numbers, `x - lo` is below `hi - lo` exactly when `x` is
    /// in the range (`c >= 'a' && c <= 'z'`: `c - 97` below 26). Returns the variable, `lo` and
    /// how many numbers the range holds.
    fn range_test<'e>(&self, a: &'e Expr, op: &Token, b: &Expr) -> Option<(&'e str, i64, i64)> {
        let (Expr::Binary { left: x, op: low, right: from }, Expr::Binary { left: y, op: high, right: limit }) = (a, b) else { return None };
        let (Expr::Variable(first), Expr::Variable(second)) = (&**x, &**y) else { return None };
        if first != second || self.vars.get(first).is_none_or(|(_, ty)| *ty != Ty::Int) {
            return None;
        }
        let (lo, limit) = (CodeGen::constant(from)?, CodeGen::constant(limit)?);
        let end = match (op, low, high) {
            (Token::AndAnd, Token::GreaterEqual, Token::Less) | (Token::OrOr, Token::Less, Token::GreaterEqual) => limit,
            (Token::AndAnd, Token::GreaterEqual, Token::LessEqual) | (Token::OrOr, Token::Less, Token::Greater) => limit.checked_add(1)?,
            _ => return None,
        };
        let n = end.checked_sub(lo)?;
        let int = |c: i64| c >= i64::from(i32::MIN) && c <= i64::from(i32::MAX);
        (n > 0 && n <= i64::from(i32::MAX) && int(lo) && int(end)).then_some((first.as_str(), lo, n))
    }

    /// The first `parts` of an `||` chain that are `x == number` (of an `&&` one, `x != number`),
    /// for one int `x` (a variable, or what's read the same way in each: `t.bytes[i]`, read once
    /// then, nothing changing it in between), if there are at least three and the numbers are
    /// less than 64 apart: `x`, the least number, how far the greatest is from it, the bit of each
    /// (from the least) and how many parts.
    fn set_test<'e>(&self, parts: &[&'e Expr], and: bool) -> Option<(&'e Expr, i64, i64, u64, usize)> {
        // (read with nothing done but the reading and its checks)
        fn read_only(e: &Expr) -> bool {
            match e {
                Expr::Call { name, .. } if name != INDEX && name != NONNULL => false,
                Expr::Literal(_) | Expr::Variable(_) => true,
                _ => children(e).into_iter().all(read_only),
            }
        }
        let wanted = if and { Token::BangEqual } else { Token::EqualEqual };
        let mut tested: Option<(&'e Expr, String)> = None;
        let mut numbers = Vec::new();
        for part in parts {
            let Expr::Binary { left, op, right } = part else { break };
            let Some(c) = CodeGen::constant(right) else { break };
            // (the same reading, wherever each is written: its checks fail first in the first)
            let key = without_places(&format!("{left:?}"));
            if *op != wanted || tested.as_ref().is_some_and(|(_, k)| *k != key) || !fits(c) {
                break;
            }
            if tested.is_none() {
                if !small_int(&self.cg.types.of(left).resolved()) || !read_only(left) {
                    break;
                }
                tested = Some((&**left, key));
            }
            numbers.push(c);
        }
        let (lo, hi) = (*numbers.iter().min()?, *numbers.iter().max()?);
        // (for the shorter code, a comparison and a jump take 5 bytes each; the range test and the
        // `bt` of a mask 18, or 24 with a mask of 64 bits)
        let least = match (self.f.small, hi - lo >= 32) {
            (false, _) => 3,
            (true, false) => 4,
            (true, true) => 5,
        };
        if numbers.len() < least || hi - lo >= 64 {
            return None;
        }
        let mask = numbers.iter().fold(0u64, |m, c| m | 1 << (c - lo));
        Some((tested?.0, lo, hi - lo, mask, numbers.len()))
    }

    /// Go to `yes` if `cond` holds, else to `no`.
    fn branch(&mut self, cond: &Expr, yes: B, no: B) {
        if let Expr::Binary { left, op, right } = cond
            && let Some((cc, a, b)) = self.wide_comparison(left, op, right)
        {
            self.compare_branch(cc, true, a, b, yes, no);
            return;
        }
        match cond {
            Expr::Binary { left, op, right } if is_comparison(op) && (self.is_float(left) || self.is_float(right)) => {
                // (a jump on what `ucomisd` says, no 0 or 1 made first; `==` and `!=` need a NaN, equal to
                // nothing, told apart too: `x != x` is that alone)
                let (a, b) = (self.fexpr(left), self.fexpr(right));
                let cc = match op {
                    Token::Greater => Some((Cc::A, a, b)),
                    Token::GreaterEqual => Some((Cc::Ae, a, b)),
                    Token::Less => Some((Cc::A, b, a)),
                    Token::LessEqual => Some((Cc::Ae, b, a)),
                    _ => None,
                };
                if let Some((cc, x, y)) = cc {
                    self.end(Term::Br { cc, wide: false, cmp: Cmp::Float(x, y), yes, no });
                } else {
                    let (equal, other) = if *op == Token::EqualEqual { (yes, no) } else { (no, yes) };
                    if a != b {
                        let ordered = self.block();
                        self.end(Term::Br { cc: Cc::Ne, wide: false, cmp: Cmp::Float(a, b), yes: other, no: ordered });
                        self.start(ordered);
                    }
                    self.end(Term::Br { cc: Cc::P, wide: false, cmp: Cmp::Float(a, b), yes: other, no: equal });
                }
            }
            // (one the ranges of what it compares decide: `a >= 0` where `a = x & 0xFFFFFF`)
            Expr::Binary { left, op, right } if self.decided(left, op, right).is_some() => {
                let holds = self.decided(left, op, right).expect("checked");
                self.jump(if holds { yes } else { no });
            }
            // (one known to hold, from what's known of one variable against another)
            Expr::Binary { .. } if at_least_fact(cond).is_some_and(|fact| self.at_least.contains(&fact) && !matches!(cond, Expr::Binary { op: Token::Greater | Token::Less, .. })) => {
                self.jump(yes);
            }
            Expr::Binary { left, op, right } if is_comparison(op) && unsigned_sides(op, left, right).is_some() => {
                let (cc, a, b) = unsigned_sides(op, left, right).expect("checked");
                let (l, r) = (self.expr(&a), self.expr(&b));
                self.compare_branch(cc, false, l, r, yes, no);
            }
            Expr::Binary { left, op, right } if is_comparison(op) => {
                let wide = self.is_ptr(left) || self.is_ptr(right);
                // (`x > 0` of an `x` that's 0 or more is `x != 0`, `x <= 0` `x == 0`: what the
                // flags of an `add` or `sub` that made `x` say, without a `test`; see `Emit`)
                let natural = !wide && CodeGen::constant(right) == Some(0) && self.interval(left).is_some_and(|(least, _)| least >= 0);
                let cc = match op {
                    Token::Greater if natural => Cc::Ne,
                    Token::LessEqual if natural => Cc::E,
                    _ => Cc::of(op),
                };
                let (l, r) = (self.expr(left), self.expr(right));
                self.compare_branch(cc, wide, l, r, yes, no);
            }
            Expr::Binary { op: op @ (Token::AndAnd | Token::OrOr), .. } => {
                // the whole chain `a && b && c` (or `a || b || c`), left to right
                fn chain<'e>(e: &'e Expr, op: &Token, parts: &mut Vec<&'e Expr>) {
                    match e {
                        Expr::Binary { left, op: inner, right } if inner == op => {
                            chain(left, op, parts);
                            chain(right, op, parts);
                        }
                        _ => parts.push(e),
                    }
                }
                let mut parts = Vec::new();
                chain(cond, op, &mut parts);
                // (tests that can't fail or be seen can go in any order: the two ends of a range
                // side by side, `x < 0 || y < 0 || x >= n || y >= n` tested as
                // `x < 0 || x >= n || y < 0 || y >= n`, two unsigned comparisons)
                if parts.iter().all(|part| harmless(part)) {
                    let mut i = 0;
                    while i + 2 < parts.len() {
                        if self.range_test(parts[i], op, parts[i + 1]).is_none()
                            && let Some(j) = (i + 2..parts.len()).find(|j| self.range_test(parts[i], op, parts[*j]).is_some())
                        {
                            let other = parts.remove(j);
                            parts.insert(i + 1, other);
                            i += 2;
                        } else {
                            i += 1;
                        }
                    }
                }
                let and = *op == Token::AndAnd;
                // (a loop's test: after its first part, what that part says holds; see `stmts`)
                let test = (std::mem::take(&mut self.test_ranges), std::mem::take(&mut self.test_first));
                let test_ranges = if and && !test.0.is_empty() && parts.first().is_some_and(|p| without_places(&format!("{p:?}")) == test.1) { test.0 } else { Vec::new() };
                let mut before: Vec<(String, Option<(i64, i64)>)> = Vec::new();
                let mut pushed = 0;
                let mut i = 0;
                while i < parts.len() {
                    if i == 1 {
                        for (name, range) in &test_ranges {
                            let known = self.ranges.get(name).map_or(*range, |r| (r.0.max(range.0), r.1.min(range.1)));
                            before.push((name.clone(), self.ranges.insert(name.clone(), known)));
                        }
                    }
                    // (`c == ' ' || c == 10 || c == 9`, or `!=` and `&&`: whether `c` is one of a
                    // few numbers less than 64 apart, with a range test and a `bt` of their bits)
                    if let Some((tested, lo, span, mask, count)) = self.set_test(&parts[i..], and) {
                        i += count;
                        let on = if i == parts.len() { None } else { Some(self.block()) };
                        let (to_yes, to_no) = if and { (on.unwrap_or(yes), no) } else { (yes, on.unwrap_or(no)) };
                        let (member, other) = if and { (to_no, to_yes) } else { (to_yes, to_no) };
                        match self.expr(tested) {
                            Op::I(c) => {
                                let at = i64::from((c as i32).wrapping_sub(lo as i32));
                                self.jump(if (0..=span).contains(&at) && mask >> at & 1 == 1 { member } else { other });
                            }
                            Op::R(v) => {
                                let at = if lo == 0 {
                                    v
                                } else {
                                    let moved = self.v(false);
                                    self.emit(Ins::Bin { op: BinOp::Sub, wide: false, dst: moved, a: v, b: Op::I(lo) });
                                    moved
                                };
                                let inside = self.block();
                                self.compare_branch(Cc::B, false, Op::R(at), Op::I(span + 1), inside, other);
                                self.start(inside);
                                let wide = mask > i64::from(i32::MAX) as u64;
                                let bits = self.v(wide);
                                self.emit(Ins::Mov { dst: bits, src: Op::I(mask as i64) });
                                self.end(Term::Br { cc: Cc::B, wide, cmp: Cmp::Bit(bits, Op::R(at)), yes: member, no: other });
                            }
                        }
                        if let Some(on) = on {
                            self.start(on);
                        }
                        continue;
                    }
                    let range = parts.get(i + 1).and_then(|next| self.range_test(parts[i], op, next));
                    i += if range.is_some() { 2 } else { 1 };
                    // `a && b` fails as soon as one does; `a || b` holds as soon as one does
                    let on = if i == parts.len() { None } else { Some(self.block()) };
                    let (to_yes, to_no) = if and { (on.unwrap_or(yes), no) } else { (yes, on.unwrap_or(no)) };
                    match range {
                        Some((variable, lo, n)) => {
                            let x = self.read(variable);
                            let x = match (x, lo) {
                                (x, 0) => x,
                                (Op::I(c), lo) => Op::I(i64::from((c as i32).wrapping_sub(lo as i32))),
                                (Op::R(v), lo) => {
                                    let moved = self.v(false);
                                    self.emit(Ins::Bin { op: BinOp::Sub, wide: false, dst: moved, a: v, b: Op::I(lo) });
                                    Op::R(moved)
                                }
                            };
                            self.compare_branch(if and { Cc::B } else { Cc::Ae }, false, x, Op::I(n), to_yes, to_no);
                        }
                        None => self.branch(parts[i - 1], to_yes, to_no),
                    }
                    if let Some(on) = on {
                        self.start(on);
                    }
                    // (after `x >= y` in `x >= y && ...`, the rest is worked out where it holds)
                    if and && let Some(fact) = at_least_fact(parts[i - 1]).filter(|(x, y)| self.int_register(x) && self.int_register(y)) {
                        self.at_least.push(fact);
                        pushed += 1;
                    }
                }
                self.at_least.truncate(self.at_least.len() - pushed);
                for (name, range) in before.into_iter().rev() {
                    match range {
                        Some(range) => self.ranges.insert(name, range),
                        None => self.ranges.remove(&name),
                    };
                }
            }
            Expr::Unary { op: Token::Bang, expr } => self.branch(expr, no, yes),
            _ if self.is_float(cond) => {
                let holds = self.ftruth(cond);
                self.compare_branch(Cc::Ne, false, holds, Op::I(0), yes, no);
            }
            _ => {
                // an int or a pointer holds unless it's 0
                let wide = self.is_ptr(cond);
                let value = self.expr(cond);
                self.compare_branch(Cc::Ne, wide, value, Op::I(0), yes, no);
            }
        }
    }

    // ---- loops done several elements at a time ----

    /// Whether `e` has the same value all through a loop that assigns `changed`: numbers and
    /// variables in registers that the loop leaves alone, put together without reading memory,
    /// calling anything or dividing; addresses of variables in memory; and what's read from a
    /// variable in the frame whose address nothing else knows (`unshared`: a struct's field,
    /// `spare.at`), which can't fail, when `changed` has it among the variables the loop writes to
    /// or lets anything else reach (see `frames_touched`).
    fn invariant(&self, e: &Expr, changed: &HashSet<String>) -> bool {
        match e {
            Expr::Unary { op: Token::Star, expr } => self.frame_read(expr).is_some_and(|v| !changed.contains(v)),
            Expr::Literal(Literal::Int(_) | Literal::Char(_)) => true,
            Expr::Variable(v) => !changed.contains(v) && (self.fixed.contains_key(v) || matches!(self.vars.get(v), Some((Place::Reg(_), _)))),
            Expr::Unary { op: Token::Ampersand, expr } => matches!(&**expr, Expr::Variable(v) if matches!(self.vars.get(v), Some((Place::Slot(_) | Place::Global(_), _)))),
            Expr::Unary { op: Token::Minus | Token::Tilde, expr } | Expr::Cast { expr, .. } => self.invariant(expr, changed),
            Expr::Binary { left, op: Token::Plus | Token::Minus | Token::Star | Token::Ampersand | Token::Pipe | Token::Caret | Token::Shl | Token::Shr, right } => {
                self.invariant(left, changed) && self.invariant(right, changed)
            }
            _ => false,
        }
    }

    /// The variable in the frame that `address` is the address of a part of (`&v`, or that and a
    /// number, as any kind of pointer), if nothing else knows where it is (`unshared`).
    fn frame_read<'v>(&self, address: &'v Expr) -> Option<&'v str> {
        match address {
            Expr::Cast { expr, ty: Type::Pointer(_) } => self.frame_read(expr),
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                Expr::Variable(v) if matches!(self.vars.get(v), Some((Place::Slot(_), _))) && self.unshared.contains(v) => Some(v),
                _ => None,
            },
            Expr::Binary { left, op: Token::Plus | Token::Minus, right } if CodeGen::constant(right).is_some() => self.frame_read(left),
            _ => None,
        }
    }

    /// What pointer `p` starts from and how many bytes on from there it is (see `ArrayRef`), and
    /// whether that's a pointer variable's value.
    fn root(&self, p: &Expr, changed: &HashSet<String>) -> Option<(String, i64, bool)> {
        match p {
            // (a pointer in a struct in the frame that stays the same: `spare.at`)
            Expr::Unary { op: Token::Star, .. } if self.is_ptr(p) && self.invariant(p, changed) => Some((without_places(&format!("{p:?}")), 0, true)),
            Expr::Cast { expr, ty: Type::Pointer(_) | Type::String } => self.root(expr, changed),
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                Expr::Variable(v) if matches!(self.vars.get(v), Some((Place::Slot(_) | Place::Global(_), _))) => Some((format!("&{v}"), 0, false)),
                _ => None,
            },
            Expr::Variable(v) if self.is_ptr(p) && self.invariant(p, changed) => Some((v.clone(), 0, true)),
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } if self.is_ptr(left) && !self.is_ptr(right) => {
                let moved = CodeGen::constant(right)?.checked_mul(CodeGen::element_size(&self.cg.types.of(left)))?;
                let (root, bytes, pointed) = self.root(left, changed)?;
                Some((root, if *op == Token::Plus { bytes + moved } else { bytes - moved }, pointed))
            }
            _ => None,
        }
    }

    /// Index `i` of an array of doubles as the counter times a number, and what's added to it (see
    /// `counter_plus`): `i * N + p`, a column of a matrix.
    fn strided<'e>(&self, i: &'e Expr, counter: &str, changed: &HashSet<String>) -> Option<(i64, i64, Option<&'e Expr>)> {
        if let Some((by, plus)) = self.counter_plus(i, counter, changed) {
            return Some((1, by, plus));
        }
        let times = |e: &Expr| -> Option<i64> {
            let Expr::Binary { left, op: Token::Star, right } = e else { return None };
            let k = match (&**left, &**right) {
                (Expr::Variable(v), k) if v == counter => CodeGen::constant(k)?,
                (k, Expr::Variable(v)) if v == counter => CodeGen::constant(k)?,
                _ => return None,
            };
            (2..=1 << 20).contains(&k).then_some(k)
        };
        if let Some(k) = times(i) {
            return Some((k, 0, None));
        }
        let Expr::Binary { left, op: Token::Plus, right } = i else { return None };
        let (k, other) = match (times(left), times(right)) {
            (Some(k), _) => (k, &**right),
            (_, Some(k)) => (k, &**left),
            _ => return None,
        };
        match CodeGen::constant(other) {
            Some(c) if fits(c) => Some((k, c, None)),
            None if self.invariant(other, changed) && !self.is_ptr(other) => Some((k, 0, Some(other))),
            _ => None,
        }
    }

    /// A double `e` in every lane of a kernel of doubles (see `float_vectorized`): elements of
    /// arrays (not of one written earlier in the round: the rounds read first), sums,
    /// differences and products, the body's variables given one value, and what's the same all
    /// through (a variable in a register, a number). Each lane works out what the loop does, in
    /// the same order, so the doubles are the same.
    fn float_lanes<'e>(&self, e: &'e Expr, plan: &mut Plan<'e>, changed: &HashSet<String>) -> Option<usize> {
        if plan.size != 0 && plan.size != 8 {
            return None;
        }
        plan.size = 8;
        plan.float = true;
        let double = |e: &Expr| self.cg.types.of(e).resolved() == Ty::Float;
        let value = match e {
            Expr::At { expr, .. } => return self.float_lanes(expr, plan, changed),
            Expr::Unary { op: Token::Star, expr } => {
                let array = self.array_ref(expr, plan, changed)?;
                if plan.stored.contains(&array) {
                    return None;
                }
                if let Some(found) = plan.values.iter().position(|v| matches!(v, LanesOf::Load(a) if *a == array)) {
                    return Some(found);
                }
                LanesOf::Load(array)
            }
            Expr::Variable(v) if plan.temps.iter().any(|(t, _)| t == v) => return plan.temps.iter().find(|(t, _)| t == v).map(|(_, i)| *i),
            Expr::Literal(Literal::Float(_)) => LanesOf::Splat(e),
            Expr::Variable(_) if double(e) && self.invariant(e, changed) => LanesOf::Splat(e),
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus | Token::Star), right } if double(e) && double(left) && double(right) => {
                let a = self.float_lanes(left, plan, changed)?;
                let b = self.float_lanes(right, plan, changed)?;
                LanesOf::Bin(
                    match op {
                        Token::Plus => VBin::Add,
                        Token::Minus => VBin::Sub,
                        _ => VBin::Mul,
                    },
                    a,
                    b,
                )
            }
            _ => return None,
        };
        // (one splat for each value)
        if let LanesOf::Splat(x) = value
            && let Some(found) = plan.values.iter().position(|v| matches!(v, LanesOf::Splat(y) if format!("{y:?}") == format!("{x:?}")))
        {
            return Some(found);
        }
        plan.values.push(value);
        Some(plan.values.len() - 1)
    }

    /// Index `i` as the counter and what's added to it: a number, and an int the loop leaves
    /// alone.
    fn counter_plus<'e>(&self, i: &'e Expr, counter: &str, changed: &HashSet<String>) -> Option<(i64, Option<&'e Expr>)> {
        let is_counter = |e: &Expr| matches!(e, Expr::Variable(v) if v == counter);
        match i {
            _ if is_counter(i) => Some((0, None)),
            Expr::Binary { left, op: Token::Plus, right } => {
                let other = if is_counter(left) {
                    right
                } else if is_counter(right) {
                    left
                } else {
                    return None;
                };
                match CodeGen::constant(other) {
                    Some(c) => Some((c, None)),
                    None if self.invariant(other, changed) && !self.is_ptr(other) => Some((0, Some(&**other))),
                    None => None,
                }
            }
            Expr::Binary { left, op: Token::Minus, right } if is_counter(left) => Some((CodeGen::constant(right)?.checked_neg()?, None)),
            _ => None,
        }
    }

    /// The array `*address` is an element of (the same one each time it's met), if it's one
    /// `vector_plan` can take: a pointer that stays the same, indexed by the counter.
    fn array_ref<'e>(&self, address: &'e Expr, plan: &mut Plan<'e>, changed: &HashSet<String>) -> Option<usize> {
        let ty = stored(self.cg.types, address);
        let size = match ty {
            Ty::Int => 4,
            Ty::U8 | Ty::I8 | Ty::Bool => 1,
            Ty::Float => 8,
            _ => return None,
        };
        self.array_of(address, size, size == 8, plan, changed)
    }

    /// The same for elements of `size` bytes, doubles if `float` (else whole numbers).
    fn array_of<'e>(&self, address: &'e Expr, size: u8, float: bool, plan: &mut Plan<'e>, changed: &HashSet<String>) -> Option<usize> {
        if plan.size != 0 && (plan.size != size || plan.float != float) {
            return None;
        }
        plan.size = size;
        plan.float = float;
        let Expr::Binary { left, op: Token::Plus, right } = address else { return None };
        let (pointer, index) = if self.is_ptr(left) { (&**left, &**right) } else { (&**right, &**left) };
        // (a pointer checked where it's read, `spare.at[i]`: checked once, before the rounds, as
        // a check of its own in the loop is)
        let pointer = match pointer {
            Expr::Call { name, args } if name == NONNULL => match &args[..] {
                [p, Expr::Literal(Literal::String(at))] if self.invariant(p, changed) => {
                    if !plan.nulls.iter().any(|(q, _)| format!("{q:?}") == format!("{p:?}")) {
                        plan.nulls.push((p, at.as_str()));
                    }
                    p
                }
                _ => return None,
            },
            other => other,
        };
        // (an index checked against the number of elements: in range for every round, or the
        // rounds stop before it isn't)
        let (index, len) = match index {
            Expr::Call { name, args } if name == INDEX => match &args[..] {
                [index, len, Expr::Literal(Literal::String(_))] => (index, Some(CodeGen::constant(len)?)),
                _ => return None,
            },
            other => (other, None),
        };
        if CodeGen::element_size(&self.cg.types.of(pointer)) != i64::from(size) {
            return None;
        }
        let (stride, by, plus) = if float {
            self.strided(index, plan.counter, changed)?
        } else {
            let (by, plus) = self.counter_plus(index, plan.counter, changed)?;
            (1, by, plus)
        };
        let (root, bytes, pointed) = self.root(pointer, changed)?;
        let same = |r: &ArrayRef| {
            r.root == root && r.bytes == bytes && r.stride == stride && r.by == by && r.len == len && format!("{:?}", r.plus) == format!("{plus:?}") && format!("{:?}", r.pointer) == format!("{pointer:?}")
        };
        if let Some(found) = plan.refs.iter().position(same) {
            return Some(found);
        }
        plan.refs.push(ArrayRef { pointer, stride, by, plus, len, root, bytes, pointed });
        Some(plan.refs.len() - 1)
    }

    /// The 64-bit number at address `e`, worked out in every lane of a kernel; `written` are the
    /// 64-bit variables the loop writes.
    fn wide_lanes<'e>(&self, e: &'e Expr, plan: &mut Plan<'e>, changed: &HashSet<String>, written: &HashSet<&String>) -> Option<usize> {
        let value = match uncast(e) {
            inner if wide_variable(inner).is_some() => {
                let name = wide_variable(inner)?;
                if self.wide_home(inner).is_none() || written.contains(name) || name == plan.counter {
                    return None;
                }
                LanesOf::Splat(inner)
            }
            Expr::Call { name, args } if name == "__sf_wide_set" && matches!(&args[..], [out, a, b] if scratch(out) && CodeGen::constant(a).is_some() && CodeGen::constant(b).is_some()) => LanesOf::Splat(uncast(e)),
            Expr::Call { name, args } if args.len() == 3 && scratch(&args[2]) && wide_name(e) => {
                let op = match name.as_str() {
                    "__sf_wide_add" => VBin::Add,
                    "__sf_wide_sub" => VBin::Sub,
                    "__sf_wide_and" => VBin::And,
                    "__sf_wide_or" => VBin::Or,
                    "__sf_wide_xor" => VBin::Xor,
                    _ => return None,
                };
                let a = self.wide_lanes(&args[0], plan, changed, written)?;
                let b = self.wide_lanes(&args[1], plan, changed, written)?;
                LanesOf::Bin(op, a, b)
            }
            address @ Expr::Binary { op: Token::Plus, .. } => {
                let array = self.array_of(address, 8, false, plan, changed)?;
                plan.late.push((array, plan.stores.len()));
                if let Some(found) = plan.values.iter().position(|v| matches!(v, LanesOf::Load(a) if *a == array)) {
                    return Some(found);
                }
                LanesOf::Load(array)
            }
            _ => return None,
        };
        plan.values.push(value);
        Some(plan.values.len() - 1)
    }

    /// `e`, worked out in every lane of a kernel: its value's place in `plan.values`.
    fn lanes<'e>(&self, e: &'e Expr, plan: &mut Plan<'e>, changed: &HashSet<String>) -> Option<usize> {
        if plan.float || self.cg.types.of(e).resolved() == Ty::Float {
            return self.float_lanes(e, plan, changed);
        }
        let ints = |plan: &Plan| plan.size != 1;
        let value = match e {
            Expr::Unary { op: Token::Star, expr } => {
                let array = self.array_ref(expr, plan, changed)?;
                plan.late.push((array, plan.stores.len()));
                if let Some(found) = plan.values.iter().position(|v| matches!(v, LanesOf::Load(a) if *a == array)) {
                    return Some(found);
                }
                LanesOf::Load(array)
            }
            Expr::Variable(v) if v == plan.counter => {
                // (one vector of them, stepped each round)
                if let Some(found) = plan.values.iter().position(|v| matches!(v, LanesOf::Counter)) {
                    return Some(found);
                }
                LanesOf::Counter
            }
            _ if !self.is_ptr(e) && self.invariant(e, changed) => {
                if !small_int(&self.cg.types.of(e).resolved()) {
                    return None;
                }
                LanesOf::Splat(e)
            }
            // (bytes: what lands in each is its low 8 bits, which nothing that's done here
            // takes from higher ones)
            Expr::Cast { expr, ty } => match ty {
                Type::Int | Type::U32 => return self.lanes(expr, plan, changed),
                Type::U8 | Type::I8 | Type::U16 | Type::I16 if plan.size == 1 => return self.lanes(expr, plan, changed),
                _ => return None,
            },
            Expr::Unary { op: Token::Minus, expr } => {
                let a = self.lanes(expr, plan, changed)?;
                plan.values.push(LanesOf::Splat(&ZERO_EXPR));
                LanesOf::Bin(VBin::Sub, plan.values.len() - 1, a)
            }
            Expr::Unary { op: Token::Tilde, expr } => LanesOf::Not(self.lanes(expr, plan, changed)?),
            Expr::Binary { left, op: op @ (Token::Shl | Token::Shr), right } if ints(plan) => {
                let by = CodeGen::constant(right)? & 31;
                if *op == Token::Shr && self.cg.types.of(left).resolved() != Ty::Int {
                    return None;
                }
                LanesOf::Shift { left: *op == Token::Shl, a: self.lanes(left, plan, changed)?, by: by as u8 }
            }
            Expr::Binary { left, op, right } => {
                let op = match op {
                    Token::Plus => VBin::Add,
                    Token::Minus => VBin::Sub,
                    Token::Star if ints(plan) => VBin::Mul,
                    Token::Ampersand => VBin::And,
                    Token::Pipe => VBin::Or,
                    Token::Caret => VBin::Xor,
                    _ => return None,
                };
                if self.is_ptr(left) || self.is_ptr(right) {
                    return None;
                }
                let a = self.lanes(left, plan, changed)?;
                let b = self.lanes(right, plan, changed)?;
                LanesOf::Bin(op, a, b)
            }
            Expr::Call { name, args } if ints(plan) && matches!(callee(self.cg, name), "max" | "min" | "__sf_max_int" | "__sf_min_int") => {
                let [a, b] = &args[..] else { return None };
                if [a, b].iter().any(|e| self.cg.types.of(e).resolved() != Ty::Int) {
                    return None;
                }
                let how = if callee(self.cg, name).contains("max") { VBin::Max } else { VBin::Min };
                let (a, b) = (self.lanes(a, plan, changed)?, self.lanes(b, plan, changed)?);
                LanesOf::Bin(how, a, b)
            }
            _ => return None,
        };
        if matches!(value, LanesOf::Counter) && !ints(plan) {
            return None;
        }
        plan.values.push(value);
        Some(plan.values.len() - 1)
    }

    /// `nodes` with each call of a function whose code goes in its place (see `inline`) written
    /// out as that code, its parameters the arguments, where that's simple: the function returns
    /// nothing, declares nothing and assigns no parameter, and each argument is read where it
    /// would be worked out: one that reads memory is read once, by the code's first statement
    /// (after its checks of pointers), and one read more than once or not at all is worked out
    /// without effects. For `vector_plan`, which then sees what a loop does. None if there's no
    /// such call.
    fn written_out(&self, nodes: &[IRNode], depth: usize) -> Option<Vec<IRNode>> {
        fn reads(e: &Expr, name: &str) -> usize {
            match e {
                Expr::Variable(v) => usize::from(v == name),
                _ => children(e).into_iter().map(|c| reads(c, name)).sum(),
            }
        }
        fn replaced(e: &mut Expr, name: &str, value: &Expr) {
            if matches!(e, Expr::Variable(v) if v == name) {
                *e = value.clone();
                return;
            }
            for c in crate::frontend::optimize::children_mut(e) {
                replaced(c, name, value);
            }
        }
        fn simple(nodes: &[IRNode]) -> bool {
            nodes.iter().all(|n| match n {
                IRNode::Store { .. } | IRNode::Assign { .. } | IRNode::Eval(_) | IRNode::Call { .. } => true,
                IRNode::If { then_branch, else_branch, .. } => simple(then_branch) && simple(else_branch.as_deref().unwrap_or_default()),
                _ => false,
            })
        }
        if depth > 3 {
            return None;
        }
        let mut out = Vec::new();
        let mut any = false;
        for node in nodes {
            let IRNode::Call { name, args } = node else {
                out.push(node.clone());
                continue;
            };
            let name = callee(self.cg, name);
            let leaf = self.cg.leaf_inline.get(&(self.function.clone(), name.to_string())).copied();
            let Some(IRNode::Function { params, return_type: Type::Void, body, .. }) = self.cg.inline.get(name).map(|(node, _)| *node).or(leaf) else {
                out.push(node.clone());
                continue;
            };
            if self.inlining.iter().any(|f| f == name) || args.len() != params.len() || !simple(body) {
                return None;
            }
            let vars: Vec<String> = params.iter().map(|(param, _)| format!("{name}_{param}{VAR_NAME_EXTENSION}")).collect();
            if vars.iter().any(|v| assigns(body, v)) {
                return None;
            }
            // (the code's first statement, after its checks)
            let first = body.iter().position(|n| !marker(n) && !matches!(n, IRNode::Eval(Expr::Call { name, .. }) if name == NONNULL));
            for (var, arg) in vars.iter().zip(args) {
                let mut count = 0;
                let mut at_first = 0;
                for (k, n) in body.iter().enumerate() {
                    let mut here = 0;
                    top_exprs(std::slice::from_ref(n), &mut |e| here += reads(e, var));
                    count += here;
                    if Some(k) == first {
                        at_first = here;
                    }
                }
                if !harmless(arg) && !(count == 1 && at_first == 1) {
                    return None;
                }
            }
            let mut code = body.clone();
            crate::frontend::cells::exprs_mut(&mut code, &mut |e| {
                for (var, arg) in vars.iter().zip(args) {
                    replaced(e, var, arg);
                }
            });
            let code = self.written_out(&code, depth + 1).unwrap_or(code);
            out.extend(code);
            any = true;
        }
        any.then_some(out)
    }

    /// -1 in the lanes where comparison `cond` holds (of ints), 0 in the others.
    fn mask<'e>(&self, cond: &'e Expr, plan: &mut Plan<'e>, changed: &HashSet<String>) -> Option<usize> {
        let Expr::Binary { left, op, right } = cond else { return None };
        if !is_comparison(op) || plan.size == 1 || [left, right].iter().any(|e| self.cg.types.of(e).resolved() != Ty::Int) {
            return None;
        }
        let a = self.lanes(left, plan, changed)?;
        let b = self.lanes(right, plan, changed)?;
        plan.values.push(LanesOf::Mask { cc: Cc::of(op), a, b });
        Some(plan.values.len() - 1)
    }

    /// Whether `e` is a byte from 0 to 255 whatever type it's seen as: an element of an array of
    /// them, a value of that type that stays the same, or a number.
    fn byte_side(&self, e: &Expr, changed: &HashSet<String>) -> bool {
        let byte = |e: &Expr| matches!(self.cg.types.of(e).resolved(), Ty::U8 | Ty::Bool);
        match e {
            Expr::At { expr, .. } => self.byte_side(expr, changed),
            Expr::Cast { expr, ty: Type::Int | Type::U32 } => self.byte_side(expr, changed),
            Expr::Unary { op: Token::Star, .. } => byte(e),
            _ => CodeGen::constant(e).is_some_and(|c| (0..256).contains(&c)) || byte(e) && self.invariant(e, changed),
        }
    }

    /// 1 in the lanes where condition `cond` holds (of unsigned bytes, elements of arrays among
    /// them), 0 in the others.
    fn byte_ones<'e>(&self, cond: &'e Expr, plan: &mut Plan<'e>, changed: &HashSet<String>) -> Option<usize> {
        let one = |plan: &mut Plan<'e>| {
            plan.values.iter().position(|v| matches!(v, LanesOf::Splat(e) if std::ptr::eq(*e, &ONE_EXPR))).unwrap_or_else(|| {
                plan.values.push(LanesOf::Splat(&ONE_EXPR));
                plan.values.len() - 1
            })
        };
        let value = match cond {
            Expr::At { expr, .. } => return self.byte_ones(expr, plan, changed),
            Expr::Binary { left, op: op @ (Token::AndAnd | Token::OrOr), right } => {
                let a = self.byte_ones(left, plan, changed)?;
                let b = self.byte_ones(right, plan, changed)?;
                LanesOf::Bin(if *op == Token::AndAnd { VBin::And } else { VBin::Or }, a, b)
            }
            Expr::Binary { left, op, right } if is_comparison(op) && self.byte_side(left, changed) && self.byte_side(right, changed) => {
                let a = self.lanes(left, plan, changed)?;
                let b = self.lanes(right, plan, changed)?;
                LanesOf::Ones { cc: Cc::of(op), a, b, one: one(plan) }
            }
            // (a flag)
            Expr::Unary { op: Token::Star, .. } if self.byte_side(cond, changed) => {
                let a = self.lanes(cond, plan, changed)?;
                if self.cg.types.of(cond).resolved() == Ty::Bool {
                    return (plan.size == 1).then_some(a);
                }
                plan.values.push(LanesOf::Splat(&ZERO_EXPR));
                let b = plan.values.len() - 1;
                LanesOf::Ones { cc: Cc::Ne, a, b, one: one(plan) }
            }
            _ => return None,
        };
        plan.values.push(value);
        (plan.size == 1).then_some(plan.values.len() - 1)
    }

    /// Bytes to add up in each lane for `s += e`: elements as they are, or 1 where `e` holds.
    fn byte_terms<'e>(&self, e: &'e Expr, plan: &mut Plan<'e>, changed: &HashSet<String>) -> Option<usize> {
        match e {
            Expr::At { expr, .. } | Expr::Cast { expr, ty: Type::Int | Type::U32 } => self.byte_terms(expr, plan, changed),
            Expr::Unary { op: Token::Star, .. } if self.byte_side(e, changed) => self.lanes(e, plan, changed).filter(|_| plan.size == 1),
            Expr::Binary { op, .. } if is_comparison(op) || matches!(op, Token::AndAnd | Token::OrOr) => self.byte_ones(e, plan, changed),
            _ => None,
        }
    }

    /// Whether every comparison in `cond` is of bytes (see `byte_ones`).
    fn of_bytes(&self, cond: &Expr, changed: &HashSet<String>) -> bool {
        match cond {
            Expr::At { expr, .. } | Expr::Cast { expr, ty: Type::Int | Type::U32 } => self.of_bytes(expr, changed),
            Expr::Binary { left, op: Token::AndAnd | Token::OrOr, right } => self.of_bytes(left, changed) && self.of_bytes(right, changed),
            Expr::Binary { left, op, right } if is_comparison(op) => self.byte_side(left, changed) && self.byte_side(right, changed),
            Expr::Unary { op: Token::Star, .. } => self.byte_side(cond, changed),
            _ => false,
        }
    }

    /// The loop with this condition, body and step, as a kernel can do it, if it can: a loop that
    /// counts up by 1 to a limit that stays the same, whose body only writes elements of arrays at
    /// the counter (each the same work on elements of arrays at the counter and on values that
    /// stay the same) and adds them up into an int variable, or keeps the greatest or the least
    /// (`s += a[i]`, `s = max(s, a[i])`, `if (a[i] > s) s = a[i]`, `if (a[i] == k) s++`). It may
    /// check that pointers it uses aren't null. Ints or bytes, as long as every array has the same.
    fn vector_plan<'e>(&self, cond: &'e Option<Expr>, body: &'e [IRNode], step: &'e [IRNode]) -> Option<Plan<'e>> {
        let Some(Expr::Binary { left, op, right: limit }) = cond else { return None };
        let Expr::Variable(counter) = &**left else { return None };
        let inclusive = match op {
            Token::Less => false,
            Token::LessEqual => true,
            _ => return None,
        };
        let [IRNode::Assign { name, value: Expr::Binary { left: from, op: Token::Plus, right: one } }] = step else { return None };
        if name != counter || !matches!(&**from, Expr::Variable(v) if v == counter) || CodeGen::constant(one) != Some(1) {
            return None;
        }
        if !matches!(self.vars.get(counter), Some((Place::Reg(_), Ty::Int))) || self.fixed.contains_key(counter) {
            return None;
        }
        let mut changed = HashSet::default();
        assigned_names(body, &mut changed);
        frames_touched(body, &mut changed);
        changed.insert(counter.clone());
        if self.is_ptr(limit) || !self.invariant(limit, &changed) {
            return None;
        }
        let mut plan = Plan { counter, limit, inclusive, size: 0, refs: Vec::new(), nulls: Vec::new(), values: Vec::new(), stores: Vec::new(), folds: Vec::new(), float: false, temps: Vec::new(), stored: Vec::new(), store_at: Vec::new(), late: Vec::new() };
        let mut folded = HashSet::default();
        // (the double variables the body declares)
        let mut declared: HashSet<&'e str> = HashSet::default();
        // (the 64-bit variables it writes)
        let mut written: HashSet<&String> = HashSet::default();
        for node in body {
            if let IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) = node {
                written.extend(if name == COPY { args.first() } else { args.last() }.and_then(wide_variable));
            }
        }
        for node in body.iter().filter(|n| !marker(n)) {
            // a variable folded: an int in a register, folded once and read nowhere else (the
            // loop assigns it, so no value of the kernel reads it)
            let mut fold = |plan: &mut Plan<'e>, name: &'e String, how: Fold, value: usize| {
                // (or a global int no pointer reaches: read before the kernel, written after)
                let private = matches!(self.vars.get(name), Some((Place::Global(symbol), Ty::Int)) if self.cg.private_globals.contains(symbol));
                let fine = name != counter && (matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int))) || private) && folded.insert(name.clone());
                plan.folds.push((name.as_str(), how, value));
                fine
            };
            let fine = match node {
                // (doubles the body declares, each given one value in a round before it's read:
                // that value, in the lanes)
                IRNode::VarDecl(locals) if locals.iter().all(|l| matches!(l.ty, Type::Float)) => {
                    declared.extend(locals.iter().map(|l| l.name.as_str()));
                    true
                }
                IRNode::Assign { name, value } if declared.contains(name.as_str()) && !plan.temps.iter().any(|(t, _)| *t == name.as_str()) => {
                    let value = self.float_lanes(value, &mut plan, &changed)?;
                    plan.temps.push((name.as_str(), value));
                    true
                }
                IRNode::If { .. } if plan.float => false,
                IRNode::Eval(Expr::Call { name, args }) if name == NONNULL => match &args[..] {
                    [p, Expr::Literal(Literal::String(at))] if self.invariant(p, &changed) => {
                        plan.nulls.push((p, at.as_str()));
                        true
                    }
                    _ => false,
                },
                // (64-bit numbers: one added to a variable, or put in an array)
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) if name == "__sf_wide_add" && args.len() == 3 => {
                    let to = wide_variable(&args[2])?;
                    let other = match (wide_variable(&args[0]) == Some(to), wide_variable(&args[1]) == Some(to)) {
                        (true, false) => &args[1],
                        (false, true) => &args[0],
                        _ => return None,
                    };
                    let value = self.wide_lanes(other, &mut plan, &changed, &written)?;
                    plan.folds.push((to.as_str(), Fold::Sum, value));
                    self.wide_home(&args[2]).is_some() && folded.insert(to.clone())
                }
                // (`s = s + a[i]`: worked out into a place of its own, then copied)
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) if name == COPY && matches!(uncast(&args[1]), Expr::Call { name, args: sum } if name == "__sf_wide_add" && sum.len() == 3 && scratch(&sum[2])) && wide_variable(&args[0]).is_some() => {
                    let to = wide_variable(&args[0])?;
                    let Expr::Call { args: sum, .. } = uncast(&args[1]) else { return None };
                    let other = match (wide_variable(&sum[0]) == Some(to), wide_variable(&sum[1]) == Some(to)) {
                        (true, false) => &sum[1],
                        (false, true) => &sum[0],
                        _ => return None,
                    };
                    let value = self.wide_lanes(other, &mut plan, &changed, &written)?;
                    plan.folds.push((to.as_str(), Fold::Sum, value));
                    self.wide_home(&args[0]).is_some() && folded.insert(to.clone())
                }
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) if name == COPY && matches!(args.get(2).and_then(CodeGen::constant), Some(8)) && wide_marked(&args[1]) => {
                    let value = self.wide_lanes(&args[1], &mut plan, &changed, &written)?;
                    let Expr::Binary { op: Token::Plus, .. } = uncast(&args[0]) else { return None };
                    let array = self.array_of(uncast(&args[0]), 8, false, &mut plan, &changed)?;
                    plan.stored.push(array);
                    plan.store_at.push(plan.values.len());
                    plan.stores.push((array, value));
                    true
                }
                IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, value } => {
                    let value = self.lanes(value, &mut plan, &changed)?;
                    let array = self.array_ref(expr, &mut plan, &changed)?;
                    plan.stored.push(array);
                    plan.store_at.push(plan.values.len());
                    plan.stores.push((array, value));
                    true
                }
                IRNode::Assign { name, value } => {
                    let is_it = |e: &Expr| matches!(e, Expr::Variable(v) if v == name);
                    match value {
                        Expr::Binary { left, op: Token::Plus, right } if is_it(left) || is_it(right) => {
                            let other = if is_it(left) { right } else { left };
                            if self.of_bytes(other, &changed) {
                                let value = self.byte_terms(other, &mut plan, &changed)?;
                                if !fold(&mut plan, name, Fold::Bytes, value) {
                                    return None;
                                }
                                continue;
                            }
                            let value = self.lanes(other, &mut plan, &changed)?;
                            fold(&mut plan, name, Fold::Sum, value)
                        }
                        Expr::Binary { left, op: Token::Minus, right } if is_it(left) => {
                            let taken = self.lanes(right, &mut plan, &changed)?;
                            plan.values.push(LanesOf::Splat(&ZERO_EXPR));
                            plan.values.push(LanesOf::Bin(VBin::Sub, plan.values.len() - 1, taken));
                            {
                            let last = plan.values.len() - 1;
                            fold(&mut plan, name, Fold::Sum, last)
                        }
                        }
                        Expr::Call { name: called, args } if matches!(callee(self.cg, called), "max" | "min" | "__sf_max_int" | "__sf_min_int") && args.len() == 2 && args.iter().any(is_it) => {
                            let other = if is_it(&args[0]) { &args[1] } else { &args[0] };
                            if self.cg.types.of(other).resolved() != Ty::Int || plan.size == 1 {
                                return None;
                            }
                            let value = self.lanes(other, &mut plan, &changed)?;
                            fold(&mut plan, name, if callee(self.cg, called).contains("max") { Fold::Max } else { Fold::Min }, value)
                        }
                        _ => false,
                    }
                }
                IRNode::If { cond, then_branch, else_branch: None } => {
                    let then: Vec<&IRNode> = then_branch.iter().filter(|n| !marker(n)).collect();
                    let [IRNode::Assign { name, value }] = then[..] else { return None };
                    let is_it = |e: &Expr| matches!(e, Expr::Variable(v) if v == name);
                    match (cond, value) {
                        // (the same of bytes)
                        (_, Expr::Binary { left, op: Token::Plus, right }) if is_it(left) && CodeGen::constant(right) == Some(1) && self.of_bytes(cond, &changed) => {
                            let value = self.byte_ones(cond, &mut plan, &changed)?;
                            fold(&mut plan, name, Fold::Bytes, value)
                        }
                        // `if (a[i] == k) s += 1`: a count
                        (_, Expr::Binary { left, op: Token::Plus, right }) if is_it(left) && CodeGen::constant(right).is_some() => {
                            let mask = self.mask(cond, &mut plan, &changed)?;
                            plan.values.push(LanesOf::Splat(&**right));
                            plan.values.push(LanesOf::Bin(VBin::And, mask, plan.values.len() - 1));
                            {
                            let last = plan.values.len() - 1;
                            fold(&mut plan, name, Fold::Sum, last)
                        }
                        }
                        // `if (a[i] == k) found = 1`: whether any element is, as a number
                        (_, value) if CodeGen::constant(value).is_some_and(fits) && plan.size != 1 => {
                            let mask = self.mask(cond, &mut plan, &changed)?;
                            fold(&mut plan, name, Fold::Any(CodeGen::constant(value).unwrap()), mask)
                        }
                        // `if (x > s) s = x`, `if (s < x) s = x`: the greatest (and the least the
                        // other way round)
                        (Expr::Binary { left, op, right }, _) if plan.size != 1 && self.cg.types.of(value).resolved() == Ty::Int => {
                            let shown = format!("{value:?}");
                            let how = match op {
                                Token::Greater | Token::GreaterEqual if is_it(right) && format!("{left:?}") == shown => Fold::Max,
                                Token::Less | Token::LessEqual if is_it(left) && format!("{right:?}") == shown => Fold::Max,
                                Token::Less | Token::LessEqual if is_it(right) && format!("{left:?}") == shown => Fold::Min,
                                Token::Greater | Token::GreaterEqual if is_it(left) && format!("{right:?}") == shown => Fold::Min,
                                _ => return None,
                            };
                            let value = self.lanes(value, &mut plan, &changed)?;
                            fold(&mut plan, name, how, value)
                        }
                        _ => false,
                    }
                }
                _ => false,
            };
            if !fine {
                return None;
            }
        }
        if plan.refs.is_empty() || (plan.stores.is_empty() && plan.folds.is_empty()) {
            return None;
        }
        // (bytes are written only with what takes nothing from higher bits, and added up only as
        // unsigned ones)
        let ints_only = |v: &LanesOf<&Expr>| matches!(v, LanesOf::Counter | LanesOf::Shift { .. } | LanesOf::Mask { .. } | LanesOf::Bin(VBin::Mul | VBin::Max | VBin::Min, ..));
        if plan.folds.iter().any(|(_, how, _)| (*how == Fold::Bytes) != (plan.size == 1)) || plan.size == 1 && plan.values.iter().any(ints_only) {
            return None;
        }
        if plan.size == 8 && !plan.float && plan.folds.iter().any(|(name, ..)| matches!(self.vars.get(*name), Some((Place::Reg(v), _)) if !self.f.wide[*v])) {
            return None;
        }
        // (doubles: every array as far apart from one lane to the next, nothing folded, the
        // values in the vector registers there are; arrays from the same start apart by more than
        // an element from each other's lanes, as far as is known now)
        if plan.float {
            let stride = plan.refs.first()?.stride;
            if plan.refs.iter().any(|r| r.stride != stride) || !plan.folds.is_empty() {
                return None;
            }
            let rounds = lane_rounds(&plan.values);
            lane_registers(&plan.values, &rounds, &plan.stores, &plan.store_at)?;
            let written: HashSet<usize> = plan.stores.iter().map(|(array, _)| *array).collect();
            for i in 0..plan.refs.len() {
                for j in i + 1..plan.refs.len() {
                    let (a, b) = (&plan.refs[i], &plan.refs[j]);
                    if (written.contains(&i) || written.contains(&j)) && a.root == b.root && format!("{:?}", a.plus) == format!("{:?}", b.plus) {
                        let apart = (a.bytes + a.by * 8) - (b.bytes + b.by * 8);
                        if (-1..=1).any(|m: i64| (apart + m * stride * 8).abs() < 8) {
                            return None;
                        }
                    }
                }
            }
            return Some(plan);
        }
        // (each round's reads come before its writes: not where the loop reads what it may just have
        // written, the same array's element or another's that may start at the same place)
        if plan.late.iter().any(|&(read, before)| plan.stores[..before].iter().any(|&(array, _)| array == read || self.may_overlap(&plan, array, read))) {
            return None;
        }
        if plan.values.len() + plan.folds.len() > KERNEL_REGISTERS {
            return None;
        }
        // arrays written that may overlap others: if they start from the same place, by as much
        // as is known; else they're told apart before the rounds (see `vectorized`)
        let reach = vector_bytes(self.cg.cpu);
        let written: HashSet<usize> = plan.stores.iter().map(|(array, _)| *array).collect();
        for i in 0..plan.refs.len() {
            for j in i + 1..plan.refs.len() {
                let (a, b) = (&plan.refs[i], &plan.refs[j]);
                if !written.contains(&i) && !written.contains(&j) {
                    continue;
                }
                if a.root == b.root && format!("{:?}", a.plus) == format!("{:?}", b.plus) {
                    let apart = (a.bytes + a.by * i64::from(plan.size)) - (b.bytes + b.by * i64::from(plan.size));
                    if apart != 0 && apart.abs() < reach {
                        return None;
                    }
                }
            }
        }
        Some(plan)
    }

    /// Whether arrays `a` and `b` of `plan` need telling apart before the rounds: one is written,
    /// and they can't be told apart now.
    /// Whether a loop done as `plan` can do some of its elements twice: each array it writes it
    /// doesn't read, and nothing else it reaches or writes is anywhere in it.
    fn rewritable(&self, plan: &Plan) -> bool {
        let own = |r: &ArrayRef| r.root.strip_prefix('&').is_some_and(|v| matches!(self.vars.get(v), Some((Place::Slot(_), _))) && self.unshared.contains(v));
        let apart = |x: &ArrayRef, y: &ArrayRef| x.root != y.root && (!(x.pointed || y.pointed) || (x.pointed && own(y)) || (y.pointed && own(x)));
        plan.stores.iter().all(|&(written, _)| {
            let read = plan.values.iter().any(|v| matches!(v, LanesOf::Load(a) if *a == written));
            !read && (0..plan.refs.len()).all(|other| other == written || apart(&plan.refs[written], &plan.refs[other]))
        })
    }

    fn may_overlap(&self, plan: &Plan, a: usize, b: usize) -> bool {
        let written = |n: usize| plan.stores.iter().any(|(array, _)| *array == n);
        let (x, y) = (&plan.refs[a], &plan.refs[b]);
        if !written(a) && !written(b) {
            return false;
        }
        if x.root == y.root {
            // (the same start: known apart unless what's added differs)
            return format!("{:?}", x.plus) != format!("{:?}", y.plus);
        }
        // (different variables in memory never overlap, nor does an array of the function's own
        // that nothing else knows the address of with what a pointer points to)
        let own = |r: &ArrayRef| r.root.strip_prefix('&').is_some_and(|v| matches!(self.vars.get(v), Some((Place::Slot(_), _))) && self.unshared.contains(v));

        (x.pointed || y.pointed) && !(x.pointed && own(y)) && !(y.pointed && own(x))
    }

    /// `value` (an int, or 64 bits) as 64 bits, plus `add`.
    fn wide_plus(&mut self, value: Op, add: i64) -> Op {
        match self.wide(value) {
            Op::I(c) => Op::I(c + add),
            Op::R(v) if add == 0 => Op::R(v),
            Op::R(v) => {
                let dst = self.v(true);
                self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst, a: v, b: Op::I(add) });
                Op::R(dst)
            }
        }
    }

    /// `c` - `minus` (an int), as 64 bits.
    fn wide_less(&mut self, c: i64, minus: Option<&Expr>) -> Op {
        let Some(minus) = minus else { return Op::I(c) };
        let taken = self.expr(minus);
        match self.wide(taken) {
            Op::I(t) => Op::I(c - t),
            Op::R(t) => {
                let dst = self.v(true);
                self.mov(dst, Op::I(c));
                self.emit(Ins::Bin { op: BinOp::Sub, wide: true, dst, a: dst, b: Op::R(t) });
                Op::R(dst)
            }
        }
    }

    /// A 64-bit number as an operand that a comparison can take (in a register if it doesn't fit).
    fn operand_of(&mut self, op: Op) -> Op {
        match op {
            Op::I(c) if !fits(c) => Op::R(self.reg(op, true)),
            other => other,
        }
    }

    /// `for i in start..n { if a[i] > a[i + 1] { swap(a, i, i + 1); moves += 1; swapped = true } }`,
    /// a pass of bubble sort's, as a kernel can do it (`Kernel::pass`): with vector registers'
    /// maxima and minima, and no jumps the processor would guess wrong. The greater of the two
    /// compared goes on to the next round in a register, the lesser is written where the first
    /// was (the one already there, where they weren't swapped), and the swaps are counted; after,
    /// each variable a swap adds a number to has that number times the swaps added, and each it
    /// sets to a number is set if there were any. For ints of 32 bits a pointer points to (whose
    /// indexes aren't checked); the comparison may be either way round (`<` sorts the other way),
    /// and the swap the statements of calls whose code can go in their place, as long as all it
    /// does is swap the two (through variables of its own), add numbers to variables and set
    /// variables to numbers. With AVX only: SSE2 hasn't the maxima and minima of signed ints.
    fn neighbour_pass<'e>(&self, cond: &'e Option<Expr>, body: &'e [IRNode], step: &'e [IRNode]) -> Option<Pass<'e>> {
        if self.cg.cpu == Cpu::Sse2 || self.f.small {
            return None;
        }
        let Some(Expr::Binary { left, op: Token::Less, right: limit }) = cond else { return None };
        let Expr::Variable(counter) = &**left else { return None };
        if !matches!(self.vars.get(counter), Some((Place::Reg(_), Ty::Int))) || self.fixed.contains_key(counter) {
            return None;
        }
        let [IRNode::Assign { name, value: Expr::Binary { left: from, op: Token::Plus, right: by } }] = step else { return None };
        if name != counter || !matches!(&**from, Expr::Variable(v) if v == counter) || CodeGen::constant(by) != Some(1) {
            return None;
        }
        // (beside the checks that the pointer isn't null, made once before the rounds)
        fn check(n: &IRNode) -> Option<(&str, &str)> {
            match n {
                IRNode::Eval(Expr::Call { name, args }) if name == NONNULL => match &args[..] {
                    [Expr::Variable(p), Expr::Literal(Literal::String(at))] => Some((p.as_str(), at.as_str())),
                    _ => None,
                },
                _ => None,
            }
        }
        let nulls: Vec<(&str, &str)> = body.iter().filter_map(check).collect();
        let tested = body.iter().position(|n| matches!(n, IRNode::If { .. }))?;
        if body[tested..].iter().any(|n| check(n).is_some()) {
            return None;
        }
        let nodes: Vec<&IRNode> = body.iter().filter(|n| !marker(n) && check(n).is_none()).collect();
        let [IRNode::If { cond: test, then_branch, else_branch }] = nodes[..] else { return None };
        if else_branch.as_ref().is_some_and(|nodes| nodes.iter().any(|n| !marker(n))) {
            return None;
        }
        let Expr::Binary { left: first, op, right: second } = bare(test) else { return None };
        let (pointer, k1) = self.neighbour(first, counter)?;
        let (other, k2) = self.neighbour(second, counter)?;
        let Expr::Variable(name) = pointer else { return None };
        if !matches!(other, Expr::Variable(v) if v == name) || !matches!(self.vars.get(name), Some((Place::Reg(_), _))) || self.fixed.contains_key(name) {
            return None;
        }
        let cc = match (k1, k2, op) {
            (0, 1, Token::Greater) | (1, 0, Token::Less) => Cc::G,
            (0, 1, Token::Less) | (1, 0, Token::Greater) => Cc::L,
            _ => return None,
        };
        let mut swap = Swap { counter, pointer: name, checked: !nulls.is_empty(), locals: HashMap::default(), cells: [Held::First, Held::Second], adds: Vec::new(), sets: Vec::new() };
        self.swapped(then_branch, &mut swap, 0)?;
        if swap.cells != [Held::Second, Held::First] {
            return None;
        }
        let mut changed: HashSet<String> = swap.adds.iter().chain(&swap.sets).map(|(v, _)| v.clone()).collect();
        changed.insert(counter.clone());
        if changed.contains(name) || !self.invariant(limit, &changed) || nulls.iter().any(|(p, _)| p != name) {
            return None;
        }
        let null = nulls.first().map(|(_, at)| *at);
        Some(Pass { counter, limit, pointer, cc, adds: swap.adds, sets: swap.sets, null })
    }

    /// `*(pointer + counter)` (0) or `*(pointer + counter + 1)` (1), of 32-bit ints, the index
    /// unchecked: the pointer and which.
    fn neighbour<'e>(&self, e: &'e Expr, counter: &str) -> Option<(&'e Expr, i64)> {
        let Expr::Unary { op: Token::Star, expr: address } = bare(e) else { return None };
        let Expr::Binary { left: pointer, op: Token::Plus, right: index } = &**address else { return None };
        if !self.cg.types.of(pointer).is_ptr() || stored(&self.cg.types, address) != Ty::Int {
            return None;
        }
        let index = match bare(index) {
            Expr::Bounds { index, .. } => bare(index),
            other => other,
        };
        match index {
            Expr::Variable(v) if v == counter => Some((bare(pointer), 0)),
            Expr::Binary { left, op: Token::Plus, right } if matches!(bare(left), Expr::Variable(v) if v == counter) && CodeGen::constant(bare(right)) == Some(1) => Some((bare(pointer), 1)),
            _ => None,
        }
    }

    /// What value `e` is, in a swap (see `Swap`), if it's one of those it knows.
    fn swap_value(&self, e: &Expr, swap: &Swap) -> Option<Held> {
        match bare(e) {
            Expr::Variable(v) => swap.locals.get(v).copied().flatten(),
            Expr::Unary { op: Token::Star, .. } => {
                let (pointer, k) = self.neighbour(e, swap.counter)?;
                matches!(pointer, Expr::Variable(p) if p == swap.pointer).then(|| swap.cells[k as usize])
            }
            Expr::Cast { expr, ty: Type::Bool } => CodeGen::constant(bare(expr)).map(Held::Number),
            other => CodeGen::constant(other).map(Held::Number),
        }
    }

    /// Follows what `nodes` do to the two elements and to variables (see `neighbour_pass`), the
    /// calls among them as their code (to 4 deep); `None` if they do anything else.
    fn swapped(&self, nodes: &[IRNode], swap: &mut Swap, depth: usize) -> Option<()> {
        for node in nodes {
            match node {
                n if marker(n) => {}
                IRNode::Eval(Expr::Call { name, args }) if name == NONNULL && swap.checked && matches!(&args[..], [Expr::Variable(p), _] if p == swap.pointer) => {}
                IRNode::VarDecl(locals) => {
                    for local in locals {
                        let held = match &local.init {
                            None => None,
                            Some(Literal::Int(i)) => Some(Held::Number(CodeGen::int(*i))),
                            Some(_) => return None,
                        };
                        swap.locals.insert(local.name.clone(), held);
                    }
                }
                IRNode::Assign { name, value } if swap.locals.contains_key(name) => {
                    let held = self.swap_value(value, swap)?;
                    swap.locals.insert(name.clone(), Some(held));
                }
                IRNode::Assign { name, value } => {
                    if name == swap.counter || name == swap.pointer || self.fixed.contains_key(name) {
                        return None;
                    }
                    let ty = self.vars.get(name)?.1.clone();
                    let added = match bare(value) {
                        Expr::Binary { left, op: Token::Plus, right } if matches!(bare(left), Expr::Variable(v) if v == name) => CodeGen::constant(bare(right)),
                        _ => None,
                    };
                    if let Some(k) = added {
                        if ty != Ty::Int || swap.sets.iter().any(|(v, _)| v == name) {
                            return None;
                        }
                        match swap.adds.iter_mut().find(|(v, _)| v == name) {
                            Some((_, sum)) => *sum = sum.wrapping_add(k),
                            None => swap.adds.push((name.clone(), k)),
                        }
                        continue;
                    }
                    let Some(Held::Number(c)) = self.swap_value(value, swap) else { return None };
                    if !matches!(ty, Ty::Int | Ty::Bool) || swap.adds.iter().any(|(v, _)| v == name) {
                        return None;
                    }
                    swap.sets.retain(|(v, _)| v != name);
                    swap.sets.push((name.clone(), c));
                }
                IRNode::Store { dst, value } => {
                    let (pointer, k) = self.neighbour(dst, swap.counter)?;
                    if !matches!(pointer, Expr::Variable(p) if p == swap.pointer) {
                        return None;
                    }
                    swap.cells[k as usize] = self.swap_value(value, swap)?;
                }
                IRNode::Call { name, args } if depth < 4 => {
                    let name = callee(self.cg, name);
                    let leaf = self.cg.leaf_inline.get(&(self.function.clone(), name.to_string())).copied();
                    let Some(IRNode::Function { params, return_type: Type::Void, body, .. }) = self.cg.inline.get(name).map(|(node, _)| *node).or(leaf) else {
                        return None;
                    };
                    // (arguments that can't be seen worked out: `harmless` ones, and addresses
                    // with indexes that aren't checked, `&bars[0]`)
                    fn unseen(e: &Expr) -> bool {
                        match e {
                            Expr::Bounds { index, .. } => unseen(index),
                            Expr::Binary { left, op, right } if !matches!(op, Token::IntDiv | Token::Slash | Token::Percent) => unseen(left) && unseen(right),
                            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                                Expr::Unary { op: Token::Star, expr } => unseen(expr),
                                _ => harmless(e),
                            },
                            Expr::At { expr, .. } => unseen(expr),
                            _ => harmless(e),
                        }
                    }
                    if args.len() != params.len() || !args.iter().all(unseen) {
                        return None;
                    }
                    let vars: Vec<String> = params.iter().map(|(param, _)| format!("{name}_{param}{VAR_NAME_EXTENSION}")).collect();
                    if vars.iter().any(|v| assigns(body, v)) {
                        return None;
                    }
                    let mut code = body.clone();
                    crate::frontend::cells::exprs_mut(&mut code, &mut |e| {
                        for (var, arg) in vars.iter().zip(args) {
                            put_in(e, var, arg);
                        }
                    });
                    self.swapped(&code, swap, depth + 1)?;
                }
                _ => return None,
            }
        }
        Some(())
    }

    /// The pass `pass` describes (see `neighbour_pass`), in place of its loop.
    fn passed(&mut self, pass: Pass) {
        let Op::R(counter) = self.read(pass.counter) else { unreachable!("a counter is in a register") };
        let limit = self.expr(pass.limit);
        let limit = self.operand_of(limit);
        // (nothing at all if there are no rounds: not even the pointer's check)
        let (rounds, skip) = (self.block(), self.block());
        self.compare_branch(Cc::L, false, Op::R(counter), limit, rounds, skip);
        self.start(rounds);
        if let Some(at) = pass.null {
            let p = self.expr(pass.pointer);
            let src = self.reg(p, true);
            self.emit(Ins::Null { src, at: at.to_string() });
        }
        let (base, disp) = self.base(pass.pointer);
        let (base, disp) = match base {
            Base::Symbol(_) | Base::Incoming(_) => (Base::Reg(self.address(base, disp)), 0),
            base if !fits(disp + 4) => (Base::Reg(self.address(base, disp)), 0),
            base => (base, disp),
        };
        let swaps = self.v(false);
        self.emit(Ins::Mov { dst: swaps, src: Op::I(0) });
        let folds = vec![Folded { how: Fold::Sum, value: 0, from: swaps, to: swaps }];
        self.emit(Ins::Vector(Box::new(Kernel { size: 4, lanes: 1, float: false, stride: 0, store_at: Vec::new(), counter, counter_out: counter, lasts: vec![limit], arrays: vec![Addr::at(base, disp)], values: vec![Lanes::Load(0)], stores: vec![(0, 0)], folds, pass: Some(pass.cc) })));
        for (name, k) in &pass.adds {
            let old = self.read(name);
            let old = self.reg(old, false);
            let by = if *k == 1 {
                swaps
            } else {
                let by = self.v(false);
                self.emit(Ins::Bin { op: BinOp::Mul, wide: false, dst: by, a: swaps, b: Op::I(*k) });
                by
            };
            let new = self.v(false);
            self.emit(Ins::Bin { op: BinOp::Add, wide: false, dst: new, a: old, b: Op::R(by) });
            self.assign(name, Op::R(new));
        }
        for (name, c) in &pass.sets {
            let old = self.read(name);
            let old = self.reg(old, false);
            let given = self.v(false);
            self.emit(Ins::Mov { dst: given, src: Op::I(*c) });
            let new = self.v(false);
            self.emit(Ins::Cmov { cc: Cc::Ne, wide: false, cmp: Cmp::Regs(swaps, Op::I(0)), dst: new, yes: given, no: old, long: false });
            self.assign(name, Op::R(new));
        }
        self.jump(skip);
        self.start(skip);
    }

    /// Whether the loop `plan` describes is a whole number of vector rounds, known now, with
    /// nothing to check before them: they're then all there is, in place of the loop, so the
    /// shorter code (`-Os`) has them too, where they're many.
    fn whole_rounds(&self, plan: &Plan, starts: &HashMap<String, i64>) -> bool {
        let lanes = vector_bytes(self.cg.cpu) / i64::from(plan.size.max(1));
        let (Some(limit), Some(start)) = (CodeGen::constant(plan.limit), starts.get(plan.counter)) else { return false };
        let limit = limit + i64::from(plan.inclusive);
        let inside = |r: &ArrayRef| match r.len {
            Some(len) => r.plus.is_none() && start + r.by >= 0 && limit + r.by <= len,
            None => r.by == 0 && r.plus.is_none(),
        };
        self.cg.opt == Opt::Os
            && !plan.float
            && plan.nulls.is_empty()
            && plan.refs.len() == 1
            && plan.refs.iter().all(inside)
            && limit - start >= 64 * lanes
            && (limit - start) % lanes == 0
    }

    /// The loop `plan` describes, done `lanes` elements at a time for as long as that can be
    /// (`Ins::Vector`); the loop itself does what's left, from where the rounds got to. The rounds
    /// start only if one can: the loop gets that far, every index checked is in range all through
    /// it (or the rounds stop before one isn't), and no array written overlaps another closer
    /// than a round's elements; then the pointers the loop uses are checked as it would. So the
    /// loop finds any error where it always would, after doing what it always did before it.
    fn vectorized(&mut self, plan: Plan) {
        let start = self.vector_start.take();
        if plan.float {
            self.float_vectorized(plan);
            return;
        }
        let size = i64::from(plan.size);
        let lanes = vector_bytes(self.cg.cpu) / size;
        let Op::R(counter) = self.read(plan.counter) else { unreachable!("a counter is in a register") };
        let skip = self.block();
        let at = self.v(true);
        self.emit(Ins::Ext { dst: at, src: counter });
        // how far the rounds can go: the loop's limit, and each array whose index is checked
        // (or that could go past the last int when it's added to)
        let limit = self.expr(plan.limit);
        let mut lasts = vec![self.wide_plus(limit, i64::from(plan.inclusive) - lanes)];
        let mut firsts = Vec::new();
        for r in &plan.refs {
            let (least, most) = match r.len {
                Some(len) => (0, len - 1),
                None if r.by != 0 || r.plus.is_some() => (i64::from(i32::MIN), i64::from(i32::MAX)),
                None => continue,
            };
            let last = self.wide_less(most - (lanes - 1) - r.by, r.plus);
            if !lasts.contains(&last) {
                lasts.push(last);
            }
            let first = self.wide_less(least - r.by, r.plus);
            firsts.push(first);
        }
        // (a bound that's a number and above another that is says nothing)
        let numbers: Vec<i64> = lasts.iter().filter_map(|l| if let Op::I(c) = l { Some(*c) } else { None }).collect();
        if let Some(least) = numbers.iter().min() {
            lasts.retain(|l| !matches!(l, Op::I(c) if c > least));
        }
        let lasts: Vec<Op> = lasts.into_iter().map(|l| self.operand_of(l)).collect();
        for last in &lasts {
            let next = self.block();
            self.compare_branch(Cc::Le, true, Op::R(at), *last, next, skip);
            self.start(next);
        }
        let least = self.counted.iter().find(|(name, _)| name.as_str() == plan.counter).map(|(_, (least, _))| *least);
        for first in firsts {
            if let (Op::I(f), Some(least)) = (first, least)
                && least >= f
            {
                continue;
            }
            let first = self.operand_of(first);
            let next = self.block();
            self.compare_branch(Cc::Ge, true, Op::R(at), first, next, skip);
            self.start(next);
        }
        // where each array's element 0 is
        let mut arrays = Vec::new();
        for r in &plan.refs {
            let (base, disp) = self.base(r.pointer);
            let disp = disp + r.by * size;
            let (base, disp) = match r.plus {
                Some(plus) => {
                    let plus = self.expr(plus);
                    let plus = self.wide(plus);
                    let start = self.address(base, disp);
                    let dst = self.v(true);
                    match plus {
                        Op::I(c) => self.emit(Ins::Lea { dst, addr: Addr::at(Base::Reg(start), c * size) }),
                        Op::R(p) => self.emit(Ins::Lea { dst, addr: Addr { base: Base::Reg(start), index: Some((p, size)), disp: 0 } }),
                    }
                    (Base::Reg(dst), 0)
                }
                None => (base, disp),
            };
            let (base, disp) = match base {
                Base::Symbol(_) | Base::Incoming(_) => (Base::Reg(self.address(base, disp)), 0),
                base if !fits(disp + vector_bytes(self.cg.cpu) * 2) => (Base::Reg(self.address(base, disp)), 0),
                base => (base, disp),
            };
            arrays.push(Addr::at(base, disp));
        }
        // arrays that could overlap: far enough apart, or the same
        let reach = lanes * size;
        for a in 0..plan.refs.len() {
            for b in a + 1..plan.refs.len() {
                if !self.may_overlap(&plan, a, b) {
                    continue;
                }
                let (x, y) = (arrays[a].clone(), arrays[b].clone());
                let x = self.address(x.base, x.disp);
                let y = self.address(y.base, y.disp);
                let apart = self.v(true);
                self.emit(Ins::Bin { op: BinOp::Sub, wide: true, dst: apart, a: x, b: Op::R(y) });
                let (same, other) = (self.block(), self.block());
                self.compare_branch(Cc::E, true, Op::R(apart), Op::I(0), same, other);
                self.start(other);
                // (apart by less than a round's bytes, either way: `apart` + reach - 1 is then
                // below 2 × (reach - 1) + 1 as an unsigned number)
                let shifted = self.v(true);
                self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: shifted, a: apart, b: Op::I(reach - 1) });
                self.compare_branch(Cc::B, true, Op::R(shifted), Op::I(2 * (reach - 1) + 1), skip, same);
                self.start(same);
            }
        }
        for (pointer, at) in &plan.nulls {
            let p = self.expr(pointer);
            let src = self.reg(p, true);
            self.emit(Ins::Null { src, at: at.to_string() });
        }
        let mut values = Vec::new();
        for value in &plan.values {
            values.push(match value {
                LanesOf::Load(a) => Lanes::Load(*a),
                LanesOf::Splat(e) if plan.size == 8 => Lanes::Splat(self.wide_value(e)),
                LanesOf::Splat(e) => {
                    let value = self.expr(e);
                    Lanes::Splat(match value {
                        Op::R(v) if self.f.wide[v] => {
                            let dst = self.v(false);
                            self.emit(Ins::Mov { dst, src: value });
                            Op::R(dst)
                        }
                        other => other,
                    })
                }
                LanesOf::Counter => Lanes::Counter,
                LanesOf::Bin(op, a, b) => Lanes::Bin(*op, *a, *b),
                LanesOf::Shift { left, a, by } => Lanes::Shift { left: *left, a: *a, by: *by },
                LanesOf::Not(a) => Lanes::Not(*a),
                LanesOf::Mask { cc, a, b } => Lanes::Mask { cc: *cc, a: *a, b: *b },
                LanesOf::Ones { cc, a, b, one } => Lanes::Ones { cc: *cc, a: *a, b: *b, one: *one },
            });
        }
        let mut folds = Vec::new();
        let mut globals = Vec::new();
        let mut any = Vec::new();
        for (name, how, value) in &plan.folds {
            let v = match self.vars.get(*name) {
                Some((Place::Reg(v), _)) if plan.size == 8 => *v,
                _ => {
                    let Op::R(v) = self.read(name) else { unreachable!("a variable folded is in a register") };
                    v
                }
            };
            if let Fold::Any(number) = how {
                // (the lanes' masks put together, then the number if any is set)
                let set = self.v(false);
                folds.push(Folded { how: *how, value: *value, from: v, to: set });
                any.push((v, set, *number));
                continue;
            }
            folds.push(Folded { how: *how, value: *value, from: v, to: v });
            if matches!(self.vars.get(*name), Some((Place::Global(_), _))) {
                globals.push((*name, v));
            }
        }
        self.depth += 1;
        let rounds = self.block();
        self.jump(rounds);
        self.start(rounds);
        // (fewer elements left than a round takes: the round from where the last one may
        // start, once more, if writing again what it wrote changes nothing; the rest isn't done
        // an element at a time)
        let again = match lasts[..] {
            [Op::I(last)] if folds.is_empty() && self.rewritable(&plan) => Some((last, arrays.clone(), values.clone())),
            _ => None,
        };
        // (rounds from a number to a last one a whole number of rounds on: the counter is then
        // where the last round leaves it, and nothing's left for the loop itself, nor for one
        // more round)
        let ends_at = match (&lasts[..], start) {
            ([Op::I(last)], Some(start)) if start <= *last && (last + lanes - start) % lanes == 0 => Some(last + lanes),
            _ => None,
        };
        self.emit(Ins::Vector(Box::new(Kernel { size: plan.size, lanes, float: false, stride: 0, store_at: Vec::new(), counter, counter_out: counter, lasts, arrays, values, stores: plan.stores.clone(), folds, pass: None })));
        for (v, set, number) in any {
            let given = self.v(false);
            self.emit(Ins::Mov { dst: given, src: Op::I(number) });
            self.emit(Ins::Cmov { cc: Cc::Ne, wide: false, cmp: Cmp::Regs(set, Op::I(0)), dst: v, yes: given, no: v, long: false });
        }
        for (name, v) in globals {
            self.assign(name, Op::R(v));
        }
        if let Some(end) = ends_at {
            self.emit(Ins::Mov { dst: counter, src: Op::I(end) });
        }
        if let Some((last, arrays, values)) = again.filter(|_| ends_at.is_none()) {
            let (tail, done) = (self.block(), self.block());
            self.compare_branch(Cc::Ge, false, Op::R(counter), Op::I(last + lanes), done, tail);
            self.start(tail);
            self.emit(Ins::Mov { dst: counter, src: Op::I(last) });
            self.emit(Ins::Vector(Box::new(Kernel { size: plan.size, lanes, float: false, stride: 0, store_at: Vec::new(), counter, counter_out: counter, lasts: vec![Op::I(last)], arrays, values, stores: plan.stores.clone(), folds: Vec::new(), pass: None })));
            self.jump(done);
            self.start(done);
        }
        self.depth -= 1;
        self.jump(skip);
        self.start(skip);
    }

    /// The loop `plan` describes, of doubles, two elements at a time (`Ins::Vector`, see
    /// `Emit::float_kernel`), for as long as two are left; the loop itself does what's left. The
    /// rounds start only if every index the loop reaches is in range (each array's at the first
    /// round and the last: an index the counter times a stride and more is as far either way as
    /// its ends), so a checked index that fails fails in the loop as always; and if no array
    /// written is within an element of another's lanes (the same array's columns `p` and `q`, `q`
    /// a row on from `p`: told apart here when that isn't known). Each lane does what the loop
    /// does with its element, so the doubles are the same.
    fn float_vectorized(&mut self, plan: Plan) {
        let lanes: i64 = 2;
        let stride = plan.refs[0].stride;
        let step = stride * 8;
        let Op::R(counter) = self.read(plan.counter) else { unreachable!("a counter is in a register") };
        let skip = self.block();
        let at = self.v(true);
        self.emit(Ins::Ext { dst: at, src: counter });
        // two rounds' worth left, at least
        let limit = self.expr(plan.limit);
        let last = self.wide_plus(limit, i64::from(plan.inclusive) - lanes);
        let last = self.operand_of(last);
        let next = self.block();
        self.compare_branch(Cc::Le, true, Op::R(at), last, next, skip);
        self.start(next);
        // every index in range, the first and the last the loop reaches (in an int's range, for
        // an index worked out from the counter: the loop's, as 32 bits, is then the same)
        let final_counter = self.wide_plus(limit, i64::from(plan.inclusive) - 1);
        // (what's known of the counter all through the loop, and of what's added: an index known
        // to be in range all through needs no check)
        let counter_range = self.counted.iter().find(|(name, _)| name == plan.counter).map(|(_, range)| *range);
        for r in &plan.refs {
            let (least, most) = match r.len {
                Some(len) => (0, len - 1),
                None if stride != 1 || r.by != 0 || r.plus.is_some() => (i64::from(i32::MIN), i64::from(i32::MAX)),
                None => continue,
            };
            let plus = match r.plus {
                Some(plus) => self.interval(plus),
                None => Some((0, 0)),
            };
            if let (Some((low, high)), Some((plus_low, plus_high))) = (counter_range, plus)
                && low <= high
                && least <= low * stride + r.by + plus_low
                && high * stride + r.by + plus_high <= most
            {
                continue;
            }
            for (from, bound, cc) in [(Op::R(at), least, Cc::Ge), (final_counter, most, Cc::Le)] {
                let from = match from {
                    Op::R(v) => v,
                    Op::I(c) => {
                        let v = self.v(true);
                        self.emit(Ins::Mov { dst: v, src: Op::I(c) });
                        v
                    }
                };
                let times = self.v(true);
                self.emit(Ins::Bin { op: BinOp::Mul, wide: true, dst: times, a: from, b: Op::I(stride) });
                let index = self.v(true);
                self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: index, a: times, b: Op::I(r.by) });
                let index = match r.plus {
                    Some(plus) => {
                        let plus = self.expr(plus);
                        let plus = self.wide(plus);
                        let sum = self.v(true);
                        self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: sum, a: index, b: plus });
                        sum
                    }
                    None => index,
                };
                let next = self.block();
                self.compare_branch(cc, true, Op::R(index), Op::I(bound), next, skip);
                self.start(next);
            }
        }
        // where each array's element is in the first lane of the counter's round 0
        let mut arrays = Vec::new();
        for r in &plan.refs {
            let (base, disp) = self.base(r.pointer);
            let disp = disp + r.by * 8;
            let (base, disp) = match r.plus {
                Some(plus) => {
                    let plus = self.expr(plus);
                    let plus = self.wide(plus);
                    let start = self.address(base, disp);
                    let dst = self.v(true);
                    match plus {
                        Op::I(c) => self.emit(Ins::Lea { dst, addr: Addr::at(Base::Reg(start), c * 8) }),
                        Op::R(p) => self.emit(Ins::Lea { dst, addr: Addr { base: Base::Reg(start), index: Some((p, 8)), disp: 0 } }),
                    }
                    (Base::Reg(dst), 0)
                }
                None => (base, disp),
            };
            let (base, disp) = match base {
                Base::Symbol(_) | Base::Incoming(_) => (Base::Reg(self.address(base, disp)), 0),
                base if !fits(disp + step * 2 + 16) => (Base::Reg(self.address(base, disp)), 0),
                base => (base, disp),
            };
            arrays.push(Addr::at(base, disp));
        }
        // arrays that could overlap: no element of one within an element of another's lanes
        for a in 0..plan.refs.len() {
            for b in a + 1..plan.refs.len() {
                if !self.may_overlap(&plan, a, b) {
                    continue;
                }
                let (x, y) = (arrays[a].clone(), arrays[b].clone());
                let x = self.address(x.base, x.disp);
                let y = self.address(y.base, y.disp);
                let apart = self.v(true);
                self.emit(Ins::Bin { op: BinOp::Sub, wide: true, dst: apart, a: x, b: Op::R(y) });
                for m in [-1, 0, 1] {
                    // (`apart` + m rounds' step within 7 bytes either way: + 7 below 15 unsigned)
                    let moved = self.v(true);
                    self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: moved, a: apart, b: Op::I(m * step + 7) });
                    let next = self.block();
                    self.compare_branch(Cc::B, true, Op::R(moved), Op::I(15), skip, next);
                    self.start(next);
                }
            }
        }
        for (pointer, at) in &plan.nulls {
            let p = self.expr(pointer);
            let src = self.reg(p, true);
            self.emit(Ins::Null { src, at: at.to_string() });
        }
        let mut values = Vec::new();
        for value in &plan.values {
            values.push(match value {
                LanesOf::Load(a) => Lanes::Load(*a),
                LanesOf::Splat(e) => Lanes::Splat(Op::R(self.fexpr(e))),
                LanesOf::Bin(op, a, b) => Lanes::Bin(*op, *a, *b),
                _ => unreachable!("a kernel of doubles has loads, splats and arithmetic"),
            });
        }
        // the rounds go on while where they are (in bytes) is at most the last one's
        let last = match last {
            Op::I(c) if fits(c * step) => Op::I(c * step),
            other => {
                let r = self.reg(other, true);
                let dst = self.v(true);
                self.emit(Ins::Bin { op: BinOp::Mul, wide: true, dst, a: r, b: Op::I(step) });
                Op::R(dst)
            }
        };
        self.depth += 1;
        let rounds = self.block();
        self.jump(rounds);
        self.start(rounds);
        self.emit(Ins::Vector(Box::new(Kernel { size: 8, lanes, float: true, stride: step, store_at: plan.store_at.clone(), counter, counter_out: counter, lasts: vec![last], arrays, values, stores: plan.stores.clone(), folds: Vec::new(), pass: None })));
        self.depth -= 1;
        self.jump(skip);
        self.start(skip);
    }

    // ---- statements ----

    fn stmts(&mut self, nodes: &[IRNode]) {
        // what loops here leave known of the variables they count with: it holds until one of
        // the statements after assigns it, or this list of statements ends
        let mut after: Vec<(String, Option<(i64, i64)>)> = Vec::new();
        let mut skip_to = 0;
        for (i, node) in nodes.iter().enumerate() {
            // (what's known of one variable against another lasts until either is given a value; a
            // loop's first test comes before its body gives any, see `stmt`)
            if !matches!(node, IRNode::Loop { .. }) {
                self.at_least.retain(|(x, y)| !assigns(std::slice::from_ref(node), x) && !assigns(std::slice::from_ref(node), y));
            }
            // (`x = y; while ... { ...; x += 1 }`: x is y or more in the loop, and after it)
            self.counting = self.counted_from(nodes, i);
            after.retain(|(name, before)| {
                let kept = !assigns(std::slice::from_ref(node), name);
                if !kept {
                    match before {
                        Some(range) => self.ranges.insert(name.clone(), *range),
                        None => self.ranges.remove(name),
                    };
                }
                kept
            });
            if self.overwritten(nodes, i) {
                continue;
            }
            // (`if (c == 'a' || c == 'h') return LEFT; ... return NONE;`: a table's byte)
            if i >= skip_to
                && let Some((last, x, first, table, otherwise)) = self.lookup(nodes, i)
            {
                self.looked_up(x, first, table, otherwise);
                skip_to = last + 1;
                continue;
            }
            if i < skip_to {
                continue;
            }
            // (a loop that works out a sum in a loop for each of its rounds, `c[j] = sum of a[i][k] *
            // b[k][j]`: four rounds' sums at once, each in its own order, while four are left and
            // nothing it stores is anywhere it reads; then the loop as written, from where that got)
            if self.unjammed == 0
                && !self.f.small
                && let Some(jam) = self.jammed(nodes, i)
            {
                self.jam(jam);
                self.unjammed += 1;
                self.stmts(std::slice::from_ref(node));
                self.unjammed -= 1;
                continue;
            }
            // (small loops whose bounds' test can't hold where a variable is in a range: a version
            // for that range without it, and the loops as written for the rest)
            if self.unversioned == 0
                && !self.f.small
                && let Some((guard, starts, fast, known)) = self.versioned(nodes, i)
            {
                let (quick, written, end) = (self.block(), self.block(), self.block());
                self.branch(&guard, quick, written);
                self.start(quick);
                // (there, the others in the ranges the condition gives them)
                let before: Vec<(String, Option<(i64, i64)>)> = known.into_iter().map(|(name, range)| (name.clone(), self.ranges.insert(name, range))).collect();
                let mut code = starts.clone();
                code.push(fast);
                self.stmts(&code);
                for (name, range) in before.into_iter().rev() {
                    match range {
                        Some(range) => self.ranges.insert(name, range),
                        None => self.ranges.remove(&name),
                    };
                }
                self.jump(end);
                self.start(written);
                self.unversioned += 1;
                let mut code = starts;
                code.push(node.clone());
                self.stmts(&code);
                self.unversioned -= 1;
                self.jump(end);
                self.start(end);
                continue;
            }
            // (a loop whose choice `if x < bound && a[j] < a[k] { v += 1 }` goes either way as by
            // chance where `bound` is large, and may go a way the processor learns where it's
            // small: a version where `a[j] < a[k]` goes without a jump, for a bound above
            // `UNFORESEEN`, and the loop as written for the rest; heap sort's child choice, on a
            // heap of thousands, and on intro sort's small heaps)
            if self.unchosen == 0
                && !self.f.small
                && let Some(bound) = self.coin_flips(node)
            {
                // (a bound known now: the one version)
                let known = CodeGen::constant(&bound).or_else(|| if let Expr::Variable(b) = bare(&bound) { self.fixed.get(b).copied() } else { None });
                if let Some(bound) = known {
                    self.unchosen += 1;
                    self.free_choices = bound > UNFORESEEN;
                    self.heap_child = heap_child(node);
                    self.stmts(std::slice::from_ref(node));
                    self.free_choices = false;
                    self.heap_child = None;
                    self.unchosen -= 1;
                    continue;
                }
                let (free, written, end) = (self.block(), self.block(), self.block());
                let at = self.expr(&bound);
                let at = Op::R(self.reg(at, false));
                self.compare_branch(Cc::G, false, at, Op::I(UNFORESEEN), free, written);
                self.unchosen += 1;
                self.start(free);
                self.free_choices = true;
                self.heap_child = heap_child(node);
                self.stmts(std::slice::from_ref(node));
                self.free_choices = false;
                self.heap_child = None;
                self.jump(end);
                self.start(written);
                self.stmts(std::slice::from_ref(node));
                self.unchosen -= 1;
                self.jump(end);
                self.start(end);
                continue;
            }
            let left = match node {
                IRNode::Loop { cond, body, step } => {
                    let starts = self.starts(nodes, i);
                    self.after_loop(&self.start_ranges(nodes, i, &starts), cond, body, step)
                }
                _ => Vec::new(),
            };
            let mut kept = self.stmt_in(nodes, i);
            if matches!(node, IRNode::Loop { .. }) {
                self.at_least.retain(|(x, y)| !assigns(std::slice::from_ref(node), x) && !assigns(std::slice::from_ref(node), y));
            }
            // (`j = i`: what's known of `i` against others is known of `j`)
            if let IRNode::Assign { name, value } = node
                && let Expr::Variable(from) = bare(value)
                && from != name
                && self.int_register(name)
            {
                let copied: Vec<(String, String)> = self.at_least.iter().filter(|(x, y)| x == from && y != name).map(|(_, y)| (name.clone(), y.clone())).collect();
                self.at_least.extend(copied);
            }
            // (`x = e`: until it's given another value, x is what e can be: `j = i`, a loop's limit
            // copied, `a = x & 0xFFFF`)
            if let IRNode::Assign { name, value } = node
                && !matches!(bare(value), Expr::Variable(from) if from == name)
                && !reads_var(value, name)
                && self.int_register(name)
                && !self.fixed.contains_key(name)
                && let Some(range) = self.interval(value)
            {
                kept.push((name.clone(), range));
            }
            // (`if n < 2 { return 0; }`: after it, n is 2 or more)
            kept.extend(self.left_unless(node));
            // (both hold: where the two know of one variable, what's in both)
            let mut known: Vec<(String, (i64, i64))> = Vec::new();
            for (name, range) in left.into_iter().chain(kept) {
                match known.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, r)) if r.0.max(range.0) <= r.1.min(range.1) => *r = (r.0.max(range.0), r.1.min(range.1)),
                    Some(_) => {}
                    None => known.push((name, range)),
                }
            }
            // (one entry for each variable, with what it had before the first loop: that's what
            // it has again once assigned)
            for (name, range) in known {
                let before = self.ranges.insert(name.clone(), range);
                if !after.iter().any(|(n, _)| *n == name) {
                    after.push((name, before));
                }
            }
        }
        for (name, before) in after.into_iter().rev() {
            match before {
                Some(range) => self.ranges.insert(name, range),
                None => self.ranges.remove(&name),
            };
        }
    }

    /// Whether statement `at`, which clears a new array (`ZERO`), is undone by what comes right
    /// after: a loop that writes each of the array's elements, the first to the last, before
    /// anything reads it (`for i in 0..n: a[i] = ...`, what it writes not reading the array, and
    /// nothing else knowing where the array is). The array is never seen cleared then: the
    /// clearing goes (C leaves such an array as it is; Surf clears it, so no garbage is seen).
    fn overwritten(&self, nodes: &[IRNode], at: usize) -> bool {
        let IRNode::Call { name, args } = &nodes[at] else { return false };
        let (true, [Expr::Unary { op: Token::Ampersand, expr }, bytes]) = (name == ZERO, &args[..]) else { return false };
        let (Expr::Variable(array), Some(bytes)) = (&**expr, CodeGen::constant(bytes)) else { return false };
        if !matches!(self.vars.get(array), Some((Place::Slot(_), _))) {
            return false;
        }
        let unshared = self.unshared.contains(array);
        if unshared && self.prefix_written(nodes, at, array) {
            return true;
        }
        // (after statements that don't name the array: nothing else knows where it is)
        let mut j = at + 1;
        while nodes.get(j).is_some_and(|n| !matches!(n, IRNode::Loop { .. }) && !common::mentions(std::slice::from_ref(n), array)) {
            j += 1;
        }
        if let Some(filled) = self.fills(nodes, j, array) {
            return unshared && filled == bytes;
        }
        // (a loop whose body fills the array first, from its first element on, then gives the
        // rest numbers as indexes, before anything reads it; the array not named after the loop:
        // a line of text made and printed in each round)
        let Some(IRNode::Loop { cond, body, step }) = nodes.get(j) else { return false };
        if common::mentions(&nodes[j + 1..], array) || common::mentions(step, array) || cond.as_ref().is_some_and(|c| common::mentions(&[IRNode::Eval(c.clone())], array)) {
            return false;
        }
        let mut k = 0;
        while body.get(k).is_some_and(|n| !matches!(n, IRNode::Loop { .. }) && !common::mentions(std::slice::from_ref(n), array)) {
            k += 1;
        }
        let Some(mut filled) = self.fills(body, k, array) else { return false };
        let mut rest = k + 1;
        for node in &body[k + 1..] {
            if filled >= bytes {
                break;
            }
            rest += 1;
            match self.element_store(node, array) {
                Some((index, value, size)) if !common::mentions(&[IRNode::Eval(value.clone())], array) => {
                    let at = match index {
                        Expr::Call { name, args } if name == INDEX => args.first().and_then(CodeGen::constant),
                        other => CodeGen::constant(other),
                    };
                    if at.is_none_or(|at| at * size != filled) {
                        return false;
                    }
                    filled += size;
                }
                _ => return false,
            }
        }
        // (where the array's address goes elsewhere, only after it's filled, and only to what
        // reads text without keeping where it is: printing it)
        let printed = |n: &IRNode| match n {
            IRNode::Print { .. } => true,
            IRNode::Call { name, .. } | IRNode::Eval(Expr::Call { name, .. }) => matches!(name.as_str(), "printf" | "puts" | "fputs" | "strlen"),
            _ => false,
        };
        filled == bytes && (unshared || body[rest..].iter().all(|n| !common::mentions(std::slice::from_ref(n), array) || printed(n)))
    }

    /// Whether array `array`, cleared by statement `at`, is only ever written at a counter that
    /// then goes up by one (`order[chosen] = best; chosen++`, the counter declared from 0 after
    /// the clearing and changed nowhere else), and only ever read at a counter of a loop that
    /// goes on while it's below that one (`for (k = 0; k < chosen; k++) ... order[k]`): each
    /// element read was written before, so the clearing is never seen.
    fn prefix_written(&self, nodes: &[IRNode], at: usize, array: &str) -> bool {
        // (the element `e` reads, `*(&array + i)`: its index)
        fn read_index<'e>(e: &'e Expr, array: &str) -> Option<&'e Expr> {
            let Expr::Unary { op: Token::Star, expr } = e else { return None };
            let Expr::Binary { left: base, op: Token::Plus, right: index } = &**expr else { return None };
            let start = match &**base {
                Expr::Cast { expr, ty: Type::Pointer(_) } => &**expr,
                other => other,
            };
            let whole = matches!(start, Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(v) if v == array));
            whole.then(|| unchecked(index))
        }
        // (an index, without its check)
        fn unchecked(e: &Expr) -> &Expr {
            match e {
                Expr::Bounds { index, .. } => index,
                Expr::Call { name, args } if name == INDEX && !args.is_empty() => &args[0],
                other => other,
            }
        }
        // (every element `e` reads is at a counter below the counter `c`: `loops` holds the
        // counters of the loops around that go on while they're below `c`)
        fn reads_fine(e: &Expr, array: &str, below: &[&str]) -> bool {
            if let Some(index) = read_index(e, array) {
                return matches!(index, Expr::Variable(k) if below.contains(&k.as_str()));
            }
            match e {
                Expr::Variable(v) => v != array,
                _ => children(e).into_iter().all(|c| reads_fine(c, array, below)),
            }
        }
        struct Walk<'w, 'c, 'a> {
            lower: &'w Lower<'c, 'a>,
            array: &'w str,
            counter: Option<String>,
            stores: usize,
        }
        impl Walk<'_, '_, '_> {
            // (the counter a loop that tests `k < c` counts: from 0 or more up by one, `c` and
            // `k` not changed in its body)
            fn below<'n>(&self, nodes: &'n [IRNode], i: usize, c: &str) -> Option<&'n str> {
                let IRNode::Loop { cond: Some(cond), body, step } = &nodes[i] else { return None };
                let mut tests = vec![cond];
                let mut k = None;
                while let Some(t) = tests.pop() {
                    match t {
                        Expr::Binary { left, op: Token::AndAnd, right } => tests.extend([&**left, &**right]),
                        Expr::Binary { left, op: Token::Less, right } if matches!(&**right, Expr::Variable(v) if v == c) => {
                            if let Expr::Variable(v) = &**left {
                                k = Some(v.as_str());
                            }
                        }
                        _ => {}
                    }
                }
                let k = k?;
                let counts = matches!(&step[..], [IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } }]
                    if name == k && matches!(&**left, Expr::Variable(v) if v == k) && CodeGen::constant(right) == Some(1));
                let from = self.lower.starts(nodes, i).get(k).copied();
                (counts && from.is_some_and(|f| f >= 0) && !assigns(body, k) && !assigns(body, c)).then_some(k)
            }

            fn stmts(&mut self, nodes: &[IRNode], below: &[&str]) -> bool {
                for (i, node) in nodes.iter().enumerate() {
                    if !common::mentions(std::slice::from_ref(node), self.array) {
                        continue;
                    }
                    let fine = match node {
                        // (a store at the counter, the counter going up by one right after)
                        IRNode::Store { value, .. } => {
                            let index = self.lower.element_store(node, self.array).map(|(index, ..)| unchecked(index));
                            let Some(Expr::Variable(c)) = index else { return false };
                            let next_counts = matches!(nodes.get(i + 1), Some(IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } })
                                if name == c && matches!(&**left, Expr::Variable(v) if v == c) && CodeGen::constant(right) == Some(1));
                            if !next_counts || self.counter.as_ref() != Some(c) || !reads_fine(value, self.array, below) {
                                return false;
                            }
                            self.stores += 1;
                            true
                        }
                        IRNode::Loop { cond, body, step } => {
                            let Some(c) = self.counter.clone() else { return false };
                            let k = self.below(nodes, i, &c);
                            let mut inner: Vec<&str> = below.to_vec();
                            if let Some(k) = k {
                                inner.push(k);
                            }
                            cond.as_ref().is_none_or(|e| reads_fine(e, self.array, below)) && self.stmts(body, &inner) && self.stmts(step, &inner)
                        }
                        IRNode::If { cond, then_branch, else_branch } => {
                            reads_fine(cond, self.array, below) && self.stmts(then_branch, below) && self.stmts(else_branch.as_deref().unwrap_or_default(), below)
                        }
                        IRNode::Assign { value, .. } | IRNode::Eval(value) => reads_fine(value, self.array, below),
                        IRNode::Call { args, .. } => args.iter().all(|a| reads_fine(a, self.array, below)),
                        _ => false,
                    };
                    if !fine {
                        return false;
                    }
                }
                true
            }

            // (the counter of the first store to the array in `nodes`)
            fn first_counter(&self, nodes: &[IRNode]) -> Option<String> {
                for node in nodes {
                    match node {
                        IRNode::Store { .. } => {
                            if let Some((index, ..)) = self.lower.element_store(node, self.array) {
                                if let Expr::Variable(c) = unchecked(index) {
                                    return Some(c.clone());
                                }
                            }
                        }
                        IRNode::Loop { body, step, .. } => {
                            if let Some(c) = self.first_counter(body).or_else(|| self.first_counter(step)) {
                                return Some(c);
                            }
                        }
                        IRNode::If { then_branch, else_branch, .. } => {
                            if let Some(c) = self.first_counter(then_branch).or_else(|| self.first_counter(else_branch.as_deref().unwrap_or_default())) {
                                return Some(c);
                            }
                        }
                        _ => {}
                    }
                }
                None
            }
        }
        let rest = &nodes[at + 1..];
        // (the counter: the index of the first store, wherever that is)
        let mut walk = Walk { lower: self, array, counter: None, stores: 0 };
        walk.counter = walk.first_counter(rest);
        if !walk.stmts(rest, &[]) || walk.stores == 0 {
            return false;
        }
        let Some(c) = walk.counter else { return false };
        // (the counter: declared from 0 after the clearing, before anything names the array, in
        // a register, and changed only where it goes up after a store)
        let first_use = rest.iter().position(|n| common::mentions(std::slice::from_ref(n), array));
        let declared = rest.iter().position(|n| matches!(n, IRNode::VarDecl(locals) if locals.iter().any(|l| l.name == c && matches!(l.init, Some(Literal::Int(0))))));
        if !matches!((declared, first_use), (Some(d), Some(u)) if d < u) || !matches!(self.vars.get(&c), Some((Place::Reg(_), Ty::Int))) {
            return false;
        }
        fn assignments(nodes: &[IRNode], name: &str) -> usize {
            nodes
                .iter()
                .map(|n| match n {
                    IRNode::Assign { name: n, .. } if n == name => 1,
                    IRNode::Loop { body, step, .. } => assignments(body, name) + assignments(step, name),
                    IRNode::If { then_branch, else_branch, .. } => assignments(then_branch, name) + assignments(else_branch.as_deref().unwrap_or_default(), name),
                    _ => 0,
                })
                .sum()
        }
        assignments(rest, &c) == walk.stores
    }

    /// The element of `array` that statement `node` stores to: its index, the value, and the
    /// element's bytes.
    fn element_store<'n>(&self, node: &'n IRNode, array: &str) -> Option<(&'n Expr, &'n Expr, i64)> {
        let IRNode::Store { dst, value } = node else { return None };
        let address = match dst {
            Expr::Unary { op: Token::Star, expr } => &**expr,
            _ => dst,
        };
        let Expr::Binary { left: base, op: Token::Plus, right: index } = address else { return None };
        let start = match &**base {
            Expr::Cast { expr, ty: Type::Pointer(_) } => &**expr,
            other => other,
        };
        let whole = matches!(start, Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(v) if v == array));
        whole.then(|| (&**index, value, CodeGen::element_size(&self.cg.types.of(base))))
    }

    /// The bytes of `array` that loop `nodes[j]` writes, from its first element on, if that's all
    /// it does to it: it counts `i` from 0 up to a number by 1, and its body writes element `i`
    /// (each way through it, by an `if`'s branches, with only pointer checks before), reading
    /// nothing of the array.
    fn fills(&self, nodes: &[IRNode], j: usize, array: &str) -> Option<i64> {
        let Some(IRNode::Loop { cond: Some(Expr::Binary { left, op: Token::Less, right }), body, step }) = nodes.get(j) else { return None };
        let (Expr::Variable(i), Some(n)) = (&**left, CodeGen::constant(right)) else { return None };
        if self.starts(nodes, j).get(i) != Some(&0) || n <= 0 {
            return None;
        }
        let counts = matches!(&step[..], [IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } }]
            if name == i && matches!(&**left, Expr::Variable(v) if v == i) && CodeGen::constant(right) == Some(1));
        if !counts {
            return None;
        }
        // (each way through `nodes` ends in a store to element `i`: the element's bytes)
        fn writes(lower: &Lower, nodes: &[IRNode], array: &str, i: &str) -> Option<i64> {
            match nodes.split_last()? {
                (IRNode::If { cond, then_branch, else_branch: Some(else_branch) }, before) => {
                    let checked = before.iter().all(|c| matches!(c, IRNode::Eval(Expr::Call { name, .. }) if name == NONNULL));
                    if !checked || common::mentions(&[IRNode::Eval(cond.clone())], array) {
                        return None;
                    }
                    let (a, b) = (writes(lower, then_branch, array, i)?, writes(lower, else_branch, array, i)?);
                    (a == b).then_some(a)
                }
                (last, checks) => {
                    let checked = checks.iter().all(|c| matches!(c, IRNode::Eval(Expr::Call { name, .. }) if name == NONNULL));
                    let (index, value, size) = lower.element_store(last, array)?;
                    let at_i = match index {
                        Expr::Variable(v) => v == i,
                        Expr::Call { name, args } => name == INDEX && matches!(args.first(), Some(Expr::Variable(v)) if v == i),
                        _ => false,
                    };
                    (checked && at_i && !common::mentions(&[IRNode::Eval(value.clone())], array)).then_some(size)
                }
            }
        }
        let size = writes(self, body, array, i)?;
        n.checked_mul(size)
    }

    /// Statement `i` of `nodes` (a loop is made knowing what the statements before it set). For a
    /// loop, what it keeps variables in (see `kept_in_range`): that holds after it too, until
    /// they're assigned again (`slot = hash % TABLE` after the loop that works out `hash`).
    /// `(x, y)` if statement `i` of `nodes` is a loop that counts `x` up from `y` (`x = y` right
    /// before it, `x` given a number more at the end of each round and nowhere else in it, `y`
    /// given nothing in it): `x` is at least `y` in the loop and after it. (One at a time, and only
    /// while it's less than something: it never goes past the greatest int.)
    fn counted_from(&self, nodes: &[IRNode], i: usize) -> Option<(String, String)> {
        let IRNode::Loop { cond: Some(Expr::Binary { left, op: Token::Less, .. }), body, step } = &nodes[i] else { return None };
        let IRNode::Assign { name: x, value } = nodes.get(i.checked_sub(1)?)? else { return None };
        let Expr::Variable(y) = bare(value) else { return None };
        if !matches!(&**left, Expr::Variable(v) if v == x) || !self.int_register(x) || !self.int_register(y) || x == y {
            return None;
        }
        let (rest, last) = if step.is_empty() { (&body[..body.len().saturating_sub(1)], body.last()) } else { (&body[..], step.last()) };
        let steps = step.is_empty() || step.len() == 1;
        let Some(IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } }) = last else { return None };
        let up = name == x && matches!(&**left, Expr::Variable(v) if v == x) && CodeGen::constant(right) == Some(1);
        (steps && up && !assigns(rest, x) && !assigns(body, y) && !assigns(step, y)).then(|| (x.clone(), y.clone()))
    }

    /// Test `cond` without its first parts (of `&&`) that are known to hold where the code being
    /// made runs (see `at_least`); `None` if all of it is.
    fn unknown_part(&self, cond: &Expr) -> Option<Expr> {
        let known = |e: &Expr| at_least_fact(e).is_some_and(|fact| self.at_least.contains(&fact)) && !matches!(e, Expr::Binary { op: Token::Greater | Token::Less, .. });
        match cond {
            Expr::Binary { left, op: Token::AndAnd, right } if known(left) => self.unknown_part(right),
            Expr::Binary { left, op: Token::AndAnd, right } => match self.unknown_part(left) {
                None => self.unknown_part(right),
                Some(rest) if known(&rest) => self.unknown_part(right),
                Some(rest) => Some(Expr::Binary { left: Part::new(rest), op: Token::AndAnd, right: right.clone() }),
            },
            _ if known(cond) => None,
            _ => Some(cond.clone()),
        }
    }

    /// Whether `name` is an int variable in a register (only giving it a value changes it).
    fn int_register(&self, name: &str) -> bool {
        matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int)))
    }

    /// Whether `left op right` holds, if what's known of the two, each an int variable or a
    /// number, says so either way.
    fn decided(&self, left: &Expr, op: &Token, right: &Expr) -> Option<bool> {
        let plain = |e: &Expr| CodeGen::constant(e).is_some() || matches!(e, Expr::Variable(v) if self.int_register(v));
        if !is_comparison(op) || !plain(left) || !plain(right) || (CodeGen::constant(left).is_some() && CodeGen::constant(right).is_some()) {
            return None;
        }
        let ((a, b), (c, d)) = (self.interval(left)?, self.interval(right)?);
        match op {
            Token::Less if b < c => Some(true),
            Token::Less if a >= d => Some(false),
            Token::LessEqual if b <= c => Some(true),
            Token::LessEqual if a > d => Some(false),
            Token::Greater if a > d => Some(true),
            Token::Greater if b <= c => Some(false),
            Token::GreaterEqual if a >= d => Some(true),
            Token::GreaterEqual if b < c => Some(false),
            Token::EqualEqual if a == b && c == d && a == c => Some(true),
            Token::EqualEqual | Token::BangEqual if b < c || d < a => Some(*op == Token::BangEqual),
            Token::BangEqual if a == b && c == d && a == c => Some(false),
            _ => None,
        }
    }

    /// What condition `cond` says of int variables where it holds, each within what was known of
    /// it (`n <= 16 && ...`: n is 16 or less), for those `branch` doesn't assign.
    fn held(&self, cond: &Expr, branch: &[IRNode]) -> Vec<(String, (i64, i64))> {
        let mut parts = vec![cond];
        let mut found: Vec<(String, (i64, i64))> = Vec::new();
        while let Some(part) = parts.pop() {
            let Expr::Binary { left, op, right } = part else { continue };
            if *op == Token::AndAnd {
                parts.push(left);
                parts.push(right);
                continue;
            }
            let (name, op, c) = match (&**left, CodeGen::constant(right), CodeGen::constant(left), &**right) {
                (Expr::Variable(v), Some(c), _, _) => (v, op.clone(), c),
                (_, _, Some(c), Expr::Variable(v)) => (
                    v,
                    match op {
                        Token::Less => Token::Greater,
                        Token::LessEqual => Token::GreaterEqual,
                        Token::Greater => Token::Less,
                        Token::GreaterEqual => Token::LessEqual,
                        other => other.clone(),
                    },
                    c,
                ),
                _ => continue,
            };
            if !matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int))) || self.fixed.contains_key(name) || assigns(branch, name) {
                continue;
            }
            let (min, max) = (i64::from(i32::MIN), i64::from(i32::MAX));
            let (least, most) = match op {
                Token::Less => (min, c - 1),
                Token::LessEqual => (min, c),
                Token::Greater => (c + 1, max),
                Token::GreaterEqual => (c, max),
                Token::EqualEqual => (c, c),
                _ => continue,
            };
            let (known_least, known_most) = found.iter().find(|(n, _)| n == name).map(|(_, r)| *r).or_else(|| self.ranges.get(name).copied()).unwrap_or((min, max));
            let range = (least.max(known_least), most.min(known_most));
            if range.0 > range.1 {
                continue;
            }
            match found.iter_mut().find(|(n, _)| n == name) {
                Some((_, r)) => *r = range,
                None => found.push((name.clone(), range)),
            }
        }
        found
    }

    /// What statement `node` leaves known of an int variable, if it's an `if` with no `else` that
    /// leaves (returns, breaks or goes on with the loop's next round) when the variable compares
    /// so with a number: the opposite comparison holds after it (`if n < 2 { return 0; }`: n is
    /// 2 or more), within what was known of it.
    fn left_unless(&self, node: &IRNode) -> Option<(String, (i64, i64))> {
        let IRNode::If { cond, then_branch, else_branch: None } = node else { return None };
        if !matches!(then_branch.last(), Some(IRNode::Return(_) | IRNode::Break(_) | IRNode::Continue(_))) {
            return None;
        }
        let Expr::Binary { left, op, right } = cond else { return None };
        let (name, op, c) = match (&**left, CodeGen::constant(right), CodeGen::constant(left), &**right) {
            (Expr::Variable(v), Some(c), _, _) => (v, op.clone(), c),
            (_, _, Some(c), Expr::Variable(v)) => (
                v,
                match op {
                    Token::Less => Token::Greater,
                    Token::LessEqual => Token::GreaterEqual,
                    Token::Greater => Token::Less,
                    Token::GreaterEqual => Token::LessEqual,
                    other => other.clone(),
                },
                c,
            ),
            _ => return None,
        };
        if !matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int))) || self.fixed.contains_key(name) {
            return None;
        }
        let (min, max) = (i64::from(i32::MIN), i64::from(i32::MAX));
        // (what holds when the test fails)
        let (least, most) = match op {
            Token::Less => (c, max),
            Token::LessEqual => (c + 1, max),
            Token::Greater => (min, c),
            Token::GreaterEqual => (min, c - 1),
            _ => return None,
        };
        let (known_least, known_most) = self.ranges.get(name).copied().unwrap_or((min, max));
        let range = (least.max(known_least), most.min(known_most));
        (range.0 <= range.1).then(|| (name.clone(), range))
    }

    fn stmt_in(&mut self, nodes: &[IRNode], i: usize) -> Vec<(String, (i64, i64))> {
        let node = &nodes[i];
        let mut kept_after = Vec::new();
        // (a loop that only counts up to the 0 after text written in the code: its length)
        if let Some((n, length)) = self.text_length(nodes, i) {
            self.assign(&n, Op::I(length));
            return kept_after;
        }
        {
            if let IRNode::Loop { cond, body, step } = node {
                // (`while i < n { ...; i += 1; }`: the body's last statement is the loop's step)
                let (whole_body, whole_step) = (body, step);
                let (body, step) = match body.split_last() {
                    Some((last @ IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus | Token::Minus, right } }, rest))
                        if step.is_empty() && matches!(&**left, Expr::Variable(v) if v == name) && CodeGen::constant(right).is_some() =>
                    {
                        (rest, std::slice::from_ref(last))
                    }
                    _ => (&body[..], &step[..]),
                };
                let starts = self.starts(nodes, i);
                let start_ranges = self.start_ranges(nodes, i, &starts);
                self.counted = self.counters(&starts, &start_ranges, cond, body, step);
                let kept = self.kept_in_range(&start_ranges, body, step);
                kept_after.clone_from(&kept);
                self.counted.extend(kept);
                // (in the test `a && b`, `b` is worked out where `a` holds)
                (self.test_ranges, self.test_first) = match cond {
                    Some(Expr::Binary { op: Token::AndAnd, .. }) => {
                        let mut first = cond.as_ref().unwrap();
                        while let Expr::Binary { left, op: Token::AndAnd, .. } = first {
                            first = left;
                        }
                        (self.bounded(&start_ranges, &Some(first.clone()), body, step), without_places(&format!("{first:?}")))
                    }
                    _ => (Vec::new(), String::new()),
                };
                self.once = cond.is_none() || self.counted_loop(&starts, cond, body, step).is_some();
                // (neither for the shorter code: both make a loop's code several times as long)
                // (but a loop that runs once is its body, for the shorter code too: `for round in
                // 0..ROUNDS` with ROUNDS 1, its `round == ROUNDS - 1` a number)
                let (wide, small) = (self.f.wide.len(), self.f.small);
                self.unroll = self.unrolled(&starts, cond, body, step).filter(|(.., rounds, _)| (wide < BUDGET && !small) || *rounds == 1);
                // (done several elements at a time first, if that's worth it: if there are at
                // least two rounds' worth)
                // (with the calls whose code goes in their place written out: `put(a, k, v)` is
                // `a[k] = v; moves += 1`)
                // (a pass of bubble sort's: see `neighbour_pass`)
                if self.unroll.is_none()
                    && let Some(pass) = self.neighbour_pass(cond, body, step)
                {
                    self.once = false;
                    self.passed(pass);
                    return kept_after;
                }
                let written = if self.f.small { None } else { self.written_out(body, 0) };
                let planned: &[IRNode] = written.as_deref().unwrap_or(body);
                if let Some(plan) = self.vector_plan(cond, planned, step).filter(|plan| !self.f.small || self.whole_rounds(plan, &starts)) {
                    let lanes = if plan.float { 2 } else { vector_bytes(self.cg.cpu) / i64::from(plan.size) };
                    // (or, from where it starts, to a limit known to be that near: `if n <= 16 {
                    // for i in 0..n ... }`)
                    let near = starts.get(plan.counter).zip(self.interval(plan.limit)).is_some_and(|(first, (_, most))| most + i64::from(plan.inclusive) - first < 2 * lanes);
                    let few = near || self.counted.iter().any(|(name, (least, most))| name == plan.counter && most - least + 1 < 2 * lanes);
                    if !few {
                        self.unroll = None;
                        self.once = false;
                        self.vector_start = starts.get(plan.counter).copied();
                        self.vectorized(plan);
                        self.stmt(node);
                        return kept_after;
                    }
                }
                // (an int a loop works out from its counter as `i * k + rest`: moved with it)
                if self.unroll.is_none()
                    && !self.f.small
                    && let Some((before, reduced)) = self.reduced(cond, (whole_body, whole_step), (body, step), &start_ranges)
                {
                    for statement in &before {
                        self.stmt(statement);
                    }
                    self.stmt(&reduced);
                    return kept_after;
                }
            }
            self.stmt(node);
        }
        kept_after
    }

    /// What the statements right before statement `at` set variables to, as ranges: the numbers
    /// `starts` found, and the closest statement's value if its range is known (`row = top + 1`
    /// with `top` known to be 0 to 20).
    fn start_ranges(&self, nodes: &[IRNode], at: usize, starts: &HashMap<String, i64>) -> HashMap<String, (i64, i64)> {
        let mut ranges: HashMap<String, (i64, i64)> = starts.iter().map(|(name, c)| (name.clone(), (*c, *c))).collect();
        if let Some(IRNode::Assign { name, value }) = at.checked_sub(1).map(|i| &nodes[i])
            && !ranges.contains_key(name)
            && matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int)))
            && let Some(range) = self.interval(value)
        {
            ranges.insert(name.clone(), range);
        }
        ranges
    }

    /// What a loop leaves known of a variable it counts with: one in a register its test keeps
    /// below a number (`v < n` among the parts of `a && b && ...`), that the loop changes only
    /// by adding a number once in a round (a statement of the body or the step, not in a branch
    /// or loop of its own), and that starts in a known range, is from where it starts to one step
    /// past the last that passed the test, after the loop (by its test, a `break` or whatever
    /// ends it); and the same for one kept above a number that a number is taken from.
    fn after_loop(&self, starts: &HashMap<String, (i64, i64)>, cond: &Option<Expr>, body: &[IRNode], step: &[IRNode]) -> Vec<(String, (i64, i64))> {
        let Some(cond) = cond else { return Vec::new() };
        let mut tests = vec![cond];
        let mut found = Vec::new();
        while let Some(test) = tests.pop() {
            let Expr::Binary { left, op, right } = test else { continue };
            if *op == Token::AndAnd {
                tests.push(left);
                tests.push(right);
                continue;
            }
            let (Expr::Variable(name), Some(limit)) = (&**left, CodeGen::constant(right)) else { continue };
            let Some((first, last)) = starts.get(name).copied() else { continue };
            if !matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int))) || found.iter().any(|(n, _)| n == name) {
                continue;
            }
            // the one change: `v = v + k` (or `- k`) right in the body or the step
            let mut by = None;
            let mut others = false;
            for node in body.iter().chain(step) {
                match node {
                    IRNode::Assign { name: changed, value: Expr::Binary { left: from, op: direction @ (Token::Plus | Token::Minus), right: amount } }
                        if changed == name && matches!(&**from, Expr::Variable(v) if v == name) && by.is_none() =>
                    {
                        by = CodeGen::constant(amount).map(|c| if *direction == Token::Minus { -c } else { c });
                        others |= by.is_none();
                    }
                    other => others |= assigns(std::slice::from_ref(other), name),
                }
            }
            let (Some(by), false) = (by, others) else { continue };
            let range = match op {
                Token::Less | Token::LessEqual if by > 0 => {
                    let most = if *op == Token::Less { limit - 1 } else { limit };
                    (first, last.max(most) + by)
                }
                Token::Greater | Token::GreaterEqual if by < 0 => {
                    let least = if *op == Token::Greater { limit + 1 } else { limit };
                    (first.min(least) + by, last)
                }
                _ => continue,
            };
            if range.0 >= i64::from(i32::MIN) && range.1 <= i64::from(i32::MAX) {
                found.push((name.clone(), range));
            }
        }
        found
    }

    /// Strength reduction: in a loop whose counter `i` moves by a number in each round (its
    /// `step`, which is the `whole` loop's step or the body's last statement), an int it works
    /// out as `i * k + rest` (`k` and `rest` the same in every round: numbers, or variables in
    /// registers the loop doesn't assign) is kept in a variable of its own, set before the loop
    /// and moved by `k` times the counter's step right after the counter moves: an addition in
    /// each round instead of a multiplication. Ints wrap the same way either way: it's always
    /// the value that was worked out. With the counter's range known, so is the new variable's.
    /// The statements before the loop, and the loop.
    fn reduced(&mut self, cond: &Option<Expr>, whole: (&[IRNode], &[IRNode]), (body, step): (&[IRNode], &[IRNode]), starts: &HashMap<String, (i64, i64)>) -> Option<(Vec<IRNode>, IRNode)> {
        // the counters, each with what it moves by
        let mut counters: Vec<(String, i64)> = Vec::new();
        for node in step {
            if let IRNode::Assign { name, value: Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } } = node
                && matches!(&**left, Expr::Variable(v) if v == name)
                && let Some(c) = CodeGen::constant(right)
                && matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int)))
                && !assigns(body, name)
            {
                counters.push((name.clone(), if *op == Token::Plus { c } else { -c }));
            }
        }
        if counters.is_empty() {
            return None;
        }
        let mut changed = HashSet::default();
        assigned_names(whole.0, &mut changed);
        assigned_names(whole.1, &mut changed);
        // (made of numbers and of variables in registers the loop leaves as they are)
        fn same(e: &Expr, changed: &HashSet<String>, vars: &HashMap<String, (Place, Ty)>) -> bool {
            if let Expr::Variable(v) = e {
                return !changed.contains(v) && matches!(vars.get(v), Some((Place::Reg(_), _)));
            }
            harmless(e) && children(e).into_iter().all(|c| same(c, changed, vars))
        }
        // `i * k + rest`: the counter and `k`
        fn linear(lower: &Lower, e: &Expr, counters: &[(String, i64)], changed: &HashSet<String>) -> Option<(String, Expr)> {
            let same = |e: &Expr| same(e, changed, &lower.vars);
            match e {
                Expr::Binary { left, op: Token::Star, right } => {
                    let (i, k) = match (&**left, &**right) {
                        (Expr::Variable(i), k) | (k, Expr::Variable(i)) if counters.iter().any(|(c, _)| c == i) && same(k) => (i, k),
                        _ => return None,
                    };
                    (!matches!(CodeGen::constant(k), Some(-1..=1))).then(|| (i.clone(), k.clone()))
                }
                Expr::Binary { left, op: Token::Plus, right } if same(right) => linear(lower, left, counters, changed),
                Expr::Binary { left, op: Token::Plus, right } if same(left) => linear(lower, right, counters, changed),
                Expr::Binary { left, op: Token::Minus, right } if same(right) => linear(lower, left, counters, changed),
                _ => None,
            }
        }
        // the largest such values in the body and the test, each once (by how it's written)
        let mut found: Vec<(String, Expr, String, Expr)> = Vec::new();
        fn find(lower: &Lower, e: &Expr, counters: &[(String, i64)], changed: &HashSet<String>, found: &mut Vec<(String, Expr, String, Expr)>) {
            if lower.cg.types.of(e).resolved() == Ty::Int
                && let Some((i, k)) = linear(lower, e, counters, changed)
            {
                let key = format!("{e:?}");
                if !found.iter().any(|(seen, ..)| *seen == key) {
                    found.push((key, e.clone(), i, k));
                }
                return;
            }
            for c in children(e) {
                find(lower, c, counters, changed, found);
            }
        }
        top_exprs(body, &mut |e| find(self, e, &counters, &changed, &mut found));
        if let Some(cond) = cond {
            find(self, cond, &counters, &changed, &mut found);
        }
        found.truncate(3);
        if found.is_empty() {
            return None;
        }
        // a variable for each, set before the loop and moved with its counter
        let mut before = Vec::new();
        let mut moves: Vec<(String, IRNode)> = Vec::new();
        let mut names: Vec<(String, String)> = Vec::new();
        for (key, e, i, k) in &found {
            let name = format!("{}.reduced{}", i, self.f.wide.len());
            let v = self.variable(false);
            self.vars.insert(name.clone(), (Place::Reg(v), Ty::Int));
            before.push(IRNode::Assign { name: name.clone(), value: e.clone() });
            let by = counters.iter().find(|(c, _)| c == i).unwrap().1;
            let step_by = match CodeGen::constant(k) {
                Some(k) => Expr::Literal(Literal::Int(k.wrapping_mul(by))),
                None if by == 1 => k.clone(),
                None => Expr::Binary { left: Part::new(k.clone()), op: Token::Star, right: Part::new(Expr::Literal(Literal::Int(by))) },
            };
            moves.push((i.clone(), IRNode::Assign { name: name.clone(), value: Expr::Binary { left: Part::new(Expr::Variable(name.clone())), op: Token::Plus, right: Part::new(step_by) } }));
            // (in the body, where the counter is in its range, so is this)
            // (and in the loop's test, after its first part, where that part says what it does)
            for test in [false, true] {
                let ranges = if test { &self.test_ranges } else { &self.counted };
                if let Some((_, range)) = ranges.iter().find(|(c, _)| c == i).cloned() {
                    let before_range = self.ranges.insert(i.clone(), range);
                    let known = self.interval(e);
                    match before_range {
                        Some(r) => self.ranges.insert(i.clone(), r),
                        None => self.ranges.remove(i),
                    };
                    if let Some(known) = known {
                        if test { self.test_ranges.push((name.clone(), known)) } else { self.counted.push((name.clone(), known)) }
                    }
                }
            }
            names.push((key.clone(), name));
        }
        let replace = |e: &mut Expr| {
            fn walk(e: &mut Expr, names: &[(String, String)]) {
                let key = format!("{e:?}");
                if let Some((_, name)) = names.iter().find(|(k, _)| *k == key) {
                    *e = Expr::Variable(name.clone());
                    return;
                }
                for c in crate::frontend::optimize::children_mut(e) {
                    walk(c, names);
                }
            }
            walk(e, &names);
        };
        let mut replace = replace;
        // the counters' steps, each followed by its variables' (where it is: the loop's step, or
        // the body's last statement)
        let followed = |list: &[IRNode]| -> Vec<IRNode> {
            let mut out = Vec::new();
            for node in list {
                out.push(node.clone());
                if let IRNode::Assign { name, .. } = node {
                    out.extend(moves.iter().filter(|(i, _)| i == name).map(|(_, m)| m.clone()));
                }
            }
            out
        };
        let in_body = whole.0.len() != body.len();
        let mut new_body: Vec<IRNode> = body.to_vec();
        crate::frontend::cells::exprs_mut(&mut new_body, &mut replace);
        let new_step = if in_body {
            new_body.extend(followed(&whole.0[body.len()..]));
            whole.1.to_vec()
        } else {
            followed(whole.1)
        };
        let mut new_cond = cond.clone();
        if let Some(c) = &mut new_cond {
            replace(c);
        }
        // (a test `i < n` of a counter nothing else in the loop reads: `i * k + rest < n * k + rest`,
        // the same where neither side can go past the greatest int nor below the least (`k` a
        // number above 0), and then nothing reads the counter but its step, which goes; see `faint`)
        let step_only = |list: &[IRNode], i: &str| {
            list.iter().all(|node| match node {
                IRNode::Assign { name, value: Expr::Binary { left, right, .. } } if name == i => matches!(&**left, Expr::Variable(v) if v == i) && CodeGen::constant(right).is_some(),
                other => !common::mentions(std::slice::from_ref(other), i),
            })
        };
        if let Some(Expr::Binary { left, op: op @ (Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual), right }) = cond
            && let Expr::Variable(i) = &**left
            && let Some(by) = counters.iter().find(|(c, _)| c == i).map(|(_, by)| *by)
            && same(right, &changed, &self.vars)
            && step_only(&new_body, i)
            && step_only(&new_step, i)
            && let Some(&(first, last)) = starts.get(i)
            && let Some((least, most)) = self.interval(right)
            && let Some((name, e)) = found.iter().zip(&names).find_map(|((_, e, c, k), (_, name))| (c == i && CodeGen::constant(k).is_some_and(|k| k > 0)).then(|| (name.clone(), e.clone())))
        {
            // where the counter is when it's tested
            let tested = match op {
                Token::Less if by > 0 => Some((first, last.max(most - 1 + by))),
                Token::LessEqual if by > 0 => Some((first, last.max(most + by))),
                Token::Greater if by < 0 => Some((first.min(least + 1 + by), last)),
                Token::GreaterEqual if by < 0 => Some((first.min(least + by), last)),
                _ => None,
            };
            if let Some(tested) = tested {
                let kept = self.ranges.insert(i.clone(), tested);
                let fits = self.interval(&e).is_some();
                match kept {
                    Some(range) => self.ranges.insert(i.clone(), range),
                    None => self.ranges.remove(i),
                };
                let mut limit = e.clone();
                fn put_in(e: &mut Expr, i: &str, n: &Expr) {
                    if matches!(e, Expr::Variable(v) if v == i) {
                        *e = n.clone();
                        return;
                    }
                    for c in crate::frontend::optimize::children_mut(e) {
                        put_in(c, i, n);
                    }
                }
                put_in(&mut limit, i, right);
                if fits && self.interval(&limit).is_some() {
                    let limit = match CodeGen::constant(&limit) {
                        Some(c) => Expr::Literal(Literal::Int(c)),
                        None => {
                            let limit_name = format!("{i}.limit{}", self.f.wide.len());
                            let v = self.variable(false);
                            self.vars.insert(limit_name.clone(), (Place::Reg(v), Ty::Int));
                            before.push(IRNode::Assign { name: limit_name.clone(), value: limit });
                            Expr::Variable(limit_name)
                        }
                    };
                    new_cond = Some(Expr::Binary { left: Part::new(Expr::Variable(name)), op: op.clone(), right: Part::new(limit) });
                }
            }
        }
        Some((before, IRNode::Loop { cond: new_cond, body: new_body, step: new_step }))
    }

    /// The bound of a loop whose round makes a choice `if x < bound && a[j] < a[k] { v += k }`
    /// (a statement of the loop's own, `a[j] < a[k]` reading memory and done without a jump if
    /// it's let, see `jump_free`), if `bound` is a variable in a register the loop leaves alone:
    /// heap sort's `if child + 1 < end && a[child] < a[child + 1] { child += 1 }`.
    fn coin_flips(&self, node: &IRNode) -> Option<Expr> {
        let IRNode::Loop { body, step, .. } = node else { return None };
        body.iter().find_map(|n| {
            let IRNode::If { cond: Expr::Binary { left, op: Token::AndAnd, right }, then_branch, else_branch: None } = n else { return None };
            let Expr::Binary { op: Token::Less | Token::LessEqual, right: bound, .. } = bare(left) else { return None };
            let steady = match bare(bound) {
                Expr::Variable(b) => (self.fixed.contains_key(b) || matches!(self.vars.get(b), Some((Place::Reg(_), Ty::Int)))) && !assigns(body, b) && !assigns(step, b),
                bound => CodeGen::constant(bound).is_some(),
            };
            let Expr::Binary { left: x, right: y, .. } = bare(right) else { return None };
            // (64-bit numbers: compared by a call, whose code is an instruction or two)
            let read = |e: &Expr| match bare(e) {
                Expr::Unary { op: Token::Star, .. } => true,
                Expr::Call { name, args } => name == "__sf_wide_cmp" && args.iter().take(2).any(|a| wide_variable(a).is_none()),
                _ => false,
            };
            (self.jump_free(right, then_branch) && (read(x) || read(y)) && steady).then(|| (**bound).clone())
        })
    }

    /// In a loop down a heap, before the choice `a[c] < a[c + 1]` (`cond`): what it chooses from two
    /// rounds on, `a[4c + 3]` to `a[4c + 10]`, on its way to the cache. With a jump the processor
    /// guesses the way down and reads ahead by itself, half the time for nothing; without one it
    /// waits for each round's values before it knows where the next ones are.
    fn fetch_ahead(&mut self, cond: &Expr) {
        let Some(child) = self.heap_child.clone() else { return };
        let Expr::Binary { left, .. } = cond else { return };
        let place = match bare(left) {
            Expr::Unary { op: Token::Star, expr } => expr,
            Expr::Call { name, args } if name == "__sf_wide_cmp" => &args[0],
            _ => return,
        };
        // (the casts between pointers say nothing here)
        fn uncast(e: &Expr) -> &Expr {
            match bare(e) {
                Expr::Cast { expr, .. } => uncast(expr),
                e => e,
            }
        }
        let Expr::Binary { left: values, op: Token::Plus, .. } = uncast(place) else { return };
        if !self.is_ptr(values) || !matches!(uncast(values), Expr::Variable(_)) {
            return;
        }
        let size = CodeGen::element_size(&self.cg.types.of(values));
        if !matches!(size, 1 | 2 | 4 | 8) {
            return;
        }
        let (base, disp) = self.base(values);
        let index = self.index(&Expr::Variable(child));
        let addr = self.indexed((base, disp + 7 * size), index, 4 * size, false);
        self.emit(Ins::Prefetch { addr });
    }

    /// Whether `without_jump` makes `if cond { then_branch }` (it does without looking at the
    /// variables' flags: an int variable in a register set to 0 or moved by a number, `cond` a
    /// comparison).
    fn jump_free(&self, cond: &Expr, then_branch: &[IRNode]) -> bool {
        let Expr::Binary { op, .. } = cond else { return false };
        let mut then = then_branch.iter().filter(|n| !marker(n));
        let (Some(IRNode::Assign { name, value }), None) = (then.next(), then.next()) else { return false };
        is_comparison(op)
            && matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int)))
            && match value {
                Expr::Literal(Literal::Int(0)) => true,
                Expr::Binary { left, op: Token::Plus | Token::Minus, right } => matches!(&**left, Expr::Variable(v) if v == name) && CodeGen::constant(right).is_some_and(fits),
                _ => false,
            }
    }

    /// `if (a < b) x = 0` and `if (a < b) x += k` (or `x -= k`), for an int variable `x` in a
    /// register: done without a jump, the comparison's 0 or 1 used as a number, which is faster
    /// where the processor can't tell which way the jump would go (a test of what's in an
    /// array, say). Whether it was done.
    fn without_jump(&mut self, cond: &Expr, then_branch: &[IRNode]) -> bool {
        let Expr::Binary { op, .. } = cond else { return false };
        // (the marks of where statements are say nothing here)
        let mut then = then_branch.iter().filter(|n| !matches!(n, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_))));
        let (Some(IRNode::Assign { name, value }), None) = (then.next(), then.next()) else { return false };
        if !is_comparison(op) || !matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int))) {
            return false;
        }
        let x = Expr::Variable(name.clone());
        // (a variable that only holds 0 or 1 set to 0: `x & !holds`, the comparison turned round)
        if self.flags.contains(name)
            && matches!(value, Expr::Literal(Literal::Int(0)))
            && let Expr::Binary { left, op, right } = cond
            && let Some(turned) = turned_round(op)
            && !self.is_float(left)
            && !self.is_float(right)
        {
            let fails = Expr::Binary { left: left.clone(), op: turned, right: right.clone() };
            let fails = self.expr(&fails);
            let fails = self.reg(fails, false);
            let old = self.expr(&x);
            let old = self.reg(old, false);
            let new = self.v(false);
            self.emit(Ins::Bin { op: BinOp::And, wide: false, dst: new, a: old, b: Op::R(fails) });
            self.assign(name, Op::R(new));
            return true;
        }
        // (a variable that only holds 0 or 1 set to 1: `x | holds`)
        if self.flags.contains(name) && matches!(value, Expr::Literal(Literal::Int(1))) {
            let holds = self.expr(cond);
            let holds = self.reg(holds, false);
            let old = self.expr(&x);
            let old = self.reg(old, false);
            let new = self.v(false);
            self.emit(Ins::Bin { op: BinOp::Or, wide: false, dst: new, a: old, b: Op::R(holds) });
            self.assign(name, Op::R(new));
            return true;
        }
        let add = match value {
            Expr::Literal(Literal::Int(0)) => None,
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } if matches!(&**left, Expr::Variable(v) if v == name) => match CodeGen::constant(right) {
                Some(k) if fits(k) => Some(if *op == Token::Plus { k } else { -k }),
                _ => return false,
            },
            _ => return false,
        };
        let holds = self.expr(cond);
        let holds = self.reg(holds, false);
        let old = self.expr(&x);
        let old = self.reg(old, false);
        let new = self.v(false);
        match add {
            // x & (holds - 1): x & 0 if it holds, x & -1 if not
            None => {
                let mask = self.v(false);
                self.emit(Ins::Bin { op: BinOp::Sub, wide: false, dst: mask, a: holds, b: Op::I(1) });
                self.emit(Ins::Bin { op: BinOp::And, wide: false, dst: new, a: old, b: Op::R(mask) });
            }
            Some(1) => self.emit(Ins::Bin { op: BinOp::Add, wide: false, dst: new, a: old, b: Op::R(holds) }),
            Some(-1) => self.emit(Ins::Bin { op: BinOp::Sub, wide: false, dst: new, a: old, b: Op::R(holds) }),
            // x + (-holds & k)
            Some(k) => {
                let (all, part) = (self.v(false), self.v(false));
                self.emit(Ins::Un { neg: true, dst: all, a: holds });
                self.emit(Ins::Bin { op: BinOp::And, wide: false, dst: part, a: all, b: Op::I(k) });
                self.emit(Ins::Bin { op: BinOp::Add, wide: false, dst: new, a: old, b: Op::R(part) });
            }
        }
        self.assign(name, Op::R(new));
        true
    }

    /// `if a[i] { total += x }` in a loop, for a variable `total` (an int or a 64-bit number) in a
    /// register and an `x` in one too (or a number): what the test reads is data, which the
    /// processor can't tell beforehand, so `x` or 0 is added, chosen by a `cmov`. Whether it was
    /// done. (A few bytes more than a jump: for the shorter code too, but not in a function seldom called.)
    fn add_if(&mut self, cond: &Expr, then_branch: &[IRNode]) -> bool {
        if self.depth == 0 || self.f.small && self.cg.opt != Opt::Os {
            return false;
        }
        let read = |e: &Expr| matches!(e, Expr::Unary { op: Token::Star, .. });
        // (what's compared: one side read from memory, the other that too or a number or variable)
        let (left, op, right) = match cond {
            Expr::Binary { left, op, right } if is_comparison(op) => {
                let simple = |e: &Expr| read(e) || matches!(e, Expr::Variable(_)) || CodeGen::constant(e).is_some();
                if !(read(left) && simple(right) || read(right) && simple(left)) {
                    return false;
                }
                (&**left, op.clone(), Some(&**right))
            }
            e if read(e) => (e, Token::BangEqual, None),
            _ => return false,
        };
        if [Some(left), right].into_iter().flatten().any(|e| !small_int(&self.cg.types.of(e).resolved())) {
            return false;
        }
        let mut then = then_branch.iter().filter(|n| !marker(n));
        let (Some(only), None) = (then.next(), then.next()) else { return false };
        let in_register = |this: &Self, v: &String| matches!(this.vars.get(v), Some((Place::Reg(_), Ty::Int)));
        // (the variable added to, and what's added)
        let (total, added, wide) = match only {
            IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } } if in_register(self, name) && matches!(&**left, Expr::Variable(v) if v == name) => {
                let Expr::Variable(x) = &**right else { return false };
                if !in_register(self, x) || x == name {
                    return false;
                }
                (None, &**right, Some(name))
            }
            IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) => {
                let (to, sum) = match name.as_str() {
                    COPY => match uncast(&args[1]) {
                        Expr::Call { name, args: sum } if name == "__sf_wide_add" && sum.len() == 3 && scratch(&sum[2]) => (&args[0], sum),
                        _ => return false,
                    },
                    "__sf_wide_add" if args.len() == 3 => (&args[2], args),
                    _ => return false,
                };
                let Some(home) = wide_variable(to) else { return false };
                let other = match (wide_variable(&sum[0]) == Some(home), wide_variable(&sum[1]) == Some(home)) {
                    (true, false) => &sum[1],
                    (false, true) => &sum[0],
                    _ => return false,
                };
                let simple = match uncast(other) {
                    Expr::Call { name, args } if name == "__sf_wide_from_int" => matches!(&args[1], Expr::Variable(v) if in_register(self, v)),
                    Expr::Call { name, args } if name == "__sf_wide_set" => CodeGen::constant(&args[1]).is_some() && CodeGen::constant(&args[2]).is_some(),
                    inner => wide_variable(inner).is_some() && self.wide_home(inner).is_some(),
                };
                if !simple || self.wide_home(to).is_none() {
                    return false;
                }
                (Some(to), other, None)
            }
            _ => return false,
        };
        let l = self.expr(left);
        let l = self.reg(l, false);
        let r = match right {
            Some(right) => self.expr(right),
            None => Op::I(0),
        };
        let long = total.is_some();
        let x = if long { self.wide_value(added) } else { self.expr(added) };
        let x = self.reg(x, long);
        let none = self.reg(Op::I(0), long);
        let part = self.v(long);
        self.emit(Ins::Cmov { cc: Cc::of(&op), wide: false, cmp: Cmp::Regs(l, r), dst: part, yes: x, no: none, long });
        let sum = self.v(long);
        match (total, wide) {
            (Some(to), _) => {
                let old = self.wide_home(to).expect("a 64-bit variable in a register");
                self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: sum, a: old, b: Op::R(part) });
                self.wide_store(to, Op::R(sum));
            }
            (None, Some(name)) => {
                let old = self.read(name);
                let old = self.reg(old, false);
                self.emit(Ins::Bin { op: BinOp::Add, wide: false, dst: sum, a: old, b: Op::R(part) });
                self.assign(name, Op::R(sum));
            }
            _ => unreachable!("one or the other"),
        }
        true
    }

    /// `if a < b { *p = a; i += 1 } else { *p = b; j += 1 }` (a merge: which of two values goes
    /// next is as good as random) without a jump the processor would guess wrong half the time:
    /// the comparison once, the value stored chosen by a `cmov`, and each variable moved by what
    /// the comparison says (0 or 1, times its step). Each way stores to the same place, if it stores
    /// at all, a value that's one of the two compared (already read: nothing new is read) or a
    /// variable or number; the rest adds numbers to variables in registers, and nothing reads a
    /// variable changed before it. Not for the shorter code.
    fn select(&mut self, cond: &Expr, then_branch: &[IRNode], else_branch: &[IRNode]) -> bool {
        if self.f.small {
            return false;
        }
        let Expr::Binary { left, op, right } = cond else { return false };
        let (lt, rt) = (self.cg.types.of(left).resolved(), self.cg.types.of(right).resolved());
        // (the compared values are worked out once, in their order, as they would be)
        if !is_comparison(op) || lt.is_float() || rt.is_float() {
            return false;
        }
        // (each compared value read from memory: what's compared is data, not a count)
        if !matches!(**left, Expr::Unary { op: Token::Star, .. }) || !matches!(**right, Expr::Unary { op: Token::Star, .. }) {
            return false;
        }
        let marks = |n: &&IRNode| !matches!(n, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_)));
        let ways: [Vec<&IRNode>; 2] = [then_branch.iter().filter(marks).collect(), else_branch.iter().filter(marks).collect()];
        let key = |e: &Expr| without_places(&format!("{e:?}"));
        let mut stored: Option<String> = None;
        let mut moved: Vec<(String, [i64; 2])> = Vec::new();
        let mut values: [Option<&Expr>; 2] = [None, None];
        let mut store_at: Option<&Expr> = None;
        for (w, way) in ways.iter().enumerate() {
            let mut changed: Vec<&str> = Vec::new();
            for node in way {
                let reads_changed = |e: &Expr| changed.iter().any(|c| common::mentions(&[IRNode::Eval(e.clone())], c));
                match node {
                    IRNode::Store { dst, value } if values[w].is_none() => {
                        let address = match dst {
                            Expr::Unary { op: Token::Star, expr } => &**expr,
                            _ => dst,
                        };
                        let fine = key(value) == key(left) || key(value) == key(right) || CodeGen::constant(value).is_some() || matches!(value, Expr::Variable(v) if matches!(self.vars.get(v), Some((Place::Reg(_), _))));
                        if !fine || reads_changed(address) || reads_changed(value) || !harmless(address) || stored.as_ref().is_some_and(|s| *s != key(address)) {
                            return false;
                        }
                        if stored.is_none() {
                            stored = Some(key(address));
                            store_at = Some(address);
                        }
                        values[w] = Some(value);
                    }
                    IRNode::Assign { name, value: Expr::Binary { left: from, op: op @ (Token::Plus | Token::Minus), right: by } }
                        if matches!(&**from, Expr::Variable(v) if v == name)
                            && matches!(self.vars.get(name), Some((Place::Reg(_), ty)) if *ty == Ty::Int || ty.is_ptr())
                            && !changed.contains(&name.as_str()) =>
                    {
                        let Some(k) = CodeGen::constant(by) else { return false };
                        let k = if *op == Token::Minus { -k } else { k };
                        let k = match self.vars.get(name) {
                            Some((_, ty)) if ty.is_ptr() => k * CodeGen::element_size(&self.cg.types.of(&Expr::Variable(name.clone()))),
                            _ => k,
                        };
                        match moved.iter_mut().find(|(n, _)| n == name) {
                            Some((_, by)) => by[w] = k,
                            None => {
                                let mut by = [0, 0];
                                by[w] = k;
                                moved.push((name.clone(), by));
                            }
                        }
                        changed.push(name);
                    }
                    _ => return false,
                }
            }
        }
        // (both ways store, or neither; something to do either way)
        if values[0].is_some() != values[1].is_some() || (values[0].is_none() && moved.is_empty()) {
            return false;
        }
        if moved.iter().any(|(_, by)| by.iter().any(|b| !fits(*b))) {
            return false;
        }
        // (no store's address nor value reads what's moved: all are worked out first)
        if let Some(address) = store_at
            && moved.iter().any(|(name, _)| common::mentions(&[IRNode::Eval(address.clone())], name))
        {
            return false;
        }
        // (nor are the values compared read through what's moved, as a merge's are: each round's
        // reads would wait on the last round's choice, a load, a comparison and a `cmov` each
        // time, where a jump the processor guesses right goes on at once)
        if moved.iter().any(|(name, _)| common::mentions(&[IRNode::Eval((**left).clone()), IRNode::Eval((**right).clone())], name)) {
            return false;
        }
        let wide = lt.is_ptr() || rt.is_ptr();
        let l = self.expr(left);
        let r = self.expr(right);
        let (l, r) = if wide { (self.wide(l), self.wide(r)) } else { (l, r) };
        let a = self.reg(l, wide);
        let b = match r {
            Op::I(c) => Op::I(c),
            Op::R(v) => Op::R(v),
        };
        let cc = Cc::of(op);
        if let (Some(address), [Some(yes), Some(no)]) = (store_at, values) {
            let pick = |this: &mut Self, value: &Expr| -> Op {
                if key(value) == key(left) {
                    Op::R(a)
                } else if key(value) == key(right) {
                    r
                } else {
                    this.expr(value)
                }
            };
            let (addr, ty) = self.place(address);
            let long = ty.is_ptr();
            let yes = pick(self, yes);
            let no = pick(self, no);
            let yes = self.reg(yes, long);
            let no = self.reg(no, long);
            let value = self.v(long);
            self.emit(Ins::Cmov { cc, wide, cmp: Cmp::Regs(a, b), dst: value, yes, no, long });
            self.store(addr, Op::R(value), size_of(&ty));
        }
        // each variable: moved one way or the other, by a `cmov` of the two (each worked out
        // beside the comparison, not after it: the next round's reads wait on the choice only)
        for (name, [then_by, else_by]) in moved {
            let long = matches!(self.vars.get(&name), Some((_, ty)) if ty.is_ptr());
            let old = self.read(&name);
            let old = self.reg(old, long);
            let moved_by = |this: &mut Self, by: i64| {
                if by == 0 {
                    return old;
                }
                let to = this.v(long);
                this.emit(Ins::Lea { dst: to, addr: Addr { base: Base::Reg(old), index: None, disp: by } });
                to
            };
            let yes = moved_by(self, then_by);
            let no = moved_by(self, else_by);
            let new = self.v(long);
            self.emit(Ins::Cmov { cc, wide, cmp: Cmp::Regs(a, b), dst: new, yes, no, long });
            self.assign(&name, Op::R(new));
        }
        true
    }

    fn stmt(&mut self, stmt: &IRNode) {
        match stmt {
            IRNode::Function { .. } => {}
            IRNode::If { cond, then_branch, else_branch: Some(else_branch) } if self.select(cond, then_branch, else_branch) => {}
            IRNode::If { cond, then_branch, else_branch: None } if self.without_jump(cond, then_branch) => {}
            IRNode::If { cond, then_branch, else_branch: None } if self.add_if(cond, then_branch) => {}
            // (`if a && b < c { x += 1 }` in the version of a loop whose choices go either way as
            // by chance, see `coin_flips`: `a` tested with a jump, `b < c` without one, see
            // `without_jump`)
            IRNode::If { cond: Expr::Binary { left, op: Token::AndAnd, right }, then_branch, else_branch: None } if self.free_choices && self.jump_free(right, then_branch) => {
                self.fetch_ahead(right);
                let inner = IRNode::If { cond: (**right).clone(), then_branch: then_branch.clone(), else_branch: None };
                self.stmt(&IRNode::If { cond: (**left).clone(), then_branch: vec![inner], else_branch: None });
            }
            IRNode::If { cond, then_branch, else_branch } => {
                let (then, end) = (self.block(), self.block());
                let otherwise = if else_branch.is_some() { self.block() } else { end };
                self.branch(cond, then, otherwise);
                self.start(then);
                // (in the branch, what the condition says of an int variable the branch leaves as
                // it is: `if n <= 16 && ... { for i in 0..n ... }`)
                let held = self.held(cond, then_branch);
                let before: Vec<(String, Option<(i64, i64)>)> = held.into_iter().map(|(name, range)| (name.clone(), self.ranges.insert(name, range))).collect();
                self.stmts(then_branch);
                for (name, range) in before.into_iter().rev() {
                    match range {
                        Some(range) => self.ranges.insert(name, range),
                        None => self.ranges.remove(&name),
                    };
                }
                if let Some(else_branch) = else_branch {
                    self.jump(end);
                    self.start(otherwise);
                    self.stmts(else_branch);
                }
                self.start(end);
            }
            IRNode::Loop { body, .. } if self.unroll.is_some() => {
                let Some((counter, first, by, rounds, statements)) = self.unroll.take() else { unreachable!() };
                // (no test is made: what its first part says goes nowhere)
                self.test_ranges.clear();
                self.test_first.clear();
                // once for each round, the counter a number in each (and in its register, for
                // what reads that)
                self.counted.clear();
                self.once = false;
                let exit = self.block();
                self.written_out += 1;
                self.rooted |= rounds > 1 && self.roots(&body[..statements], 0);
                for round in 0..rounds {
                    let value = first + by * round;
                    let next = self.block();
                    self.assign(&counter, Op::I(value));
                    self.fixed.insert(counter.clone(), value);
                    self.loops.push((next, exit));
                    self.stmts(&body[..statements]);
                    self.loops.pop();
                    self.fixed.remove(&counter);
                    self.start(next);
                }
                self.written_out -= 1;
                self.assign(&counter, Op::I(first + by * rounds));
                self.start(exit);
            }
            // (a loop that only counts: none, the counter given the limit if it's below; see `idle`)
            IRNode::Loop { cond: Some(cond), body, step } if self.idle(cond, body, step) => {
                let Expr::Binary { left, right, .. } = cond else { unreachable!() };
                let Expr::Variable(counter) = &**left else { unreachable!() };
                self.test_ranges.clear();
                self.test_first.clear();
                self.counted.clear();
                self.once = false;
                let past = IRNode::Assign { name: counter.clone(), value: (**right).clone() };
                self.stmt(&IRNode::If { cond: cond.clone(), then_branch: vec![past], else_branch: None });
            }
            IRNode::Loop { cond: Some(cond), body, step } if step.is_empty() && !self.f.small && self.halving(cond, body).is_some() => {
                let Some(halving) = self.halving(cond, body) else { unreachable!() };
                self.halving_loop(cond, halving);
            }
            IRNode::Loop { cond, body, step } => {
                // the condition is tested after the step: a round takes one jump
                let exit = self.block();
                self.depth += 1;
                let (top, next, test) = (self.block(), self.block(), self.block());
                // (a counting loop's counter stays in its range while the body runs)
                let counted = std::mem::take(&mut self.counted);
                // (a loop that runs at least once starts with its body)
                let once = std::mem::take(&mut self.once);
                // (a counter that may be negative, which its range says never goes past the
                // greatest int nor below the least: kept as 64 bits too, moved with it, for the
                // indexes it's in, which then aren't sign-extended in each round; see `index`)
                let mut shadows: Vec<(String, V, i64)> = Vec::new();
                let small = self.f.small;
                for (name, (least, most)) in counted.iter().filter(|_| !small) {
                    if *least >= 0 || !matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int))) || assigns(body, name) {
                        continue;
                    }
                    let mut by = None;
                    let mut changes = 0;
                    for node in step {
                        if let IRNode::Assign { name: stepped, value: Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } } = node
                            && stepped == name
                            && matches!(&**left, Expr::Variable(v) if v == name)
                        {
                            by = CodeGen::constant(right).map(|c| if *op == Token::Minus { -c } else { c });
                        }
                        changes += usize::from(assigns(std::slice::from_ref(node), name));
                    }
                    let Some(by) = by.filter(|by| changes == 1 && ((*by > 0 && most + by <= i64::from(i32::MAX)) || (*by < 0 && least + by >= i64::from(i32::MIN)))) else { continue };
                    let Op::R(counter) = self.read(name) else { continue };
                    let wide = self.v(true);
                    self.emit(Ins::Ext { dst: wide, src: counter });
                    shadows.push((name.clone(), wide, by));
                }
                let outer: Vec<Option<V>> = shadows.iter().map(|(name, wide, _)| self.shadows.insert(name.clone(), *wide)).collect();
                // (and a test `i < n` of such a counter, `n` the same in every round: of the 64
                // bits, with `n` as 64 bits once; nothing else may need the counter then)
                let mut wide_test = None;
                if let Some(Expr::Binary { left, op, right }) = cond
                    && let Expr::Variable(counter) = &**left
                    && let Some(&(_, wide, _)) = shadows.iter().find(|(name, ..)| name == counter)
                    && let Some(cc) = match op {
                        Token::Less => Some(Cc::L),
                        Token::LessEqual => Some(Cc::Le),
                        Token::Greater => Some(Cc::G),
                        Token::GreaterEqual => Some(Cc::Ge),
                        _ => None,
                    }
                {
                    let limit = match (CodeGen::constant(right), &**right) {
                        (Some(c), _) => Some(Op::I(c)),
                        (None, Expr::Variable(n)) if !assigns(body, n) && !assigns(step, n) && matches!(self.vars.get(n), Some((Place::Reg(_), Ty::Int))) => match self.read(n) {
                            Op::R(r) => {
                                let limit = self.v(true);
                                self.emit(Ins::Ext { dst: limit, src: r });
                                Some(Op::R(limit))
                            }
                            other => Some(other),
                        },
                        _ => None,
                    };
                    wide_test = limit.map(|limit| (cc, wide, limit));
                }
                // (a loop tested first is tested once before it, then after each round: a round
                // takes one jump, and the loop entered runs at least once, so what it works out the
                // same in every round can go before it, checks included; not for the shorter code,
                // nor for a long test, written twice)
                // (the test as made before the loop: without its first parts that are known to hold
                // there, `j >= gap` in `while j >= gap && ...` after `j = i`, see `at_least`)
                let entry = cond.as_ref().map(|c| self.unknown_part(c));
                let rotated = match &entry {
                    Some(Some(cond)) if !once && !self.f.small => {
                        let mut parts = 0;
                        top_exprs(&[IRNode::Eval(cond.clone())], &mut |e| parts += size(&[IRNode::Eval(e.clone())], &|_, _| false));
                        parts <= 12
                    }
                    Some(None) => !once && !self.f.small,
                    _ => false,
                };
                let test_ranges = (std::mem::take(&mut self.test_ranges), std::mem::take(&mut self.test_first));
                if rotated {
                    (self.test_ranges, self.test_first) = test_ranges.clone();
                    match wide_test {
                        Some((cc, wide, limit)) => self.compare_branch(cc, true, Op::R(wide), limit, top, exit),
                        None => match entry.flatten() {
                            Some(test) => self.branch(&test, top, exit),
                            None => self.jump(top),
                        },
                    }
                } else {
                    self.jump(if cond.is_some() && !once { test } else { top });
                }
                // (`j > 0 && rest`, `j` counted down, for a loop entered at its test: a test of
                // `j` for the way in and one after a round, where it's 0 or more (`counted_down`),
                // each going on to the rest of the test, which comes before the body as it did)
                let split = match cond {
                    Some(cond) if !rotated && !once && wide_test.is_none() && !self.f.small => counted_down(cond, body, step)
                        .filter(|j| matches!(self.vars.get(j), Some((Place::Reg(_), Ty::Int))) && !self.fixed.contains_key(j))
                        .filter(|j| self.ranges.get(j).is_none_or(|(_, most)| *most >= 0))
                        .map(|j| {
                            let (first, rest) = first_and_rest(cond);
                            (j, first, rest, self.block())
                        }),
                    _ => None,
                };
                // (a loop tested first runs its test at least once: that's where it starts)
                self.f.heads.push(match &split {
                    Some((.., shared)) => *shared,
                    None if cond.is_some() && !once && !rotated => test,
                    None => top,
                });
                self.start(top);
                self.loops.push((next, exit));
                for (name, range) in &counted {
                    self.ranges.insert(name.clone(), *range);
                }
                let outer_counters = std::mem::replace(&mut self.innermost, counted.iter().map(|(name, _)| name.clone()).collect());
                // (the body runs where the test held: `x >= y` in `while x >= y && ...` holds in it
                // until one of them is given a value, see `stmts`; what holds before the loop holds
                // in it of what it gives no value)
                let counting = self.counting.take();
                self.at_least.retain(|(x, y)| !assigns(body, x) && !assigns(body, y) && !assigns(step, x) && !assigns(step, y));
                self.at_least.extend(counting);
                let outer_facts = self.at_least.clone();
                if let Some(cond) = cond {
                    let mut parts = vec![cond];
                    while let Some(Expr::Binary { left, op: Token::AndAnd, right }) = parts.last().copied() {
                        parts.pop();
                        parts.push(right);
                        parts.push(left);
                    }
                    for part in parts {
                        if let Some(fact) = at_least_fact(part).filter(|(x, y)| self.int_register(x) && self.int_register(y)) {
                            self.at_least.push(fact);
                        }
                    }
                }
                self.stmts(body);
                self.at_least = outer_facts;
                self.innermost = outer_counters;
                for (name, _) in &counted {
                    self.ranges.remove(name);
                }
                self.start(next);
                // (in the step the counter moves before its 64 bits do)
                for (name, _, _) in &shadows {
                    self.shadows.remove(name);
                }
                self.stmts(step);
                for (name, wide, by) in &shadows {
                    self.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: *wide, a: *wide, b: Op::I(*by) });
                    self.shadows.insert(name.clone(), *wide);
                }
                self.loops.pop();
                match cond {
                    Some(_) if split.is_some() => {
                        let Some((j, first, rest, shared)) = split else { unreachable!() };
                        // after a round, `j > 0` is `j != 0`, which the flags of `dec` say (see
                        // `branch`)
                        let had = self.ranges.get(&j).copied();
                        self.ranges.insert(j.clone(), had.map_or((0, i64::from(i32::MAX)), |(least, most)| (least.max(0), most)));
                        self.branch(&first, shared, exit);
                        match had {
                            Some(range) => self.ranges.insert(j.clone(), range),
                            None => self.ranges.remove(&j),
                        };
                        // the way in
                        self.start(test);
                        self.branch(&first, shared, exit);
                        // the rest, knowing what the first part says (as `branch` would)
                        self.start(shared);
                        let (ranges, first_text) = test_ranges;
                        let mut before: Vec<(String, Option<(i64, i64)>)> = Vec::new();
                        if without_places(&format!("{first:?}")) == first_text {
                            for (name, range) in &ranges {
                                let known = self.ranges.get(name).map_or(*range, |r| (r.0.max(range.0), r.1.min(range.1)));
                                before.push((name.clone(), self.ranges.insert(name.clone(), known)));
                            }
                        }
                        match rest {
                            Some(rest) => self.branch(&rest, top, exit),
                            None => self.jump(top),
                        }
                        for (name, range) in before.into_iter().rev() {
                            match range {
                                Some(range) => self.ranges.insert(name, range),
                                None => self.ranges.remove(&name),
                            };
                        }
                    }
                    Some(cond) => {
                        self.start(test);
                        (self.test_ranges, self.test_first) = test_ranges;
                        // (a loop tested before it, or that runs at least once: after a round, a
                        // `j` it counts down is 0 or more, as above)
                        let down = counted_down(cond, body, step)
                            .filter(|j| (rotated || once) && matches!(self.vars.get(j), Some((Place::Reg(_), Ty::Int))) && !self.fixed.contains_key(j))
                            .filter(|j| self.ranges.get(j).is_none_or(|(_, most)| *most >= 0));
                        let had = down.as_ref().map(|j| {
                            let had = self.ranges.get(j).copied();
                            self.ranges.insert(j.clone(), had.map_or((0, i64::from(i32::MAX)), |(least, most)| (least.max(0), most)));
                            had
                        });
                        match wide_test {
                            Some((cc, wide, limit)) => self.compare_branch(cc, true, Op::R(wide), limit, top, exit),
                            None => self.branch(cond, top, exit),
                        }
                        if let (Some(j), Some(had)) = (down, had) {
                            match had {
                                Some(range) => self.ranges.insert(j, range),
                                None => self.ranges.remove(&j),
                            };
                        }
                    }
                    None => self.jump(top),
                }
                for ((name, _, _), outer) in shadows.iter().zip(outer) {
                    match outer {
                        Some(wide) => self.shadows.insert(name.clone(), wide),
                        None => self.shadows.remove(name),
                    };
                }
                self.depth -= 1;
                self.start(exit);
            }
            IRNode::Break(depth) => {
                let exit = self.loops[self.loops.len() - 1 - depth].1;
                self.jump(exit);
            }
            IRNode::Continue(depth) => {
                let next = self.loops[self.loops.len() - 1 - depth].0;
                self.jump(next);
            }
            // locals get their first value every time the `let` runs (a struct's bytes are set by
            // the code `lower` makes, and a variable assigned right away isn't set to 0 first)
            IRNode::VarDecl(locals) => {
                let declared: Vec<&crate::frontend::Local> = locals.iter().filter(|l| !matches!(l.ty, Type::Array(..)) && !self.at_once.contains(&l.name)).collect();
                for local in declared {
                    // (a float: its number, or 0)
                    if self.vars.get(&local.name).is_some_and(|(_, ty)| ty.is_float()) {
                        let x = match &local.init {
                            Some(Literal::Float(x)) => *x,
                            Some(Literal::Int(i)) => *i as f64,
                            _ => 0.0,
                        };
                        let value = self.fconst(x);
                        self.fassign(&local.name, value);
                        continue;
                    }
                    let value = match &local.init {
                        Some(Literal::Int(i)) => Op::I(CodeGen::int(*i)),
                        Some(Literal::Char(c)) => Op::I(i64::from(*c)),
                        Some(Literal::String(s)) => self.expr(&Expr::Literal(Literal::String(s.clone()))),
                        Some(Literal::Float(_)) => unreachable!("floats aren't made this way"),
                        None => Op::I(0),
                    };
                    self.assign(&local.name, value);
                }
            }
            IRNode::Assign { name, value } if self.vars.get(name).is_some_and(|(_, ty)| ty.is_float()) => {
                let value = self.fexpr(value);
                self.fassign(name, value);
            }
            IRNode::Assign { name, value } => {
                let value = self.expr(value);
                self.assign(name, value);
            }
            IRNode::Eval(Expr::Call { name, args }) | IRNode::Call { name, args } => {
                self.call(name, args, false);
                if never_returns(self.cg, name) {
                    // (nothing the function holds is needed after it; what's written after it in
                    // the code is in a block nothing leads to)
                    self.end(Term::Never);
                    let ended = self.cur;
                    self.f.blocks[ended].weight = 1;
                    let after = self.block();
                    self.cur = after;
                    self.f.order.push(after);
                }
            }
            IRNode::Eval(e) => {
                self.expr(e);
            }
            IRNode::Print { args, newline } => {
                // printf(format, values): the values are worked out left to right, as a call's
                // arguments are; a character is passed as its text, made in the frame
                let (template, values) = printed(args);
                let types: Vec<Ty> = values
                    .iter()
                    .map(|v| match v {
                        Expr::Variable(name) => self.vars[name].1.clone(),
                        v => self.cg.types.of(v).resolved(),
                    })
                    .collect();
                let (shown, format) = common::print_plan(template, &types, *newline);
                // (for the shorter code, where that's shorter: each value in a block of 8 bytes for
                // it, and the runtime's printf, which makes the floats' texts; a float takes a store
                // there, where its text made first takes 18 bytes, and any other value a store
                // where it would take a move)
                let floats = shown.iter().filter(|how| matches!(how, Shown::FloatText { .. })).count();
                let others = shown.len() - floats;
                if self.f.small
                    && floats > 0
                    && 13 * floats > 8 + 3 * others
                    && self.cg.runtime_printf
                    && let Some(runtime_format) = common::runtime_print_format(template, &types, *newline)
                {
                    // (one block for the function's prints, as big as the biggest, where no value
                    // calls a function whose code may be put here, and print here too)
                    let calls_one = values.iter().any(|v| {
                        let mut found = false;
                        common::walk_expr(v, &mut |e| {
                            if let Expr::Call { name, .. } = e {
                                found |= self.cg.inline.contains_key(name.as_str()) || self.cg.leaf_inline.contains_key(&(self.function.clone(), name.clone()));
                            }
                        });
                        found
                    });
                    let bytes = 8 * shown.len() as i64;
                    let block = match self.print_block {
                        Some(block) if !calls_one => {
                            self.f.slots[block] = self.f.slots[block].max(bytes);
                            block
                        }
                        _ => {
                            let block = self.slot(bytes);
                            if !calls_one {
                                self.print_block = Some(block);
                            }
                            block
                        }
                    };
                    let mut characters = 0;
                    for (k, ((value, how), ty)) in values.iter().zip(&shown).zip(&types).enumerate() {
                        let addr = Addr { base: Base::Slot(block), index: None, disp: 8 * k as i64 };
                        if let Shown::FloatText { .. } = how {
                            let x = self.fexpr(value);
                            self.emit(Ins::FStore { addr, src: x, single: false });
                            continue;
                        }
                        let value = self.expr(value);
                        let value = match how {
                            Shown::Char => {
                                if characters == self.texts.len() {
                                    let slot = self.slot(i64::from(how.text_room()));
                                    self.texts.push(slot);
                                }
                                let (src, dst, slot) = (self.reg(value, false), self.v(true), self.texts[characters]);
                                characters += 1;
                                self.emit(Ins::Utf8 { dst, src, slot });
                                Op::R(dst)
                            }
                            _ if ty.is_ptr() => self.wide(value),
                            _ => value,
                        };
                        let size = if ty.is_ptr() || matches!(value, Op::R(v) if self.f.wide[v]) { 8 } else { 4 };
                        self.store(addr, value, size);
                    }
                    let format = self.expr(&Expr::Literal(Literal::String(runtime_format)));
                    let at = self.v(true);
                    self.emit(Ins::Lea { dst: at, addr: Addr::slot(block) });
                    let symbol = self.text_function(runtime::PRINTF);
                    self.call_ins(symbol, vec![(format, true), (Op::R(at), true)], None, false);
                    return;
                }
                // (printf reads only 32 bits of an int its format says is one)
                let ints = printf_ints(&format).unwrap_or_default();
                let mut passed = Vec::new();
                let mut characters = 0;
                let mut float_texts = 0;
                for (at, ((value, how), ty)) in values.iter().zip(&shown).zip(&types).enumerate() {
                    // a float: its text, made by the runtime in a place in the frame
                    // (__sf_float_text(value, single, conversion, precision, flags, width, buffer))
                    if let Shown::FloatText { conversion, precision, flags, width } = how {
                        let x = self.fexpr(value);
                        if float_texts == self.float_texts.len() {
                            let slot = self.slot(i64::from(how.text_room()));
                            self.float_texts.push(slot);
                        }
                        let slot = self.float_texts[float_texts];
                        float_texts += 1;
                        let buffer = self.v(true);
                        self.emit(Ins::Lea { dst: buffer, addr: Addr::slot(slot) });
                        // (what it's told in one int, where that fits: `__sf_float_spec`)
                        let (function, args) = match runtime::float_spec(*ty == Ty::F32, i32::from(*conversion), *precision, *flags, *width) {
                            Some(spec) => (runtime::FLOAT_SPEC, vec![(Op::R(x), true), (Op::I(spec), false), (Op::R(buffer), true)]),
                            None => {
                                let numbers = [i32::from(*ty == Ty::F32), i32::from(*conversion), *precision, *flags, *width];
                                let mut args = vec![(Op::R(x), true)];
                                args.extend(numbers.iter().map(|n| (Op::I(i64::from(*n)), false)));
                                args.push((Op::R(buffer), true));
                                (runtime::FLOAT_TEXT, args)
                            }
                        };
                        let symbol = self.text_function(function);
                        let text = self.v(true);
                        self.call_ins(symbol, args, Some(text), false);
                        passed.push((Op::R(text), true));
                        continue;
                    }
                    let value = self.expr(value);
                    let value = match how {
                        Shown::Char => {
                            if characters == self.texts.len() {
                                let slot = self.slot(i64::from(how.text_room()));
                                self.texts.push(slot);
                            }
                            let (src, dst, slot) = (self.reg(value, false), self.v(true), self.texts[characters]);
                            characters += 1;
                            self.emit(Ins::Utf8 { dst, src, slot });
                            Op::R(dst)
                        }
                        Shown::Text | Shown::Number if ty.is_ptr() => self.wide(value),
                        Shown::Text | Shown::Number => value,
                        Shown::FloatText { .. } => unreachable!("a float's text is made above"),
                    };
                    let int = ints.get(at).copied().unwrap_or(false) && (matches!(value, Op::R(v) if !self.f.wide[v]) || matches!(value, Op::I(c) if fits(c)));
                    passed.push((value, !int));
                }
                let format = self.expr(&Expr::Literal(Literal::String(format)));
                passed.insert(0, (format, true));
                self.call_ins(self.cg.d.extern_symbol("printf"), passed, None, true);
            }
            IRNode::Store { dst, value } => {
                // what's stored: `*p = v`, or `p[i] = v` arriving as the address p + i. The value
                // is worked out first, then the address.
                let address = match dst {
                    Expr::Unary { op: Token::Star, expr } => &**expr,
                    _ => dst,
                };
                if stored(self.cg.types, address).resolved().is_float() {
                    let value = self.fexpr(value);
                    let (addr, ty) = self.place(address);
                    self.emit(Ins::FStore { addr, src: value, single: ty == Ty::F32 });
                    return;
                }
                let value = self.expr(value);
                let (addr, ty) = self.place(address);
                let value = if ty.is_ptr() { self.wide(value) } else { value };
                self.store(addr, value, size_of(&ty));
            }
            IRNode::Return(value) => {
                let result = self.result;
                match value {
                    Some(e) if self.f.float[result] => {
                        let value = self.fexpr(e);
                        self.fmov(result, value);
                    }
                    Some(e) => {
                        let value = self.expr(e);
                        let value = match self.returns {
                            Type::U8 => self.narrow(value, false, 1),
                            Type::I8 => self.narrow(value, true, 1),
                            Type::U16 => self.narrow(value, false, 2),
                            Type::I16 => self.narrow(value, true, 2),
                            _ => value,
                        };
                        let value = if self.f.wide[result] { self.wide(value) } else { value };
                        self.mov(result, value);
                    }
                    None => self.emit(Ins::Mov { dst: result, src: Op::I(0) }),
                }
                let exit = self.exit;
                self.jump(exit);
            }
        }
    }
}

// ---- better operations ----

/// How often each virtual register is read and written.
fn counts(f: &Func) -> (Vec<u32>, Vec<u32>) {
    let (mut reads, mut writes) = (vec![0; f.wide.len()], vec![0; f.wide.len()]);
    for &b in &f.order {
        let block = &f.blocks[b];
        for ins in &block.ins {
            ins.uses().into_iter().for_each(|u| reads[u] += 1);
            ins.defs().into_iter().for_each(|d| writes[d] += 1);
        }
        block.term.uses().into_iter().for_each(|u| reads[u] += 1);
    }
    (reads, writes)
}

/// Numbers carried forward: where a register is known to hold a number (it was just given one,
/// here or in the only block that leads here), the number is used in its place, and what can
/// then be worked out is: `n = 10; if n > 0 ...` (a function's code put in place of a call with
/// a number, say) is no test at all. Returns whether anything changed.
/// `f`'s blocks in reverse postorder: every way into a block seen before it, but the ways round a
/// loop (a loop's body after its test, wherever it's laid out); then any block the code can't get
/// to.
fn reverse_postorder(f: &Func) -> Vec<B> {
    let mut order: Vec<B> = Vec::new();
    let mut visited = vec![false; f.blocks.len()];
    let mut stack: Vec<(B, usize)> = vec![(f.order[0], 0)];
    visited[f.order[0]] = true;
    while let Some((b, k)) = stack.pop() {
        let targets = f.blocks[b].term.targets();
        if k < targets.len() {
            stack.push((b, k + 1));
            let t = targets[k];
            if !visited[t] {
                visited[t] = true;
                stack.push((t, 0));
            }
        } else {
            order.push(b);
        }
    }
    order.reverse();
    order.extend(f.order.iter().copied().filter(|b| !visited[*b]));
    order
}

fn constants(f: &mut Func, tables: &HashMap<String, (Vec<u8>, i64)>) -> bool {
    let mut changed = false;
    // (registers written once, with the address of a table no code changes: see `table_number`)
    let (_, writes_once) = counts(f);
    let mut symbols: HashMap<V, (String, i64)> = HashMap::default();
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            if let Ins::Lea { dst, addr: Addr { base: Base::Symbol(s), index: None, disp } } = ins
                && writes_once[*dst] == 1
                && tables.contains_key(s)
            {
                symbols.insert(*dst, (s.clone(), *disp));
            }
        }
    }
    let mut into = vec![Vec::new(); f.blocks.len()];
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into[to].push(b);
        }
    }
    // a register written once, with a number, holds it wherever it's read: used in its place
    // where that's no longer (a small number, or the only use)
    let (reads, writes) = counts(f);
    let mut always: HashMap<V, i64> = HashMap::default();
    // (and the floats that are one number all along)
    let mut numbers: HashMap<V, u64> = HashMap::default();
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            if let Ins::FConst { dst, bits } = ins
                && writes[*dst] == 1
            {
                numbers.insert(*dst, *bits);
            }
            if let Ins::Mov { dst, src: Op::I(c) } = ins
                && writes[*dst] == 1
                && (reads[*dst] == 1 || i8::try_from(*c).is_ok())
            {
                always.insert(*dst, *c);
            }
        }
    }
    let mut at_end: Vec<Option<HashMap<V, i64>>> = vec![None; f.blocks.len()];
    let order = reverse_postorder(f);
    for i in 0..order.len() {
        let b = order[i];
        let mut known: HashMap<V, i64> = match into[b][..] {
            [only] if i > 0 => at_end[only].clone().unwrap_or_default(),
            // (where ways meet: the numbers every way seen gives alike; and where some are ways
            // round a loop not seen yet, only those in registers the loop doesn't write: a
            // loop's step of -1 given before it)
            ref ways if i > 0 && ways.iter().any(|p| at_end[*p].is_some()) => {
                let seen: Vec<B> = ways.iter().copied().filter(|p| at_end[*p].is_some()).collect();
                let mut common = at_end[seen[0]].clone().unwrap_or_default();
                common.retain(|v, c| seen[1..].iter().all(|p| at_end[*p].as_ref().is_some_and(|known| known.get(v) == Some(c))));
                let round: Vec<B> = ways.iter().copied().filter(|p| at_end[*p].is_none()).collect();
                if !round.is_empty() {
                    let mut body: HashSet<B> = HashSet::from_iter([b]);
                    let mut todo = round;
                    let mut through = true;
                    while let Some(x) = todo.pop() {
                        if x == f.order[0] {
                            through = false;
                            break;
                        }
                        if body.insert(x) {
                            todo.extend(into[x].iter().copied());
                        }
                    }
                    if through {
                        let written: HashSet<V> = body.iter().flat_map(|x| f.blocks[*x].ins.iter().flat_map(Ins::defs)).collect();
                        common.retain(|v, _| !written.contains(v));
                    } else {
                        common.clear();
                    }
                }
                common
            }
            _ => HashMap::default(),
        };
        known.extend(&always);
        let wide = &f.wide;
        let block = &mut f.blocks[b];
        // (divisor checks of numbers other than 0: they go)
        let mut sure = Vec::new();
        // the floats known here: a constant's negation is a constant too
        let mut floats: HashMap<V, u64> = numbers.clone();
        for (index, ins) in block.ins.iter_mut().enumerate() {
            match &*ins {
                Ins::Zero { src, .. } if known.get(src).is_some_and(|c| *c != 0) => {
                    sure.push(index);
                    changed = true;
                }
                Ins::FZero { src, .. } if floats.get(src).is_some_and(|bits| f64::from_bits(*bits) != 0.0) => {
                    sure.push(index);
                    changed = true;
                }
                // (a division by a number is done another way)
                &Ins::Div { rem, dst, a, b } if known.get(&b).is_some_and(|c| worth_dividing_by(*c, f.small, false)) => {
                    *ins = Ins::DivBy { rem, dst, a, by: known[&b], positive: false, small: false };
                    changed = true;
                }
                _ => {}
            }
            // (an index known to be a number is part of the address: `[a + 4*k]`)
            for addr in ins.addrs_mut() {
                if let Some((v, scale)) = addr.index
                    && let Some(c) = known.get(&v)
                    && let Some(disp) = c.checked_mul(scale).and_then(|b| b.checked_add(addr.disp)).filter(|d| fits(*d))
                {
                    addr.index = None;
                    addr.disp = disp;
                    changed = true;
                }
            }
            // (a shift takes the count's low bits; any other number must fit in 32)
            let shift = match ins {
                Ins::Shift { wide: false, .. } => Some(31),
                Ins::Shift { .. } | Ins::ShiftZeros { .. } => Some(63),
                _ => None,
            };
            for op in ins.numbers_mut() {
                if let Op::R(v) = *op
                    && let Some(c) = known.get(&v)
                    && fits(*c)
                {
                    *op = Op::I(shift.map_or(*c, |bits| c & bits));
                    changed = true;
                }
            }
            // (one of two values, where which is known; a number taken from 0: made negative)
            let simpler = match &*ins {
                Ins::Cmov { cc, wide: compared, cmp: Cmp::Regs(a, Op::I(b)), dst, yes, no, .. } => known.get(a).map(|a| if cc.holds(*compared, *a, *b) { *yes } else { *no }).filter(|v| wide[*v] == wide[*dst]).map(|v| Ins::Mov { dst: *dst, src: Op::R(v) }),
                Ins::Bin { op: BinOp::Sub, wide: w, dst, a, b: Op::R(b) } if known.get(a) == Some(&0) && *w == wide[*dst] && *w == wide[*b] => Some(Ins::Un { neg: true, dst: *dst, a: *b }),
                _ => None,
            };
            if let Some(simpler) = simpler {
                *ins = simpler;
                changed = true;
            }
            // (a copy of a number too long to be written again: known, and still copied)
            let copied = match &*ins {
                Ins::Mov { dst, src: Op::R(s) } if wide[*dst] && wide[*s] => known.get(s).map(|c| (*dst, *c)),
                _ => None,
            };
            // what the instruction gives, if that's a number now
            let value = match &*ins {
                Ins::Mov { dst, src: Op::I(c) } => Some((*dst, *c)),
                Ins::Mov { dst, src: Op::R(s) } if !wide[*dst] => known.get(s).map(|c| (*dst, CodeGen::int(*c))),
                // (64-bit numbers: a short string's value, taken apart where it's added to a text)
                Ins::Bin { op, wide: true, dst, a, b } => {
                    let b = match b {
                        Op::I(b) => Some(b),
                        Op::R(b) => known.get(b),
                    };
                    known.get(a).zip(b).map(|(a, b)| {
                        let value = match op {
                            BinOp::Add => a.wrapping_add(*b),
                            BinOp::Sub => a.wrapping_sub(*b),
                            BinOp::Mul => a.wrapping_mul(*b),
                            BinOp::And => a & b,
                            BinOp::Or => a | b,
                            BinOp::Xor => a ^ b,
                        };
                        (*dst, value)
                    })
                }
                Ins::Shift { left, wide: true, dst, a, count: Op::I(k) } => known.get(a).map(|a| (*dst, if *left { a << (k & 63) } else { a >> (k & 63) })),
                Ins::ShiftZeros { dst, a, count: Op::I(k) } => known.get(a).map(|a| (*dst, ((*a as u64) >> (k & 63)) as i64)),
                Ins::Bin { op, wide: false, dst, a, b: Op::I(b) } => known.get(a).map(|a| {
                    let value = match op {
                        BinOp::Add => a.wrapping_add(*b),
                        BinOp::Sub => a.wrapping_sub(*b),
                        BinOp::Mul => a.wrapping_mul(*b),
                        BinOp::And => a & b,
                        BinOp::Or => a | b,
                        BinOp::Xor => a ^ b,
                    };
                    (*dst, CodeGen::int(value))
                }),
                Ins::Set { cc, wide, dst, cmp: Cmp::Regs(a, Op::I(b)) } => known.get(a).map(|a| (*dst, i64::from(cc.holds(*wide, *a, *b)))),
                Ins::Ext { dst, src } => known.get(src).map(|c| (*dst, *c)),
                // (a bool given to a function whose code is put here)
                Ins::Narrow { signed, size: size @ (1 | 2), dst, src } => known.get(src).map(|c| {
                    let bits = 64 - 8 * u32::from(*size);
                    (*dst, if *signed { c << bits >> bits } else { ((*c as u64) << bits >> bits) as i64 })
                }),
                // (`0x80000000 >> 0`, `~c`: a function's code put in place of a call with numbers)
                Ins::Shift { left, wide: false, dst, a, count: Op::I(k) } => known.get(a).map(|a| {
                    let (a, k) = (*a as i32, (*k & 31) as u32);
                    (*dst, i64::from(if *left { a.wrapping_shl(k) } else { a >> k }))
                }),
                Ins::Un { neg, dst, a } if wide[*dst] && wide[*a] => known.get(a).map(|a| (*dst, if *neg { a.wrapping_neg() } else { !a })),
                Ins::Un { neg, dst, a } => known.get(a).map(|a| (*dst, i64::from(if *neg { (*a as i32).wrapping_neg() } else { !(*a as i32) }))),
                // (an address worked out of numbers: `lea ecx, [rdx + rdx + 1]` with rdx 0)
                Ins::Lea { dst, addr: Addr { base: Base::Reg(b), index, disp } } if !wide[*dst] => known.get(b).and_then(|b| {
                    let i = match index {
                        None => 0,
                        Some((v, scale)) => known.get(v)?.wrapping_mul(*scale),
                    };
                    Some((*dst, CodeGen::int(b.wrapping_add(i).wrapping_add(*disp))))
                }),
                Ins::Load { dst, addr, size, signed } => table_number(addr, *size, *signed, &known, &symbols, tables).map(|c| (*dst, c)),
                Ins::Range { dst, src, len, .. } => known.get(src).filter(|c| (0..*len).contains(*c)).map(|c| (*dst, *c)),
                Ins::DivBy { rem, dst, a, by, .. } => known.get(a).map(|a| {
                    let (a, by) = (*a as i32, *by as i32);
                    (*dst, i64::from(if *rem { a.wrapping_rem(by) } else { a.wrapping_div(by) }))
                }),
                _ => None,
            };
            if let Ins::FLoad { dst, addr, single: false } = ins
                && let Some(bits) = table_number(addr, 8, false, &known, &symbols, tables)
            {
                *ins = Ins::FConst { dst: *dst, bits: bits as u64 };
                changed = true;
            }
            // (a whole number made a float)
            if let Ins::FFromInt { dst, src } = ins
                && let Some(c) = known.get(src)
            {
                *ins = Ins::FConst { dst: *dst, bits: f64::from(*c as i32).to_bits() };
                changed = true;
            }
            if let Ins::FNeg { dst, a } = ins
                && let Some(bits) = floats.get(a)
            {
                *ins = Ins::FConst { dst: *dst, bits: bits ^ 1 << 63 };
                changed = true;
            }
            // (two numbers' sum, difference, product or quotient: what the processor would give, as
            // it's one rounding of the exact result there too; not one that isn't a number)
            if let Ins::FBin { op, dst, a, b, single } = ins
                && let (Some(x), Some(y)) = (floats.get(a), floats.get(b))
            {
                let (x, y) = (f64::from_bits(*x), f64::from_bits(*y));
                let made = match op {
                    FOp::Add => x + y,
                    FOp::Sub => x - y,
                    FOp::Mul => x * y,
                    FOp::Div => x / y,
                    FOp::Bits => f64::NAN,
                };
                let made = if *single { f64::from(made as f32) } else { made };
                if made.is_finite() {
                    *ins = Ins::FConst { dst: *dst, bits: made.to_bits() };
                    changed = true;
                }
            }
            for d in ins.defs() {
                floats.remove(&d);
            }
            if let Ins::FConst { dst, bits } = ins {
                floats.insert(*dst, *bits);
            }
            for d in ins.defs() {
                if !always.contains_key(&d) {
                    known.remove(&d);
                }
            }
            if let Some((dst, c)) = copied {
                known.insert(dst, c);
            }
            if let Some((dst, c)) = value {
                if !matches!(ins, Ins::Mov { src: Op::I(_), .. }) {
                    *ins = Ins::Mov { dst, src: Op::I(c) };
                    changed = true;
                }
                // (an int's number as its register holds it, a pointer's as it is)
                known.insert(dst, if wide[dst] { c } else { CodeGen::int(c) });
            }
        }
        for index in sure.into_iter().rev() {
            block.ins.remove(index);
        }
        if let Term::Br { cc, wide, cmp: Cmp::Regs(a, other), yes, no } = &mut block.term {
            if let Op::R(v) = *other
                && let Some(c) = known.get(&v)
                && fits(*c)
            {
                *other = Op::I(*c);
                changed = true;
            }
            if let (Some(a), Op::I(other)) = (known.get(a), *other) {
                block.term = Term::Jmp(if cc.holds(*wide, *a, other) { *yes } else { *no });
                changed = true;
            }
        }
        at_end[b] = Some(known);
    }
    // (a division by a power of two is a multiplication by its inverse, to the last bit)
    for b in f.order.clone() {
        for i in (0..f.blocks[b].ins.len()).rev() {
            let Ins::FBin { op: FOp::Div, dst, a, b: by, single } = f.blocks[b].ins[i] else { continue };
            let Some(x) = numbers.get(&by).map(|bits| f64::from_bits(*bits)) else { continue };
            if x.to_bits() << 12 != 0 || !(1e-30..1e30).contains(&x.abs()) {
                continue;
            }
            let inverse = f.fresh_float(false);
            f.blocks[b].ins[i] = Ins::FBin { op: FOp::Mul, dst, a, b: inverse, single };
            f.blocks[b].ins.insert(i, Ins::FConst { dst: inverse, bits: (1.0 / x).to_bits() });
            changed = true;
        }
    }
    changed
}

/// The number at `addr` (`size` bytes, sign-extended if `signed`), if it's in one of `tables`
/// (whose symbols the registers in `symbols` hold) at a place known: what the table starts with
/// there, since no code changes it (see `read_only_tables`).
fn table_number(addr: &Addr, size: u8, signed: bool, known: &HashMap<V, i64>, symbols: &HashMap<V, (String, i64)>, tables: &HashMap<String, (Vec<u8>, i64)>) -> Option<i64> {
    let (symbol, start) = match &addr.base {
        Base::Symbol(s) => (s, 0),
        Base::Reg(r) => {
            let (s, disp) = symbols.get(r)?;
            (s, *disp)
        }
        _ => return None,
    };
    let (bytes, total) = tables.get(symbol)?;
    let index = match addr.index {
        None => 0,
        Some((v, scale)) => known.get(&v)?.checked_mul(scale)?,
    };
    let at = start.checked_add(addr.disp)?.checked_add(index)?;
    let size = i64::from(size);
    if at < 0 || at + size > *total || !matches!(size, 1 | 2 | 4 | 8) {
        return None;
    }
    // (past the bytes it starts with, it's 0)
    let mut value: u64 = 0;
    for k in 0..size {
        let byte = bytes.get((at + k) as usize).copied().unwrap_or(0);
        value |= u64::from(byte) << (8 * k);
    }
    let bits = 8 * size;
    Some(if signed && bits < 64 { ((value << (64 - bits)) as i64) >> (64 - bits) } else { value as i64 })
}

/// The program's tables no code changes: globals that start with numbers (see `Data::Bytes`)
/// whose every mention in the code is a read through their address (`*(t + i)`, `t[i]`), never
/// written, nor their address given anywhere; and floats (a `const` too) only ever read by name. By symbol: the bytes each starts with, and its size.
pub(super) fn read_only_tables(cg: &CodeGen, nodes: &[IRNode]) -> HashMap<String, (Vec<u8>, i64)> {
    // whether `e` uses global `g` only to read it
    fn reads(e: &Expr, g: (&str, bool)) -> bool {
        match e {
            Expr::Unary { op: Token::Star, expr } => at(expr, g),
            Expr::Variable(v) => v != g.0 || g.1,
            Expr::Unary { op: Token::Ampersand, expr } if mentions(expr, g) => false,
            _ => children(e).into_iter().all(|c| reads(c, g)),
        }
    }
    // whether address `e` is `g`'s (or moved from it) with nothing else of `g`'s in it
    fn at(e: &Expr, g: (&str, bool)) -> bool {
        match e {
            Expr::Variable(v) if v == g.0 => true,
            Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(v) if v == g.0) => true,
            Expr::Cast { expr, .. } => at(expr, g),
            Expr::Binary { left, op: Token::Plus | Token::Minus, right } => at(left, g) && reads(right, g),
            _ => reads(e, g),
        }
    }
    fn mentions(e: &Expr, g: (&str, bool)) -> bool {
        matches!(e, Expr::Variable(v) if v == g.0) || children(e).into_iter().any(|c| mentions(c, g))
    }
    fn fine(nodes: &[IRNode], g: (&str, bool)) -> bool {
        nodes.iter().all(|n| match n {
            IRNode::Function { body, .. } => fine(body, g),
            IRNode::Assign { name, value } => name != g.0 && reads(value, g),
            IRNode::Store { dst, value } => !mentions(dst, g) && reads(value, g),
            IRNode::Eval(e) | IRNode::Return(Some(e)) => reads(e, g),
            IRNode::Call { args, .. } => args.iter().all(|a| reads(a, g)),
            IRNode::Print { args, .. } => args.iter().all(|a| match a {
                PrintArg::Expr(e) => reads(e, g),
                PrintArg::Variable(v) => v != g.0 || g.1,
                PrintArg::Literal(_) => true,
            }),
            IRNode::If { cond, then_branch, else_branch } => reads(cond, g) && fine(then_branch, g) && else_branch.as_ref().is_none_or(|b| fine(b, g)),
            IRNode::Loop { cond, body, step } => cond.as_ref().is_none_or(|c| reads(c, g)) && fine(body, g) && fine(step, g),
            IRNode::VarDecl(_) | IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) => true,
        })
    }
    cg.globals
        .iter()
        .filter_map(|g| match &g.data {
            Some(crate::frontend::Data::Bytes(bytes)) if fine(nodes, (&g.name, g.kind == VarKind::Float || g.name.starts_with("__sf_short"))) => Some((g.symbol.clone(), (bytes.clone(), g.bytes))),
            _ => None,
        })
        .collect()
}

/// A block that ends by testing a bool a comparison just set (seen through copies of it, as a
/// function put in place of its call gives one: `if is_zero(x)`) tests the comparison itself:
/// `setb al` / `movzx eax, al` / `test eax, eax` / `jne` is `jb`. Returns whether anything changed.
fn set_branches(f: &mut Func) -> bool {
    let (reads, _) = counts(f);
    let mut changed = false;
    for &b in &f.order {
        let block = &mut f.blocks[b];
        let Term::Br { cc: tested @ (Cc::E | Cc::Ne), cmp: Cmp::Regs(mut t, Op::I(0)), .. } = block.term else { continue };
        // (back from the end: copies of the bool, then the comparison that set it)
        let mut i = block.ins.len();
        let found = loop {
            if i == 0 || reads[t] != 1 {
                break None;
            }
            i -= 1;
            match &block.ins[i] {
                Ins::Mov { dst, src: Op::R(s) } | Ins::Narrow { signed: false, size: 1, dst, src: s } if *dst == t => t = *s,
                Ins::Set { cc, wide, dst, cmp } if *dst == t && !matches!(cmp, Cmp::Float(..)) => break Some((*cc, *wide, cmp.clone())),
                _ => break None,
            }
        };
        let Some((cc, wide, cmp)) = found else { continue };
        let Term::Br { cc: c, wide: w, cmp: tested_cmp, .. } = &mut block.term else { unreachable!() };
        *c = if tested == Cc::Ne { cc } else { cc.negated() };
        *w = wide;
        *tested_cmp = cmp;
        block.ins.truncate(i);
        changed = true;
    }
    changed
}

/// A block that ends by setting a value to a number and jumping to blocks that only copy values
/// around and then decide on that value goes straight to where they'd send it, doing the copies
/// itself (`taken = a || b; if (!taken) ...` jumps from `a` to the `if`'s end). Returns whether
/// anything changed.
fn thread(f: &mut Func) -> bool {
    let mut changed = false;
    for i in 0..f.order.len() {
        let p = f.order[i];
        let Term::Jmp(first) = f.blocks[p].term else { continue };
        let mut known: HashMap<V, i64> = HashMap::default();
        for ins in f.blocks[p].ins.iter().rev() {
            let Ins::Mov { dst, src: Op::I(c) } = ins else { break };
            known.entry(*dst).or_insert(*c);
        }
        if known.is_empty() {
            continue;
        }
        let mut copies = Vec::new();
        let mut at = first;
        let mut target = None;
        for _ in 0..4 {
            let block = &f.blocks[at];
            if at == p || block.ins.len() + copies.len() > 3 || !block.ins.iter().all(|ins| matches!(ins, Ins::Mov { .. } | Ins::Narrow { signed: false, size: 1, .. })) {
                break;
            }
            for ins in &block.ins {
                // (a bool's byte too: `c & 255`)
                let (dst, value) = match ins {
                    Ins::Mov { dst, src: Op::I(c) } => (dst, Some(*c)),
                    Ins::Mov { dst, src: Op::R(from) } => (dst, known.get(from).copied()),
                    Ins::Narrow { dst, src, .. } => (dst, known.get(src).map(|c| c & 255)),
                    _ => unreachable!(),
                };
                match value {
                    Some(c) => known.insert(*dst, c),
                    None => known.remove(dst),
                };
                copies.push(ins.clone());
            }
            match &block.term {
                Term::Jmp(next) => at = *next,
                Term::Br { cc, wide, cmp: Cmp::Regs(a, Op::I(k)), yes, no } => {
                    target = known.get(a).map(|c| if cc.holds(*wide, *c, *k) { *yes } else { *no });
                    break;
                }
                _ => break,
            }
        }
        if let Some(target) = target {
            f.blocks[p].ins.extend(copies);
            f.blocks[p].term = Term::Jmp(target);
            changed = true;
        }
    }
    changed
}

/// The value read in `v`'s place: the one that stands for it, or for that one, and so on.
fn standing(stands: &HashMap<V, V>, mut v: V) -> V {
    for _ in 0..stands.len() {
        match stands.get(&v) {
            Some(first) => v = *first,
            None => break,
        }
    }
    v
}

/// What a division divides by.
#[derive(Clone, PartialEq)]
enum Divisor {
    Reg(V),
    Number(i64),
}

/// Whether dividing by number `by` is done without `idiv` (`Ins::DivBy`): by any number but 0, a
/// power of two with shifts, another by multiplying by about 2^32 / `by` (see `magic`), as C
/// compilers do: `idiv` takes 12 to 26 cycles, a multiplication 3. But the multiplication's code
/// is three times as long: for the shorter code (`small`), only by a power of two, and only where
/// the shifts are short: what's divided known not to be negative (`positive`: a shift or an
/// `and`), or by 2 (whose remainder's tests `parity` finds). Rounding a negative number toward 0
/// takes 13 to 24 bytes otherwise; `cdq` / `idiv` 3, and the number's `mov` (see `divisions`).
fn worth_dividing_by(by: i64, small: bool, positive: bool) -> bool {
    let d = i64::from(by as i32).unsigned_abs();
    by as i32 != 0 && (!small || (d.is_power_of_two() && (positive || d <= 2)))
}

/// The number to multiply an int by, and how far to shift the top half of the product right,
/// to divide it by `d` (neither 0, 1 nor -1, nor a power of two): Hacker's Delight's `magic`
/// (Warren, 10-1). The multiplier is 32 bits, read as signed; see `Emit::divide_by` for the rest.
fn magic(d: i32) -> (i32, u32) {
    const TWO31: u32 = 1 << 31;
    let ad = d.unsigned_abs();
    let t = TWO31.wrapping_add((d as u32) >> 31);
    let anc = t.wrapping_sub(1).wrapping_sub(t % ad);
    let mut p = 31;
    let (mut q1, mut r1) = (TWO31 / anc, TWO31.wrapping_sub((TWO31 / anc).wrapping_mul(anc)));
    let (mut q2, mut r2) = (TWO31 / ad, TWO31.wrapping_sub((TWO31 / ad).wrapping_mul(ad)));
    loop {
        p += 1;
        q1 = q1.wrapping_mul(2);
        r1 = r1.wrapping_mul(2);
        if r1 >= anc {
            q1 = q1.wrapping_add(1);
            r1 = r1.wrapping_sub(anc);
        }
        q2 = q2.wrapping_mul(2);
        r2 = r2.wrapping_mul(2);
        if r2 >= ad {
            q2 = q2.wrapping_add(1);
            r2 = r2.wrapping_sub(ad);
        }
        let delta = ad.wrapping_sub(r2);
        if !(q1 < delta || (q1 == delta && r1 == 0)) {
            break;
        }
    }
    let m = q2.wrapping_add(1) as i32;
    (if d < 0 { m.wrapping_neg() } else { m }, p - 32)
}

/// How many bits a dividend `small_magic` divides has at most.
const SMALL_DIVIDEND: u32 = 25;

/// Whether a division by `by` (`Ins::DivBy`, not of what's known to be small) is a 64-bit
/// multiplication by a number of up to 33 bits and a shift: by a number above 1, not a power of
/// two, whose 32-bit multiplier (see `magic`) would need the dividend added back after it. Then
/// `m` = 2^`s` / `by` rounded up, `s` = 31 + the bits of `by`, gives `x * m >> s` = `x / by`
/// rounded down for every int `x` (`m * by - 2^s` is below 2^(s - 31), Granlund and Montgomery),
/// with no overflow (`m` is at most 2^32); taking `x`'s sign (-1 or 0) away rounds toward 0. Its
/// latency: the sign extension, the multiplication, one shift and one subtraction.
fn wide_division(by: i64, small: bool) -> Option<(u64, u32)> {
    if by <= 1 || by > i64::from(i32::MAX) || (by as u64).is_power_of_two() || (small && small_magic(by as u64, SMALL_DIVIDEND).is_some()) || magic(by as i32).0 >= 0 {
        return None;
    }
    let bits = 64 - (by as u64 - 1).leading_zeros();
    let shift = 31 + bits;
    let m = (1u128 << shift).div_ceil(by as u128) as u64;
    (m <= 1 << 32).then_some((m, shift))
}

/// For every `x` from 0 to 2^`bits` - 1 and `d` above 1: a multiplier `m` below 2^31 (an
/// `imul`'s number) and a shift `k` with `x * m >> k` = `x / d`, if there's one. `m` is 2^k / d
/// rounded up; that's exact for those `x` when `m * d` is at most 2^k + 2^(k - bits) (Granlund
/// and Montgomery). The greatest `k` that keeps `m` below 2^31.
fn small_magic(d: u64, bits: u32) -> Option<(i64, u32)> {
    (bits..63).rev().find_map(|k| {
        let m = (1u128 << k).div_ceil(u128::from(d));
        let err = m * u128::from(d) - (1u128 << k);
        (m < 1 << 31 && err <= 1u128 << (k - bits)).then_some((m as i64, k))
    })
}

/// `x / d` as `Emit::divide_by` works it out with `magic` (for its test).
#[cfg(test)]
fn divided_by_magic(x: i32, d: i32) -> i32 {
    let (m, s) = magic(d);
    let product = i64::from(x) * i64::from(m);
    let q = if d > 0 && m < 0 {
        ((product >> 32) as i32).wrapping_add(x) >> s
    } else if d < 0 && m > 0 {
        ((product >> 32) as i32).wrapping_sub(x) >> s
    } else {
        (product >> (32 + s)) as i32
    };
    // (by a positive number, 1 more where `x` is negative; by a negative one, where `q` is)
    if d > 0 { q.wrapping_sub(x >> 31) } else { q.wrapping_add(((q as u32) >> 31) as i32) }
}

/// The most memory operands that use a place in the frame directly instead of through a
/// register holding its address: each is a byte longer that way, and the address not made
/// saves five to eight.
const DIRECT: u32 = 6;

/// A register that only holds the address of a place in the frame or of a global (written once,
/// by a `lea`), and is only used as the base of a few memory operands: those name the place
/// itself (`[rsp+2348]` for `[rbx+2308]` after `lea rbx, [rsp+40]`), and the address is never
/// made. A function's code put in place of a call given `&s` reads `s`'s fields that way.
fn direct_places(f: &mut Func) {
    for _ in 0..8 {
        let (reads, writes) = counts(f);
        let mut places: HashMap<V, (Base, i64)> = HashMap::default();
        let mut as_base = vec![0u32; f.wide.len()];
        let mut indexed = vec![false; f.wide.len()];
        for &b in &f.order.clone() {
            let block = &mut f.blocks[b];
            if let Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } = &block.term
                && let Base::Reg(v) = addr.base
            {
                as_base[v] += 1;
                indexed[v] |= addr.index.is_some();
            }
            for ins in &mut block.ins {
                if let Ins::Lea { dst, addr: Addr { base: base @ (Base::Slot(_) | Base::Incoming(_) | Base::Symbol(_)), index: None, disp } } = ins
                    && writes[*dst] == 1
                {
                    places.insert(*dst, (base.clone(), *disp));
                }
                for addr in ins.addrs_mut() {
                    if let Base::Reg(v) = addr.base {
                        as_base[v] += 1;
                        indexed[v] |= addr.index.is_some();
                    }
                }
            }
        }
        // (a global takes no index: `[symbol+rax*4]` can't be written)
        // (for the faster code, however many: a place named is one `promote` can keep in a
        // register through a loop; and a copy of such a register is one too, written once: the
        // `self` of methods put in place of calls, each given the one before)
        let most = if f.small { DIRECT } else { u32::MAX };
        let mut copies: Vec<(V, V)> = Vec::new();
        if !f.small {
            loop {
                let before = places.len();
                for &b in &f.order {
                    for ins in &f.blocks[b].ins {
                        if let Ins::Mov { dst, src: Op::R(src) } = ins
                            && writes[*dst] == 1
                            && !places.contains_key(dst)
                            && let Some(place) = places.get(src).cloned()
                        {
                            places.insert(*dst, place);
                            copies.push((*src, *dst));
                        }
                    }
                }
                if places.len() == before {
                    break;
                }
            }
        }
        // (each read of one an address in an instruction, or a copy that's one too)
        loop {
            let before = places.len();
            let copied = |v: V, places: &HashMap<V, (Base, i64)>| copies.iter().filter(|(from, to)| *from == v && places.contains_key(to)).count() as u32;
            let keep: Vec<V> = places
                .iter()
                .filter(|(v, (base, _))| as_base[**v] + copied(**v, &places) == reads[**v] && as_base[**v] <= most && !(indexed[**v] && matches!(base, Base::Symbol(_))))
                .map(|(v, _)| *v)
                .collect();
            places.retain(|v, _| keep.contains(v));
            if places.len() == before {
                break;
            }
        }
        if places.is_empty() {
            return;
        }
        let direct = |addr: &mut Addr| {
            if let Base::Reg(v) = addr.base
                && let Some((base, disp)) = places.get(&v)
                && fits(addr.disp + disp)
            {
                *addr = Addr { base: base.clone(), index: addr.index, disp: addr.disp + disp };
            }
        };
        for block in &mut f.blocks {
            if let Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } = &mut block.term {
                direct(addr);
            }
            block.ins.iter_mut().flat_map(Ins::addrs_mut).for_each(direct);
        }
    }
}

/// A place past the start of what a pointer points to (`p + 24`, `p` read or written through
/// elsewhere) isn't address 0: a test whether it is goes one way. A method's `self`, a field of a
/// block, put in place of its call checks that.
fn fields_not_null(f: &mut Func) -> bool {
    let (_, writes) = counts(f);
    let mut bases = HashSet::default();
    let mut fields = Vec::new();
    for &b in &f.order {
        for ins in &mut f.blocks[b].ins {
            if let Ins::Bin { op: BinOp::Add, wide: true, dst, a, b: Op::I(1..=4096) } | Ins::Lea { dst, addr: Addr { base: Base::Reg(a), index: None, disp: 1..=4096 } } = ins {
                fields.push((*dst, *a));
            }
            for addr in ins.addrs_mut() {
                if let Base::Reg(v) = addr.base {
                    bases.insert(v);
                }
            }
        }
    }
    fields.retain(|(v, of)| writes[*v] == 1 && bases.contains(of));
    let mut changed = false;
    for b in f.order.clone() {
        if let Term::Br { cc: cc @ (Cc::E | Cc::Ne), wide: true, cmp: Cmp::Regs(v, Op::I(0)), yes, no } = f.blocks[b].term
            && fields.iter().any(|(field, _)| *field == v)
        {
            f.blocks[b].term = Term::Jmp(if cc == Cc::Ne { yes } else { no });
            changed = true;
        }
    }
    changed
}

/// An index checked against a list's length twice, neither changed between the two and the first
/// check on the only way to the second: the second's is the first's. (`if a[i] <= v { break; } a[j] =
/// a[i]`.) A check is `d = i`, a jump if `i` isn't below the length (as unsigned numbers) to a
/// block that calls `__sf_list_back_slow` for `d` and comes back.
fn checked_again(f: &mut Func) {
    let (_, writes) = counts(f);
    let mut into: HashMap<B, Vec<B>> = HashMap::default();
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into.entry(to).or_default().push(b);
        }
    }
    // each check: by its block, what it's of, the length, where the index goes, the block after
    let mut checks: HashMap<B, (V, Op, V, B)> = HashMap::default();
    for &b in &f.order {
        if let Term::Br { cc: Cc::Ae, wide: false, cmp: Cmp::Regs(x, length), yes, no } = f.blocks[b].term
            && into[&yes].len() == 1
            && matches!(f.blocks[yes].term, Term::Jmp(to) if to == no)
            && let [Ins::Call { symbol, args, ret: Some(d), .. }] = &f.blocks[yes].ins[..]
            && symbol.ends_with("__sf_list_back_slow")
            && matches!(args[..], [(Op::R(i), false), (l, false), _] if i == x && l == length)
            && writes[*d] == 2
            && let Some(Ins::Mov { dst, src: Op::R(from) }) = f.blocks[b].ins.last()
            && dst == d
            && *from == x
        {
            checks.insert(b, (x, length, *d, no));
        }
    }
    let changes = |b: B, x: V, length: Op, f: &Func| f.blocks[b].ins.iter().any(|ins| ins.defs().iter().any(|v| *v == x || length == Op::R(*v)));
    let mut again: Vec<(B, V, V)> = Vec::new();
    for (&b, &(x, length, d, _)) in &checks {
        let mut at = b;
        for _ in 0..16 {
            if changes(at, x, length, f) {
                break;
            }
            at = match into.get(&at).map(|ways| &ways[..]) {
                Some([only]) => *only,
                // (or after a check: from it)
                Some([p, q]) if checks.get(p).is_some_and(|c| c.3 == at) && matches!(&f.blocks[*p].term, Term::Br { yes, .. } if yes == q) => *p,
                Some([p, q]) if checks.get(q).is_some_and(|c| c.3 == at) && matches!(&f.blocks[*q].term, Term::Br { yes, .. } if yes == p) => *q,
                _ => break,
            };
            if at == b {
                break;
            }
            if let Some(&(x2, length2, d2, _)) = checks.get(&at)
                && x2 == x
                && length2 == length
            {
                again.push((b, d, d2));
                break;
            }
        }
    }
    let (reads, _) = counts(f);
    // (the first of them all, where one before is the same as one before it: that one goes)
    let before: HashMap<V, V> = again.iter().map(|(_, d, d2)| (*d, *d2)).collect();
    for (b, d, mut d2) in again {
        while let Some(first) = before.get(&d2) {
            d2 = *first;
        }
        // (read only by the block after: the first's itself is, so what's worked out from it is seen
        // to be the same: see `reuse`)
        let after = checks[&b].3;
        let there = f.blocks[after].ins.iter().flat_map(Ins::uses).filter(|v| *v == d).count();
        if there == reads[d] as usize && !f.blocks[after].ins.iter().any(|ins| ins.defs().contains(&d2)) {
            f.blocks[after].ins.iter_mut().flat_map(Ins::uses_mut).filter(|v| **v == d).for_each(|v| *v = d2);
            f.blocks[b].ins.pop();
            f.blocks[b].term = Term::Jmp(after);
            continue;
        }
        *f.blocks[b].ins.last_mut().expect("a check's") = Ins::Mov { dst: d, src: Op::R(d2) };
        f.blocks[b].term = Term::Jmp(checks[&b].3);
    }
    f.clean();
}

/// An address worked out by a `lea` for one instruction after it in its block, which uses it only
/// as the base of its memory operands: those are the `lea`'s address itself (`mov dword [rax+4], 7`
/// for `lea rcx, [rax+4]` / `mov dword [rcx], 7`), its registers unchanged in between. Loops
/// unrolled through an array make those.
fn folded_addresses(f: &mut Func) {
    let (reads, writes) = counts(f);
    for b in f.order.clone() {
        let ins = &mut f.blocks[b].ins;
        let mut i = 0;
        while i < ins.len() {
            // (or a number added to an address, which is one)
            let (t, place) = match &ins[i] {
                Ins::Lea { dst, addr } => (*dst, addr.clone()),
                Ins::Bin { op: BinOp::Add, wide: true, dst, a, b: Op::I(c) } => (*dst, Addr::at(Base::Reg(*a), *c)),
                Ins::Bin { op: BinOp::Sub, wide: true, dst, a, b: Op::I(c) } if fits(-*c) => (*dst, Addr::at(Base::Reg(*a), -*c)),
                _ => {
                    i += 1;
                    continue;
                }
            };
            let user = (i + 1..ins.len()).find(|j| ins[*j].uses().contains(&t));
            let mut registers: Vec<V> = Vec::new();
            place.uses(&mut registers);
            let folded = user.filter(|j| {
                f.wide[t] && reads[t] == 1 && writes[t] == 1 && !ins[i + 1..*j].iter().any(|between| between.defs().iter().any(|d| registers.contains(d) || *d == t))
            });
            match folded {
                Some(j) if fold_address(&mut ins[j], t, &place) => {
                    ins.remove(i);
                }
                // (and for the faster code, for up to four instructions: a table's row read a column
                // at a time, `[base+index*8+8]`, costs no `lea`)
                _ if !f.small && place.index.is_some() && f.wide[t] && (2..=4).contains(&reads[t]) && writes[t] == 1 => {
                    let users: Vec<usize> = (i + 1..ins.len()).filter(|j| ins[*j].uses().contains(&t)).collect();
                    let whole = users.iter().map(|j| ins[*j].uses().iter().filter(|u| **u == t).count() as u64).sum::<u64>() == reads[t] as u64;
                    let last = users.last().copied().unwrap_or(i);
                    let steady = !ins[i + 1..last.max(i + 1)].iter().any(|between| between.defs().iter().any(|d| registers.contains(d)));
                    let mut made: Vec<Ins> = users.iter().map(|j| ins[*j].clone()).collect();
                    if whole && steady && made.iter_mut().all(|user| fold_address(user, t, &place)) {
                        for (j, new) in users.into_iter().zip(made) {
                            ins[j] = new;
                        }
                        ins.remove(i);
                    } else {
                        i += 1;
                    }
                }
                _ => i += 1,
            }
        }
    }
}

/// The same for a table's row that the math's first stages read in more than one block, `[base+index*8]`
/// each time, of registers written once.
fn rows_read(f: &mut Func) {
    let (reads, writes) = counts(f);
    for b in f.order.clone() {
        let mut i = 0;
        while i < f.blocks[b].ins.len() {
            i += 1;
            let Ins::Lea { dst: t, addr: place } = f.blocks[b].ins[i - 1].clone() else { continue };
            let mut registers = Vec::new();
            place.uses(&mut registers);
            if place.index.is_none() || !(2..=4).contains(&reads[t]) || writes[t] != 1 || registers.iter().any(|r| writes[*r] != 1) || !matches!(place.base, Base::Reg(_)) {
                continue;
            }
            let mut other = Vec::new();
            let mut found = 0;
            for &from in &f.order {
                for (at, ins) in f.blocks[from].ins.iter().enumerate() {
                    let uses = ins.uses().iter().filter(|u| **u == t).count() as u64;
                    let mut new = ins.clone();
                    if uses > 0 && fold_address(&mut new, t, &place) {
                        found += uses;
                        other.push((from, at, new));
                    }
                }
            }
            if found == reads[t] as u64 {
                for (from, at, new) in other {
                    f.blocks[from].ins[at] = new;
                }
                f.blocks[b].ins.remove(i - 1);
                i -= 1;
            }
        }
    }
}

/// What the test of the range of an exponential's kk adds to its steps, a whole number of times its
/// table's 1024 rows (`__sf_whole(kk, 1017856)`).
const STEPS_OFF: i64 = 994 * 1024;

/// What `math.sf`'s `__sf_fine_test` gives for 1, by its bits.
const FINE_TEST: u64 = 0x3F67_FFFF_FFFF_FF00;

/// Instruction `ins`'s memory operands based on `t` made from address `place` instead (see
/// `folded_addresses`), if `ins` uses `t` only so and each can be written that way.
fn fold_address(ins: &mut Ins, t: V, place: &Addr) -> bool {
    let uses = ins.uses().iter().filter(|u| **u == t).count();
    let addrs = ins.addrs_mut();
    let bases = addrs.iter().filter(|a| a.base == Base::Reg(t)).count();
    let fine = addrs.iter().all(|a| {
        !matches!(a.index, Some((i, _)) if i == t)
            && (a.base != Base::Reg(t)
                || (fits(a.disp + place.disp) && (a.index.is_none() || place.index.is_none()) && (a.index.is_none() || !matches!(place.base, Base::Symbol(_)))))
    });
    if uses == 0 || uses != bases || !fine {
        return false;
    }
    for a in addrs {
        if a.base == Base::Reg(t) {
            *a = Addr { base: place.base.clone(), index: a.index.or(place.index), disp: a.disp + place.disp };
        }
    }
    true
}

/// The address of a place in the frame or of a global is never null: a null check of a register
/// that only ever holds one (written once, by a `lea` or a copy of such a register) goes. A
/// function's code put in place of a call given `&s` checks `s`'s address that way.
fn addresses_not_null(f: &mut Func) {
    let (_, writes) = counts(f);
    let mut place = vec![false; f.wide.len()];
    loop {
        let mut more = false;
        // (the blocks the code can get to, which `counts` counts)
        for &b in &f.order {
            for ins in &f.blocks[b].ins {
                let found = match ins {
                    Ins::Lea { dst, addr: Addr { base: Base::Slot(_) | Base::Incoming(_) | Base::Symbol(_), index: None, .. } } => Some(*dst),
                    Ins::Mov { dst, src: Op::R(src) } if place[*src] => Some(*dst),
                    _ => None,
                };
                if let Some(v) = found
                    && writes[v] == 1
                    && !place[v]
                {
                    place[v] = true;
                    more = true;
                }
            }
        }
        if !more {
            break;
        }
    }
    for block in &mut f.blocks {
        block.ins.retain(|ins| !matches!(ins, Ins::Null { src, .. } if place[*src]));
    }
}

/// Work a loop does the same in every round is done once, before it. In each loop, the blocks
/// every round goes through first (the one it's entered through, `Func::heads`, which runs even
/// when the loop makes no rounds, and those it goes straight on to) give up what they work out
/// from values made outside the loop:
/// arithmetic, reads of memory nothing in the loop can change, and checks (in their order, and
/// only before anything that stays and could be seen or fail: what fails before the loop failed
/// in its first round, with nothing done before it). Those go to a new block the loop is
/// entered through. Loops inside others first, so what they give up can go on out.
/// A value read in each round of a loop from the place the round before wrote it to: read once,
/// before the loop. Heap sort's `a[root]`: each round compares it with the larger child, swaps
/// the two (`a[root] = a[child]; a[child] = <what a[root] held>`) and goes on with `root =
/// child`, so the value read at `a[root]` is the same in every round, and a read just after the
/// write of the same place would wait for it. It holds where
/// - the read is `v = [base + i * scale + disp]`, `i` made from `x` (`Ext`, or a `Range` that
///   checks nothing), `base` the same in every round, `v` set nowhere else, and nothing writes
///   memory in a round before the read, which every round that goes on to the next makes
/// - the block that goes back to the loop's start (its only one) stores `v` itself to `[base +
///   j * scale + disp]`, `j` made the same way from `y` (or from a copy of `y`: an inlined
///   `swap(a, root, child)`'s `j = child`), then sets `x = y`, `y` unchanged from where `j` was
///   made, and writes no memory after the store; `x` is set nowhere else in the loop.
fn carried_loads(f: &mut Func) {
    let (_, writes) = counts(f);
    let reads_only = |ins: &Ins| ins.pure() || matches!(ins, Ins::Load { .. } | Ins::FLoad { .. } | Ins::BinMem { .. } | Ins::Set { .. } | Ins::Cmov { .. });
    for head in f.heads.clone() {
        if !f.order.contains(&head) {
            continue;
        }
        let mut preds: HashMap<B, Vec<B>> = HashMap::default();
        for &b in &f.order {
            for to in f.blocks[b].term.targets() {
                preds.entry(to).or_default().push(b);
            }
        }
        // the loop's blocks (see `hoist`)
        let mut around = HashSet::from_iter([head]);
        let mut todo = vec![f.order[0]];
        while let Some(b) = todo.pop() {
            if around.insert(b) {
                todo.extend(f.blocks[b].term.targets());
            }
        }
        let mut body = HashSet::from_iter([head]);
        let mut todo: Vec<B> = preds[&head].iter().copied().filter(|p| !around.contains(p)).collect();
        while let Some(b) = todo.pop() {
            if body.insert(b) {
                todo.extend(preds.get(&b).into_iter().flatten().copied());
            }
        }
        let outside: Vec<B> = preds[&head].iter().copied().filter(|p| around.contains(p) && *p != head).collect();
        let latches: Vec<B> = preds[&head].iter().copied().filter(|p| body.contains(p)).collect();
        let (&[latch], false) = (&latches[..], outside.is_empty()) else { continue };
        // (where each register is set in the loop)
        let mut set_in: HashMap<V, Vec<(B, usize)>> = HashMap::default();
        for &b in &body {
            for (k, ins) in f.blocks[b].ins.iter().enumerate() {
                for d in ins.defs() {
                    set_in.entry(d).or_default().push((b, k));
                }
            }
        }
        let latch_ins = &f.blocks[latch].ins;
        // the latch's last write of memory: a store of `v`
        let Some(s) = latch_ins.iter().rposition(|ins| !reads_only(ins)) else { continue };
        let Ins::Store { addr: stored, src: Op::R(v), size } = &latch_ins[s] else { continue };
        let (stored, v, size) = (stored.clone(), *v, *size);
        let (Base::Reg(base), Some((at_y, scale))) = (&stored.base, stored.index) else { continue };
        let base = *base;
        if set_in.contains_key(&base) || writes[v] != 1 {
            continue;
        }
        // (an index made once in the loop from one register: where, and from what)
        let made_from = |at: V| match set_in.get(&at).map(|s| &s[..]) {
            Some([(b, k)]) => match &f.blocks[*b].ins[*k] {
                Ins::Ext { src, .. } | Ins::Range { src, checked: false, .. } => Some((*b, *k, *src)),
                _ => None,
            },
            _ => None,
        };
        let Some((y_block, y_at, y)) = made_from(at_y) else { continue };
        // (`y`, or what it's a copy of, made once in the loop)
        let copied = match set_in.get(&y).map(|s| &s[..]) {
            Some([(b, k)]) => match &f.blocks[*b].ins[*k] {
                Ins::Mov { src: Op::R(w), .. } => Some((*b, *k, *w)),
                _ => None,
            },
            _ => None,
        };
        // the copy `x = y` (or `x = w`) after the store
        let Some(copy) = latch_ins[s..].iter().position(|ins| matches!(ins, Ins::Mov { src: Op::R(z), .. } if *z == y || copied.is_some_and(|(_, _, w)| w == *z))).map(|k| k + s) else { continue };
        let Ins::Mov { dst: x, src: Op::R(z) } = latch_ins[copy] else { continue };
        if set_in.get(&x).map(Vec::len) != Some(1) {
            continue;
        }
        // (what the copy reads unchanged from where the address was made from it, or where `y`
        // was copied from it, to the copy: in the latch, or in a block whose only way on is to
        // the latch, which only it comes into)
        let (from_block, from_at) = match copied {
            Some((b, k, w)) if w == z => (b, k),
            _ => (y_block, y_at),
        };
        let unchanged = |r: V, (b, k): (B, usize), to: usize| {
            let kept = |from: &[Ins]| !from.iter().any(|ins| ins.defs().contains(&r));
            if b == latch {
                k < to && kept(&latch_ins[k + 1..to])
            } else {
                preds.get(&latch).is_some_and(|p| p == &vec![b]) && kept(&f.blocks[b].ins[k + 1..]) && kept(&latch_ins[..to])
            }
        };
        if !unchanged(z, (from_block, from_at), copy) || (z != y && !unchanged(y, (y_block, y_at), s)) {
            continue;
        }
        // the read of `v`: every block before it in a round writing no memory, and the latch
        // reached only through its block
        let Some(&(read_block, read_at)) = set_in.get(&v).and_then(|s| s.first()) else { continue };
        let Ins::Load { addr: read, size: read_size, signed, .. } = &f.blocks[read_block].ins[read_at] else { continue };
        let (read, read_size, signed) = (read.clone(), *read_size, *signed);
        let Some((at_x, read_scale)) = read.index else { continue };
        if read.base != Base::Reg(base) || read_scale != scale || read.disp != stored.disp || read_size != size || size < 4 {
            continue;
        }
        let Some((x_block, x_at, from_x)) = made_from(at_x) else { continue };
        if from_x != x || x_block != read_block || x_at > read_at || (read_block == latch && read_at > s) {
            continue;
        }
        let mut reach = HashSet::default();
        let mut todo = vec![head];
        while let Some(b) = todo.pop() {
            if b != read_block && body.contains(&b) && reach.insert(b) {
                todo.extend(f.blocks[b].term.targets());
            }
        }
        if reach.contains(&latch) || (read_block != latch && !preds.get(&latch).is_some_and(|p| p == &vec![read_block])) {
            continue;
        }
        if reach.iter().any(|b| !f.blocks[*b].ins.iter().all(reads_only)) || !f.blocks[read_block].ins[..read_at].iter().all(reads_only) {
            continue;
        }
        // read before the loop, from where `x` says then
        let (first_at, held) = (f.fresh(true, false), f.fresh(f.wide[v], false));
        let mut made = f.blocks[x_block].ins[x_at].clone();
        if let Ins::Ext { dst, src } | Ins::Range { dst, src, .. } = &mut made {
            (*dst, *src) = (first_at, x);
        }
        let before = vec![made, Ins::Load { dst: held, addr: Addr { base: Base::Reg(base), index: Some((first_at, scale)), disp: read.disp }, size, signed }];
        f.blocks[read_block].ins[read_at] = Ins::Mov { dst: v, src: Op::R(held) };
        let weight = (f.blocks[head].weight / 8).max(1);
        f.blocks.push(Block { ins: before, term: Term::Jmp(head), weight });
        let pre = f.blocks.len() - 1;
        for p in &outside {
            match &mut f.blocks[*p].term {
                Term::Jmp(to) if *to == head => *to = pre,
                Term::Br { yes, no, .. } => {
                    for to in [yes, no] {
                        if *to == head {
                            *to = pre;
                        }
                    }
                }
                _ => {}
            }
        }
        let at = f.order.iter().position(|b| *b == head).unwrap();
        f.order.insert(at, pre);
    }
}

fn hoist(f: &mut Func) {
    let (_, writes) = counts(f);
    // (a table's address is worth a register through a loop: made each time round, it's one of the few
    // instructions a cycle can start; where registers run out, it's made again: see `spill`)
    let small = f.small;
    // (frame places whose address is taken: a store through a pointer may be to them; and the
    // registers that only ever hold a copy of another that's written once)
    let mut addressed = HashSet::default();
    let mut copies: HashMap<V, V> = HashMap::default();
    // (the blocks the code can get to, which `counts` counts)
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            match ins {
                Ins::Lea { addr: Addr { base: Base::Slot(slot), .. }, .. } => {
                    addressed.insert(*slot);
                }
                Ins::Mov { dst, src: Op::R(src) } if writes[*dst] == 1 && writes[*src] == 1 && dst != src => {
                    copies.insert(*dst, *src);
                }
                _ => {}
            }
        }
    }
    for head in f.heads.clone().into_iter().rev() {
        if !f.order.contains(&head) {
            continue;
        }
        let mut preds: HashMap<B, Vec<B>> = HashMap::default();
        for &b in &f.order {
            for to in f.blocks[b].term.targets() {
                preds.entry(to).or_default().push(b);
            }
        }
        // the loop: the blocks on a way back to its head that can only be reached through it
        let mut around = HashSet::from_iter([head]);
        let mut todo = vec![f.order[0]];
        while let Some(b) = todo.pop() {
            if around.insert(b) {
                todo.extend(f.blocks[b].term.targets());
            }
        }
        let mut body = HashSet::from_iter([head]);
        let mut todo: Vec<B> = preds[&head].iter().copied().filter(|p| !around.contains(p)).collect();
        while let Some(b) = todo.pop() {
            if body.insert(b) {
                todo.extend(preds.get(&b).into_iter().flatten().copied());
            }
        }
        let outside: Vec<B> = preds[&head].iter().copied().filter(|p| around.contains(p) && *p != head).collect();
        if outside.is_empty() {
            continue;
        }
        let math = body.iter().any(|b| f.blocks[*b].ins.iter().any(Ins::math));
        // what the loop changes
        let mut defined = vec![false; f.wide.len()];
        let (mut calls, mut anywhere) = (false, false);
        let (mut slots, mut symbols) = (HashSet::default(), HashSet::default());
        for &b in &body {
            for ins in &f.blocks[b].ins {
                for d in ins.defs() {
                    defined[d] = true;
                }
                match ins {
                    ins if ins.math() => {}
                    Ins::Call { .. } | Ins::Params(_) => calls = true,
                    Ins::Store { addr, .. } | Ins::MemBin { addr, .. } | Ins::Move16 { to: addr, .. } | Ins::FStore { addr, .. } | Ins::PairStore { addr, .. } => match &addr.base {
                        Base::Slot(slot) => {
                            slots.insert(*slot);
                        }
                        Base::Symbol(symbol) => {
                            symbols.insert(symbol.clone());
                        }
                        Base::Reg(_) | Base::Incoming(_) => anywhere = true,
                    },
                    Ins::Utf8 { .. } => anywhere = true,
                    Ins::Vector(k) if !k.stores.is_empty() => anywhere = true,
                    _ => {}
                }
            }
        }
        let unchanged = |addr: &Addr| {
            !calls
                && match &addr.base {
                    Base::Slot(slot) => !slots.contains(slot) && !(anywhere && addressed.contains(slot)),
                    Base::Symbol(symbol) => !symbols.contains(symbol) && !anywhere,
                    Base::Reg(_) | Base::Incoming(_) => !anywhere && symbols.is_empty() && slots.iter().all(|s| !addressed.contains(s)),
                }
        };
        // the blocks every round goes through first, one after the other
        let mut chain = vec![head];
        while let Term::Jmp(to) = f.blocks[*chain.last().unwrap()].term
            && to != head
            && body.contains(&to)
            && preds[&to].len() == 1
            && !chain.contains(&to)
        {
            chain.push(to);
        }
        let mut moved = Vec::new();
        // (a number, or an address made of none, costs nothing where it's used, and would take a
        // register: one goes only with what's made from it, see below; where each was)
        let mut remade_from: Vec<(usize, B)> = Vec::new();
        // (whether nothing that could be seen or fail has stayed in the loop so far)
        let mut first = true;
        for &b in &chain {
            let mut kept = Vec::new();
            for ins in std::mem::take(&mut f.blocks[b].ins) {
                let outer = !ins.uses().iter().any(|v| defined[*v]) && ins.defs().iter().all(|d| writes[*d] == 1);
                let goes = outer
                    && match &ins {
                        ins if ins.pure() => true,
                        Ins::Load { addr, .. } => first && unchanged(addr),
                        // (a float for one of Surf's math functions, which then goes too: C's
                        // may set `errno`, so a C compiler leaves them)
                        Ins::FLoad { addr, .. } => first && math && unchanged(addr),
                        ins if ins.math() => true,
                        Ins::Range { .. } | Ins::Null { .. } | Ins::Zero { .. } => first,
                        _ => false,
                    };
                if goes {
                    for d in ins.defs() {
                        defined[d] = false;
                    }
                    if matches!(ins, Ins::FLoad { .. }) || remade(&ins) && !long(&ins) && (small || !matches!(&ins, Ins::Lea { addr: Addr { base: Base::Symbol(_), .. }, .. })) {
                        remade_from.push((moved.len(), b));
                    }
                    moved.push(ins);
                } else {
                    // (what's stored before a check can't be seen if the check fails: the program
                    // stops there; so a check after stores can still go before the loop. Not after
                    // a call, which may print)
                    first &= ins.pure() || ins.math() || matches!(ins, Ins::Load { .. } | Ins::FLoad { .. } | Ins::Store { .. } | Ins::FStore { .. } | Ins::MemBin { .. });
                    kept.push(ins);
                }
            }
            f.blocks[b].ins = kept;
        }
        // (arithmetic can't fail or be seen: what the rest of the loop works out from values
        // made outside it goes too, though a round may not get there)
        let rest: Vec<B> = f.order.iter().copied().filter(|b| body.contains(b) && !chain.contains(b)).collect();
        // (a call of Surf's math goes too where the first round is sure to come to it, and a load
        // for one if nothing in the loop could stop the program first)
        let safe = math && body.iter().all(|b| f.blocks[*b].ins.iter().all(|ins| ins.pure() || ins.math() || matches!(ins, Ins::Load { .. } | Ins::FLoad { .. } | Ins::Store { .. } | Ins::FStore { .. } | Ins::MemBin { .. })));
        let sure_of = |b: B, f: &Func| {
            let mut seen = HashSet::from_iter([head]);
            let mut todo = vec![head];
            while let Some(x) = todo.pop() {
                for to in f.blocks[x].term.targets() {
                    if to == head || !body.contains(&to) {
                        return false;
                    }
                    if to != b && seen.insert(to) {
                        todo.push(to);
                    }
                }
            }
            true
        };
        for b in rest {
            // (what only a call hardly ever made is given stays with it, in no register)
            if rare(&f.blocks[b]) {
                continue;
            }
            let certain = math && sure_of(b, f);
            let mut kept = Vec::new();
            for ins in std::mem::take(&mut f.blocks[b].ins) {
                let may = ins.pure()
                    || certain
                        && match &ins {
                            Ins::FLoad { addr, .. } => safe && unchanged(addr),
                            ins => ins.math(),
                        };
                let goes = may && !ins.uses().iter().any(|v| defined[*v]) && ins.defs().iter().all(|d| writes[*d] == 1);
                if goes {
                    for d in ins.defs() {
                        defined[d] = false;
                    }
                    if matches!(ins, Ins::FLoad { .. }) || remade(&ins) && !long(&ins) && (small || !matches!(&ins, Ins::Lea { addr: Addr { base: Base::Symbol(_), .. }, .. })) {
                        remade_from.push((moved.len(), b));
                    }
                    moved.push(ins);
                } else {
                    kept.push(ins);
                }
            }
            f.blocks[b].ins = kept;
        }
        // (a number or an address that nothing gone with it is made from goes back, to the start
        // of its block)
        let used: HashSet<V> = moved.iter().flat_map(Ins::uses).collect();
        let mut back: Vec<(usize, B)> = remade_from.into_iter().filter(|(i, _)| !moved[*i].defs().iter().any(|d| used.contains(d))).collect();
        back.sort();
        for &(i, b) in back.iter().rev() {
            let ins = moved.remove(i);
            f.blocks[b].ins.insert(0, ins);
        }
        // (the same long number, wanted in several places, once)
        let mut numbers: HashMap<(i64, bool), V> = HashMap::default();
        let mut same: HashMap<V, V> = HashMap::default();
        moved.retain(|ins| match ins {
            Ins::Mov { dst, src: Op::I(c) } if long(ins) => match numbers.get(&(*c, f.wide[*dst])) {
                Some(first) => {
                    same.insert(*dst, *first);
                    false
                }
                None => {
                    numbers.insert((*c, f.wide[*dst]), *dst);
                    true
                }
            },
            _ => true,
        });
        if !same.is_empty() {
            let renamed = |v: &mut V| *v = same.get(v).copied().unwrap_or(*v);
            for ins in &mut moved {
                ins.uses_mut().into_iter().for_each(renamed);
            }
            for &b in &f.order {
                for ins in &mut f.blocks[b].ins {
                    ins.uses_mut().into_iter().for_each(renamed);
                }
                f.blocks[b].term.uses_mut().into_iter().for_each(renamed);
            }
        }
        if moved.is_empty() {
            continue;
        }
        // (the same checks elsewhere in the loop are made already: of the same value, or of a
        // copy of it)
        let root = |mut v: V| {
            for _ in 0..copies.len() {
                match copies.get(&v) {
                    Some(&from) => v = from,
                    None => break,
                }
            }
            v
        };
        let mut nulls = HashSet::default();
        let mut zeros = HashSet::default();
        let mut ranges = HashMap::default();
        for ins in &moved {
            match ins {
                Ins::Null { src, .. } => {
                    nulls.insert(root(*src));
                }
                Ins::Zero { src, .. } => {
                    zeros.insert(root(*src));
                }
                Ins::Range { dst, src, len, .. } => {
                    ranges.insert((root(*src), *len), *dst);
                }
                _ => {}
            }
        }
        for &b in &body {
            for ins in &mut f.blocks[b].ins {
                if let Ins::Range { dst, src, len, .. } = ins
                    && let Some(made) = ranges.get(&(root(*src), *len))
                {
                    *ins = Ins::Mov { dst: *dst, src: Op::R(*made) };
                }
            }
            f.blocks[b].ins.retain(|ins| !matches!(ins, Ins::Null { src, .. } if nulls.contains(&root(*src))) && !matches!(ins, Ins::Zero { src, .. } if zeros.contains(&root(*src))));
        }
        let weight = (f.blocks[head].weight / 8).max(1);
        f.blocks.push(Block { ins: moved, term: Term::Jmp(head), weight });
        let pre = f.blocks.len() - 1;
        // (the new block goes after the one way in, which jumps to it, if it's a jump: a loop
        // tested first is entered by a jump to its test, at its end, and its last block would
        // have to jump over the new block in every round)
        let after = match outside[..] {
            [only] if matches!(f.blocks[only].term, Term::Jmp(_)) => Some(only),
            _ => None,
        };
        for p in outside {
            match &mut f.blocks[p].term {
                Term::Jmp(to) if *to == head => *to = pre,
                Term::Br { yes, no, .. } => {
                    for to in [yes, no] {
                        if *to == head {
                            *to = pre;
                        }
                    }
                }
                _ => {}
            }
        }
        let at = match after {
            Some(p) => f.order.iter().position(|b| *b == p).unwrap() + 1,
            None => f.order.iter().position(|b| *b == head).unwrap(),
        };
        f.order.insert(at, pre);
    }
}

/// The program's ints that are globals whose address is never taken (`&g` nowhere): only code
/// that names one reads or changes it, so a loop that calls nothing can keep it in a register
/// (see `promote`). Their symbols.
pub(super) fn private_globals(cg: &CodeGen, nodes: &[IRNode]) -> HashSet<String> {
    fn walk(e: &Expr, taken: &mut HashSet<String>) {
        if let Expr::Unary { op: Token::Ampersand, expr } = e
            && let Expr::Variable(v) = &**expr
        {
            taken.insert(v.clone());
        }
        for c in children(e) {
            walk(c, taken);
        }
    }
    let taken = crate::fast::parts(nodes, |part| {
        let mut taken = HashSet::default();
        top_exprs(part, &mut |e| walk(e, &mut taken));
        taken
    });
    let taken: HashSet<String> = taken.into_iter().flatten().collect();
    cg.globals
        .iter()
        .filter(|g| g.kind == VarKind::Int && !taken.contains(&g.name) && matches!(cg.types.var(&g.name).resolved(), Ty::Int | Ty::U32 | Ty::Char | Ty::I64 | Ty::U64))
        .map(|g| g.symbol.clone())
        .chain(whole_globals(cg, nodes))
        .collect()
}

/// The program's 64-bit numbers that are globals named only for the whole number (see
/// `wide_uses`), nowhere for their address. Their symbols.
fn whole_globals(cg: &CodeGen, nodes: &[IRNode]) -> Vec<String> {
    let (mut all, mut whole) = (HashMap::default(), HashMap::default());
    let eight = |g: &str| matches!(cg.types.var(g).resolved(), Ty::Array(of, 8) if of.is_byte());
    let asked: HashSet<&str> = cg.globals.iter().map(|g| g.name.as_str()).filter(|g| eight(g)).collect();
    if asked.is_empty() {
        return Vec::new();
    }
    let outside: Vec<IRNode> = nodes.iter().filter(|n| !matches!(n, IRNode::Function { .. })).cloned().collect();
    let found = crate::fast::parts(nodes, |part| {
        let mut found = Vec::new();
        for n in part {
            if let IRNode::Function { body, .. } = n {
                found.push(wide_uses(body, true));
            }
        }
        found.iter_mut().for_each(|(a, w)| {
            a.retain(|name, _| asked.contains(name.as_str()));
            w.retain(|name, _| asked.contains(name.as_str()));
        });
        found
    });
    for (a, w) in found.into_iter().flatten().chain([wide_uses(&outside, true)]) {
        a.into_iter().for_each(|(name, n)| *all.entry(name).or_insert(0) += n);
        w.into_iter().for_each(|(name, n)| *whole.entry(name).or_insert(0) += n);
    }
    cg.globals.iter().filter(|g| eight(&g.name) && whole.contains_key(&g.name) && all.get(&g.name) == whole.get(&g.name)).map(|g| g.symbol.clone()).collect()
}

/// The private globals (see `private_globals`, by symbol) a call of each of the program's
/// functions (by symbol) may read or change: those its code names, and those of what it calls;
/// and those a call of anything else may (a C function's, a lambda's, a function called where its
/// address is kept): those of every function whose address is taken, as a lambda's, a cell's
/// drop. In a program that starts threads, every call may: another thread may change a global
/// while this one waits for a lock, or once it has taken it.
pub(super) fn touched_globals(cg: &CodeGen, nodes: &[IRNode]) -> (HashMap<String, HashSet<String>>, HashSet<String>) {
    let symbols: HashMap<&str, &str> = cg.globals.iter().filter(|g| cg.private_globals.contains(&g.symbol)).map(|g| (g.name.as_str(), g.symbol.as_str())).collect();
    let functions: HashSet<&str> = nodes.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(name.as_str()) } else { None }).collect();
    fn assigned(nodes: &[IRNode], out: &mut HashSet<String>) {
        for node in nodes {
            match node {
                IRNode::Assign { name, .. } => {
                    out.insert(name.clone());
                }
                IRNode::Loop { body, step, .. } => {
                    assigned(body, out);
                    assigned(step, out);
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    assigned(then_branch, out);
                    assigned(else_branch.as_deref().unwrap_or_default(), out);
                }
                _ => {}
            }
        }
    }
    // (and the functions whose addresses it takes: `__sf_fn_address("f")`, a function value)
    fn names(e: &Expr, out: &mut HashSet<String>) {
        match e {
            Expr::Variable(v) => {
                out.insert(v.clone());
            }
            Expr::Call { name, args } if name == crate::frontend::lower::FN_ADDRESS => {
                if let [Expr::Literal(Literal::String(function))] = &args[..] {
                    out.insert(function.clone());
                }
            }
            _ => {}
        }
        for c in children(e) {
            names(c, out);
        }
    }
    // each function's own: the globals it names, what it calls, whether it calls anything else
    let (program, target) = (cg.functions, cg.d.target);
    let found = crate::fast::parts(nodes, |part| {
        let mut own: Vec<(&str, HashSet<String>, HashSet<String>, bool)> = Vec::new();
        let mut taken: HashSet<String> = HashSet::default();
        for node in part {
            let IRNode::Function { name, body, .. } = node else { continue };
            let mut named = HashSet::default();
            assigned(body, &mut named);
            top_exprs(body, &mut |e| names(e, &mut named));
            let mut calls = HashSet::default();
            each_call(body, &mut |called| {
                let called = callee_of(program, target, called);
                if !calls.contains(called) {
                    calls.insert(called.to_string());
                }
            });
            // (a function named but not called: its address is kept)
            taken.extend(named.iter().filter(|n| functions.contains(n.as_str())).cloned());
            let other = calls.iter().any(|c| !functions.contains(c.as_str()));
            let globals: HashSet<String> = named.iter().filter_map(|n| symbols.get(n.as_str()).map(|s| s.to_string())).collect();
            own.push((name.as_str(), globals, calls, other));
        }
        (own, taken)
    });
    let mut own: Vec<(&str, HashSet<String>, HashSet<String>, bool)> = Vec::new();
    let mut taken: HashSet<String> = HashSet::default();
    for (o, t) in found {
        own.extend(o);
        taken.extend(t);
    }
    if own.iter().any(|(_, _, calls, _)| calls.contains("__sf_blocks_shared")) {
        let all: HashSet<String> = symbols.values().map(|s| s.to_string()).collect();
        return (own.iter().map(|(name, ..)| (cg.d.function_symbol(name), all.clone())).collect(), all);
    }
    let mut touched: HashMap<&str, HashSet<String>> = own.iter().map(|(name, globals, ..)| (*name, globals.clone())).collect();
    let mut elsewhere: HashSet<String> = HashSet::default();
    loop {
        let mut changed = false;
        for (name, _, calls, other) in &own {
            let mut more: HashSet<String> = calls.iter().filter_map(|c| touched.get(c.as_str())).flatten().cloned().collect();
            if *other {
                more.extend(elsewhere.iter().cloned());
            }
            let mine = touched.get_mut(name).expect("each function's");
            for g in more {
                changed |= mine.insert(g);
            }
        }
        for t in &taken {
            for g in touched.get(t.as_str()).into_iter().flatten() {
                changed |= elsewhere.insert(g.clone());
            }
        }
        if !changed {
            break;
        }
    }
    let by_symbol = touched.into_iter().map(|(name, globals)| (cg.d.function_symbol(name), globals)).collect();
    (by_symbol, elsewhere)
}

/// What `promote` keeps in a register: a global int (by its symbol), or a place in the frame
/// whose address no pointer holds (its slot, and the bytes from the slot's start).
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Kept {
    Global(String),
    Frame(usize, i64),
}

/// Whether each of these places in the frame (a slot no pointer reaches, the bytes from its start,
/// how many) may still be read as each block starts, before it's written again whole: one list for
/// each block, by its number.
fn still_read(f: &Func, places: &[(usize, i64, i64)]) -> Vec<Vec<bool>> {
    // what a block does with each first: reads it (true), writes it whole (false), or neither
    let mut first: Vec<Vec<Option<bool>>> = vec![vec![None; places.len()]; f.blocks.len()];
    for &b in &f.order {
        let first = &mut first[b];
        let note = |first: &mut Vec<Option<bool>>, slot: usize, bytes: Option<(i64, i64)>, writes: bool| {
            for (i, (at, from, size)) in places.iter().enumerate() {
                if *at != slot || first[i].is_some() {
                    continue;
                }
                let (start, end) = bytes.unwrap_or((i64::MIN, i64::MAX));
                if writes {
                    if start <= *from && from + size <= end {
                        first[i] = Some(false);
                    }
                } else if start < from + size && *from < end {
                    first[i] = Some(true);
                }
            }
        };
        for ins in &f.blocks[b].ins {
            match ins {
                Ins::Load { addr: Addr { base: Base::Slot(slot), index: None, disp }, size, .. } => note(first, *slot, Some((*disp, disp + i64::from(*size))), false),
                Ins::FLoad { addr: Addr { base: Base::Slot(slot), index: None, disp }, single, .. } => note(first, *slot, Some((*disp, disp + if *single { 4 } else { 8 })), false),
                Ins::Store { addr: Addr { base: Base::Slot(slot), index: None, disp }, size, .. } => note(first, *slot, Some((*disp, disp + i64::from(*size))), true),
                Ins::FStore { addr: Addr { base: Base::Slot(slot), index: None, disp }, single, .. } => note(first, *slot, Some((*disp, disp + if *single { 4 } else { 8 })), true),
                // (a store at an index may not write it, and reads nothing)
                Ins::Store { .. } | Ins::FStore { .. } => {}
                Ins::Vector(_) => first.iter_mut().filter(|x| x.is_none()).for_each(|x| *x = Some(true)),
                other => {
                    if let Ins::Call { kept, .. } = other {
                        for (slot, ..) in kept.iter().flatten() {
                            note(first, *slot, None, false);
                        }
                    }
                    if let Ins::Utf8 { slot, .. } = other {
                        note(first, *slot, None, false);
                    }
                    for addr in other.clone().addrs_mut() {
                        if let Base::Slot(slot) = addr.base {
                            note(first, slot, None, false);
                        }
                    }
                }
            }
        }
        if let Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } = &f.blocks[b].term
            && let Base::Slot(slot) = addr.base
        {
            note(first, slot, None, false);
        }
    }
    let mut live: Vec<Vec<bool>> = first.iter().map(|one| one.iter().map(|x| *x == Some(true)).collect()).collect();
    loop {
        let mut changed = false;
        for &b in f.order.iter().rev() {
            for to in f.blocks[b].term.targets() {
                for i in 0..places.len() {
                    if live[to][i] && !live[b][i] && first[b][i].is_none() {
                        live[b][i] = true;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            return live;
        }
    }
}

/// A value a loop reads or changes in memory lives in a register while the loop runs: read before
/// it, written back on each way out of it (its checks that fail end the program, which reads it
/// no more). That's a global int that's `private` (see `private_globals`), in a loop that calls
/// nothing, or an int or a float in a place in the frame no pointer can reach (see
/// `escaping_places`: nothing the loop calls can either), each read and written whole, by name, in
/// the loop. A place in the frame is read before the loop only if the loop may read it before it
/// writes it, and written back only where it may be read after (see `still_read`): a variable of
/// the loop's body is neither. Loops inside others first, so the reads and writes before and after them can go on
/// out. With `only`, only those places in the frame (and no global). The registers it makes.
fn promote(f: &mut Func, private: &HashSet<String>, touched: &(HashMap<String, HashSet<String>>, HashSet<String>), only: Option<&HashSet<usize>>) -> Vec<V> {
    let escaping = escaping_places(f);
    let mut made = Vec::new();
    for head in f.heads.clone().into_iter().rev() {
        if !f.order.contains(&head) {
            continue;
        }
        let mut preds: HashMap<B, Vec<B>> = HashMap::default();
        for &b in &f.order {
            for to in f.blocks[b].term.targets() {
                preds.entry(to).or_default().push(b);
            }
        }
        // the loop, as in `hoist`
        let mut around = HashSet::from_iter([head]);
        let mut todo = vec![f.order[0]];
        while let Some(b) = todo.pop() {
            if around.insert(b) {
                todo.extend(f.blocks[b].term.targets());
            }
        }
        let mut body = HashSet::from_iter([head]);
        let mut todo: Vec<B> = preds.get(&head).into_iter().flatten().copied().filter(|p| !around.contains(p)).collect();
        while let Some(b) = todo.pop() {
            if body.insert(b) {
                todo.extend(preds.get(&b).into_iter().flatten().copied());
            }
        }
        let outside: Vec<B> = preds.get(&head).into_iter().flatten().copied().filter(|p| around.contains(p) && *p != head).collect();
        if outside.is_empty() {
            continue;
        }
        let key = |addr: &Addr| match addr {
            Addr { base: Base::Symbol(s), index: None, disp: 0 } if private.contains(s) && only.is_none() => Some(Kept::Global(s.clone())),
            Addr { base: Base::Slot(slot), index: None, disp } if !escaping.contains(slot) && only.is_none_or(|only| only.contains(slot)) => Some(Kept::Frame(*slot, *disp)),
            _ => None,
        };
        // what it may keep: each with its bytes and whether it's a float, or None if it can't
        let mut kept: HashMap<Kept, Option<(u8, bool)>> = HashMap::default();
        // (and the bytes each read or write of a place in the frame covers)
        let mut covered: HashMap<usize, Vec<(i64, i64)>> = HashMap::default();
        let mut note = |k: Kept, how: Option<(u8, bool)>, bytes: i64| {
            if let Kept::Frame(slot, disp) = &k {
                covered.entry(*slot).or_default().push((*disp, bytes));
            }
            let entry = kept.entry(k).or_insert(how);
            if how.is_none() || *entry != how {
                *entry = None;
            }
        };
        let (mut calls, mut vector) = (false, false);
        // (the globals the loop's calls may read or change)
        let mut reached: HashSet<&String> = HashSet::default();
        // (how often each is read or written in the loop, and those written)
        let mut accesses: HashMap<Kept, usize> = HashMap::default();
        let mut stored: HashSet<Kept> = HashSet::default();
        let mut passed: HashSet<usize> = HashSet::default();
        // (places in the frame used some other way: an element at an index, a copy of 16 bytes)
        let mut other_ways: HashSet<usize> = HashSet::default();
        let mut touch_other = |addr: &Addr, note: &mut dyn FnMut(Kept, Option<(u8, bool)>, i64)| match &addr.base {
            Base::Symbol(s) => note(Kept::Global(s.clone()), None, 0),
            Base::Slot(slot) => {
                other_ways.insert(*slot);
            }
            _ => {}
        };
        for &b in &body {
            for ins in &f.blocks[b].ins {
                // (a call may pass an argument from where it's kept in the frame: see `spill`)
                if let Ins::Call { kept: from_frame, .. } = ins {
                    passed.extend(from_frame.iter().flatten().map(|(slot, ..)| *slot));
                }
                if let Ins::Call { symbol, .. } = ins {
                    reached.extend(touched.0.get(symbol).unwrap_or(&touched.1));
                }
                match ins {
                    Ins::Call { .. } | Ins::Params(_) => calls = true,
                    Ins::Vector(_) => vector = true,
                    Ins::Load { dst, addr, size, .. } if key(addr).is_some() => {
                        let whole = (*size == 4 && !f.wide[*dst]) || (*size == 8 && f.wide[*dst]);
                        *accesses.entry(key(addr).unwrap()).or_default() += 1;
                        note(key(addr).unwrap(), whole.then_some((*size, false)), i64::from(*size));
                    }
                    Ins::Store { addr, src, size } if key(addr).is_some() => {
                        let whole = match src {
                            Op::R(v) => (*size == 4 && !f.wide[*v]) || (*size == 8 && f.wide[*v]),
                            Op::I(_) => *size == 4 || *size == 8,
                        };
                        *accesses.entry(key(addr).unwrap()).or_default() += 1;
                        stored.insert(key(addr).unwrap());
                        note(key(addr).unwrap(), whole.then_some((*size, false)), i64::from(*size));
                    }
                    Ins::FLoad { addr, single, .. } | Ins::FStore { addr, single, .. } if key(addr).is_some() => {
                        *accesses.entry(key(addr).unwrap()).or_default() += 1;
                        if matches!(ins, Ins::FStore { .. }) {
                            stored.insert(key(addr).unwrap());
                        }
                        note(key(addr).unwrap(), (!single).then_some((8, true)), if *single { 4 } else { 8 });
                    }
                    _ => {
                        for addr in ins.clone().addrs_mut() {
                            touch_other(addr, &mut note);
                        }
                    }
                }
            }
            if let Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } = &f.blocks[b].term {
                touch_other(addr, &mut note);
            }
        }
        if vector {
            continue;
        }
        let mut kept: Vec<(Kept, u8, bool)> = kept.into_iter().filter_map(|(k, how)| how.map(|(size, float)| (k, size, float))).collect();
        kept.retain(|(k, ..)| match k {
            // (one no call in the loop can read or change)
            Kept::Global(symbol) => !calls || !reached.contains(symbol),
            Kept::Frame(slot, _) => !other_ways.contains(slot) && !passed.contains(slot),
        });
        // (a place in the frame whose bytes another read or write in the loop covers some of: no)
        kept.retain(|(k, size, _)| match k {
            Kept::Frame(slot, disp) => covered.get(slot).into_iter().flatten().all(|(d, bytes)| (*d == *disp && *bytes == i64::from(*size)) || *d + *bytes <= *disp || *disp + i64::from(*size) <= *d),
            Kept::Global(_) => true,
        });
        // (for the shorter code, only one the loop reads more than once and doesn't write: one
        // read before the loop for several in it; one it writes is changed where it is, `inc
        // dword [m]`, see `fuse`)
        if f.small {
            kept.retain(|(k, ..)| accesses.get(k).copied().unwrap_or(0) > 1 && !stored.contains(k));
        }
        if kept.is_empty() {
            continue;
        }
        kept.sort();
        let weight = (f.blocks[head].weight / 8).max(1);
        let regs: Vec<(Kept, u8, bool, V)> = kept.into_iter().map(|(k, size, float)| (k, size, float, if float { f.fresh_float(false) } else { f.fresh(size == 8, false) })).collect();
        made.extend(regs.iter().map(|(.., r)| *r));
        let at = |k: &Kept| match k {
            Kept::Global(s) => Addr::at(Base::Symbol(s.clone()), 0),
            Kept::Frame(slot, disp) => Addr { base: Base::Slot(*slot), index: None, disp: *disp },
        };
        let frame: Vec<(usize, i64, i64)> = regs
            .iter()
            .filter_map(|(k, size, ..)| match k {
                Kept::Frame(slot, disp) => Some((*slot, *disp, i64::from(*size))),
                Kept::Global(_) => None,
            })
            .collect();
        let live = still_read(f, &frame);
        let needed = |k: &Kept, b: B| match k {
            Kept::Frame(slot, disp) => frame.iter().position(|(s, d, _)| s == slot && d == disp).is_none_or(|i| live[b][i]),
            Kept::Global(_) => true,
        };
        let held = |addr: &Addr| key(addr).and_then(|k| regs.iter().find(|(kept, ..)| *kept == k).map(|(.., r)| *r));
        // in the loop: the register
        for &b in &body {
            for ins in &mut f.blocks[b].ins {
                let new = match ins {
                    Ins::Load { dst, addr, .. } => held(addr).map(|r| Ins::Mov { dst: *dst, src: Op::R(r) }),
                    Ins::Store { addr, src, .. } => held(addr).map(|r| Ins::Mov { dst: r, src: *src }),
                    Ins::FLoad { dst, addr, .. } => held(addr).map(|r| Ins::FMov { dst: *dst, src: r }),
                    Ins::FStore { addr, src, .. } => held(addr).map(|r| Ins::FMov { dst: r, src: *src }),
                    _ => None,
                };
                if let Some(new) = new {
                    *ins = new;
                }
            }
        }
        let write = |(k, size, float, r): &(Kept, u8, bool, V)| if *float { Ins::FStore { addr: at(k), src: *r, single: false } } else { Ins::Store { addr: at(k), src: Op::R(*r), size: *size } };
        let read = |(k, size, float, r): &(Kept, u8, bool, V)| if *float { Ins::FLoad { dst: *r, addr: at(k), single: false } } else { Ins::Load { dst: *r, addr: at(k), size: *size, signed: true } };
        // the ways out: each written back on the way to a block outside, or before a return from
        // the loop (a global: the frame goes)
        let mut exits: Vec<B> = Vec::new();
        for &b in &f.order {
            if body.contains(&b) {
                if matches!(f.blocks[b].term, Term::Ret(_)) {
                    let stores: Vec<Ins> = regs.iter().filter(|(k, ..)| matches!(k, Kept::Global(_)) && stored.contains(k)).map(write).collect();
                    f.blocks[b].ins.extend(stores);
                }
                for to in f.blocks[b].term.targets() {
                    if !body.contains(&to) && !exits.contains(&to) {
                        exits.push(to);
                    }
                }
            }
        }
        // (a place the loop only reads holds what it held)
        let written: Vec<&(Kept, u8, bool, V)> = regs.iter().filter(|(k, ..)| stored.contains(k)).collect();
        for to in exits.into_iter().filter(|_| !written.is_empty()) {
            let stores: Vec<Ins> = written.iter().filter(|(k, ..)| needed(k, to)).map(|r| write(r)).collect();
            if stores.is_empty() {
                continue;
            }
            f.blocks.push(Block { ins: stores, term: Term::Jmp(to), weight: f.blocks[to].weight });
            let out = f.blocks.len() - 1;
            for &b in &body {
                retarget(&mut f.blocks[b].term, to, out);
            }
            let place = f.order.iter().position(|b| *b == to).unwrap();
            f.order.insert(place, out);
        }
        // the way in: each read first
        let loads = regs.iter().filter(|(k, ..)| needed(k, head)).map(read).collect();
        f.blocks.push(Block { ins: loads, term: Term::Jmp(head), weight });
        let pre = f.blocks.len() - 1;
        let after = match outside[..] {
            [only] if matches!(f.blocks[only].term, Term::Jmp(_)) => Some(only),
            _ => None,
        };
        for p in outside {
            retarget(&mut f.blocks[p].term, head, pre);
        }
        let place = match after {
            Some(p) => f.order.iter().position(|b| *b == p).unwrap() + 1,
            None => f.order.iter().position(|b| *b == head).unwrap(),
        };
        f.order.insert(place, pre);
    }
    made
}

/// Whether `ins` gives its register a value made of no other: a number, or the address of a
/// place in the frame or of a global. That's cheaper made again where it's needed than kept in a
/// register (or in memory, if registers run short).
fn remade(ins: &Ins) -> bool {
    matches!(ins, Ins::Mov { src: Op::I(_), .. } | Ins::Lea { addr: Addr { base: Base::Slot(_) | Base::Symbol(_) | Base::Incoming(_), index: None, .. }, .. })
}

/// A number of more than 32 bits, whose `mov` takes 10 bytes: better kept in a register through a
/// loop than made each time round.
fn long(ins: &Ins) -> bool {
    matches!(ins, Ins::Mov { src: Op::I(c), .. } if i32::try_from(*c).is_err() && u32::try_from(*c).is_err())
}

/// A float number that's only stored (whole, 8 bytes) is stored as the int its bits are: `mov
/// qword [m], 0` for 0.0, `mov r11, bits` / `mov [m], r11` for another, with no vector register.
fn numbers_stored(f: &mut Func) {
    let (reads, writes) = counts(f);
    let mut numbers: HashMap<V, u64> = HashMap::default();
    // (the blocks the code can get to: one it can't may give the same register another number)
    for &b in &f.order {
        let block = &f.blocks[b];
        for ins in &block.ins {
            if let Ins::FConst { dst, bits } = ins
                && reads[*dst] == 1
                && writes[*dst] == 1
            {
                numbers.insert(*dst, *bits);
            }
        }
    }
    let mut stored = HashSet::default();
    for &b in &f.order {
        for ins in &mut f.blocks[b].ins {
            if let Ins::FStore { addr, src, single: false } = ins
                && let Some(bits) = numbers.get(src)
            {
                stored.insert(*src);
                *ins = Ins::Store { addr: addr.clone(), src: Op::I(*bits as i64), size: 8 };
            }
        }
    }
    for &b in &f.order {
        f.blocks[b].ins.retain(|ins| !matches!(ins, Ins::FConst { dst, .. } if stored.contains(dst)));
    }
}

/// A jump on an int's lowest byte, `if (x & 255) < 3`, compares just that: `cmp al, 3`.
fn byte_tests(f: &mut Func) {
    let (reads, _) = counts(f);
    for b in f.order.clone() {
        let block = &mut f.blocks[b];
        // (as an unsigned number)
        if let Term::Br { cc, wide: false, cmp: Cmp::Regs(low, Op::I(c @ 1..=255)), .. } = block.term
            && let Some(Ins::Bin { op: BinOp::And, wide: false, dst, a, b: Op::I(255) }) = block.ins.last()
            && *dst == low
            && reads[low] == 1
        {
            let x = *a;
            block.ins.pop();
            if let Term::Br { cc: test, cmp, .. } = &mut block.term {
                *test = match cc {
                    Cc::L => Cc::B,
                    Cc::Ge => Cc::Ae,
                    Cc::G => Cc::A,
                    Cc::Le => Cc::Be,
                    same => same,
                };
                *cmp = Cmp::Byte(x, c);
            }
        }
    }
}

/// A jump on one bit of an int, `if (x >> n) & 1`, tests it where it is: `bt x, n` / `jc`, rather
/// than shifting, masking and comparing with 0.
fn bit_tests(f: &mut Func) {
    let (reads, _) = counts(f);
    for b in f.order.clone() {
        let block = &mut f.blocks[b];
        let Term::Br { cc: cc @ (Cc::E | Cc::Ne), wide: false, cmp: Cmp::Regs(bit, Op::I(0)), .. } = block.term else { continue };
        let n = block.ins.len();
        // (through a copy read only here: a function's result, its code put in place of the call)
        let (bit, copied) = match block.ins.last() {
            Some(Ins::Mov { dst, src: Op::R(src) }) if *dst == bit && reads[bit] == 1 && reads[*src] == 1 => (*src, 1),
            _ => (bit, 0),
        };
        if n < 1 + copied {
            continue;
        }
        // (`(x >> n) & 1`: one bit)
        if n >= 2 + copied
            && let (Ins::Shift { left: false, wide: false, dst: shifted, a: x, count }, Ins::Bin { op: BinOp::And, wide: false, dst: masked, a: from, b: Op::I(1) }) = (&block.ins[n - copied - 2], &block.ins[n - copied - 1])
            && *masked == bit
            && *from == *shifted
            && reads[*shifted] == 1
            && reads[*masked] == 1
        {
            let (x, count) = (*x, *count);
            block.ins.truncate(n - copied - 2);
            if let Term::Br { cc: test, cmp, .. } = &mut block.term {
                *test = if cc == Cc::E { Cc::Ae } else { Cc::B };
                *cmp = Cmp::Bit(x, count);
            }
            continue;
        }
        // (`x % 8 == 0`, `x & 7 != 0`: whether those bits are 0, whatever the sign)
        let bits = match &block.ins[n - copied - 1] {
            Ins::DivBy { rem: true, dst, a, by, .. } if *dst == bit && reads[bit] == 1 && i64::from(*by as i32).unsigned_abs().is_power_of_two() => Some((*a, (i64::from(*by as i32).unsigned_abs() - 1) as i64)),
            Ins::Bin { op: BinOp::And, wide: false, dst, a, b: Op::I(mask) } if *dst == bit && reads[bit] == 1 && fits(*mask) => Some((*a, *mask)),
            _ => None,
        };
        if let Some((x, mask)) = bits {
            block.ins.truncate(n - copied - 1);
            if let Term::Br { cmp, .. } = &mut block.term {
                *cmp = Cmp::Test(x, mask);
            }
        }
    }
}

/// A number added to a sum, or to a multiplication by 2, 3, 5 or 9, made right before for that
/// alone is part of one `lea`: `lea eax, [rcx+rcx*2+1]` for `3 * n + 1`, `lea eax, [rcx+rcx+1]`
/// for `2 * n + 1`, `lea eax, [rcx+rdx+4]` for `a + b + 4`.
fn leas(f: &mut Func) {
    let (reads, _) = counts(f);
    for b in f.order.clone() {
        let ins = &mut f.blocks[b].ins;
        let mut i = 1;
        while i < ins.len() {
            let made = match (&ins[i - 1], &ins[i]) {
                (first, Ins::Bin { op: op @ (BinOp::Add | BinOp::Sub), wide, dst, a, b: Op::I(c) }) if reads[*a] == 1 && first.defs() == [*a] && f.wide[*dst] == f.wide[*a] => {
                    let c = if *op == BinOp::Add { Some(*c) } else { c.checked_neg() };
                    let addr = match first {
                        Ins::Bin { op: BinOp::Mul, wide: w, a: x, b: Op::I(m @ (3 | 5 | 9)), .. } if w == wide => Some(Addr { base: Base::Reg(*x), index: Some((*x, m - 1)), disp: 0 }),
                        // (`2 * x + 1`: `lea eax, [rcx+rcx+1]`)
                        Ins::Bin { op: BinOp::Mul, wide: w, a: x, b: Op::I(2), .. } | Ins::Shift { left: true, wide: w, a: x, count: Op::I(1), .. } if w == wide => {
                            Some(Addr { base: Base::Reg(*x), index: Some((*x, 1)), disp: 0 })
                        }
                        Ins::Bin { op: BinOp::Add, wide: w, a: x, b: Op::R(y), .. } if w == wide => Some(Addr { base: Base::Reg(*x), index: Some((*y, 1)), disp: 0 }),
                        Ins::Lea { addr: addr @ Addr { base: Base::Reg(_), .. }, .. } => Some(addr.clone()),
                        _ => None,
                    };
                    match (addr, c) {
                        (Some(addr), Some(c)) if fits(addr.disp + c) => Some(Ins::Lea { dst: *dst, addr: Addr { disp: addr.disp + c, ..addr } }),
                        _ => None,
                    }
                }
                // (`x << 2` added to `y`, made for that alone: `lea eax, [rdx+rcx*4]`)
                (Ins::Shift { left: true, wide: w, dst: t, a: x, count: Op::I(k @ 1..=3) }, Ins::Bin { op: BinOp::Add, wide, dst, a, b: Op::R(b) })
                    if w == wide && reads[*t] == 1 && (*a == *t) != (*b == *t) && f.wide[*dst] == f.wide[*t] =>
                {
                    let y = if *a == *t { *b } else { *a };
                    Some(Ins::Lea { dst: *dst, addr: Addr { base: Base::Reg(y), index: Some((*x, 1 << k)), disp: 0 } })
                }
                // (and `x * 4`, which is that shift)
                (Ins::Bin { op: BinOp::Mul, wide: w, dst: t, a: x, b: Op::I(m @ (2 | 4 | 8)) }, Ins::Bin { op: BinOp::Add, wide, dst, a, b: Op::R(b) })
                    if w == wide && reads[*t] == 1 && (*a == *t) != (*b == *t) && f.wide[*dst] == f.wide[*t] =>
                {
                    let y = if *a == *t { *b } else { *a };
                    Some(Ins::Lea { dst: *dst, addr: Addr { base: Base::Reg(y), index: Some((*x, *m)), disp: 0 } })
                }
                _ => None,
            };
            match made {
                Some(lea) => {
                    ins[i] = lea;
                    ins.remove(i - 1);
                }
                None => i += 1,
            }
        }
    }
}

/// A register given a value in one place only, a copy of another, is the other wherever it's read, if
/// on every way from the copy to where it's read the other keeps its value (`merge_copies` sees to
/// those in one block).
fn copies_seen_through(f: &mut Func) {
    let (_, mut writes) = counts(f);
    let mut writers: HashMap<V, HashSet<B>> = HashMap::default();
    let mut readers: HashMap<V, HashSet<B>> = HashMap::default();
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            ins.defs().into_iter().for_each(|d| drop(writers.entry(d).or_default().insert(b)));
            ins.uses().into_iter().for_each(|u| drop(readers.entry(u).or_default().insert(b)));
        }
        f.blocks[b].term.uses().into_iter().for_each(|u| drop(readers.entry(u).or_default().insert(b)));
    }
    for b in f.order.clone() {
        let mut i = 0;
        while i < f.blocks[b].ins.len() {
            let (to, from) = match f.blocks[b].ins[i] {
                Ins::Mov { dst, src: Op::R(src) } if f.wide[dst] == f.wide[src] && !f.float[dst] && !f.float[src] => (dst, src),
                Ins::FMov { dst, src } => (dst, src),
                _ => {
                    i += 1;
                    continue;
                }
            };
            if to == from || writes[to] != 1 || f.unspillable[from] {
                i += 1;
                continue;
            }
            // each place the code gets to from the copy, and whether `from` may be another value there
            let none = HashSet::default();
            let (given, read) = (writers.get(&from).unwrap_or(&none), readers.get(&to).unwrap_or(&none));
            let mut same = true;
            let mut seen: HashSet<(B, bool)> = HashSet::default();
            let mut todo = vec![(b, i + 1, false)];
            'ways: while let Some((at, first, mut stale)) = todo.pop() {
                if first > 0 || given.contains(&at) || read.contains(&at) || at == b {
                    for (k, ins) in f.blocks[at].ins.iter().enumerate().skip(first) {
                        if at == b && k == i {
                            continue 'ways;
                        }
                        if stale && ins.uses().contains(&to) {
                            same = false;
                            break 'ways;
                        }
                        stale |= ins.defs().contains(&from);
                    }
                    if stale && f.blocks[at].term.uses().contains(&to) {
                        same = false;
                        break;
                    }
                }
                for next in f.blocks[at].term.targets() {
                    if seen.insert((next, stale)) {
                        todo.push((next, 0, stale));
                    }
                }
            }
            if !same {
                i += 1;
                continue;
            }
            f.blocks[b].ins.remove(i);
            writes[to] = 0;
            for at in readers.remove(&to).unwrap_or_default() {
                let block = &mut f.blocks[at];
                block.ins.iter_mut().flat_map(Ins::uses_mut).chain(block.term.uses_mut()).filter(|u| **u == to).for_each(|u| *u = from);
                readers.entry(from).or_default().insert(at);
            }
        }
    }
}

/// Copies within a block that needn't be made: a value worked out only to be copied into a
/// variable (`t = a + b; x = t`) is worked out into it (`x = a + b`), and a copy of a variable read
/// only by the instructions that follow, before the variable changes (`t = x; ... t ...`), is the
/// variable itself. Such copies come from values kept in memory and brought into registers (see
/// `promote`), and from functions' code put in place of their calls.
fn merge_copies(f: &mut Func) {
    let (mut reads, mut writes) = counts(f);
    for b in f.order.clone() {
        let mut i = 0;
        while i < f.blocks[b].ins.len() {
            let ins = &f.blocks[b].ins;
            let copy = match &ins[i] {
                Ins::Mov { dst, src: Op::R(src) } if f.wide[*dst] == f.wide[*src] && !f.float[*dst] && !f.float[*src] => Some((*dst, *src)),
                Ins::FMov { dst, src } => Some((*dst, *src)),
                _ => None,
            };
            let Some((to, from)) = copy else {
                i += 1;
                continue;
            };
            if to == from {
                f.blocks[b].ins.remove(i);
                continue;
            }
            let mentions = |ins: &Ins, v: V| ins.uses().contains(&v) || ins.defs().contains(&v);
            // `from` made just for this: by an instruction before, in this block, with `to` not
            // read or written in between (a value that must have a register, read from the frame for
            // one instruction, isn't made any earlier or read any later: many at once wouldn't fit)
            if writes[from] == 1 && reads[from] == 1 && !f.float[from] == !f.float[to] {
                let made = (0..i).rev().find(|j| ins[*j].defs().contains(&from));
                if let Some(j) = made
                    && (j + 1 == i || !f.unspillable[to])
                    && ins[j].defs().len() == 1
                    && !ins[j + 1..i].iter().any(|between| mentions(between, to))
                    && !matches!(ins[j], Ins::Call { .. } | Ins::Params(_) | Ins::Vector(_))
                {
                    let block = &mut f.blocks[b];
                    block.ins[j].defs_mut().into_iter().for_each(|d| *d = to);
                    block.ins.remove(i);
                    (reads[from], writes[from]) = (0, 0);
                    continue;
                }
            }
            // `to` a copy read only by what follows in this block, before `from` changes
            if writes[to] == 1 && !f.blocks[b].term.uses().contains(&to) {
                let after = &ins[i + 1..];
                let used = after.iter().map(|later| later.uses().iter().filter(|u| **u == to).count() as u32).sum::<u32>();
                let last = after.iter().rposition(|later| later.uses().contains(&to));
                if used == reads[to]
                    && let Some(last) = last
                    && (last == 0 || !f.unspillable[from])
                    && !after[..last].iter().any(|later| later.defs().contains(&from))
                {
                    let block = &mut f.blocks[b];
                    for later in &mut block.ins[i + 1..=i + 1 + last] {
                        later.uses_mut().into_iter().filter(|u| **u == to).for_each(|u| *u = from);
                    }
                    block.ins.remove(i);
                    // (the copy read `from` once, its readers now do)
                    reads[from] = reads[from] + used - 1;
                    (reads[to], writes[to]) = (0, 0);
                    continue;
                }
            }
            i += 1;
        }
    }
}

/// Two steps with numbers, the first made only for the second, are one: `(x * 2) * 4096` is
/// `x * 8192`, `(x + 8) - 3` is `x + 5`, `(x << 1) << 12` is `x << 13`, `(x & 255) & 15` is
/// `x & 15` (ints wrap the same way in either order).
fn chains(f: &mut Func) {
    let (reads, writes) = counts(f);
    // (an int number as it is in 32 bits, or a 64-bit one that an instruction can hold)
    let number = |c: i64, wide: bool| if wide { fits(c).then_some(c) } else { Some(i64::from(c as i32)) };
    for b in f.order.clone() {
        let mut i = 0;
        while i < f.blocks[b].ins.len() {
            let ins = &f.blocks[b].ins;
            // the second step: what it does, on 64 bits or not, where it goes, from what, with what
            let (second, wide, dst, t, c2) = match &ins[i] {
                Ins::Bin { op, wide, dst, a, b: Op::I(c) } if *op != BinOp::Sub => (Some(*op), *wide, *dst, *a, *c),
                Ins::Bin { op: BinOp::Sub, wide, dst, a, b: Op::I(c) } => (Some(BinOp::Sub), *wide, *dst, *a, *c),
                Ins::Shift { left: true, wide, dst, a, count: Op::I(c) } => (None, *wide, *dst, *a, *c),
                _ => {
                    i += 1;
                    continue;
                }
            };
            let first = (0..i).rev().find(|j| ins[*j].defs().contains(&t));
            let Some(j) = first.filter(|_| reads[t] == 1 && writes[t] == 1 && f.wide[t] == wide) else {
                i += 1;
                continue;
            };
            let (first_op, x, c1) = match &ins[j] {
                Ins::Bin { op, wide: w, a, b: Op::I(c), .. } if *w == wide => (Some(*op), *a, *c),
                Ins::Shift { left: true, wide: w, a, count: Op::I(c), .. } if *w == wide => (None, *a, *c),
                _ => {
                    i += 1;
                    continue;
                }
            };
            // (`x` the same in between)
            if ins[j + 1..i].iter().any(|between| between.defs().contains(&x)) {
                i += 1;
                continue;
            }
            let bits = if wide { 64 } else { 32 };
            // a shift left by `n` as a multiplication by 2^n
            let times = |shift: i64| (0..bits).contains(&shift).then(|| 1i64.wrapping_shl(shift as u32));
            let made = match (first_op, second) {
                (Some(BinOp::Add | BinOp::Sub), Some(BinOp::Add | BinOp::Sub)) => {
                    let sign = |op: Option<BinOp>, c: i64| if op == Some(BinOp::Sub) { c.wrapping_neg() } else { c };
                    number(sign(first_op, c1).wrapping_add(sign(second, c2)), wide).map(|c| Ins::Bin { op: BinOp::Add, wide, dst, a: x, b: Op::I(c) })
                }
                (Some(op @ (BinOp::Mul | BinOp::And | BinOp::Or | BinOp::Xor)), Some(op2)) if op == op2 => {
                    let c = match op {
                        BinOp::Mul => c1.wrapping_mul(c2),
                        BinOp::And => c1 & c2,
                        BinOp::Or => c1 | c2,
                        _ => c1 ^ c2,
                    };
                    number(c, wide).map(|c| Ins::Bin { op, wide, dst, a: x, b: Op::I(c) })
                }
                (None, None) if c1 + c2 < bits => Some(Ins::Shift { left: true, wide, dst, a: x, count: Op::I(c1 + c2) }),
                (None, Some(BinOp::Mul)) => times(c1).and_then(|m| number(m.wrapping_mul(c2), wide)).map(|c| Ins::Bin { op: BinOp::Mul, wide, dst, a: x, b: Op::I(c) }),
                (Some(BinOp::Mul), None) => times(c2).and_then(|m| number(c1.wrapping_mul(m), wide)).map(|c| Ins::Bin { op: BinOp::Mul, wide, dst, a: x, b: Op::I(c) }),
                _ => None,
            };
            match made {
                Some(made) => {
                    let block = &mut f.blocks[b];
                    block.ins[i] = made;
                    block.ins.remove(j);
                    // (look again at what's now there: a third step may follow)
                    i = j;
                }
                None => i += 1,
            }
        }
    }
}

/// A test whose result is known on the way to it is skipped: after `if s == 2 ... else if s == 1
/// && a ... else if s == 1 && b`, where `s == 1` failed once it fails again, so that way goes on
/// to where the second test would send it. (A way to a block with nothing in it but a test of
/// the same register against the same number: `a == k` decides any such test, `a != k` decides
/// `==` and `!=`, and the same test, or its opposite, is decided either way.)
fn known_tests(f: &mut Func) -> bool {
    let decided = |cc: Cc, held: bool, other: Cc, k: i64| -> Option<bool> {
        if other == cc {
            return Some(held);
        }
        if other == cc.negated() {
            return Some(!held);
        }
        match (cc, held) {
            (Cc::E, true) | (Cc::Ne, false) => Some(other.holds(true, k, k)),
            (Cc::E, false) | (Cc::Ne, true) => match other {
                Cc::E => Some(false),
                Cc::Ne => Some(true),
                _ => None,
            },
            _ => None,
        }
    };
    let mut changed = false;
    for b in f.order.clone() {
        let Term::Br { cc, wide, cmp: Cmp::Regs(a, Op::I(k)), yes, no } = f.blocks[b].term.clone() else { continue };
        let mut targets = [yes, no];
        for (target, held) in targets.iter_mut().zip([true, false]) {
            let mut at = *target;
            for _ in 0..8 {
                let block = &f.blocks[at];
                if !block.ins.is_empty() || at == b {
                    break;
                }
                match &block.term {
                    Term::Jmp(next) => at = *next,
                    Term::Br { cc: other, wide: w, cmp: Cmp::Regs(a2, Op::I(k2)), yes: y2, no: n2 } if *a2 == a && *k2 == k && *w == wide => match decided(cc, held, *other, k) {
                        Some(true) => at = *y2,
                        Some(false) => at = *n2,
                        None => break,
                    },
                    _ => break,
                }
            }
            if at != *target {
                *target = at;
                changed = true;
            }
        }
        if let Term::Br { yes, no, .. } = &mut f.blocks[b].term {
            (*yes, *no) = (targets[0], targets[1]);
        }
    }
    // (and a test decided by one further back, on the only way to it: each block on the way
    // reached from one place, and nothing there changing the register)
    let mut into: HashMap<B, Vec<B>> = HashMap::default();
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into.entry(to).or_default().push(b);
        }
    }
    for t in f.order.clone() {
        let Term::Br { cc: other, wide, cmp: Cmp::Regs(a, Op::I(k)), yes: y2, no: n2 } = f.blocks[t].term.clone() else { continue };
        let mut at = t;
        let mut outcome = None;
        for _ in 0..8 {
            if f.blocks[at].ins.iter().any(|ins| ins.defs().contains(&a)) {
                break;
            }
            let Some([p]) = into.get(&at).map(Vec::as_slice) else { break };
            let p = *p;
            if p == t {
                break;
            }
            if let Term::Br { cc, wide: w, cmp: Cmp::Regs(a1, Op::I(k1)), yes, no } = &f.blocks[p].term
                && *a1 == a
                && *k1 == k
                && *w == wide
                && yes != no
            {
                outcome = decided(*cc, *yes == at, other, k);
                if outcome.is_some() || f.blocks[p].ins.iter().any(|ins| ins.defs().contains(&a)) {
                    break;
                }
            }
            at = p;
        }
        if let Some(holds) = outcome {
            f.blocks[t].term = Term::Jmp(if holds { y2 } else { n2 });
            changed = true;
        }
    }
    if changed {
        f.clean();
    }
    changed
}

/// A byte (or 16 bits) of a value made of one already, the same way: a copy, not a second
/// `movzx`/`movsx` (`(u8)('0' + n)` put in a `u8`); and so where it was just read from memory as one.
fn narrowed_twice(f: &mut Func) {
    let (_, writes) = counts(f);
    let mut made: HashMap<V, (bool, u8)> = HashMap::default();
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            if let Ins::Narrow { signed, size, dst, .. } = ins
                && writes[*dst] == 1
            {
                made.insert(*dst, (*signed, *size));
            }
        }
    }
    for b in f.order.clone() {
        let mut read: HashMap<V, (bool, u8)> = HashMap::default();
        for ins in f.blocks[b].ins.iter_mut() {
            if let Ins::Narrow { signed, size, dst, src } = *ins
                && (made.get(&src) == Some(&(signed, size)) || read.get(&src) == Some(&(signed, size)))
            {
                *ins = Ins::Mov { dst, src: Op::R(src) };
            }
            for d in ins.defs() {
                read.remove(&d);
            }
            if let Ins::Load { dst, size: size @ (1 | 2), signed, .. } = ins {
                read.insert(*dst, (*signed, *size));
            }
        }
    }
}

/// Two numbers stored side by side, one right after the other (`g->x = 0; g->y = 0`): one store
/// of both, twice as wide, if the two make a number an instruction takes (sign-extended from 32
/// bits for 8 bytes). The same bytes are written.
fn merge_stores(f: &mut Func) {
    for b in f.order.clone() {
        let ins = &mut f.blocks[b].ins;
        let mut i = 1;
        while i < ins.len() {
            let merged = match (&ins[i - 1], &ins[i]) {
                (Ins::Store { addr: a, src: Op::I(x), size }, Ins::Store { addr: b, src: Op::I(y), size: size2 })
                    if size == size2 && matches!(size, 1 | 2 | 4) && a.base == b.base && a.index == b.index && (b.disp - a.disp).abs() == i64::from(*size) =>
                {
                    let bits = u32::from(*size) * 8;
                    let mask = (1i128 << bits) - 1;
                    let (low, high, at) = if b.disp > a.disp { (*x, *y, a.clone()) } else { (*y, *x, b.clone()) };
                    let both = (i128::from(high) & mask) << bits | (i128::from(low) & mask);
                    let wide = *size * 2;
                    // (as the signed number of the wider size it is)
                    let width = u32::from(wide) * 8;
                    let value = if both >> (width - 1) & 1 == 1 { both - (1i128 << width) } else { both };
                    (wide < 8 || i32::try_from(value).is_ok()).then(|| Ins::Store { addr: at, src: Op::I(value as i64), size: wide })
                }
                _ => None,
            };
            match merged {
                Some(store) => {
                    ins[i - 1] = store;
                    ins.remove(i);
                }
                None => i += 1,
            }
        }
    }
}

/// Stores nothing reads: one to a place stored to again before anything reads memory (a struct
/// cleared, then given its field), and those to a place in the frame that nothing reads at all,
/// whose address nothing knows (a struct copied out field by field and left). After
/// `forward_stores`, which leaves such stores where reads were.
fn dead_stores(f: &mut Func) {
    // (the places in the frame read, or whose address is worked out, anywhere)
    let mut read: HashSet<usize> = HashSet::default();
    let mut vector = false;
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            match ins {
                Ins::Store { addr, .. } | Ins::FStore { addr, .. } => {
                    // (a store to a place by name reads nothing of it; by a register it's elsewhere)
                    if !matches!(addr.base, Base::Slot(_)) {
                        continue;
                    }
                }
                Ins::Call { kept, .. } => read.extend(kept.iter().flatten().map(|(slot, ..)| *slot)),
                Ins::Utf8 { slot, .. } => {
                    read.insert(*slot);
                }
                Ins::Vector(_) => vector = true,
                other => {
                    for addr in other.clone().addrs_mut() {
                        if let Base::Slot(slot) = addr.base {
                            read.insert(slot);
                        }
                    }
                }
            }
        }
        if let Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } = &f.blocks[b].term
            && let Base::Slot(slot) = addr.base
        {
            read.insert(slot);
        }
    }
    let escaping = escaping_places(f);
    read.extend(escaping.iter().copied());
    // (a place in the frame no pointer can reach)
    let private = |addr: &Addr| matches!(addr.base, Base::Slot(slot) if !escaping.contains(&slot));
    for b in f.order.clone() {
        let ins = std::mem::take(&mut f.blocks[b].ins);
        let mut dead = vec![false; ins.len()];
        // (the stores since memory was last read: each one's place, its bytes, where it is)
        let mut stored: Vec<(Addr, u8, usize)> = Vec::new();
        for (i, one) in ins.iter().enumerate() {
            let store = match one {
                Ins::Store { addr, size, .. } => Some((addr, *size)),
                Ins::FStore { addr, single, .. } => Some((addr, if *single { 4 } else { 8 })),
                _ => None,
            };
            if let Some((addr, size)) = store {
                if !vector && matches!(addr.base, Base::Slot(slot) if !read.contains(&slot)) {
                    dead[i] = true;
                    continue;
                }
                stored.retain(|(before, before_size, at)| {
                    let covered = before == addr && *before_size <= size;
                    if covered {
                        dead[*at] = true;
                    }
                    !covered
                });
                stored.push((addr.clone(), size, i));
                continue;
            }
            let reads_memory = !matches!(
                one,
                Ins::Mov { .. }
                    | Ins::Lea { .. }
                    | Ins::Bin { .. }
                    | Ins::Un { .. }
                    | Ins::Ctz { .. }
                    | Ins::Shift { .. }
                    | Ins::Set { cmp: Cmp::Regs(..), .. }
                    | Ins::Cmov { cmp: Cmp::Regs(..), .. }
                    | Ins::Ext { .. }
                    | Ins::Narrow { .. }
                    | Ins::Div { .. }
                    | Ins::DivWide { .. }
                    | Ins::MulHigh { .. }
                    | Ins::ShiftZeros { .. }
                    | Ins::DivRem { .. }
                    | Ins::DivBy { .. }
                    | Ins::FConst { .. }
                    | Ins::FMov { .. }
            );
            if let Ins::Call { kept, .. } = one {
                // (a call reads no place no pointer reaches, but those it's given)
                let defs = one.defs();
                stored.retain(|(addr, ..)| {
                    let mut made_of = Vec::new();
                    addr.uses(&mut made_of);
                    private(addr) && !kept.iter().flatten().any(|(slot, ..)| addr.base == Base::Slot(*slot)) && !defs.iter().any(|d| made_of.contains(d))
                });
            } else if reads_memory {
                stored.clear();
            } else {
                let defs = one.defs();
                stored.retain(|(addr, ..)| {
                    let mut made_of = Vec::new();
                    addr.uses(&mut made_of);
                    !defs.iter().any(|d| made_of.contains(d))
                });
            }
        }
        f.blocks[b].ins = ins.into_iter().zip(dead).filter(|(_, dead)| !dead).map(|(one, _)| one).collect();
    }
}

/// Places in the frame that are only ever written, by name or through their address worked out
/// once and used for nothing else (the struct a constructor makes, copied whole to its variable
/// and left): their stores go, and the addresses worked out for them.
fn write_only(f: &mut Func) {
    let (_, writes) = counts(f);
    let mut alias: HashMap<V, usize> = HashMap::default();
    for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
        if let Ins::Lea { dst, addr: Addr { base: Base::Slot(slot), index: None, .. } } = ins
            && writes[*dst] == 1
        {
            alias.insert(*dst, *slot);
        }
    }
    // (the place an instruction only writes, if that's all it does with a place's address)
    let target = |ins: &Ins| -> Option<usize> {
        let (addr, src) = match ins {
            Ins::Store { addr, src, .. } => (addr, if let Op::R(v) = src { Some(*v) } else { None }),
            Ins::FStore { addr, .. } => (addr, None),
            Ins::Move16 { to, from: None } => (to, None),
            Ins::Fill { to, from: None, .. } => return alias.get(to).copied(),
            _ => return None,
        };
        let slot = match addr.base {
            Base::Slot(slot) => slot,
            Base::Reg(v) => *alias.get(&v)?,
            _ => return None,
        };
        let others = addr.index.iter().map(|(v, _)| *v).chain(src);
        others.into_iter().all(|v| !alias.contains_key(&v)).then_some(slot)
    };
    let mut read: HashSet<usize> = HashSet::default();
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            match ins {
                Ins::Lea { dst, .. } if alias.contains_key(dst) => continue,
                Ins::Vector(_) => return,
                Ins::Call { kept, .. } => read.extend(kept.iter().flatten().map(|(slot, ..)| *slot)),
                Ins::Utf8 { slot, .. } => {
                    read.insert(*slot);
                }
                _ => {}
            }
            if target(ins).is_some() {
                continue;
            }
            for addr in ins.clone().addrs_mut() {
                if let Base::Slot(slot) = addr.base {
                    read.insert(slot);
                }
            }
            read.extend(ins.uses().iter().filter_map(|v| alias.get(v)));
        }
        let term = &f.blocks[b].term;
        if let Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } = term
            && let Base::Slot(slot) = addr.base
        {
            read.insert(slot);
        }
        read.extend(term.uses().iter().filter_map(|v| alias.get(v)));
    }
    for b in f.order.clone() {
        f.blocks[b].ins.retain(|ins| match ins {
            Ins::Lea { dst, .. } if alias.get(dst).is_some_and(|slot| !read.contains(slot)) => false,
            _ => target(ins).is_none_or(|slot| read.contains(&slot)),
        });
    }
}

/// Bytes of a place in the frame known to be 0, from each place's start: ranges, apart.
type Zeros = HashMap<usize, Vec<(i64, i64)>>;

fn zero_add(zeros: &mut Zeros, slot: usize, lo: i64, hi: i64) {
    let ranges = zeros.entry(slot).or_default();
    ranges.push((lo, hi));
    ranges.sort();
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (lo, hi) in ranges.drain(..) {
        match merged.last_mut() {
            Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
            _ => merged.push((lo, hi)),
        }
    }
    *ranges = merged;
}

fn zero_take(zeros: &mut Zeros, slot: usize, lo: i64, hi: i64) {
    if let Some(ranges) = zeros.get_mut(&slot) {
        let mut left = Vec::new();
        for (a, b) in ranges.drain(..) {
            if b <= lo || hi <= a {
                left.push((a, b));
                continue;
            }
            if a < lo {
                left.push((a, lo));
            }
            if hi < b {
                left.push((hi, b));
            }
        }
        *ranges = left;
    }
}

fn zero_covers(zeros: &Zeros, slot: usize, lo: i64, hi: i64) -> bool {
    zeros.get(&slot).is_some_and(|ranges| ranges.iter().any(|(a, b)| *a <= lo && hi <= *b))
}

/// Stores of 0 to bytes known to be 0 already: a place in the frame cleared (`rep stos`, 16 bytes
/// at a time) and then given 0s field by field (Blocks' `Game g;`, then `reset(&g)` put in place).
/// What's known holds until something can change the place: a store of anything else there, or,
/// once its address is somewhere other than an address (an argument, a copy, a store), a call or
/// a store through a pointer. A store of 0 anywhere leaves 0s 0. What's known goes on to a block
/// from the ways into it seen before it (and into a loop that stores nothing but 0s and calls
/// nothing).
fn known_zero(f: &mut Func) {
    let (reads, writes) = counts(f);
    // (the registers that are a place's address: written once, by `lea`)
    let mut alias: HashMap<V, (usize, i64)> = HashMap::default();
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            if let Ins::Lea { dst, addr: Addr { base: Base::Slot(slot), index: None, disp } } = ins
                && writes[*dst] == 1
            {
                alias.insert(*dst, (*slot, *disp));
            }
        }
    }
    let place = |addr: &Addr| -> Option<(usize, i64)> {
        if addr.index.is_some() {
            return None;
        }
        match addr.base {
            Base::Slot(slot) => Some((slot, addr.disp)),
            Base::Reg(v) => alias.get(&v).map(|(slot, d)| (*slot, d + addr.disp)),
            _ => None,
        }
    };
    let slot_of = |addr: &Addr| -> Option<usize> {
        match addr.base {
            Base::Slot(slot) => Some(slot),
            Base::Reg(v) => alias.get(&v).map(|(slot, _)| *slot),
            _ => None,
        }
    };
    let mut into: Vec<Vec<B>> = vec![Vec::new(); f.blocks.len()];
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into[to].push(b);
        }
    }
    let mut at_end: Vec<Option<(Zeros, HashSet<usize>)>> = vec![None; f.blocks.len()];
    for i in 0..f.order.len() {
        let b = f.order[i];
        let seen: Vec<B> = into[b].iter().copied().filter(|p| at_end[*p].is_some()).collect();
        let (mut zeros, mut exposed): (Zeros, HashSet<usize>) = if i == 0 || seen.is_empty() {
            (HashMap::default(), HashSet::default())
        } else {
            // (what all the ways seen know)
            let (first, mut exposed) = at_end[seen[0]].clone().unwrap();
            let mut zeros: Zeros = HashMap::default();
            for (slot, ranges) in &first {
                for (lo, hi) in ranges {
                    if seen[1..].iter().all(|p| zero_covers(&at_end[*p].as_ref().unwrap().0, *slot, *lo, *hi)) {
                        zero_add(&mut zeros, *slot, *lo, *hi);
                    }
                }
            }
            for p in &seen[1..] {
                exposed.extend(at_end[*p].as_ref().unwrap().1.iter().copied());
            }
            // (ways round a loop not seen yet: only into a loop that stores nothing but 0s and
            // calls nothing)
            let round: Vec<B> = into[b].iter().copied().filter(|p| at_end[*p].is_none()).collect();
            if !round.is_empty() {
                let mut body: HashSet<B> = HashSet::from_iter([b]);
                let mut todo = round;
                let mut through = true;
                while let Some(x) = todo.pop() {
                    if x == f.order[0] {
                        through = false;
                        break;
                    }
                    if body.insert(x) {
                        todo.extend(into[x].iter().copied());
                    }
                }
                let quiet = through
                    && body.iter().all(|x| {
                        f.blocks[*x].ins.iter().all(|ins| match ins {
                            Ins::Store { src: Op::I(0), .. } | Ins::Move16 { from: None, .. } | Ins::Fill { from: None, .. } => true,
                            Ins::Store { .. } | Ins::FStore { .. } | Ins::PairStore { .. } | Ins::MemBin { .. } | Ins::Move16 { .. } | Ins::Fill { .. } | Ins::Call { .. } | Ins::Vector(_) | Ins::Params(_) | Ins::Utf8 { .. } => false,
                            other => other.uses().iter().all(|v| !alias.contains_key(v)) || matches!(other, Ins::Load { .. } | Ins::FLoad { .. }),
                        })
                    });
                if !quiet {
                    zeros.clear();
                }
            }
            (zeros, exposed)
        };
        // (a loop that only writes 0s, from where `i` is 0 while `i < n`, to bytes known to be 0
        // already: it goes, `i` given the number it would end with, if anything reads it)
        if let Term::Br { cc: Cc::L | Cc::B, cmp: Cmp::Regs(counter, Op::I(n)), yes, no, .. } = f.blocks[b].term.clone()
            && yes == b
            && no != b
            && n > 0
            // (the index the counter itself, or it as 64 bits: an unchecked `Range` or an `Ext`)
            && let (widened, [Ins::Store { addr, src: Op::I(0), size }, Ins::Bin { op: BinOp::Add, dst, a, b: Op::I(1), .. }]) = match &f.blocks[b].ins[..] {
                [Ins::Range { dst, src, checked: false, .. } | Ins::Ext { dst, src }, rest @ ..] if *src == counter => (Some(*dst), rest),
                all => (None, all),
            }
            && *dst == counter
            && *a == counter
            && let Some((index, scale)) = addr.index
            && (index == counter || Some(index) == widened)
            && let [before] = into[b].iter().copied().filter(|p| *p != b).collect::<Vec<B>>()[..]
            && matches!(f.blocks[before].term, Term::Jmp(to) if to == b)
            && f.blocks[before].ins.iter().rev().find(|ins| ins.defs().contains(&counter)).is_some_and(|ins| matches!(ins, Ins::Mov { src: Op::I(0), .. }))
            && let Some((slot, d)) = match addr.base {
                Base::Slot(slot) => Some((slot, 0)),
                Base::Reg(v) => alias.get(&v).copied(),
                _ => None,
            }
            && zero_covers(&zeros, slot, d + addr.disp, d + addr.disp + (n - 1) * scale + i64::from(*size))
        {
            // (the loop reads it three times: the store, the step and the test)
            f.blocks[b].ins = if reads[counter] > 3 { vec![Ins::Mov { dst: counter, src: Op::I(n) }] } else { Vec::new() };
            f.blocks[b].term = Term::Jmp(no);
        }
        let mut gone = vec![false; f.blocks[b].ins.len()];
        for (k, ins) in f.blocks[b].ins.iter().enumerate() {
            // (a write of what may not be 0: what's known of the bytes it may write goes)
            let write = |zeros: &mut Zeros, exposed: &HashSet<usize>, addr: &Addr, size: i64| match (place(addr), slot_of(addr)) {
                (Some((slot, d)), _) => zero_take(zeros, slot, d, d + size),
                (None, Some(slot)) => {
                    zeros.remove(&slot);
                }
                (None, None) => zeros.retain(|slot, _| !exposed.contains(slot)),
            };
            match ins {
                Ins::Fill { to, from: None, bytes } => {
                    if let Some((slot, d)) = alias.get(to) {
                        zero_add(&mut zeros, *slot, *d, d + bytes);
                    }
                }
                Ins::Fill { to, from: Some(_), bytes } => match alias.get(to) {
                    Some((slot, d)) => zero_take(&mut zeros, *slot, *d, d + bytes),
                    None => zeros.retain(|slot, _| !exposed.contains(slot)),
                },
                Ins::Move16 { to, from: None } => {
                    if let Some((slot, d)) = place(to) {
                        zero_add(&mut zeros, slot, d, d + 16);
                    }
                }
                Ins::Move16 { to, from: Some(_) } => write(&mut zeros, &exposed, to, 16),
                Ins::Store { addr, src: Op::I(0), size } => {
                    if let Some((slot, d)) = place(addr)
                        && zero_covers(&zeros, slot, d, d + i64::from(*size))
                    {
                        gone[k] = true;
                    }
                }
                Ins::Store { addr, size, .. } | Ins::MemBin { addr, size, .. } => write(&mut zeros, &exposed, addr, i64::from(*size)),
                Ins::FStore { addr, single, .. } => write(&mut zeros, &exposed, addr, if *single { 4 } else { 8 }),
                Ins::PairStore { addr, .. } => write(&mut zeros, &exposed, addr, 16),
                Ins::Utf8 { slot, .. } => {
                    zeros.remove(slot);
                }
                Ins::Vector(_) => zeros.clear(),
                _ => {}
            }
            // (a place's address anywhere but in an address: it's somewhere else now)
            let mut addressing = Vec::new();
            for addr in ins.clone().addrs_mut() {
                addr.uses(&mut addressing);
            }
            if let Ins::Fill { to, from, .. } = ins {
                addressing.push(*to);
                addressing.extend(*from);
            }
            let stored_address = matches!(ins, Ins::Store { src: Op::R(v), .. } if alias.contains_key(v));
            for v in ins.uses() {
                if let Some((slot, _)) = alias.get(&v)
                    && (!addressing.contains(&v) || stored_address)
                {
                    exposed.insert(*slot);
                }
            }
            if let Ins::Call { kept, .. } = ins {
                exposed.extend(kept.iter().flatten().map(|(slot, ..)| *slot));
                zeros.retain(|slot, _| !exposed.contains(slot));
            }
        }
        let ins = std::mem::take(&mut f.blocks[b].ins);
        f.blocks[b].ins = ins.into_iter().zip(gone).filter(|(_, gone)| !gone).map(|(ins, _)| ins).collect();
        // (a term's comparison with a place's address: it's elsewhere, as above)
        for v in f.blocks[b].term.uses() {
            if let Some((slot, _)) = alias.get(&v) {
                exposed.insert(*slot);
            }
        }
        at_end[b] = Some((zeros, exposed));
    }
}

/// A value stored and read back from the same place, nothing between writing memory or changing
/// the registers of the address or the value: the register it was stored from, moved (an 8-byte
/// float, or an int of 4 or 8 bytes read as it was written), not a read of memory.
fn forward_stores(f: &mut Func) {
    for b in f.order.clone() {
        // (what was last stored where, the place's registers, and whether a float)
        let mut stored: Option<(Addr, V, u8, bool)> = None;
        for ins in f.blocks[b].ins.iter_mut() {
            let forwarded = match (&stored, &*ins) {
                (Some((addr, src, 0, true)), Ins::FLoad { dst, addr: read, single: false }) if read == addr => Some(Ins::FMov { dst: *dst, src: *src }),
                (Some((addr, src, size, false)), Ins::Load { dst, addr: read, size: s, .. }) if read == addr && s == size && *size >= 4 && f.wide[*src] == (*size == 8) && f.wide[*dst] == f.wide[*src] => {
                    Some(Ins::Mov { dst: *dst, src: Op::R(*src) })
                }
                _ => None,
            };
            if let Some(mov) = forwarded {
                *ins = mov;
            }
            // (what's known goes with a write of memory, a call, or a register it names changing)
            let next = match &*ins {
                Ins::FStore { addr, src, single: false } => Some((addr.clone(), *src, 0, true)),
                Ins::Store { addr, src: Op::R(src), size } => Some((addr.clone(), *src, *size, false)),
                _ => None,
            };
            if next.is_some() {
                stored = next;
                continue;
            }
            let writes_memory = !matches!(&*ins, Ins::Mov { .. } | Ins::Lea { .. } | Ins::Load { .. } | Ins::FLoad { .. } | Ins::Bin { .. } | Ins::Un { .. } | Ins::Ctz { .. } | Ins::Shift { .. } | Ins::ShiftZeros { .. } | Ins::MulHigh { .. } | Ins::Set { .. } | Ins::Ext { .. } | Ins::Narrow { .. } | Ins::FConst { .. } | Ins::FMov { .. } | Ins::FBin { .. } | Ins::FNeg { .. } | Ins::FAbs { .. } | Ins::FHead { .. } | Ins::FSteps { .. } | Ins::FPower { .. } | Ins::FSqrt { .. } | Ins::FFromInt { .. } | Ins::FToInt { .. } | Ins::FBits { .. } | Ins::FWords { .. } | Ins::FMulSub { .. } | Ins::FMantissa { .. } | Ins::FExponent { .. } | Ins::AddWide { .. } | Ins::FRaw { .. } | Ins::FOfRaw { .. } | Ins::FBinMem { .. } | Ins::FMulSubMem { .. } | Ins::FMulMemSub { .. } | Ins::FRound { .. } | Ins::FSet { .. } | Ins::FSelect { .. } | Ins::FSigned { .. } | Ins::Pair { .. } | Ins::PairMulSub { .. } | Ins::PairSqrt { .. } | Ins::PairConst { .. } | Ins::PairOf { .. } | Ins::PairPick { .. } | Ins::PairMask { .. } | Ins::PairZero { .. } | Ins::PairSecond { .. } | Ins::PairLoad { .. });
            if let Some((addr, src, ..)) = &stored {
                let mut named = Vec::new();
                addr.uses(&mut named);
                named.push(*src);
                if writes_memory || ins.defs().iter().any(|d| named.contains(d)) {
                    stored = None;
                }
            }
        }
    }
}

/// `count += x == 0` counts with the carry: `cmp x, 1` / `adc count, 0` (`x` is below 1, as an
/// unsigned number, exactly when it's 0), and `count += x != 0` with `sbb count, -1`: no 0 or 1
/// made in a register first. So does one unsigned number below another, the carry itself: `child +=
/// a[child] < a[child + 1]`.
/// Two ints that can't be below 0 (two bytes, say) are compared as unsigned ones first.
fn carries(f: &mut Func) {
    let (reads, _) = counts(f);
    let natural = not_negative(f);
    for b in f.order.clone() {
        let ins = &mut f.blocks[b].ins;
        for at in ins.iter_mut() {
            if let Ins::Set { cc, wide: false, cmp: Cmp::Regs(x, y), .. } = at
                && natural[*x]
                && match y {
                    Op::R(y) => natural[*y],
                    Op::I(c) => (0..i64::from(i32::MAX)).contains(c),
                }
            {
                *cc = match *cc {
                    Cc::L => Cc::B,
                    Cc::Le => Cc::Be,
                    Cc::G => Cc::A,
                    Cc::Ge => Cc::Ae,
                    other => other,
                };
            }
        }
        let mut i = 1;
        while i < ins.len() {
            let made = match (&ins[i - 1], &ins[i]) {
                (Ins::Set { cc: cc @ (Cc::E | Cc::Ne), wide: false, dst: bit, cmp }, Ins::Bin { op: BinOp::Add, wide: false, dst, a, b: Op::R(other) }) if reads[*bit] == 1 && (*other == *bit || *a == *bit) => {
                    let count = if *other == *bit { *a } else { *other };
                    let one = match cmp {
                        Cmp::Regs(x, Op::I(0)) => Some(Cmp::Regs(*x, Op::I(1))),
                        Cmp::Left(addr, size, Op::I(0)) => Some(Cmp::Left(addr.clone(), *size, Op::I(1))),
                        _ => None,
                    };
                    one.filter(|_| count != *bit).map(|cmp| Ins::Adc { dst: *dst, a: count, cmp, wide: false, sub: *cc == Cc::Ne })
                }
                (Ins::Set { cc: cc @ (Cc::B | Cc::Ae | Cc::A | Cc::Be), wide, dst: bit, cmp }, Ins::Bin { op: BinOp::Add, wide: false, dst, a, b: Op::R(other) }) if reads[*bit] == 1 && (*other == *bit || *a == *bit) => {
                    let count = if *other == *bit { *a } else { *other };
                    let whole = if *wide { 8 } else { 4 };
                    // (above: below with the sides the other way round)
                    // (above a number: not below the next one)
                    let next = matches!((cc, cmp), (Cc::A | Cc::Be, Cmp::Regs(_, Op::I(c))) if (0..i64::from(i32::MAX)).contains(c));
                    let below = match (cc, cmp) {
                        (Cc::B | Cc::Ae, cmp) => Some(cmp.clone()),
                        (_, Cmp::Regs(x, Op::I(c))) if next => Some(Cmp::Regs(*x, Op::I(c + 1))),
                        (_, Cmp::Regs(x, Op::R(y))) => Some(Cmp::Regs(*y, Op::R(*x))),
                        (_, Cmp::Left(addr, size, Op::R(y))) if *size == whole => Some(Cmp::Right(*y, addr.clone())),
                        (_, Cmp::Right(x, addr)) => Some(Cmp::Left(addr.clone(), whole, Op::R(*x))),
                        _ => None,
                    };
                    below.filter(|_| count != *bit).map(|cmp| Ins::Adc { dst: *dst, a: count, cmp, wide: *wide, sub: matches!(cc, Cc::Ae | Cc::Be) != next })
                }
                _ => None,
            };
            match made {
                Some(adc) => {
                    ins[i] = adc;
                    ins.remove(i - 1);
                }
                None => i += 1,
            }
        }
    }
}

/// `flag &= x != 0` where `flag` only ever holds 0 or 1: `setne` only sets the low byte of a
/// register, and `and` with 0 or 1 only keeps the lowest bit, so nothing clears the register
/// first (as gcc does). Holding 0 or 1 is what every value written to the register is: a
/// number 0 or 1, a `Set` (in full), or an `and` with something that holds 0 or 1.
fn low_bytes(f: &mut Func) {
    let (reads, writes) = counts(f);
    let mut bits = vec![true; f.wide.len()];
    loop {
        let mut changed = false;
        for &b in &f.order {
            for ins in &f.blocks[b].ins {
                let clean = match ins {
                    Ins::Mov { src: Op::I(0 | 1), .. } | Ins::Set { .. } => true,
                    Ins::Bin { op: BinOp::And, wide: false, a, b, .. } => bits[*a] || matches!(b, Op::R(b) if bits[*b]) || matches!(b, Op::I(0 | 1)),
                    _ => false,
                };
                if !clean {
                    for d in ins.defs() {
                        changed |= std::mem::replace(&mut bits[d], false);
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    // (a `Set` read once, by such an `and`, the other side holding 0 or 1; but the first in each
    // block is cleared all the same: writing a byte waits for the register's last value, and
    // those in a loop would each wait for the round before, a chain the processor can't run
    // side by side, as gcc does)
    let mut sets: HashMap<V, bool> = HashMap::default();
    for &b in &f.order {
        let mut first = true;
        for ins in &f.blocks[b].ins {
            match ins {
                Ins::Set { dst, wide: false, .. } if reads[*dst] == 1 && writes[*dst] == 1 && !f.wide[*dst] => {
                    sets.insert(*dst, false);
                }
                Ins::Bin { op: BinOp::And, wide: false, a, b: Op::R(b), .. } if a != b => {
                    for (low, other) in [(*b, *a), (*a, *b)] {
                        if bits[other] && let Some(used) = sets.get_mut(&low) {
                            *used = !std::mem::replace(&mut first, false);
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    f.low = sets.into_iter().filter(|(_, used)| *used).map(|(v, _)| v).collect();
}

/// Whether the result of `ins` is odd, if that's known from what's known of the registers it reads
/// (`bits`): `3 * n + 1` of an odd `n` is even.
fn low_bit(bits: &HashMap<V, bool>, ins: &Ins) -> Option<bool> {
    let of = |o: &Op| match o {
        Op::I(c) => Some(c & 1 == 1),
        Op::R(v) => bits.get(v).copied(),
    };
    match ins {
        Ins::Mov { src, .. } => of(src),
        Ins::Lea { addr, .. } => {
            let Base::Reg(base) = addr.base else { return None };
            let index = match addr.index {
                Some((i, 1)) => bits.get(&i).copied()?,
                _ => false,
            };
            Some(bits.get(&base).copied()? ^ index ^ (addr.disp & 1 == 1))
        }
        Ins::Bin { op, a, b, .. } => {
            let (x, y) = (bits.get(a).copied(), of(b));
            match op {
                BinOp::Add | BinOp::Sub | BinOp::Xor => Some(x? ^ y?),
                BinOp::And | BinOp::Mul => match (x, y) {
                    (Some(false), _) | (_, Some(false)) => Some(false),
                    (Some(p), Some(q)) => Some(p && q),
                    _ => None,
                },
                BinOp::Or => match (x, y) {
                    (Some(true), _) | (_, Some(true)) => Some(true),
                    (Some(p), Some(q)) => Some(p || q),
                    _ => None,
                },
            }
        }
        Ins::Un { neg, a, .. } => bits.get(a).map(|odd| odd ^ !neg),
        Ins::Shift { left: true, count: Op::I(c), .. } if *c >= 1 => Some(false),
        _ => None,
    }
}

/// How a test turns out, if whether its register is odd decides it.
fn parity_decides(bits: &HashMap<V, bool>, cc: Cc, cmp: &Cmp) -> Option<bool> {
    match cmp {
        Cmp::Test(x, mask) if mask & 1 == 1 && matches!(cc, Cc::E | Cc::Ne) => {
            // (`x & mask` isn't 0 where x is odd; where it's even, only a mask of 1 says it is)
            let zero = match bits.get(x)? {
                true => false,
                false if *mask == 1 => true,
                false => return None,
            };
            Some(zero == (cc == Cc::E))
        }
        Cmp::Bit(x, Op::I(0)) if matches!(cc, Cc::B | Cc::Ae) => Some(*bits.get(x)? == (cc == Cc::B)),
        Cmp::Regs(x, Op::I(k)) if matches!(cc, Cc::E | Cc::Ne) => (*bits.get(x)? != (k & 1 == 1)).then_some(cc == Cc::Ne),
        _ => None,
    }
}

/// What a test of a register's lowest bit says on the way into a block, through the block: there,
/// `n div 2` of an even `n` is a shift (no rounding toward 0 to do), and a block that ends by going
/// on to tests that the parity of a register decides (`n != 1` where `n` is even, `n % 2 == 0`)
/// goes straight on to where they lead, doing the few instructions of the blocks it skips (as
/// gcc does with Collatz's `3 * n + 1`, which is even: it's halved next, untested). Returns whether
/// anything changed.
fn parity(f: &mut Func) -> bool {
    let mut into: HashMap<B, Vec<B>> = HashMap::default();
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into.entry(to).or_default().push(b);
        }
    }
    let mut changed = false;
    for p in f.order.clone() {
        let Some(&[q]) = into.get(&p).map(Vec::as_slice) else { continue };
        let mut bits: HashMap<V, bool> = HashMap::default();
        if let Term::Br { cc, cmp, yes, no, .. } = &f.blocks[q].term
            && yes != no
        {
            let held = *yes == p;
            match (cmp, cc) {
                (Cmp::Test(x, 1), Cc::E | Cc::Ne) => {
                    bits.insert(*x, (*cc == Cc::Ne) == held);
                }
                (Cmp::Bit(x, Op::I(0)), Cc::B | Cc::Ae) => {
                    bits.insert(*x, (*cc == Cc::B) == held);
                }
                _ => {}
            }
        }
        if bits.is_empty() {
            continue;
        }
        for ins in f.blocks[p].ins.iter_mut() {
            if let Ins::DivBy { rem: false, dst, a, by: 2, .. } = *ins
                && bits.get(&a) == Some(&false)
            {
                *ins = Ins::Shift { left: false, wide: false, dst, a, count: Op::I(1) };
                changed = true;
            }
            let bit = low_bit(&bits, ins);
            for d in ins.defs() {
                match bit {
                    Some(odd) => bits.insert(d, odd),
                    None => bits.remove(&d),
                };
            }
        }
        let Term::Jmp(first) = f.blocks[p].term else { continue };
        // (on through blocks of a few instructions, as long as tests are decided)
        let mut at = first;
        let mut copied: Vec<Ins> = Vec::new();
        let mut last = None;
        for _ in 0..6 {
            if at == p || f.blocks[at].ins.len() > 3 {
                break;
            }
            for ins in &f.blocks[at].ins {
                let bit = low_bit(&bits, ins);
                for d in ins.defs() {
                    match bit {
                        Some(odd) => bits.insert(d, odd),
                        None => bits.remove(&d),
                    };
                }
                copied.push(ins.clone());
            }
            match &f.blocks[at].term {
                Term::Br { cc, cmp, yes, no, .. } => match parity_decides(&bits, *cc, cmp) {
                    Some(held) => {
                        at = if held { *yes } else { *no };
                        last = Some((copied.len(), at));
                    }
                    None => break,
                },
                Term::Jmp(next) => at = *next,
                _ => break,
            }
        }
        if let Some((n, to)) = last {
            copied.truncate(n);
            f.blocks[p].ins.extend(copied);
            f.blocks[p].term = Term::Jmp(to);
            changed = true;
        }
    }
    changed
}

/// For the shorter code, a division by a power of two of what may be negative, left so by the
/// passes that find it isn't (`parity`): `idiv` by a register holding the number, as gcc -Os
/// does: `cdq` / `idiv` take 3 bytes and the number's `mov` 5, where rounding toward 0 with
/// shifts takes 13 to 24 (a quotient by 2 takes 12 that way, and stays).
fn divisions(f: &mut Func) {
    if !f.small {
        return;
    }
    for b in f.order.clone() {
        let mut out = Vec::with_capacity(f.blocks[b].ins.len());
        for ins in std::mem::take(&mut f.blocks[b].ins) {
            if let Ins::DivBy { rem, dst, a, by, positive: false, .. } = ins {
                let by = i64::from(by as i32);
                let d = by.unsigned_abs();
                if d.is_power_of_two() && d > 1 && (rem || d > 2) {
                    let number = f.fresh(false, false);
                    out.push(Ins::Mov { dst: number, src: Op::I(by) });
                    out.push(Ins::Div { rem, dst, a, b: number });
                    continue;
                }
            }
            out.push(ins);
        }
        f.blocks[b].ins = out;
    }
}

/// Divisions in loops of a number the loop doesn't change (`n % d` in
/// a test of whether `n` is prime) made with the vector unit's division of doubles, whose rounds
/// overlap more than `idiv`'s do (a fifth less time on a Ryzen 5950X): the quotient of two ints is
/// that of their doubles without its fraction, exactly (the double's error is below 2^-22 of the
/// divisor's 1/|b|, and a quotient that isn't whole is at least that far from one), the remainder
/// the dividend less it times the divisor; the least int by -1 gives what `idiv` would wrap to.
/// Not where one quotient goes on to the next division: a double's division takes longer.
fn float_divisions(f: &mut Func) {
    if f.small {
        return;
    }
    // the loops: each one's first block (where a later one jumps back to) and its blocks
    let at: HashMap<B, usize> = f.order.iter().enumerate().map(|(i, b)| (*b, i)).collect();
    let mut into: Vec<Vec<B>> = vec![Vec::new(); f.blocks.len()];
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into[to].push(b);
        }
    }
    // (a jump back: to a block on the way to it, as a depth-first walk from the start finds)
    let mut back: Vec<(B, B)> = Vec::new();
    let mut state = vec![0u8; f.blocks.len()];
    let mut stack: Vec<(B, usize)> = vec![(f.order[0], 0)];
    state[f.order[0]] = 1;
    while let Some((x, k)) = stack.pop() {
        let targets = f.blocks[x].term.targets();
        if let Some(&to) = targets.get(k) {
            stack.push((x, k + 1));
            match state[to] {
                0 => {
                    state[to] = 1;
                    stack.push((to, 0));
                }
                1 => back.push((x, to)),
                _ => {}
            }
        } else {
            state[x] = 2;
        }
    }
    let _ = &at;
    let mut loops: HashMap<B, HashSet<B>> = HashMap::default();
    for (t, h) in back {
        {
            {
                let body = loops.entry(h).or_insert_with(|| HashSet::from_iter([h]));
                let mut todo = vec![t];
                while let Some(x) = todo.pop() {
                    if body.insert(x) {
                        todo.extend(into[x].iter().copied());
                    }
                }
            }
        }
    }
    // (each dividend's double for each loop, made before the loop)
    let mut doubles: HashMap<(V, B), V> = HashMap::default();
    for b in f.order.clone() {
        let Some((head, body)) = loops.iter().filter(|(_, body)| body.contains(&b)).min_by_key(|(_, body)| body.len()).map(|(h, body)| (*h, body.clone())) else { continue };
        let mut i = 0;
        while i < f.blocks[b].ins.len() {
            let (rem, dst, quot_dst, a, d) = match f.blocks[b].ins[i] {
                Ins::Div { rem, dst, a, b: d } => (rem, dst, None, a, d),
                Ins::DivRem { quot, rem, a, b: d } => (true, rem, Some(quot), a, d),
                _ => {
                    i += 1;
                    continue;
                }
            };
            let changes = body.iter().any(|x| f.blocks[*x].ins.iter().any(|ins| ins.defs().contains(&a)));
            if changes || f.wide[a] || f.wide[d] || a == d {
                i += 1;
                continue;
            }
            let fa = match doubles.get(&(a, head)) {
                Some(fa) => *fa,
                None => {
                    let fa = f.fresh_float(false);
                    // (before the loop, where it's entered from one place only; else at its start)
                    let outside: Vec<B> = into[head].iter().copied().filter(|p| !body.contains(p)).collect();
                    match outside[..] {
                        [p] if matches!(f.blocks[p].term, Term::Jmp(_)) => f.blocks[p].ins.push(Ins::FFromInt { dst: fa, src: a }),
                        _ => {
                            f.blocks[head].ins.insert(0, Ins::FFromInt { dst: fa, src: a });
                            if head == b {
                                i += 1;
                            }
                        }
                    }
                    doubles.insert((a, head), fa);
                    fa
                }
            };
            let (fd, fq, q) = (f.fresh_float(false), f.fresh_float(false), f.fresh(false, false));
            let mut made = vec![
                Ins::FFromInt { dst: fd, src: d },
                Ins::FBin { op: FOp::Div, dst: fq, a: fa, b: fd, single: false },
                Ins::FToInt { dst: q, src: fq },
            ];
            if rem {
                let times = f.fresh(false, false);
                made.push(Ins::Bin { op: BinOp::Mul, wide: false, dst: times, a: q, b: Op::R(d) });
                made.push(Ins::Bin { op: BinOp::Sub, wide: false, dst, a, b: Op::R(times) });
            } else {
                made.push(Ins::Mov { dst, src: Op::R(q) });
            }
            if let Some(quot) = quot_dst {
                made.push(Ins::Mov { dst: quot, src: Op::R(q) });
            }
            let n = made.len();
            f.blocks[b].ins.splice(i..=i, made);
            i += n;
        }
    }
}

/// The ints only ever read as their lowest byte: stored as a byte, extended from it, or copied to
/// such an int (a character worked out in branches and stored in a string). A number given to one
/// need only be given to that byte.
fn byte_only(f: &Func) -> Vec<bool> {
    let mut only = vec![true; f.wide.len()];
    let mut copies: Vec<(V, V)> = Vec::new();
    for &b in &f.order {
        let block = &f.blocks[b];
        for ins in &block.ins {
            if let Ins::Mov { dst, src: Op::R(src) } = ins {
                copies.push((*dst, *src));
                continue;
            }
            // (the one value read as a byte; any other read, the address's registers too, is whole)
            let byte = match ins {
                Ins::Store { src: Op::R(src), size: 1, .. } | Ins::MemBin { src: Op::R(src), size: 1, .. } | Ins::Narrow { src, size: 1, .. } => Some(*src),
                _ => None,
            };
            let uses = ins.uses();
            for u in &uses {
                if Some(*u) != byte || uses.iter().filter(|x| *x == u).count() > 1 {
                    only[*u] = false;
                }
            }
        }
        for u in block.term.uses() {
            only[u] = false;
        }
    }
    // (a copy is read the way what it's copied to is)
    loop {
        let mut changed = false;
        for (to, from) in &copies {
            if !only[*to] && only[*from] {
                only[*from] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for (v, float) in f.float.iter().enumerate() {
        only[v] &= !float;
    }
    only
}

/// Two tests of the same kind, the second's block nothing else, both failing to the same place:
/// one test of the two or'ed together, as gcc makes it. Both 0 is `(x | y) == 0`, both below the
/// same power of two as unsigned numbers (`x < 16 && y < 16`, `x >= 0` among them) is
/// `(x | y) < 16`: an `or` where a comparison and a jump were.
fn or_tests(f: &mut Func) -> bool {
    // a test: of what, its kind (0 for "is 0", else the power of two it's below), on how many
    // bits, and where it goes when it holds and when it doesn't
    let test = |term: &Term| -> Option<(V, i64, bool, B, B)> {
        let Term::Br { cc, wide, cmp: Cmp::Regs(x, Op::I(c)), yes, no } = term else { return None };
        let power = |m: i64| m > 0 && (m as u64).is_power_of_two();
        let (kind, holds) = match (cc, *c) {
            (Cc::E, 0) => (0, true),
            (Cc::Ne, 0) => (0, false),
            (Cc::B, m) if power(m) => (m, true),
            (Cc::Ae, m) if power(m) => (m, false),
            (Cc::Be, m) if power(m + 1) => (m + 1, true),
            (Cc::A, m) if power(m + 1) => (m + 1, false),
            _ => return None,
        };
        Some(if holds { (*x, kind, *wide, *yes, *no) } else { (*x, kind, *wide, *no, *yes) })
    };
    let mut changed = false;
    loop {
        let mut ways_in = vec![0usize; f.blocks.len()];
        for &b in &f.order {
            for to in f.blocks[b].term.targets() {
                ways_in[to] += 1;
            }
        }
        let mut found = None;
        for &a in &f.order {
            let Some((x, kind, wide, next, fail)) = test(&f.blocks[a].term) else { continue };
            if next == a || ways_in[next] != 1 || !f.blocks[next].ins.is_empty() {
                continue;
            }
            let Some((y, kind2, wide2, pass, fail2)) = test(&f.blocks[next].term) else { continue };
            if kind == kind2 && wide == wide2 && fail == fail2 && next != pass {
                found = Some((a, x, y, kind, wide, pass, fail));
                break;
            }
        }
        let Some((a, x, y, kind, wide, pass, fail)) = found else { break };
        let both = f.fresh(wide, false);
        f.blocks[a].ins.push(Ins::Bin { op: BinOp::Or, wide, dst: both, a: x, b: Op::R(y) });
        f.blocks[a].term = Term::Br { cc: if kind == 0 { Cc::E } else { Cc::B }, wide, cmp: Cmp::Regs(both, Op::I(kind)), yes: pass, no: fail };
        f.clean();
        changed = true;
    }
    changed
}

/// For the shorter code, the same store at the end of every way into a block (`line[col] = ' '` in
/// one branch, `'#'` in another): each way gives a register the value, and the block stores it
/// once (`mov dl, 32` where a store took 5 bytes). The address's registers hold at the block what
/// they held at the end of each way.
fn sink_stores(f: &mut Func) {
    if !f.small {
        return;
    }
    let mut into: Vec<Vec<B>> = vec![Vec::new(); f.blocks.len()];
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into[to].push(b);
        }
    }
    for b in f.order.clone() {
        let ways = into[b].clone();
        if ways.len() < 2 || ways.contains(&b) || b == f.order[0] {
            continue;
        }
        let store = |p: B| match (&f.blocks[p].term, f.blocks[p].ins.last()) {
            (Term::Jmp(_), Some(Ins::Store { addr, src, size })) => Some((addr.clone(), *src, *size)),
            _ => None,
        };
        let Some((addr, _, size)) = store(ways[0]) else { continue };
        if !ways.iter().all(|p| store(*p).is_some_and(|(a, _, s)| a == addr && s == size)) || size > 8 {
            continue;
        }
        let value = f.fresh(size == 8, false);
        for p in &ways {
            let Some(Ins::Store { src, .. }) = f.blocks[*p].ins.pop() else { unreachable!() };
            f.blocks[*p].ins.push(Ins::Mov { dst: value, src });
        }
        f.blocks[b].ins.insert(0, Ins::Store { addr, src: Op::R(value), size });
    }
}

/// For the shorter code, blocks that do the same and go on to the same place (`return 0` in two
/// places, the same error in two): one of them, the others' ways in going there.
fn same_blocks(f: &mut Func) {
    if !f.small {
        return;
    }
    loop {
        let mut first: HashMap<String, B> = HashMap::default();
        let mut instead: HashMap<B, B> = HashMap::default();
        for &b in &f.order[1..] {
            let block = &f.blocks[b];
            if matches!(block.term, Term::Open) {
                continue;
            }
            let key = format!("{:?}|{:?}", block.ins, block.term);
            match first.get(&key) {
                Some(&kept) => {
                    instead.insert(b, kept);
                }
                None => {
                    first.insert(key, b);
                }
            }
        }
        if instead.is_empty() {
            return;
        }
        for b in f.order.clone() {
            for (gone, kept) in &instead {
                retarget(&mut f.blocks[b].term, *gone, *kept);
            }
        }
        f.clean();
    }
}

/// A loop whose first block can go straight on to its last (`if composite[i] continue`, the last
/// block the step and the test that goes round again) is laid out with the last block first:
/// that way round takes one jump back instead of a jump forward and one back, as gcc lays it out.
/// The block that went on into the last one gets a copy of it, so the rest of the body still ends
/// in one jump back. (Not for the shorter code: the copy is more code.)
fn latches(f: &mut Func) {
    if f.small {
        return;
    }
    let mut i = 0;
    while i < f.order.len() {
        let last = f.order[i];
        let block = &f.blocks[last];
        let Term::Br { yes, no, .. } = block.term else {
            i += 1;
            continue;
        };
        // (the test going round to a first block before it, which can come straight here)
        let first_at = [yes, no].iter().filter_map(|t| f.order[..i].iter().position(|b| b == t)).next();
        let Some(first_at) = first_at.filter(|_| block.ins.len() <= 4 && yes != no) else {
            i += 1;
            continue;
        };
        let first = f.order[first_at];
        if first == last || !f.blocks[first].term.targets().contains(&last) || first_at + 1 == i {
            i += 1;
            continue;
        }
        // (the block before, which went on into this one: to a copy of it, where it was)
        let before = f.order[i - 1];
        if f.blocks[before].term.targets().contains(&last) {
            let copy = Block { ins: f.blocks[last].ins.clone(), term: f.blocks[last].term.clone(), weight: f.blocks[last].weight };
            let c = f.blocks.len();
            f.blocks.push(copy);
            retarget(&mut f.blocks[before].term, last, c);
            f.order[i] = c;
        } else {
            f.order.remove(i);
        }
        f.order.insert(first_at, last);
        i += 2;
    }
}

/// A loop whose test block goes one of two ways, each way then going on to one small block that
/// tests one end (a merge: which value goes next, then whether either side is done), the loop's
/// last block testing the other: the small block is copied into each way, and the blocks are
/// laid out as gcc lays them out, one way, the last block, the test, the other way. Round the
/// loop either way then takes one jump: the test's to the first way, which goes on into the last
/// block and the test, or the other way's back to the last block. (Not for the shorter code.)
fn two_way_loops(f: &mut Func) {
    if f.small {
        return;
    }
    let mut into = vec![0usize; f.blocks.len()];
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into[to] += 1;
        }
    }
    for k in f.order.clone() {
        let Some(k_at) = f.order.iter().position(|b| *b == k) else { continue };
        // the last block: a test going back to the loop's test block, before it
        let Term::Br { yes, no, .. } = f.blocks[k].term else { continue };
        let Some(h) = [yes, no].into_iter().find(|t| f.order[..k_at].contains(t)) else { continue };
        if !f.blocks[k].ins.is_empty() || h == k {
            continue;
        }
        let Term::Br { yes: a, no: b, .. } = f.blocks[h].term else { continue };
        if a == b || [a, b].iter().any(|x| *x == k || *x == h || into[*x] != 1) {
            continue;
        }
        // (both ways go on to one small block, which tests and goes on to the last one or out)
        let (Term::Jmp(j), Term::Jmp(j2)) = (&f.blocks[a].term, &f.blocks[b].term) else { continue };
        let j = *j;
        if j != *j2 || into[j] != 2 || into[k] != 1 || f.blocks[j].ins.len() > 3 || [a, b, h, k].contains(&j) {
            continue;
        }
        let Term::Br { yes: jy, no: jn, .. } = f.blocks[j].term else { continue };
        if jy != k && jn != k || jy == jn {
            continue;
        }
        // the copies
        for way in [a, b] {
            let ins = f.blocks[j].ins.clone();
            f.blocks[way].ins.extend(ins);
            f.blocks[way].term = f.blocks[j].term.clone();
        }
        f.blocks[j].ins.clear();
        f.blocks[j].term = Term::Never;
        into[k] = 2;
        // the order: the first way, the last block, the test, the other way
        f.order.retain(|x| *x != a && *x != k && *x != j && *x != b);
        let h_at = f.order.iter().position(|x| *x == h).unwrap();
        f.order.insert(h_at + 1, b);
        f.order.insert(h_at, k);
        f.order.insert(h_at, a);
    }
}

/// For the shorter code, the same instructions at the end of each way into a block (`c =
/// getchar()` before a loop and at the end of its body): made once, in a block of their own
/// just before it, that each way goes on to.
fn shared_tails(f: &mut Func) {
    if !f.small {
        return;
    }
    let mut into: Vec<Vec<B>> = vec![Vec::new(); f.blocks.len()];
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into[to].push(b);
        }
    }
    for j in f.order.clone() {
        let ways = into[j].clone();
        if ways.len() < 2 || ways.contains(&j) || j == f.order[0] || !ways.iter().all(|w| matches!(f.blocks[*w].term, Term::Jmp(to) if to == j)) {
            continue;
        }
        // (the longest run of instructions every way ends with)
        let shown = |b: B, k: usize| format!("{:?}", f.blocks[b].ins[f.blocks[b].ins.len() - k]);
        let mut common = 0;
        while ways.iter().all(|w| f.blocks[*w].ins.len() > common) && ways.iter().all(|w| shown(*w, common + 1) == shown(ways[0], common + 1)) {
            common += 1;
        }
        // (worth it where what's shared is more than a jump: a call, or two instructions)
        let start = f.blocks[ways[0]].ins.len() - common;
        let shared: Vec<Ins> = f.blocks[ways[0]].ins[start..].to_vec();
        if common == 0 || (common == 1 && !matches!(shared[0], Ins::Call { .. })) || shared.iter().any(|i| matches!(i, Ins::Params(_) | Ins::Vector(_))) {
            continue;
        }
        for w in &ways {
            let len = f.blocks[*w].ins.len();
            f.blocks[*w].ins.truncate(len - common);
        }
        let t = f.blocks.len();
        f.blocks.push(Block { ins: shared, term: Term::Jmp(j), weight: f.blocks[j].weight });
        into.push(Vec::new());
        for w in &ways {
            f.blocks[*w].term = Term::Jmp(t);
        }
        let at = f.order.iter().position(|b| *b == j).unwrap();
        f.order.insert(at, t);
        into[j] = vec![t];
        into[t] = ways;
    }
}

/// For the faster code, a block that ends by jumping to a small block laid out elsewhere (Crunch's
/// `n = 3 * n + 1`, then the halving that follows every step) takes a copy of that block's code
/// and its end: the jump goes, and the copy goes on where the block would. (Not for the shorter
/// code: the copy is more code.)
fn tail_copies(f: &mut Func) {
    if f.small {
        return;
    }
    for i in 0..f.order.len() {
        let a = f.order[i];
        let Term::Jmp(b) = f.blocks[a].term else { continue };
        let next = f.order.get(i + 1).copied();
        let small = f.blocks[b].ins.len() <= 3 && f.blocks[b].ins.iter().all(|ins| !matches!(ins, Ins::Call { .. } | Ins::Vector(_) | Ins::Params(_) | Ins::Fill { .. } | Ins::Utf8 { .. }));
        if b == a || Some(b) == next || b == f.order[0] || !small || !matches!(f.blocks[b].term, Term::Br { .. }) {
            continue;
        }
        let (ins, term) = (f.blocks[b].ins.clone(), f.blocks[b].term.clone());
        f.blocks[a].ins.extend(ins);
        f.blocks[a].term = term;
    }
}

/// `term` going to block `to` instead of `from`.
fn retarget(term: &mut Term, from: B, to: B) {
    match term {
        Term::Jmp(target) if *target == from => *target = to,
        Term::Br { yes, no, .. } => {
            for target in [yes, no] {
                if *target == from {
                    *target = to;
                }
            }
        }
        _ => {}
    }
}

/// See `Emit::tail_call`; `bare`: function `f` has nothing in its frame and no registers to give
/// back.
fn tail_call(f: &Func, windows: bool, bare: bool, b: B) -> bool {
    let block = &f.blocks[b];
    let Some(Ins::Call { args, kept, ret, .. }) = block.ins.last() else { return false };
    let floats: Vec<bool> = (0..args.len()).map(|i| kept[i].is_some_and(|(_, _, float)| float) || matches!(args[i].0, Op::R(v) if f.float[v])).collect();
    if arg_places(windows, &floats).iter().any(|at| matches!(at, ArgAt::Stack(_))) {
        return false;
    }
    // (for the shorter code, not where the frame given back would be written again: a jump to
    // the one there is is shorter)
    let returned = match &block.term {
        Term::Ret(v) => *v,
        Term::Jmp(to) if f.blocks[*to].ins.is_empty() && (bare || !f.small) => match f.blocks[*to].term {
            Term::Ret(v) => v,
            _ => return false,
        },
        _ => return false,
    };
    match returned {
        None => true,
        Some(v) => *ret == Some(v),
    }
}

/// The places in the frame whose address a pointer may hold: a write through a pointer may be to
/// them. An address only compared or worked with (the check that two arrays don't overlap, before
/// a loop copies one to the other a vector at a time) isn't one.
fn escaping_places(f: &Func) -> HashSet<usize> {
    // the registers made from a place's address: it, moved, or with something added
    let mut from: HashMap<V, usize> = HashMap::default();
    loop {
        let before = from.len();
        for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
            let made = match ins {
                Ins::Lea { dst, addr: Addr { base: Base::Slot(slot), .. } } => Some((*dst, *slot)),
                Ins::Lea { dst, addr: Addr { base: Base::Reg(r), .. } } | Ins::Mov { dst, src: Op::R(r) } | Ins::Bin { dst, a: r, .. } => from.get(r).map(|slot| (*dst, *slot)),
                _ => None,
            };
            if let Some((dst, slot)) = made {
                from.entry(dst).or_insert(slot);
            }
        }
        if from.len() == before {
            break;
        }
    }
    let mut escaping = HashSet::default();
    for block in f.order.iter().map(|b| &f.blocks[*b]) {
        for ins in &block.ins {
            let worked_with = match ins {
                Ins::Lea { addr: Addr { base: Base::Reg(_), index: None, .. }, .. } | Ins::Mov { .. } | Ins::Bin { .. } | Ins::Set { cmp: Cmp::Regs(..), .. } | Ins::Ext { .. } => true,
                _ => false,
            };
            if !worked_with {
                for used in ins.uses() {
                    if let Some(slot) = from.get(&used) {
                        escaping.insert(*slot);
                    }
                }
            }
        }
        if !matches!(block.term, Term::Br { cmp: Cmp::Regs(..), .. }) {
            for used in block.term.uses() {
                if let Some(slot) = from.get(&used) {
                    escaping.insert(*slot);
                }
            }
        }
    }
    escaping
}

/// A value worked out before that's still there.
#[derive(Clone)]
enum Known {
    /// a division's quotient or remainder: of what, by what, which of the two, and where the
    /// division is (its block and its place there)
    Div(V, Divisor, bool, (B, usize)),
    /// an int sign-extended
    Ext(V),
    /// an index checked against a length
    Range(V, i64),
    /// a pointer checked not to be null
    Null(V),
    /// what's at an address: its bytes, whether they're sign-extended, and whether into 64 bits
    Load(Addr, u8, bool, bool),
    /// a float at an address (and whether it's 4 bytes)
    FLoad(Addr, bool),
    /// arithmetic: `a op b` (and whether on 64 bits)
    Bin(BinOp, bool, V, Op),
    /// a shift: left or right, on 64 bits or not, of what, by what
    Shift(bool, bool, V, Op),
    /// an address worked out from registers
    Lea(Addr),
    /// arithmetic on floats, in a function that calls Surf's math (what it's called with, twice)
    FBin(FOp, bool, V, V),
    /// a call of one of Surf's math functions
    Math(String, Vec<Op>),
    /// a float number, in such a function
    FNumber(u64),
    /// a float divided by a number (and whether they're 4 bytes), the float read for nothing else (see `reuse`)
    FDivBy(bool, V, u64),
    /// a number other than 0 (and whether on 64 bits), for the shorter code: `mov r, n` takes 5
    /// bytes, a register that has it already none (`x / 4096` three times with `idiv`)
    Number(i64, bool),
}

/// The registers what's known is made of.
fn known_reads(k: &Known) -> Vec<V> {
    match k {
        Known::Number(..) | Known::FNumber(_) => Vec::new(),
        Known::FBin(_, _, a, b) => vec![*a, *b],
        Known::FDivBy(_, a, _) => vec![*a],
        Known::Math(_, args) => args.iter().filter_map(|a| if let Op::R(v) = a { Some(*v) } else { None }).collect(),
        Known::Ext(src) | Known::Range(src, _) | Known::Null(src) => vec![*src],
        Known::Div(a, Divisor::Reg(b), ..) => vec![*a, *b],
        Known::Div(a, Divisor::Number(_), ..) => vec![*a],
        Known::Load(addr, ..) | Known::Lea(addr) | Known::FLoad(addr, _) => {
            let mut used = Vec::new();
            addr.uses(&mut used);
            used
        }
        Known::Bin(_, _, a, b) | Known::Shift(_, _, a, b) => match b {
            Op::R(b) => vec![*a, *b],
            Op::I(_) => vec![*a],
        },
    }
}

/// A sign extension, a range check or a read of memory that's made again with nothing changed
/// since is the first one's value: what read the second reads the first (or a copy of it, if
/// either is written elsewhere too). What's known goes from a block to the next where that's the
/// only way in.
fn reuse(f: &mut Func) {
    let (_, writes) = counts(f);
    let addressed = escaping_places(f);
    // the numbers some values are (each written once)
    let mut numbers: HashMap<V, i64> = HashMap::default();
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            if let Ins::Mov { dst, src: Op::I(c) } = ins
                && writes[*dst] == 1
            {
                numbers.insert(*dst, *c);
            }
        }
    }
    // the floats read by nothing but divisions by one number, two or more of them (and where they're
    // changed: `sum += x`): known across any
    // call, the quotient takes no register its dividend didn't (`sum / N` printed, then returned)
    let mut others: HashSet<V> = HashSet::default();
    let mut float_numbers: HashMap<V, u64> = HashMap::default();
    for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
        if let Ins::FConst { dst, bits } = ins
            && writes[*dst] == 1
        {
            float_numbers.insert(*dst, *bits);
        }
    }
    let mut divided: HashMap<(V, u64, bool), u32> = HashMap::default();
    for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
        if let Ins::FBin { op: FOp::Div, a, b: by, single, .. } = ins
            && let Some(bits) = float_numbers.get(by)
        {
            *divided.entry((*a, *bits, *single)).or_default() += 1;
        } else {
            let defs = ins.defs();
            others.extend(ins.uses().into_iter().filter(|v| !defs.contains(v)));
        }
    }
    others.extend(f.order.iter().flat_map(|b| f.blocks[*b].term.uses()));
    let by_one: HashMap<V, usize> = divided.keys().fold(HashMap::default(), |mut m, (a, ..)| {
        *m.entry(*a).or_default() += 1;
        m
    });
    divided.retain(|(a, ..), n| *n > 1 && by_one[a] == 1 && !others.contains(a));
    // the values that stand for others: each is read in the other's place
    let mut stands: HashMap<V, V> = HashMap::default();
    let mut into = vec![Vec::new(); f.blocks.len()];
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            into[to].push(b);
        }
    }
    let mut at_end: Vec<Option<Vec<(Known, V)>>> = vec![None; f.blocks.len()];
    let wide = f.wide.clone();
    let small = f.small;
    let math = f.order.iter().any(|b| f.blocks[*b].ins.iter().any(Ins::math));
    let order = reverse_postorder(f);
    for i in 0..order.len() {
        let b = order[i];
        let mut known: Vec<(Known, V)> = match into[b][..] {
            [only] if i > 0 => at_end[only].clone().unwrap_or_default(),
            // (where several ways meet, all of them seen already: what each knows, in the same
            // register; not a division's other result, which is found where the division is)
            ref ways if i > 0 && !ways.is_empty() && ways.iter().all(|p| at_end[*p].is_some()) => {
                let same = |a: &(Known, V), b: &(Known, V)| a.1 == b.1 && (a.0 == b.0 || matches!((&a.0, &b.0), (Known::Null(x), Known::Null(y)) if x == y));
                let first = at_end[ways[0]].clone().unwrap_or_default();
                first
                    .into_iter()
                    .filter(|k| !matches!(k.0, Known::Div(..)) && ways[1..].iter().all(|p| at_end[*p].as_ref().is_some_and(|other| other.iter().any(|o| same(k, o)))))
                    .collect()
            }
            // (a loop's first block, the ways round not seen yet: what's known coming in that the
            // loop can't change, the registers it's in and is made of written nowhere in the loop,
            // and memory read only if the loop writes none: `n = min(len[a], len[b])` before a
            // loop and `len[a] - len[b]` after it read once)
            ref ways if i > 0 && ways.iter().any(|p| at_end[*p].is_some()) => {
                let seen: Vec<B> = ways.iter().copied().filter(|p| at_end[*p].is_some()).collect();
                let round: Vec<B> = ways.iter().copied().filter(|p| at_end[*p].is_none()).collect();
                // the loop: the blocks that get to a way round without going through this one
                // (none can be got to from where the function starts but through it)
                let mut body: HashSet<B> = HashSet::from_iter([b]);
                let mut todo = round;
                let mut through = true;
                while let Some(x) = todo.pop() {
                    if x == f.order[0] {
                        through = false;
                        break;
                    }
                    if body.insert(x) {
                        todo.extend(into[x].iter().copied());
                    }
                }
                if !through {
                    Vec::new()
                } else {
                    let mut written: HashSet<V> = HashSet::default();
                    let mut memory = false;
                    for x in &body {
                        for ins in &f.blocks[*x].ins {
                            written.extend(ins.defs());
                            memory |= matches!(ins, Ins::Store { .. } | Ins::MemBin { .. } | Ins::FStore { .. } | Ins::Move16 { .. } | Ins::Fill { .. } | Ins::Call { .. } | Ins::Vector(_));
                        }
                    }
                    let same = |a: &(Known, V), b: &(Known, V)| a.1 == b.1 && (a.0 == b.0 || matches!((&a.0, &b.0), (Known::Null(x), Known::Null(y)) if x == y));
                    let first = at_end[seen[0]].clone().unwrap_or_default();
                    first
                        .into_iter()
                        .filter(|k| !matches!(k.0, Known::Div(..)) && seen[1..].iter().all(|p| at_end[*p].as_ref().is_some_and(|other| other.iter().any(|o| same(k, o)))))
                        .filter(|(k, value)| {
                            !written.contains(value) && !known_reads(k).iter().any(|r| written.contains(r)) && !(memory && matches!(k, Known::Load(..) | Known::FLoad(..))) && !matches!(k, Known::Number(..))
                        })
                        .collect()
                }
            }
            _ => Vec::new(),
        };
        let mut kept: Vec<Ins> = Vec::with_capacity(f.blocks[b].ins.len());
        // the stores since memory was last read: each one's place, its bytes, where it is
        let mut stored: Vec<(Addr, u8, usize)> = Vec::new();
        let mut dead: Vec<usize> = Vec::new();
        for mut ins in std::mem::take(&mut f.blocks[b].ins) {
            for used in ins.uses_mut() {
                *used = standing(&stands, *used);
            }
            // a copy of a value that's written once, itself written once: the value itself
            if let Ins::Mov { dst, src: Op::R(src) } = &ins
                && writes[*dst] == 1
                && writes.get(*src).is_none_or(|n| *n == 1)
                && wide.get(*dst) == wide.get(*src)
                && dst != src
            {
                stands.insert(*dst, *src);
                continue;
            }
            // a pointer checked before, and not changed since: not checked again
            if let Ins::Null { src, .. } = &ins
                && known.iter().any(|(k, _)| matches!(k, Known::Null(checked) if checked == src))
            {
                continue;
            }
            // a store to a place stored to before, with nothing read from memory since: only this
            // one counts (what's between works on registers, or stores elsewhere)
            let reads_memory = !matches!(
                &ins,
                Ins::Mov { .. }
                    | Ins::Lea { .. }
                    | Ins::Bin { .. }
                    | Ins::Un { .. }
                    | Ins::Ctz { .. }
                    | Ins::Shift { .. }
                    | Ins::Set { cmp: Cmp::Regs(..), .. }
                    | Ins::Cmov { cmp: Cmp::Regs(..), .. }
                    | Ins::Ext { .. }
                    | Ins::Narrow { .. }
                    | Ins::Store { .. }
                    | Ins::Div { .. }
                    | Ins::DivWide { .. }
                    | Ins::MulHigh { .. }
                    | Ins::ShiftZeros { .. }
                    | Ins::DivRem { .. }
                    | Ins::DivBy { .. }
                    | Ins::FConst { .. }
                    | Ins::FMov { .. }
            );
            if let Ins::Store { addr, size, .. } = &ins {
                stored.retain(|(before, before_size, index)| {
                    let covered = before == addr && before_size <= size;
                    if covered {
                        dead.push(*index);
                    }
                    !covered
                });
                stored.push((addr.clone(), *size, kept.len()));
            } else if reads_memory {
                stored.clear();
            } else {
                // (a place whose address is made of a register written here is another place now)
                let defs = ins.defs();
                stored.retain(|(addr, ..)| {
                    let mut made_of = Vec::new();
                    addr.uses(&mut made_of);
                    !defs.iter().any(|d| made_of.contains(d))
                });
            }
            let key = match &ins {
                Ins::Ext { src, .. } => Some(Known::Ext(*src)),
                Ins::Range { src, len, .. } => Some(Known::Range(*src, *len)),
                // (bytes that fill the register are the same signed or not)
                Ins::Load { dst, addr, size, signed } => Some(Known::Load(addr.clone(), *size, *signed || *size == if wide[*dst] { 8 } else { 4 }, wide[*dst])),
                Ins::Div { rem, a, b: by, .. } => Some(Known::Div(*a, numbers.get(by).map_or(Divisor::Reg(*by), |c| Divisor::Number(*c)), *rem, (b, kept.len()))),
                Ins::Bin { op, wide, a, b: by, .. } => Some(Known::Bin(*op, *wide, *a, *by)),
                Ins::FLoad { addr, single, .. } => Some(Known::FLoad(addr.clone(), *single)),
                Ins::Shift { left, wide, a, count, .. } => Some(Known::Shift(*left, *wide, *a, *count)),
                Ins::Lea { addr, .. } => Some(Known::Lea(addr.clone())),
                Ins::Mov { dst, src: Op::I(c) } if small && *c != 0 => Some(Known::Number(*c, wide[*dst])),
                Ins::FBin { op: FOp::Div, a, b: by, single, .. } if float_numbers.get(by).is_some_and(|bits| divided.contains_key(&(*a, *bits, *single))) => Some(Known::FDivBy(*single, *a, float_numbers[by])),
                Ins::FBin { op, a, b, single, .. } if math => Some(Known::FBin(*op, *single, *a, *b)),
                Ins::FConst { bits, .. } if math => Some(Known::FNumber(*bits)),
                Ins::Call { symbol, args, .. } if ins.math() => Some(Known::Math(symbol.clone(), args.iter().map(|(a, _)| *a).collect())),
                _ => None,
            };
            let defs = ins.defs();
            let mut again = key.as_ref().and_then(|key| known.iter().find(|(k, _)| k == key)).map(|(_, value)| *value);
            // the other result of a division made before: that division gives both
            if again.is_none()
                && let Some(Known::Div(a, by, rem, _)) = &key
                && let Some((Known::Div(.., (block, index)), first)) = known.iter().find(|(k, _)| matches!(k, Known::Div(a2, by2, rem2, _) if a2 == a && by2 == by && rem2 != rem)).cloned()
            {
                let other = f.fresh(false, false);
                let place = if block == b { &mut kept[index] } else { &mut f.blocks[block].ins[index] };
                if let Ins::Div { a, b, .. } = *place {
                    let (quot, remainder) = if *rem { (first, other) } else { (other, first) };
                    *place = Ins::DivRem { quot, rem: remainder, a, b };
                    known.push((Known::Div(a, by.clone(), *rem, (block, index)), other));
                    again = Some(other);
                }
            }
            if let Some(value) = again {
                if writes[defs[0]] == 1 && writes.get(value).is_none_or(|n| *n == 1) {
                    stands.insert(defs[0], value);
                    continue;
                }
                ins = if f.float[defs[0]] { Ins::FMov { dst: defs[0], src: value } } else { Ins::Mov { dst: defs[0], src: Op::R(value) } };
            }
            // what the instruction changes is no longer known
            // (what a write to memory can change: a place in the frame whose address is never
            // taken, only a write to it, by name; any other place, any write or call but those)
            let private = |addr: &Addr| matches!(addr.base, Base::Slot(slot) if !addressed.contains(&slot));
            let written = match &ins {
                Ins::Store { addr, .. } | Ins::MemBin { addr, .. } | Ins::FStore { addr, .. } | Ins::Move16 { to: addr, .. } => Some(addr),
                _ => None,
            };
            let changes = |read: &Addr| match (&ins, written) {
                (Ins::Vector(_), _) => true,
                (call, _) if call.math() => false,
                (Ins::Call { .. }, _) => !private(read),
                (_, Some(to)) if private(to) => read.base == to.base,
                (_, Some(_)) => !private(read),
                _ => false,
            };
            let reads = known_reads;
            // (nor a number across a call: kept, it would take a register the function saves)
            // (of floats, only what's called with: across any other call it would take one too)
            let call = matches!(ins, Ins::Call { .. });
            let other_call = call && !ins.math();
            known.retain(|(k, value)| {
                !defs.contains(value) && !matches!(k, Known::Load(read, ..) | Known::FLoad(read, _) if changes(read)) && !reads(k).iter().any(|r| defs.contains(r)) && !(call && matches!(k, Known::Number(..) | Known::FNumber(_))) && !(other_call && matches!(k, Known::FBin(..)))
            });
            // (what's just been stored whole is what a read of the place gives)
            if let Ins::Store { addr, src: Op::R(src), size } = &ins
                && *size == if wide.get(*src).copied().unwrap_or(false) { 8 } else { 4 }
            {
                known.push((Known::Load(addr.clone(), *size, true, *size == 8), *src));
            }
            // (a value read into a register it's made from says nothing of that register now)
            if again.is_none()
                && let Some(key) = key
                && !reads(&key).contains(&defs[0])
            {
                known.push((key, defs[0]));
            }
            if let Ins::Null { src, .. } = &ins {
                known.push((Known::Null(*src), *src));
            }
            kept.push(ins);
        }
        // (a division found again later is changed where it is, by its place: the stores that
        // don't count go only now)
        let at_end_of_block = known;
        let mut index = 0;
        kept.retain(|_| {
            index += 1;
            !dead.contains(&(index - 1))
        });
        let known: Vec<(Known, V)> = at_end_of_block
            .into_iter()
            .map(|(k, v)| match k {
                Known::Div(a, by, rem, (block, at)) if block == b => (Known::Div(a, by, rem, (block, at - dead.iter().filter(|d| **d < at).count())), v),
                other => (other, v),
            })
            .collect();
        f.blocks[b].ins = kept;
        at_end[b] = Some(known);
    }
    // (a value may be read before the code that made it, in the order the blocks are written)
    for block in &mut f.blocks {
        for used in block.ins.iter_mut().flat_map(Ins::uses_mut).chain(block.term.uses_mut()) {
            *used = standing(&stands, *used);
        }
    }
}

/// The sine and the cosine of the same angle are worked out by one call, which gives both in one
/// register (`math.sf`'s `__sf_sincos`): most of what either takes, the angle's place in the circle,
/// is the same for both. Returns whether there were any.
fn sines_and_cosines(f: &mut Func) -> bool {
    let of = |ins: &Ins| match ins {
        Ins::Call { symbol, args, ret: Some(ret), .. } if args.len() == 1 && ins.math() => {
            let bare = symbol.trim_end_matches(']');
            let cosine = bare.ends_with("surf_cos") || bare.ends_with("surf_avx2_cos");
            if cosine || bare.ends_with("surf_sin") || bare.ends_with("surf_avx2_sin") { Some((cosine, args[0].0, *ret)) } else { None }
        }
        _ => None,
    };
    let mut any = false;
    if !f.order.iter().any(|b| f.blocks[*b].ins.iter().any(|ins| of(ins).is_some())) {
        return false;
    }
    let (_, writes) = counts(f);
    let once = |v: V| writes.get(v).is_some_and(|n| *n == 1);
    for b in f.order.clone() {
        // (the blocks that can only be got to through this one)
        let mut around = HashSet::from_iter([b]);
        let mut todo = if b == f.order[0] { Vec::new() } else { vec![f.order[0]] };
        while let Some(x) = todo.pop() {
            if around.insert(x) {
                todo.extend(f.blocks[x].term.targets());
            }
        }
        let after: Vec<B> = f.order.iter().copied().filter(|x| !around.contains(x) && f.blocks[*x].weight >= f.blocks[b].weight).collect();
        let mut at = 0;
        while at < f.blocks[b].ins.len() {
            let ins = &f.blocks[b].ins;
            let Some((cosine, angle, first)) = of(&ins[at]) else {
                at += 1;
                continue;
            };
            // (the other one, before the angle, or what the other gives, is anything else)
            let mut other = None;
            for (i, later) in ins.iter().enumerate().skip(at + 1) {
                if let Some((c, a, ret)) = of(later)
                    && c != cosine
                    && a == angle
                    && ret != first
                    && Op::R(ret) != angle
                    && !ins[at + 1..i].iter().any(|x| x.uses().contains(&ret) || x.defs().contains(&ret))
                {
                    other = Some((i, ret));
                    break;
                }
                if later.defs().iter().any(|d| Op::R(*d) == angle) {
                    break;
                }
            }
            let mut place = other.map(|(i, second)| (b, i, second));
            // (or in a block that comes after, each of the three written once)
            if place.is_none() && once(first) && matches!(angle, Op::R(v) if once(v)) {
                place = after.iter().find_map(|&x| {
                    f.blocks[x].ins.iter().enumerate().find_map(|(i, later)| of(later).filter(|(c, a, ret)| *c != cosine && *a == angle && once(*ret)).map(|(_, _, ret)| (x, i, ret)))
                });
            }
            let Some((from, i, second)) = place.filter(|_| Op::R(first) != angle) else {
                at += 1;
                continue;
            };
            let both = f.fresh_float(true);
            let (sine, cos) = if cosine { (second, first) } else { (first, second) };
            f.blocks[from].ins.remove(i);
            let ins = &mut f.blocks[b].ins;
            if let Ins::Call { symbol, ret, .. } = &mut ins[at] {
                let end = symbol.trim_end_matches(']').len();
                symbol.replace_range(end - 3..end, "sincos");
                *ret = Some(both);
            }
            ins.splice(at + 1..at + 1, [Ins::PairSecond { dst: cos, a: both }, Ins::FMov { dst: sine, src: both }]);
            any = true;
            at += 3;
        }
    }
    any
}

/// `compare`, which reads `value`, reading it from memory instead (it's `size` bytes there,
/// sign-extended if `signed`); returns whether it could.
fn fuse_compare(cc: Cc, wide: bool, compare: &mut Cmp, value: V, addr: &Addr, size: u8, signed: bool) -> bool {
    let compared = if wide { 8 } else { 4 };
    let whole = size >= 4 && size >= compared;
    match *compare {
        Cmp::Regs(a, b) if a == value && b != Op::R(value) => {
            // (a byte can be compared where it is with a number it could be, for equality)
            let byte = size == 1 && matches!(cc, Cc::E | Cc::Ne) && matches!(b, Op::I(c) if if signed { (-128..=127).contains(&c) } else { (0..=255).contains(&c) });
            if whole || byte {
                *compare = Cmp::Left(addr.clone(), if byte { 1 } else { compared }, b);
            }
            whole || byte
        }
        Cmp::Regs(a, Op::R(b)) if b == value && a != value && whole => {
            *compare = Cmp::Right(a, addr.clone());
            true
        }
        _ => false,
    }
}

/// Values read from memory for one instruction are read by that instruction itself, where it has
/// a form for it: `mov eax, [m]` / `cmp eax, 5` is `cmp dword [m], 5`, and `mov eax, [m]` /
/// `inc eax` / `mov [m], eax` is `inc dword [m]`.
/// The double `value`, read from `mem` by `ins[at]`, read by the operation that takes it instead
/// (its only reader, in this block, with nothing written on the way if it's at an address):
/// whether it could be.
fn fuse_double(ins: &mut [Ins], at: usize, value: V, mem: FMem) -> bool {
    let mut made_of = Vec::new();
    mem.uses(&mut made_of);
    for next in &mut ins[at + 1..] {
        if !next.uses().contains(&value) {
            let kept = matches!(mem, FMem::Bits(_))
                || !(matches!(next, Ins::Store { .. } | Ins::MemBin { .. } | Ins::Call { .. } | Ins::Move16 { .. } | Ins::Params(_) | Ins::Vector(_) | Ins::FStore { .. } | Ins::PairStore { .. } | Ins::Utf8 { .. } | Ins::Fill { .. })
                    || next.defs().iter().any(|d| made_of.contains(d)));
            if kept {
                continue;
            }
            return false;
        }
        let new = match *next {
            Ins::FBin { op, dst, a, b, single } if b == value && a != value && op != FOp::Bits => Ins::FBinMem { op, dst, a, b: mem, single },
            Ins::FBin { op: op @ (FOp::Add | FOp::Mul), dst, a, b, single } if a == value && b != value => Ins::FBinMem { op, dst, a: b, b: mem, single },
            Ins::FMulSub { op, dst, a, b, c } if c == value && a != value && b != value => Ins::FMulSubMem { op, dst, a, b, c: mem },
            Ins::FMulSub { op, dst, a, b, c } if b == value && a != value && c != value => Ins::FMulMemSub { op, dst, a, b: mem, c },
            Ins::FMulSub { op, dst, a, b, c } if a == value && b != value && c != value => Ins::FMulMemSub { op, dst, a: b, b: mem, c },
            _ => return false,
        };
        *next = new;
        return true;
    }
    false
}

fn fuse(f: &mut Func) {
    let (reads, writes) = counts(f);
    let once = |v: V| reads[v] == 1 && writes[v] == 1;
    for &b in &f.order {
        let wide = &f.wide;
        let block = &mut f.blocks[b];
        let mut i = 0;
        while i < block.ins.len() {
            // (a double read by the one operation that takes it: from memory, no register for it)
            let double = match &block.ins[i] {
                Ins::FConst { dst, bits } if *bits != 0 && once(*dst) => Some((*dst, FMem::Bits(*bits))),
                Ins::FLoad { dst, addr, single: false } if once(*dst) => Some((*dst, FMem::At(addr.clone()))),
                _ => None,
            };
            if let Some((value, mem)) = double {
                if fuse_double(&mut block.ins, i, value, mem) {
                    block.ins.remove(i);
                } else {
                    i += 1;
                }
                continue;
            }
            let Ins::Load { dst: value, addr, size, signed } = block.ins[i].clone() else {
                i += 1;
                continue;
            };
            // ([m] = [m] op x for a value kept in the frame, which one register holds as it's
            // read, changed and written back (see `spill`): `inc dword [m]`)
            if i + 2 < block.ins.len()
                && reads[value] == 2
                && writes[value] == 2
                && let Ins::Bin { op, dst, a, b: other, .. } = block.ins[i + 1].clone()
                && dst == value
                && a == value
                && other != Op::R(value)
                && !matches!(op, BinOp::Mul)
                && let Ins::Store { addr: to, src: Op::R(stored), size: stored_size } = &block.ins[i + 2]
                && *stored == value
                && *to == addr
                && *stored_size == size
            {
                block.ins.splice(i..i + 3, [Ins::MemBin { op, size, addr, src: other }]);
                i += 1;
                continue;
            }
            if !once(value) {
                i += 1;
                continue;
            }
            // [m] = [m] op x
            if i + 2 < block.ins.len()
                && let Ins::Bin { op, dst: result, a, b: other, .. } = block.ins[i + 1].clone()
                && let Ins::Store { addr: to, src: Op::R(stored), size: stored_size } = &block.ins[i + 2]
                && once(result)
                && *stored == result
                && *to == addr
                && *stored_size == size
                && !matches!(op, BinOp::Mul)
            {
                let by = if a == value && other != Op::R(value) {
                    Some(other)
                } else if other == Op::R(value) && a != value && op != BinOp::Sub {
                    Some(Op::R(a))
                } else {
                    None
                };
                if let Some(src) = by {
                    block.ins.splice(i..i + 3, [Ins::MemBin { op, size, addr, src }]);
                    i += 1;
                    continue;
                }
            }
            // the instruction that reads it, if what's between changes neither memory nor the
            // registers the address is made of
            let mut made_of = Vec::new();
            addr.uses(&mut made_of);
            let mut reader = None;
            for j in i + 1..=block.ins.len() {
                let Some(next) = block.ins.get(j) else {
                    reader = block.term.uses().contains(&value).then_some(j);
                    break;
                };
                if next.uses().contains(&value) {
                    reader = Some(j);
                    break;
                }
                if matches!(next, Ins::Store { .. } | Ins::MemBin { .. } | Ins::Call { .. } | Ins::Move16 { .. } | Ins::Params(_) | Ins::Vector(_) | Ins::FStore { .. } | Ins::PairStore { .. }) || next.defs().iter().any(|d| made_of.contains(d)) {
                    break;
                }
            }
            let fused = match reader {
                Some(j) if j == block.ins.len() => match &mut block.term {
                    Term::Br { cc, wide, cmp, .. } => fuse_compare(*cc, *wide, cmp, value, &addr, size, signed),
                    _ => false,
                },
                Some(j) => {
                    let ins = &mut block.ins[j];
                    match ins {
                        Ins::Bin { op, wide: wide_op, dst, a, b } if size >= 4 && size >= if *wide_op { 8 } else { 4 } => {
                            let with = if *b == Op::R(value) && *a != value {
                                Some(*a)
                            } else if *a == value && *op != BinOp::Sub {
                                match *b {
                                    Op::R(other) if other != value => Some(other),
                                    _ => None,
                                }
                            } else {
                                None
                            };
                            match with {
                                Some(a) => {
                                    *ins = Ins::BinMem { op: *op, wide: *wide_op, dst: *dst, a, addr: addr.clone() };
                                    true
                                }
                                None => false,
                            }
                        }
                        Ins::Set { cc, wide, cmp, .. } => fuse_compare(*cc, *wide, cmp, value, &addr, size, signed),
                        // an int from memory sign-extended: read that way
                        Ins::Ext { dst, src } if *src == value && size == 4 && !wide[value] => {
                            *ins = Ins::Load { dst: *dst, addr: addr.clone(), size: 4, signed: true };
                            true
                        }
                        _ => false,
                    }
                }
                None => false,
            };
            if fused {
                block.ins.remove(i);
            } else {
                i += 1;
            }
        }
    }
}

impl PartialEq for Known {
    fn eq(&self, other: &Known) -> bool {
        match (self, other) {
            (Known::Div(a, by, rem, _), Known::Div(a2, by2, rem2, _)) => a == a2 && by == by2 && rem == rem2,
            (Known::Ext(a), Known::Ext(b)) => a == b,
            (Known::Range(a, n), Known::Range(b, m)) => a == b && n == m,
            (Known::Load(a, size, signed, wide), Known::Load(b, size2, signed2, wide2)) => a == b && size == size2 && signed == signed2 && wide == wide2,
            (Known::Bin(op, wide, a, b), Known::Bin(op2, wide2, a2, b2)) => op == op2 && wide == wide2 && a == a2 && b == b2,
            (Known::Shift(left, wide, a, b), Known::Shift(left2, wide2, a2, b2)) => left == left2 && wide == wide2 && a == a2 && b == b2,
            (Known::Lea(a), Known::Lea(b)) => a == b,
            (Known::FLoad(a, single), Known::FLoad(b, single2)) => a == b && single == single2,
            (Known::Number(a, wide), Known::Number(b, wide2)) => a == b && wide == wide2,
            (Known::FBin(op, single, a, b), Known::FBin(op2, single2, a2, b2)) => op == op2 && single == single2 && a == a2 && b == b2,
            (Known::Math(name, args), Known::Math(name2, args2)) => name == name2 && args == args2,
            (Known::FNumber(a), Known::FNumber(b)) => a == b,
            (Known::FDivBy(s1, a1, n1), Known::FDivBy(s2, a2, n2)) => s1 == s2 && a1 == a2 && n1 == n2,
            _ => false,
        }
    }
}

// ---- which registers ----

type Bits = Vec<u64>;

fn has(bits: &Bits, i: usize) -> bool {
    bits[i / 64] & (1 << (i % 64)) != 0
}

fn put(bits: &mut Bits, i: usize) {
    bits[i / 64] |= 1 << (i % 64);
}

fn take(bits: &mut Bits, i: usize) {
    bits[i / 64] &= !(1 << (i % 64));
}

fn ones(bits: &Bits) -> impl Iterator<Item = usize> + '_ {
    bits.iter().enumerate().flat_map(|(w, word)| (0..64).filter(move |b| word & (1 << b) != 0).map(move |b| w * 64 + b))
}

/// The virtual registers whose values are still needed at the end of each block.
fn liveness(f: &Func) -> Vec<Bits> {
    let words = f.wide.len().div_ceil(64).max(1);
    let empty = vec![0u64; words];
    // what each block reads before writing it, and what it writes
    let mut reads = vec![empty.clone(); f.blocks.len()];
    let mut writes = vec![empty.clone(); f.blocks.len()];
    for &b in &f.order {
        let block = &f.blocks[b];
        for ins in &block.ins {
            for v in ins.uses() {
                if !has(&writes[b], v) {
                    put(&mut reads[b], v);
                }
            }
            for v in ins.defs() {
                put(&mut writes[b], v);
            }
        }
        for v in block.term.uses() {
            if !has(&writes[b], v) {
                put(&mut reads[b], v);
            }
        }
    }
    let mut live_in = vec![empty.clone(); f.blocks.len()];
    let mut live_out = vec![empty; f.blocks.len()];
    loop {
        let mut changed = false;
        for &b in f.order.iter().rev() {
            let mut out = live_out[b].clone();
            for to in f.blocks[b].term.targets() {
                for (word, other) in out.iter_mut().zip(&live_in[to]) {
                    *word |= other;
                }
            }
            let into: Bits = (0..words).map(|w| reads[b][w] | (out[w] & !writes[b][w])).collect();
            if out != live_out[b] || into != live_in[b] {
                changed = true;
                live_out[b] = out;
                live_in[b] = into;
            }
        }
        if !changed {
            return live_out;
        }
    }
}

/// Leave out the operations whose value is never read. Returns whether any was.
/// What's live at the end of each block, counting only what's read by an instruction that's kept
/// (one with an effect, or whose result is read in turn): a counter read by nothing but its own
/// step is dead, with the step (see `Lower::reduced`).
fn faint(f: &Func) -> Vec<Bits> {
    let words = f.wide.len().div_ceil(64).max(1);
    let empty = vec![0u64; words];
    let mut live_in = vec![empty.clone(); f.blocks.len()];
    let mut live_out = vec![empty; f.blocks.len()];
    loop {
        let mut changed = false;
        for &b in f.order.iter().rev() {
            let block = &f.blocks[b];
            let mut out = live_out[b].clone();
            for to in block.term.targets() {
                for (word, other) in out.iter_mut().zip(&live_in[to]) {
                    *word |= other;
                }
            }
            let mut live = out.clone();
            for v in block.term.uses() {
                put(&mut live, v);
            }
            for ins in block.ins.iter().rev() {
                let defs = ins.defs();
                let kept = !ins.pure() || defs.iter().any(|d| has(&live, *d));
                for d in defs {
                    take(&mut live, d);
                }
                if kept {
                    for u in ins.uses() {
                        put(&mut live, u);
                    }
                }
            }
            if out != live_out[b] || live != live_in[b] {
                changed = true;
                live_out[b] = out;
                live_in[b] = live;
            }
        }
        if !changed {
            return live_out;
        }
    }
}

fn remove_dead(f: &mut Func, live_out: &[Bits]) -> bool {
    let mut removed = false;
    for &b in &f.order {
        let block = &mut f.blocks[b];
        let mut live = live_out[b].clone();
        for v in block.term.uses() {
            put(&mut live, v);
        }
        let mut kept = Vec::with_capacity(block.ins.len());
        for ins in std::mem::take(&mut block.ins).into_iter().rev() {
            let defs = ins.defs();
            if ins.pure() && defs.iter().all(|d| !has(&live, *d)) {
                removed = true;
                continue;
            }
            for d in defs {
                take(&mut live, d);
            }
            for u in ins.uses() {
                put(&mut live, u);
            }
            kept.push(ins);
        }
        kept.reverse();
        block.ins = kept;
    }
    removed
}

/// A register a virtual one would best be in.
#[derive(Clone, Copy)]
enum Hint {
    Reg(u8),
    /// the same as that one's (a move between them is then nothing)
    Same(V),
}

/// Which virtual registers are needed at the same time, and what each one's instructions ask of
/// its register.
struct Graph {
    /// for each, those whose values are needed while it holds its own
    with: Vec<Bits>,
    /// the registers it can't be in: those changed by an instruction it lives across
    forbidden: Vec<u32>,
    hints: Vec<Vec<Hint>>,
    /// how often it's used, counting loops (what's least used is kept in memory first)
    cost: Vec<u64>,
    /// how many instructions name it
    count: Vec<i64>,
}

impl Graph {
    fn build(f: &Func, live_out: &[Bits], os: Os) -> Graph {
        let n = f.wide.len();
        let words = n.div_ceil(64).max(1);
        let mut g = Graph { with: vec![vec![0; words]; n], forbidden: vec![0; n], hints: vec![Vec::new(); n], cost: vec![0; n], count: vec![0; n] };
        for &b in &f.order {
            let block = &f.blocks[b];
            let weight = block.weight;
            let mut live = live_out[b].clone();
            for v in block.term.uses() {
                put(&mut live, v);
                g.note(v, weight);
            }
            if let Term::Ret(Some(v)) = block.term {
                g.hints[v].push(Hint::Reg(if f.float[v] { XMM } else { RAX }));
            }
            for ins in block.ins.iter().rev() {
                let (defs, uses) = (ins.defs(), ins.uses());
                // a copy can share its source's register (they hold the same value)
                let same = match ins {
                    Ins::Mov { src: Op::R(s), .. } | Ins::Ext { src: s, .. } | Ins::Range { src: s, .. } | Ins::FMov { src: s, .. } => Some(*s),
                    _ => None,
                };
                for &d in &defs {
                    g.note(d, weight);
                    for other in ones(&live).chain(defs.iter().copied()) {
                        // (an int and a float are never in the same registers)
                        if other != d && Some(other) != same && f.float[other] == f.float[d] {
                            put(&mut g.with[d], other);
                            put(&mut g.with[other], d);
                        }
                    }
                }
                // what the instruction itself needs of the registers
                let mut changed = 0;
                let mut spared = None;
                match ins {
                    Ins::Call { args, ret, kept, .. } => {
                        changed = caller_saved(os);
                        let floats: Vec<bool> = args.iter().zip(kept).map(|((arg, _), kept)| kept.is_some_and(|(_, _, float)| float) || matches!(arg, Op::R(v) if f.float[*v])).collect();
                        for ((arg, _), at) in args.iter().zip(arg_places(os == Os::Windows, &floats)) {
                            if let (Op::R(v), ArgAt::Reg(r)) = (arg, at) {
                                g.hints[*v].push(Hint::Reg(r));
                            }
                        }
                        if let Some(ret) = ret {
                            g.hints[*ret].push(Hint::Reg(if f.float[*ret] { XMM } else { RAX }));
                        }
                    }
                    // (a loop done in vector registers uses them all; a 16-byte move goes through xmm0)
                    Ins::Vector(_) => changed = ALL_XMM,
                    Ins::Move16 { .. } => changed = bit(XMM),
                    Ins::Fill { to, from, .. } => {
                        changed = bit(RAX) | bit(RCX) | bit(RDI) | if from.is_some() { bit(RSI) } else { 0 };
                        g.hints[*to].push(Hint::Reg(RDI));
                        if let Some(from) = from {
                            g.hints[*from].push(Hint::Reg(RSI));
                        }
                    }
                    Ins::FSigned { dst, a: src, .. } => g.same(*dst, *src),
                    Ins::FMov { dst, src } | Ins::FNeg { dst, a: src } | Ins::FAbs { dst, a: src } | Ins::FHead { dst, a: src } | Ins::FSteps { dst, a: src } | Ins::FPower { dst, a: src } | Ins::FSqrt { dst, a: src } | Ins::FRound { dst, src } => g.same(*dst, *src),
                    Ins::FBin { op, dst, a, b, .. } => {
                        g.same(*dst, *a);
                        if matches!(op, FOp::Add | FOp::Mul | FOp::Bits) {
                            g.same(*dst, *b);
                        } else if dst != b && a != b {
                            // (`a - b` where `b` is would take a third register: `subsd` writes
                            // its first operand)
                            put(&mut g.with[*dst], *b);
                            put(&mut g.with[*b], *dst);
                        }
                    }
                    // eax is divided (edx:eax, in fact), the result is in eax, the remainder in edx
                    Ins::Div { rem, dst, a, b } => {
                        changed = bit(RAX) | bit(RDX);
                        g.forbidden[*b] |= changed;
                        g.hints[*a].push(Hint::Reg(RAX));
                        g.hints[*dst].push(Hint::Reg(if *rem { RDX } else { RAX }));
                    }
                    // (the factors either way round: rax holds one)
                    Ins::MulHigh { dst, a, b, .. } => {
                        changed = bit(RAX) | bit(RDX);
                        g.forbidden[*b] |= changed;
                        g.hints[*a].push(Hint::Reg(RAX));
                        g.hints[*dst].push(Hint::Reg(RDX));
                    }
                    Ins::DivWide { rem, dst, a, b, .. } => {
                        changed = bit(RAX) | bit(RDX);
                        g.forbidden[*b] |= changed;
                        g.hints[*a].push(Hint::Reg(RAX));
                        g.hints[*dst].push(Hint::Reg(if *rem { RDX } else { RAX }));
                    }
                    // (by a power of two, where the registers are; by another number, in eax and
                    // edx: see `Emit::divide_by`)
                    Ins::DivBy { by, .. } if i64::from(*by as i32).unsigned_abs().is_power_of_two() => {}
                    // (a 64-bit multiplication, the dividend read again after rax and rdx are written)
                    Ins::DivBy { dst, a, by, small, .. } if wide_division(i64::from(*by as i32), *small).is_some() => {
                        changed = bit(RAX) | bit(RDX);
                        g.forbidden[*a] |= changed;
                        g.hints[*dst].push(Hint::Reg(RAX));
                    }
                    Ins::DivBy { dst, a, .. } => {
                        changed = bit(RAX) | bit(RDX);
                        g.hints[*a].push(Hint::Reg(RAX));
                        g.hints[*dst].push(Hint::Reg(RAX));
                    }
                    Ins::DivRem { quot, rem, a, b } => {
                        changed = bit(RAX) | bit(RDX);
                        g.forbidden[*b] |= changed;
                        g.hints[*a].push(Hint::Reg(RAX));
                        g.hints[*quot].push(Hint::Reg(RAX));
                        g.hints[*rem].push(Hint::Reg(RDX));
                    }
                    // the count of a shift is in cl
                    Ins::Shift { dst, a, count: Op::R(count), .. } | Ins::ShiftZeros { dst, a, count: Op::R(count) } => {
                        changed = bit(RCX);
                        spared = Some(*count);
                        g.forbidden[*dst] |= changed;
                        if a != count {
                            g.forbidden[*a] |= changed;
                        }
                        g.hints[*count].push(Hint::Reg(RCX));
                        g.same(*dst, *a);
                    }
                    // (written with eax and ecx: see `Emit::ins`)
                    Ins::Utf8 { src, .. } => {
                        changed = bit(RAX) | bit(RCX);
                        g.hints[*src].push(Hint::Reg(RAX));
                    }
                    Ins::Params(list) => {
                        for (v, register) in list {
                            g.hints[*v].push(Hint::Reg(*register));
                        }
                    }
                    Ins::Mov { dst, src: Op::R(src) } | Ins::Ext { dst, src } | Ins::Narrow { dst, src, .. } | Ins::Range { dst, src, .. } => g.same(*dst, *src),
                    Ins::BinMem { dst, a, .. } | Ins::FBinMem { dst, a, .. } => g.same(*dst, *a),
                    Ins::FMulSub { dst, c, .. } | Ins::FMulMemSub { dst, c, .. } => g.same(*dst, *c),
                    Ins::Pair { op, dst, a, b: Two::Reg(b) } if ordered(op) => {
                        g.same(*dst, *a);
                        if dst != b && a != b {
                            put(&mut g.with[*dst], *b);
                            put(&mut g.with[*b], *dst);
                        }
                    }
                    Ins::PairPick { dst, a, b, .. } => {
                        g.same(*dst, *a);
                        if dst != b && a != b {
                            put(&mut g.with[*dst], *b);
                            put(&mut g.with[*b], *dst);
                        }
                    }
                    Ins::Pair { dst, a, .. } | Ins::PairOf { dst, first: a, .. } | Ins::PairMulSub { dst, c: Two::Reg(a), .. } | Ins::PairMulSub { dst, a, .. } => g.same(*dst, *a),
                    Ins::FMulSubMem { dst, a, b, .. } => {
                        g.same(*dst, *a);
                        g.same(*dst, *b);
                    }
                    // (in either value's register, the `cmov` is all: see `Emit::ins`)
                    Ins::Cmov { dst, yes, no, .. } => {
                        g.same(*dst, *no);
                        g.same(*dst, *yes);
                    }
                    Ins::Bin { op, dst, a, b, .. } => {
                        g.same(*dst, *a);
                        if let Op::R(b) = b
                            && *op != BinOp::Sub
                        {
                            g.same(*dst, *b);
                        }
                    }
                    Ins::Un { dst, a, .. } | Ins::Shift { dst, a, .. } | Ins::ShiftZeros { dst, a, .. } | Ins::AddWide { dst, a, .. } => g.same(*dst, *a),
                    _ => {}
                }
                if changed != 0 {
                    for v in ones(&live) {
                        if !defs.contains(&v) && Some(v) != spared {
                            g.forbidden[v] |= changed;
                        }
                    }
                }
                for d in defs {
                    take(&mut live, d);
                }
                for u in uses {
                    put(&mut live, u);
                    g.note(u, weight);
                }
            }
        }
        g
    }

    fn note(&mut self, v: V, weight: u64) {
        self.cost[v] += weight;
        self.count[v] += 1;
    }

    fn same(&mut self, a: V, b: V) {
        self.hints[a].push(Hint::Same(b));
        self.hints[b].push(Hint::Same(a));
    }

    /// A register for each virtual one, or the ones that can't get any.
    fn color(&self, f: &Func, os: Os) -> Result<Vec<u8>, Vec<V>> {
        let floats = float_allocatable(f);
        let n = f.wide.len();
        let allowed = |v: V| if f.float[v] { floats } else { ALLOCATABLE } & !self.forbidden[v];
        // the ones sure to get a register (fewer others around than registers they can be in) are
        // set aside first, the least used first, so the most used choose first; when none is
        // sure, the one least worth a register is set aside to try its luck last
        let mut gone: Vec<bool> = (0..n).map(|v| self.count[v] == 0).collect();
        let mut around: Vec<u32> = (0..n).map(|v| ones(&self.with[v]).filter(|u| !gone[*u]).count() as u32).collect();
        let mut stack = Vec::new();
        // (one that's sure stays so: those around it only go)
        let is_sure = |v: V, around: &[u32]| around[v] < allowed(v).count_ones();
        let key = |v: V| std::cmp::Reverse((f.unspillable[v], self.cost[v], v));
        let mut sure: std::collections::BinaryHeap<_> = (0..n).filter(|v| !gone[*v] && is_sure(*v, &around)).map(key).collect();
        loop {
            let left = || (0..n).filter(|v| !gone[*v]);
            let worth = |v: &V| (self.cost[*v] as f64) / f64::from(around[*v].max(1));
            let Some(pick) = sure
                .pop()
                .map(|std::cmp::Reverse((_, _, v))| v)
                .or_else(|| left().filter(|v| !f.unspillable[*v]).min_by(|a, b| worth(a).total_cmp(&worth(b)).then(a.cmp(b))))
                .or_else(|| left().next())
            else {
                break;
            };
            gone[pick] = true;
            stack.push(pick);
            for u in ones(&self.with[pick]) {
                if !gone[u] {
                    let was = is_sure(u, &around);
                    around[u] -= 1;
                    if !was && is_sure(u, &around) {
                        sure.push(key(u));
                    }
                }
            }
        }
        // (rdi and rsi are saved already where `rep stos` / `rep movs` use them: free for the
        // addresses they're given)
        let fills: u32 = callee_saved(os)
            & f.order.iter().flat_map(|b| &f.blocks[*b].ins).fold(0, |m, ins| match ins {
                Ins::Fill { from, .. } => m | bit(RDI) | if from.is_some() { bit(RSI) } else { 0 },
                _ => m,
            });
        // the registers the values get, chosen one value after another from the end of `stack`: with
        // those a caller wants back that they use, and the values that got none
        // (the registers each would take to save a move: a parameter's, an argument's)
        let wants: Vec<u32> = (0..n)
            .map(|v| if self.count[v] > 0 { self.hints[v].iter().fold(0, |m, h| if let Hint::Reg(wanted) = h { m | bit(*wanted) } else { m }) } else { 0 })
            .collect();
        let choose = |mut stack: Vec<V>| {
            let mut reg = vec![NONE; n];
            let mut spilled = Vec::new();
            let mut saved: u32 = 0;
            while let Some(v) = stack.pop() {
                let mut free = allowed(v);
                // (a register a value around it, not placed yet, would take to save a move: taking it
                // would make that value move)
                let mut wanted_around = [0i64; 32];
                for u in ones(&self.with[v]) {
                    if reg[u] != NONE {
                        free &= !bit(reg[u]);
                    } else {
                        let mut wanted = wants[u];
                        while wanted != 0 {
                            let r = wanted.trailing_zeros() as usize;
                            wanted_around[r] += if r >= 8 { 3 } else { 2 };
                            wanted &= wanted - 1;
                        }
                    }
                }
                // the cheapest register in bytes of code: one with a longer name (r8 to r15) costs a
                // byte in most instructions, one that must be saved its push and pop, and one that
                // makes a move unnecessary saves the move
                let score = |r: u8| {
                    let mut bytes = 0;
                    if r >= 8 && (r < XMM || r >= XMM + 8) {
                        bytes += if f.wide[v] { self.count[v] / 2 } else { self.count[v] };
                    }
                    let given = fills & bit(r) != 0 && self.hints[v].iter().any(|h| matches!(h, Hint::Reg(wanted) if *wanted == r));
                    // (and for the faster code, more than its bytes: the push and the pop are made at
                    // each call, a register's longer name costs nothing)
                    if callee_saved(os) & bit(r) != 0 && saved & bit(r) == 0 && !given {
                        bytes += if f.small { if r >= 8 { 4 } else { 2 } } else { 16 };
                    }
                    for hint in &self.hints[v] {
                        match hint {
                            Hint::Reg(wanted) if *wanted == r => bytes -= if r >= 8 { 3 } else { 2 },
                            Hint::Same(other) if reg[*other] == r => bytes -= if r >= 8 { 3 } else { 2 },
                            // (the other isn't placed yet, and can't be here: the move would stay)
                            Hint::Same(other) if reg[*other] == NONE && self.count[*other] > 0 && allowed(*other) & bit(r) == 0 => bytes += 1,
                            _ => {}
                        }
                    }
                    bytes + wanted_around[bit(r).trailing_zeros() as usize]
                };
                let order = if f.float[v] { float_preference(os) } else { preference(os) };
                match order.iter().copied().filter(|r| free & bit(*r) != 0).min_by_key(|r| score(*r)) {
                    Some(r) => {
                        reg[v] = r;
                        saved |= bit(r) & callee_saved(os);
                    }
                    None if !f.unspillable[v] => spilled.push(v),
                    // (a value read from the frame for one instruction must have a register: the
                    // least used of those around it that has one it could take is kept in the frame)
                    None => {
                        let evicted = ones(&self.with[v]).filter(|u| reg[*u] != NONE && !f.unspillable[*u] && allowed(v) & bit(reg[*u]) != 0 && !spilled.contains(u)).min_by_key(|u| (self.cost[*u], *u));
                        match evicted {
                            Some(u) => spilled.push(u),
                            None if spilled.is_empty() => panic!("internal error: no register for a value read from the frame"),
                            None => {}
                        }
                    }
                }
            }
            (reg, saved, spilled)
        };
        let (mut reg, mut saved, spilled) = choose(stack.clone());
        if !spilled.is_empty() {
            return Err(spilled);
        }
        // (for the faster code, where vector registers a caller wants back are used: floats once more
        // as they first appear, which needs no more registers than there are values at a time where
        // the code goes straight on; the better of the two)
        let floats_saved = |saved: u32| (saved & (0xFFFF << XMM)).count_ones();
        if !f.small && floats_saved(saved) > 0 {
            let mut appear: Vec<V> = Vec::new();
            for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
                appear.extend(ins.defs().into_iter().filter(|v| f.float[*v]));
            }
            let mut seen = vec![false; n];
            appear.retain(|v| !std::mem::replace(&mut seen[*v], true));
            // (the ones never given a value are the parameters: before all others)
            let mut again: Vec<V> = stack.iter().copied().filter(|v| !f.float[*v]).collect();
            let placed: HashSet<V> = stack.iter().copied().filter(|v| f.float[*v]).collect();
            again.extend(appear.iter().rev().filter(|v| placed.contains(v)));
            again.extend(stack.iter().copied().filter(|v| f.float[*v] && !seen[*v]));
            let (other, other_saved, spilled) = choose(again);
            if spilled.is_empty() && floats_saved(other_saved) < floats_saved(saved) {
                (reg, saved) = (other, other_saved);
            }
        }
        self.settle(&mut reg, saved, &allowed, f);
        Ok(reg)
    }

    /// Registers chosen one after the other leave moves that ones chosen later would have made
    /// unnecessary: each value goes to the register of one it's copied from or to, where nothing
    /// needed beside it is there, or changes places with the one value that is, as long as moves
    /// are saved by it. No register is used that wasn't (each may have to be saved).
    fn settle(&self, reg: &mut [u8], saved: u32, allowed: &dyn Fn(V) -> u32, f: &Func) {
        let taken: u32 = reg.iter().filter(|r| **r != NONE).fold(saved, |m, r| m | bit(*r));
        // what being in `r` saves `v`: a move for each hint it meets, weighed by how often it runs
        let gain = |reg: &[u8], v: V, r: u8| -> u64 {
            self.hints[v]
                .iter()
                .map(|h| match h {
                    Hint::Reg(wanted) if *wanted == r => self.cost[v] / (self.count[v].max(1) as u64),
                    Hint::Same(other) if reg[*other] == r => (self.cost[v] / (self.count[v].max(1) as u64)).min(self.cost[*other] / (self.count[*other].max(1) as u64)),
                    _ => 0,
                })
                .sum()
        };
        for _ in 0..8 {
            let mut changed = false;
            for v in 0..reg.len() {
                let from = reg[v];
                if from == NONE || self.hints[v].is_empty() {
                    continue;
                }
                let mut wanted: Vec<u8> = self.hints[v].iter().map(|h| match h { Hint::Reg(r) => *r, Hint::Same(o) => reg[*o] }).filter(|r| *r != NONE && *r != from && taken & bit(*r) != 0 && allowed(v) & bit(*r) != 0).collect();
                wanted.sort_unstable();
                wanted.dedup();
                for to in wanted {
                    let mut there = ones(&self.with[v]).filter(|u| reg[*u] == to);
                    let (first, more) = (there.next(), there.next().is_some());
                    if more {
                        continue;
                    }
                    let before = gain(reg, v, from) + first.map_or(0, |u| gain(reg, u, to));
                    if let Some(u) = first {
                        // (changing places: the other must fit where this one was)
                        if f.float[u] != f.float[v] || allowed(u) & bit(from) == 0 || ones(&self.with[u]).any(|w| w != v && reg[w] == from) {
                            continue;
                        }
                        reg[u] = from;
                    }
                    reg[v] = to;
                    let after = gain(reg, v, to) + first.map_or(0, |u| gain(reg, u, from));
                    if after > before {
                        changed = true;
                        break;
                    }
                    reg[v] = from;
                    if let Some(u) = first {
                        reg[u] = to;
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }
}

/// Whether `ins` uses `v`, the address `place` (of a place in the frame or of a global), only as
/// the base of its memory operands; those then name the place itself (`mov [rsp+296], rbx` for
/// `lea rax, [rsp+296]` / `mov [rax], rbx`), and the address needn't be made.
fn named_directly(ins: &mut Ins, v: V, place: &Addr) -> bool {
    let uses = ins.uses().iter().filter(|u| **u == v).count();
    let addrs = ins.addrs_mut();
    let bases = addrs.iter().filter(|a| a.base == Base::Reg(v)).count();
    let fine = addrs.iter().all(|a| {
        !matches!(a.index, Some((i, _)) if i == v)
            && (a.base != Base::Reg(v) || (fits(a.disp + place.disp) && (a.index.is_none() || !matches!(place.base, Base::Symbol(_)))))
    });
    if uses == 0 || uses != bases || !fine {
        return false;
    }
    for a in addrs {
        if a.base == Base::Reg(v) {
            *a = Addr { base: place.base.clone(), index: a.index, disp: a.disp + place.disp };
        }
    }
    true
}

/// Keep each of `spilled` in the frame: read into a register of its own for each instruction that
/// uses it, and written back from one after each that sets it.
fn spill(f: &mut Func, spilled: &[V]) -> Vec<(usize, V)> {
    let (reads, writes) = counts(f);
    // (the place in the frame each is kept in)
    let mut kept_at = Vec::new();
    for &v in spilled {
        // (an address made of no register: made again before each read, not kept in the frame,
        // where that's no longer than the frame's write and reads: an address in the frame
        // however often (5 bytes, as a read is), a global's (7 bytes) up to 6 times; and a float
        // number, read from the program's data where it's needed, however often, but for one of so
        // many arguments that a register for each at once isn't sure: a call passes what's kept in
        // the frame from there)
        let made = f.order.iter().flat_map(|b| &f.blocks[*b].ins).find(|ins| ins.defs().contains(&v)).cloned();
        let number = matches!(made, Some(Ins::FConst { .. }));
        // (the same of an address, where a call takes more than there are sure to be registers for)
        let at_once = if number { FLOAT_ARGS } else { 10 };
        let one_of_many = f.order.iter().flat_map(|b| &f.blocks[*b].ins).any(|ins| matches!(ins, Ins::Call { args, .. } if args.len() > at_once && ins.uses().contains(&v)));
        let often = |ins: &Ins| match ins {
            Ins::Lea { addr: Addr { base: Base::Symbol(_), .. }, .. } => 6,
            _ => u32::MAX,
        };
        if let Some(lea @ (Ins::Lea { .. } | Ins::FConst { .. })) = made.filter(|ins| writes[v] == 1 && !one_of_many && (number || (remade(ins) && reads[v] <= often(ins)))) {
            for b in 0..f.blocks.len() {
                let mut ins_out = Vec::new();
                for mut ins in std::mem::take(&mut f.blocks[b].ins) {
                    if ins.defs().contains(&v) {
                        continue;
                    }
                    if let Ins::Lea { addr: place, .. } = &lea
                        && named_directly(&mut ins, v, place)
                    {
                        ins_out.push(ins);
                        continue;
                    }
                    if ins.uses().contains(&v) {
                        let held = if number { f.fresh_float(true) } else { f.fresh(true, true) };
                        let mut again = lea.clone();
                        again.defs_mut().into_iter().for_each(|d| *d = held);
                        ins_out.push(again);
                        ins.uses_mut().into_iter().filter(|u| **u == v).for_each(|u| *u = held);
                    }
                    ins_out.push(ins);
                }
                if f.blocks[b].term.uses().contains(&v) {
                    let held = if number { f.fresh_float(true) } else { f.fresh(true, true) };
                    let mut again = lea.clone();
                    again.defs_mut().into_iter().for_each(|d| *d = held);
                    ins_out.push(again);
                    f.blocks[b].term.uses_mut().into_iter().filter(|u| **u == v).for_each(|u| *u = held);
                }
                f.blocks[b].ins = ins_out;
            }
            continue;
        }
        let slot = f.slots.len();
        f.slots.push(8);
        kept_at.push((slot, v));
        let wide = f.wide[v];
        let float = f.float[v];
        let size = if wide { 8 } else { 4 };
        // (a float: read and written as a double)
        let load = |dst: V| if float { Ins::FLoad { dst, addr: Addr::slot(slot), single: false } } else { Ins::Load { dst, addr: Addr::slot(slot), size, signed: true } };
        let store = |src: V| if float { Ins::FStore { addr: Addr::slot(slot), src, single: false } } else { Ins::Store { addr: Addr::slot(slot), src: Op::R(src), size } };
        for b in 0..f.blocks.len() {
            let mut ins_out = Vec::new();
            for mut ins in std::mem::take(&mut f.blocks[b].ins) {
                // (a call's arguments are passed from where they're kept)
                if let Ins::Call { args, kept, .. } = &mut ins {
                    for ((arg, _), kept) in args.iter_mut().zip(kept) {
                        if *arg == Op::R(v) {
                            *arg = Op::I(0);
                            *kept = Some((slot, wide, float));
                        }
                    }
                }
                let (used, set) = (ins.uses().contains(&v), ins.defs().contains(&v));
                if !used && !set {
                    ins_out.push(ins);
                    continue;
                }
                // (a number is stored as it is)
                if let Ins::Mov { src: Op::I(c), .. } = ins
                    && fits(c)
                {
                    ins_out.push(Ins::Store { addr: Addr::slot(slot), src: Op::I(c), size });
                    continue;
                }
                // (and a float number as the int its bits are)
                if let Ins::FConst { bits, .. } = ins {
                    ins_out.push(Ins::Store { addr: Addr::slot(slot), src: Op::I(bits as i64), size: 8 });
                    continue;
                }
                let held = if float { f.fresh_float(true) } else { f.fresh(wide, true) };
                if used {
                    ins_out.push(load(held));
                    ins.uses_mut().into_iter().filter(|u| **u == v).for_each(|u| *u = held);
                }
                ins.defs_mut().into_iter().filter(|d| **d == v).for_each(|d| *d = held);
                ins_out.push(ins);
                if set {
                    ins_out.push(store(held));
                }
            }
            if f.blocks[b].term.uses().contains(&v) {
                let held = if float { f.fresh_float(true) } else { f.fresh(wide, true) };
                ins_out.push(load(held));
                f.blocks[b].term.uses_mut().into_iter().filter(|u| **u == v).for_each(|u| *u = held);
            }
            f.blocks[b].ins = ins_out;
        }
    }
    kept_at
}

/// The ints live across calls of functions seldom called (`*_slow`, see `inlined`) and no other
/// calls, those calls outside loops: each written to the frame before such a call and read back
/// after it, rather than kept in a register calls keep, which the function would save on entry
/// and give back on return however seldom it made those calls (the map's `place`: its index
/// made again now and then, the rest of it without a register saved).
/// With `only`, those of these values that live across no calls but ones hardly ever made (see
/// `rare`), in loops too: there are too few registers that calls keep, and others are free. Returns
/// whether there were any.
fn around_slow_calls(f: &mut Func, only: Option<&[V]>) -> bool {
    let live_out = liveness(f);
    let n = f.wide.len();
    let seldom = |ins: &Ins, weight: u64| matches!(ins, Ins::Call { symbol, .. } if symbol.ends_with("_slow") && (weight <= 1 || only.is_some() && hardly_ever(symbol)));
    // (the values live across each call, after it: the call's result isn't)
    let across = |f: &Func, b: B, visit: &mut dyn FnMut(usize, &Ins, &Bits)| {
        let block = &f.blocks[b];
        let mut live = live_out[b].clone();
        for v in block.term.uses() {
            put(&mut live, v);
        }
        for (k, ins) in block.ins.iter().enumerate().rev() {
            for d in ins.defs() {
                take(&mut live, d);
            }
            if matches!(ins, Ins::Call { .. }) {
                visit(k, ins, &live);
            }
            for u in ins.uses() {
                put(&mut live, u);
            }
        }
    };
    let (mut rare, mut other) = (vec![false; n], vec![false; n]);
    // (a number or a place's address is made again instead: see `spill`)
    if only.is_some() {
        let (_, writes) = counts(f);
        for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins).filter(|ins| remade(ins)) {
            ins.defs().into_iter().filter(|d| writes[*d] == 1).for_each(|d| other[d] = true);
        }
    }
    for &b in &f.order {
        let weight = f.blocks[b].weight;
        across(f, b, &mut |_, ins, live| {
            let to = if seldom(ins, weight) { &mut rare } else { &mut other };
            for v in ones(live) {
                to[v] = true;
            }
        });
    }
    let chosen: HashMap<V, usize> = (0..n)
        .filter(|v| rare[*v] && !other[*v] && !f.float[*v] && only.is_none_or(|only| only.contains(v)))
        .map(|v| {
            f.slots.push(8);
            (v, f.slots.len() - 1)
        })
        .collect();
    if chosen.is_empty() {
        return false;
    }
    for b in f.order.clone() {
        let weight = f.blocks[b].weight;
        let mut around: Vec<(usize, Vec<V>)> = Vec::new();
        across(f, b, &mut |k, ins, live| {
            if seldom(ins, weight) {
                around.push((k, ones(live).filter(|v| chosen.contains_key(v)).collect()));
            }
        });
        // (from the last call back, so the places of those before stay where they were)
        for (k, saved) in around {
            let size = |v: V| if f.wide[v] { 8 } else { 4 };
            let after: Vec<Ins> = saved.iter().map(|&v| Ins::Load { dst: v, addr: Addr::slot(chosen[&v]), size: size(v), signed: true }).collect();
            let before: Vec<Ins> = saved.iter().map(|&v| Ins::Store { addr: Addr::slot(chosen[&v]), src: Op::R(v), size: size(v) }).collect();
            let ins = &mut f.blocks[b].ins;
            ins.splice(k + 1..k + 1, after);
            ins.splice(k..k, before);
        }
    }
    true
}

/// No place in the frame (see `slots_named`).
const NO_PLACE: i64 = i64::MIN;

/// Which of `f`'s slots its code names: the others need no place in the frame.
fn slots_named(f: &Func) -> Vec<bool> {
    let mut named = vec![false; f.slots.len()];
    let note = |named: &mut Vec<bool>, addr: &Addr| {
        if let Base::Slot(slot) = addr.base {
            named[slot] = true;
        }
    };
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            match ins {
                // (it names its own)
                Ins::Vector(_) => return vec![true; f.slots.len()],
                Ins::Call { kept, .. } => kept.iter().flatten().for_each(|(slot, ..)| named[*slot] = true),
                Ins::Utf8 { slot, .. } => named[*slot] = true,
                Ins::Cmov { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } => note(&mut named, addr),
                _ => ins.clone().addrs_mut().into_iter().for_each(|addr| note(&mut named, addr)),
            }
        }
        if let Term::Br { cmp: Cmp::Left(addr, ..) | Cmp::Right(_, addr), .. } = &f.blocks[b].term {
            note(&mut named, addr);
        }
    }
    named
}

/// A machine register for each virtual register of `f` (which changes: what's never read goes,
/// and what gets no register is kept in the frame).
fn allocate(f: &mut Func, os: Os) -> Result<Vec<u8>, HashSet<B>> {
    if !f.small {
        around_slow_calls(f, None);
    }
    // (the registers `promote` made: one kept in the frame after all stays there)
    let mut made: HashSet<V> = HashSet::default();
    while remove_dead(f, &faint(f)) {}
    for _ in 0..64 {
        let live = liveness(f);
        if remove_dead(f, &live) {
            continue;
        }
        match Graph::build(f, &live, os).color(f, os) {
            Ok(reg) => return Ok(reg),
            // (two doubles don't fit in a place in the frame: the caller makes those loops without them)
            Err(spilled) if spilled.iter().any(|v| f.pairs.contains_key(v)) => return Err(spilled.iter().filter_map(|v| f.pairs.get(v).copied()).collect()),
            // (one that only calls hardly ever made keep from a register is written before them)
            Err(spilled) if !f.small && around_slow_calls(f, Some(&spilled)) => {}
            Err(spilled) => {
                let kept_at = spill(f, &spilled);
                // (a value kept in the frame for want of registers somewhere in the function is
                // still kept in a register in each loop that uses it, read before the loop and
                // written back after: it's in the frame only where registers run short)
                let fresh: HashSet<usize> = kept_at.into_iter().filter(|(_, v)| !made.contains(v)).map(|(slot, _)| slot).collect();
                if !fresh.is_empty() {
                    made.extend(promote(f, &HashSet::default(), &(HashMap::default(), HashSet::default()), Some(&fresh)));
                    merge_copies(f);
                }
                // (what's read from the frame for one instruction is read by that instruction)
                fuse(f);
            }
        }
    }
    panic!("internal error: a function's values couldn't be given registers")
}

/// The ints that can't be below 0, whatever their value: every instruction that gives one a value
/// gives it one that isn't (an `and` with a number that isn't, a byte or 16 bits read without
/// their sign, a comparison's 0 or 1, an index checked, a number that isn't, the remainder of one
/// by a number above 0, one shifted right, a copy of one). Such an int is the same number as 64
/// bits once its register's upper half is 0 (see `Ins::Ext`).
fn not_negative(f: &Func) -> Vec<bool> {
    let n = f.wide.len();
    // (assumed of each until an instruction gives it a value that may be below 0)
    let mut fine = vec![true; n];
    let mut defined = vec![false; n];
    loop {
        let mut changed = false;
        for &b in &f.order {
            for ins in &f.blocks[b].ins {
                let ok = match ins {
                    Ins::Bin { op: BinOp::And, wide: false, b: Op::I(c), .. } => (0..=i64::from(i32::MAX)).contains(c),
                    Ins::Load { size: 1 | 2, signed: false, .. } => true,
                    Ins::Narrow { signed: false, .. } => true,
                    Ins::Set { .. } => true,
                    Ins::Range { checked: true, .. } => true,
                    Ins::Mov { src: Op::I(c), .. } => (0..=i64::from(i32::MAX)).contains(c),
                    Ins::Mov { src: Op::R(r), .. } => !f.wide[*r] && fine[*r] && defined[*r],
                    Ins::DivBy { rem: true, a, by, positive, .. } => *by > 0 && (*positive || (fine[*a] && defined[*a])),
                    Ins::Shift { left: false, wide: false, a, .. } => fine[*a] && defined[*a],
                    _ => false,
                };
                for d in ins.defs() {
                    defined[d] = true;
                    if !ok && fine[d] {
                        fine[d] = false;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            return fine.iter().zip(&defined).map(|(f, d)| *f && *d).collect();
        }
    }
}

/// The ints whose register's upper half may hold something other than 0: what arrives from
/// outside (parameters, results of calls), and the copies of those (a copy to the same register
/// is no instruction). Every instruction that writes an int's register clears that half.
fn unclean(f: &Func) -> Vec<bool> {
    let mut unclean = vec![false; f.wide.len()];
    loop {
        let mut changed = false;
        let mut mark = |v: V, unclean: &mut Vec<bool>| {
            if !unclean[v] {
                unclean[v] = true;
                changed = true;
            }
        };
        for &b in &f.order {
            for ins in &f.blocks[b].ins {
                match ins {
                    Ins::Params(list) => list.iter().for_each(|(v, _)| mark(*v, &mut unclean)),
                    // (a list's index from its end: a sum of ints, made by this generator's code)
                    Ins::Call { symbol, .. } if symbol.ends_with("__sf_list_back_slow") => {}
                    Ins::Call { ret: Some(ret), .. } => mark(*ret, &mut unclean),
                    Ins::Mov { dst, src: Op::R(src) } | Ins::Bin { op: BinOp::Add | BinOp::Sub, dst, a: src, b: Op::I(0), .. } if f.wide[*src] || unclean[*src] => mark(*dst, &mut unclean),
                    _ => {}
                }
            }
        }
        if !changed {
            return unclean;
        }
    }
}

/// Whether block `b` calls what's hardly ever called (see `rare_last`).
fn rare(b: &Block) -> bool {
    b.ins.iter().any(|ins| matches!(ins, Ins::Call { symbol, .. } if hardly_ever(symbol)))
}

/// The runtime's functions that a loop hardly ever calls: a list's index from its end or out of
/// range, a list that grows.
fn hardly_ever(symbol: &str) -> bool {
    symbol.ends_with("__sf_list_back_slow") || symbol.ends_with("__grow_slow")
}

/// The blocks that call what's hardly ever called (a list's index from its end or out of range, a
/// list that grows) go after the others, out of the way of what runs again and again.
fn rare_last(f: &mut Func) {
    // (for the shorter code only those in loops: the jump back takes room)
    let (last, rest): (Vec<B>, Vec<B>) = f.order.iter().copied().partition(|b| *b != f.order[0] && rare(&f.blocks[*b]) && (!f.small || f.blocks[*b].weight > 1));
    if !last.is_empty() {
        f.order = rest.into_iter().chain(last).collect();
    }
}

// ---- the code ----

/// How a value gets to a register.
#[derive(Clone, Copy, PartialEq)]
enum Move {
    /// all 64 bits
    Whole,
    /// the low 32
    Half,
    /// the low 32, sign-extended to 64
    Extended,
}

/// The instructions of a kernel (see `Emit::kernel`), for one CPU level: SSE2's two-operand
/// forms on xmm registers, AVX2's three-operand ones on ymm, AVX-512's on zmm. Vector registers
/// are named by number; `width` is how many bytes of them an instruction works on.
struct VectorCode {
    cpu: Cpu,
    lines: Vec<String>,
}

impl VectorCode {
    fn line(&mut self, text: String) {
        self.lines.push(text);
    }

    /// Register `n` as `width` bytes.
    fn reg(width: i64, n: usize) -> String {
        match width {
            16 => format!("xmm{n}"),
            32 => format!("ymm{n}"),
            _ => format!("zmm{n}"),
        }
    }

    /// In the lines from `start`, what's read into a register for one instruction, its last operand there,
    /// is read by that instruction (AVX's may read at any address; SSE2's only at a multiple of 16).
    fn read_in_place(&mut self, start: usize) {
        if self.cpu == Cpu::Sse2 {
            return;
        }
        let mut i = start;
        while i < self.lines.len() {
            let read = self.lines[i].strip_prefix("vmovdqu").and_then(|rest| rest.split_once(' ')).and_then(|(_, operands)| operands.split_once(", "));
            let Some((register, place)) = read.filter(|(_, place)| place.ends_with(']')).map(|(r, p)| (r.to_string(), p.to_string())) else {
                i += 1;
                continue;
            };
            // (a register by its number: `ymm1` and `xmm1` are one, `ymm12` another)
            let number = &register[3..];
            let names = |line: &str| line.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| w.get(1..3) == Some("mm") && w[3..] == *number).count();
            let users: Vec<usize> = (start..self.lines.len()).filter(|j| *j != i && names(&self.lines[*j]) > 0).collect();
            let last = format!(", {register}");
            match users[..] {
                [j] if j > i && names(&self.lines[j]) == 1 && self.lines[j].starts_with("vp") && self.lines[j].matches(", ").count() == 2 && self.lines[j].ends_with(&last) => {
                    let line = &mut self.lines[j];
                    line.truncate(line.len() - register.len());
                    line.push_str(&place);
                    self.lines.remove(i);
                }
                _ => i += 1,
            }
        }
    }

    /// `d` = a copy of `a` (SSE2, before an instruction that changes its first operand).
    fn copy(&mut self, d: usize, a: usize) {
        if d != a {
            self.line(format!("movdqa xmm{d}, xmm{a}"));
        }
    }

    /// `d` = `a op b` in every lane of `size` bytes. SSE2 hasn't 32-bit multiplications, maxima
    /// and minima of signed ints: they're put together from what it has, in registers 14 and 15.
    /// (`d` may be `a`, not `b`.)
    fn bin(&mut self, op: VBin, size: u8, width: i64, d: usize, a: usize, b: usize) {
        let s = match size {
            1 => "b",
            8 => "q",
            _ => "d",
        };
        if self.cpu == Cpu::Sse2 {
            match op {
                VBin::Mul => {
                    // the even lanes' products, then the odd ones', put back together
                    self.line(format!("movdqa xmm14, xmm{a}"));
                    self.line(format!("pmuludq xmm14, xmm{b}"));
                    self.line(format!("movdqa xmm15, xmm{a}"));
                    self.line("psrlq xmm15, 32".to_string());
                    self.line(format!("movdqa xmm{d}, xmm{b}"));
                    self.line(format!("psrlq xmm{d}, 32"));
                    self.line(format!("pmuludq xmm15, xmm{d}"));
                    self.line(format!("pshufd xmm{d}, xmm14, 8"));
                    self.line("pshufd xmm15, xmm15, 8".to_string());
                    self.line(format!("punpckldq xmm{d}, xmm15"));
                }
                VBin::Max | VBin::Min => {
                    // where `a` is the one wanted, `a`; elsewhere `b`
                    let (high, low) = if op == VBin::Max { (a, b) } else { (b, a) };
                    self.line(format!("movdqa xmm15, xmm{high}"));
                    self.line(format!("pcmpgtd xmm15, xmm{low}"));
                    self.line("movdqa xmm14, xmm15".to_string());
                    self.line(format!("pand xmm14, xmm{a}"));
                    self.line(format!("pandn xmm15, xmm{b}"));
                    self.line("por xmm15, xmm14".to_string());
                    self.line(format!("movdqa xmm{d}, xmm15"));
                }
                _ => {
                    let word = match op {
                        VBin::Add => format!("padd{s}"),
                        VBin::Sub => format!("psub{s}"),
                        VBin::And => "pand".to_string(),
                        VBin::Or => "por".to_string(),
                        _ => "pxor".to_string(),
                    };
                    self.copy(d, a);
                    self.line(format!("{word} xmm{d}, xmm{b}"));
                }
            }
            return;
        }
        let evex = width == 64;
        let word = match op {
            VBin::Add => format!("vpadd{s}"),
            VBin::Sub => format!("vpsub{s}"),
            VBin::Mul => "vpmulld".to_string(),
            VBin::And => if evex { "vpandd" } else { "vpand" }.to_string(),
            VBin::Or => if evex { "vpord" } else { "vpor" }.to_string(),
            VBin::Xor => if evex { "vpxord" } else { "vpxor" }.to_string(),
            VBin::Max => "vpmaxsd".to_string(),
            VBin::Min => "vpminsd".to_string(),
        };
        self.line(format!("{word} {}, {}, {}", Self::reg(width, d), Self::reg(width, a), Self::reg(width, b)));
    }

    /// Register 15 = every bit set.
    fn ones(&mut self, width: i64) {
        match self.cpu {
            Cpu::Sse2 => self.line("pcmpeqd xmm15, xmm15".to_string()),
            Cpu::Avx2 => self.line("vpcmpeqd ymm15, ymm15, ymm15".to_string()),
            Cpu::Avx512 => self.line(format!("vpternlogd {0}, {0}, {0}, 255", Self::reg(width, 15))),
        }
    }

    /// `d` = 0.
    fn zero(&mut self, d: usize) {
        match self.cpu {
            Cpu::Sse2 => self.line(format!("pxor xmm{d}, xmm{d}")),
            // (a VEX instruction on xmm clears the rest of the register)
            _ => self.line(format!("vpxor xmm{d}, xmm{d}, xmm{d}")),
        }
    }

    /// `d` = the 32-bit register `r` in every 4-byte lane.
    fn splat(&mut self, width: i64, d: usize, r: &str) {
        match self.cpu {
            Cpu::Sse2 => {
                self.line(format!("movd xmm{d}, {r}"));
                self.line(format!("pshufd xmm{d}, xmm{d}, 0"));
            }
            Cpu::Avx2 => {
                self.line(format!("vmovd xmm{d}, {r}"));
                self.line(format!("vpbroadcastd ymm{d}, xmm{d}"));
            }
            Cpu::Avx512 => self.line(format!("vpbroadcastd {}, {r}", Self::reg(width, d))),
        }
    }

    /// `d` = the 64-bit register `r` in every 8-byte lane.
    fn splat_wide(&mut self, width: i64, d: usize, r: &str) {
        match self.cpu {
            Cpu::Sse2 => {
                self.line(format!("movq xmm{d}, {r}"));
                self.line(format!("punpcklqdq xmm{d}, xmm{d}"));
            }
            Cpu::Avx2 => {
                self.line(format!("vmovq xmm{d}, {r}"));
                self.line(format!("vpbroadcastq ymm{d}, xmm{d}"));
            }
            Cpu::Avx512 => self.line(format!("vpbroadcastq {}, {r}", Self::reg(width, d))),
        }
    }

    /// `d` = -1 in the 4-byte lanes where `a cc b` holds (as signed ints), 0 in the others.
    fn mask(&mut self, cc: Cc, width: i64, d: usize, a: usize, b: usize) {
        if self.cpu == Cpu::Avx512 {
            let predicate = match cc {
                Cc::E => 0,
                Cc::L => 1,
                Cc::Le => 2,
                Cc::Ne => 4,
                Cc::Ge => 5,
                _ => 6,
            };
            self.line(format!("vpcmpd k1, {}, {}, {predicate}", Self::reg(width, a), Self::reg(width, b)));
            self.line(format!("vpmovm2d {}, k1", Self::reg(width, d)));
            return;
        }
        // equal, or greater (with the sides swapped for less); the rest are the opposites of those
        let (equal, x, y, flip) = match cc {
            Cc::E => (true, a, b, false),
            Cc::Ne => (true, a, b, true),
            Cc::G => (false, a, b, false),
            Cc::Le => (false, a, b, true),
            Cc::L => (false, b, a, false),
            _ => (false, b, a, true),
        };
        let word = if equal { "pcmpeqd" } else { "pcmpgtd" };
        match self.cpu {
            Cpu::Sse2 => {
                self.copy(d, x);
                self.line(format!("{word} xmm{d}, xmm{y}"));
            }
            _ => self.line(format!("v{word} ymm{d}, ymm{x}, ymm{y}")),
        }
        if flip {
            self.ones(width);
            self.bin(VBin::Xor, 4, width, d, d, 15);
        }
    }

    /// `d` = 1 in the lanes of a byte where `a cc b` holds (as unsigned ones), 0 in the others;
    /// `one` holds 1 in each.
    fn byte_ones(&mut self, cc: Cc, width: i64, d: usize, a: usize, b: usize, one: usize) {
        // (the sides swapped for greater)
        let (cc, a, b) = match cc {
            Cc::G => (Cc::L, b, a),
            Cc::Ge => (Cc::Le, b, a),
            _ => (cc, a, b),
        };
        let (d, a, b, one) = (Self::reg(width, d), Self::reg(width, a), Self::reg(width, b), Self::reg(width, one));
        if self.cpu == Cpu::Avx512 {
            let predicate = match cc {
                Cc::E => 0,
                Cc::L => 1,
                Cc::Le => 2,
                _ => 4,
            };
            self.line(format!("vpcmpub k1, {a}, {b}, {predicate}"));
            self.line(format!("vpmovm2b {d}, k1"));
            self.line(format!("vpandd {d}, {d}, {one}"));
            return;
        }
        // (below: what's left of `b` less `a`, 0 where it's less than nothing; at most: the lesser
        // of the two is `a`)
        let steps: &[(&str, &str, &str)] = match cc {
            Cc::E => &[("pcmpeqb", &a, &b), ("pand", &d, &one)],
            Cc::Ne => &[("pcmpeqb", &a, &b), ("pandn", &d, &one)],
            Cc::L => &[("psubusb", &b, &a), ("pminub", &d, &one)],
            _ => &[("pminub", &a, &b), ("pcmpeqb", &d, &a), ("pand", &d, &one)],
        };
        for (word, x, y) in steps {
            if self.cpu == Cpu::Sse2 {
                if *x != d {
                    self.line(format!("movdqa {d}, {x}"));
                }
                self.line(format!("{word} {d}, {y}"));
            } else {
                self.line(format!("v{word} {d}, {x}, {y}"));
            }
        }
    }

    /// Register `a`'s lanes put together with `op` (a sum, the greatest or the least), into its
    /// first lane: halves folded onto each other.
    /// (`size`: how many bytes a lane is)
    fn across(&mut self, op: VBin, size: u8, width: i64, a: usize) {
        if width == 64 {
            self.line(format!("vextracti64x4 ymm13, zmm{a}, 1"));
            self.bin(op, size, 32, a, a, 13);
        }
        if width >= 32 {
            self.line(format!("vextracti128 xmm13, ymm{a}, 1"));
            self.bin(op, size, 16, a, a, 13);
        }
        let shuffle = if self.cpu == Cpu::Sse2 { "pshufd" } else { "vpshufd" };
        for order in if size == 8 { &[78][..] } else { &[78, 177] } {
            self.line(format!("{shuffle} xmm13, xmm{a}, {order}"));
            self.bin(op, size, 16, a, a, 13);
        }
    }
}

/// What puts two folds of the same kind together.
fn fold_op(how: Fold) -> VBin {
    match how {
        Fold::Sum | Fold::Bytes => VBin::Add,
        Fold::Max => VBin::Max,
        Fold::Min => VBin::Min,
        Fold::Any(_) => VBin::Or,
    }
}

struct Emit<'c, 'a, 'f> {
    cg: &'c mut CodeGen<'a>,
    f: &'f Func,
    reg: &'f [u8],
    unclean: Vec<bool>,
    /// (see `not_negative`)
    natural: Vec<bool>,
    /// where each place in the frame is, from rsp
    slot_at: Vec<i64>,
    /// the bytes the frame takes below the saved registers
    frame: i64,
    /// the callee-saved registers the function uses, pushed on entry
    saved: Vec<u8>,
    /// the callee-saved vector registers it uses (Windows), each with where it's kept in the frame
    saved_xmm: Vec<(u8, i64)>,
    /// the registers of the two floats the block before compared as it ended
    compared: Option<(u8, u8)>,
    windows: bool,
    /// whether a call right before the function returns may be a jump to the function called
    /// (not in `main`, nor where a pointer may point into the frame: see `tail_call`)
    tail: bool,
    /// the call being made is such a jump
    in_tail: bool,
    /// xmm0 holds 0: the instruction before cleared 16 bytes with it
    xmm0_zero: bool,
    /// the ints only ever read as their lowest byte (see `byte_only`)
    bytes: Vec<bool>,
}

impl Emit<'_, '_, '_> {
    /// Where slot `slot` is, from rsp.
    fn place_of(&self, slot: usize) -> i64 {
        let at = self.slot_at[slot];
        assert!(at != NO_PLACE, "internal error: a place in the frame is used but was given none");
        at
    }

    fn emit(&mut self, text: &str) {
        self.cg.emit(text);
    }

    /// A trap for the check just compared (see `CodeGen::trapping`): `j<fails>` to a `ud2` after
    /// the function's code; for the shorter code, `j<holds>` over a `ud2` right there (4 bytes, not
    /// a jump that may take 6).
    fn trap(&mut self, fails: &str, holds: &str, kind: u8, reg: u8, site: String) {
        let label = self.cg.trap_label();
        if self.f.small {
            let over = self.cg.new_label();
            self.emit(&format!("j{holds} {over}"));
            self.cg.place_trap(&label);
            self.emit("ud2");
            self.cg.place_label(&over);
        } else {
            self.emit(&format!("j{fails} {label}"));
            self.cg.trap_stubs.push(label.clone());
        }
        self.cg.trap(label, kind, reg, site);
    }

    /// Virtual register `v`'s machine register, as `size` bytes.
    fn r(&self, v: V, size: u8) -> &'static str {
        name(self.reg[v], size)
    }

    fn sized(&self, size: u8, mem: &str) -> String {
        match size {
            16 => match self.cg.d.syntax {
                crate::backend::dialect::Syntax::Masm => format!("xmmword ptr {mem}"),
                crate::backend::dialect::Syntax::Fasm => format!("dqword {mem}"),
                crate::backend::dialect::Syntax::Nasm => mem.to_string(),
            },
            8 => self.cg.d.qword(mem),
            4 => self.cg.d.dword(mem),
            2 => self.cg.d.word(mem),
            _ => self.cg.d.byte(mem),
        }
    }

    /// What reads the double `m` in an instruction.
    /// The second operand of an operation on pairs.
    fn two(&mut self, b: &Two) -> String {
        match b {
            Two::Reg(v) => self.r(*v, 8).to_string(),
            Two::At(slot) => self.sized(16, &self.mem(&Addr::slot(*slot))),
            Two::Bits(bits) => {
                let lit = self.cg.numbers(&[*bits, *bits]);
                match self.cg.d.syntax {
                    crate::backend::dialect::Syntax::Masm => format!("xmmword ptr [{lit}]"),
                    crate::backend::dialect::Syntax::Fasm => format!("dqword [{lit}]"),
                    crate::backend::dialect::Syntax::Nasm => format!("[{lit}]"),
                }
            }
        }
    }

    fn fmem(&mut self, m: &FMem) -> String {
        match m {
            FMem::Bits(bits) => {
                let lit = self.cg.numbers(&[*bits]);
                self.cg.qword(&format!("[{lit}]"))
            }
            FMem::At(addr) => {
                let mem = self.mem(addr);
                self.sized(8, &mem)
            }
        }
    }

    fn mem(&self, addr: &Addr) -> String {
        let (base, disp) = match &addr.base {
            Base::Reg(v) => (self.r(*v, 8).to_string(), addr.disp),
            Base::Slot(slot) => ("rsp".to_string(), addr.disp + self.place_of(*slot)),
            Base::Incoming(above) => ("rsp".to_string(), addr.disp + self.frame + 8 * self.saved.len() as i64 + 8 + above),
            Base::Symbol(symbol) => (symbol.clone(), addr.disp),
        };
        CodeGen::memory(&base, addr.index.map(|(v, scale)| (self.r(v, 8), scale)), disp)
    }

    /// A loop done several elements at a time (`Ins::Vector`). The values that are the same every
    /// round come first, then the rounds, counted in r11; each round's values are in vector
    /// registers 0 up (each its own), the folds' in those after; 13 holds the step of the
    /// counter's lanes, 14 and 15 what operations need along the way.
    /// A loop of doubles two at a time (`Kernel::float`), SSE2 only: each array's two elements of
    /// a round `stride` bytes apart (`movsd` and `movhpd`; `movupd` side by side), r11 where the
    /// round's first ones are from each array's start; the counter moved by 2 each round. The
    /// values the same all through are put in both lanes of their registers before the rounds.
    fn float_kernel(&mut self, k: &Kernel) {
        let s = k.stride;
        let rounds = lane_rounds(&k.values);
        let reg = lane_registers(&k.values, &rounds, &k.stores, &k.store_at).expect("`vector_plan` found registers enough");
        let x = |i: usize| format!("xmm{}", reg[i]);
        let masm = self.cg.d.syntax == Syntax::Masm;
        let element = |emit: &Self, n: usize, lane: i64, whole: bool| -> String {
            let addr = &k.arrays[n];
            let (base, disp) = match &addr.base {
                Base::Reg(v) => (emit.r(*v, 8).to_string(), addr.disp),
                Base::Slot(slot) => ("rsp".to_string(), addr.disp + emit.place_of(*slot)),
                Base::Incoming(_) | Base::Symbol(_) => unreachable!("a kernel's array starts from a register or the frame"),
            };
            let mem = CodeGen::memory(&base, Some(("r11", 1)), disp + lane * s);
            match (whole, masm) {
                (true, true) => format!("xmmword ptr {mem}"),
                (true, false) => mem,
                (false, _) => emit.sized(8, &mem),
            }
        };
        // (the values the same all through: what the code has them in, at once, then in both
        // lanes)
        let moves: Vec<(u8, u8)> = k.values.iter().enumerate().filter_map(|(i, v)| match v {
            Lanes::Splat(Op::R(v)) => Some((XMM + reg[i], self.reg[*v])),
            _ => None,
        }).collect();
        self.float_moves(moves);
        for (i, v) in k.values.iter().enumerate() {
            if matches!(v, Lanes::Splat(_)) {
                self.emit(&format!("unpcklpd {0}, {0}", x(i)));
            }
        }
        let bin = |emit: &mut Self, i: usize, op: VBin, a: usize, b: usize| {
            let word = match op {
                VBin::Add => "addpd",
                VBin::Sub => "subpd",
                VBin::Mul => "mulpd",
                _ => unreachable!("a kernel of doubles adds, takes away and multiplies"),
            };
            if reg[i] != reg[a] {
                emit.emit(&format!("movapd {}, {}", x(i), x(a)));
            }
            emit.emit(&format!("{word} {}, {}", x(i), x(b)));
        };
        for (i, value) in k.values.iter().enumerate() {
            if let (false, Lanes::Bin(op, a, b)) = (rounds[i], value) {
                bin(self, i, *op, *a, *b);
            }
        }
        self.emit(&format!("movsxd r11, {}", self.r(k.counter, 4)));
        self.emit(&format!("imul r11, r11, {s}"));
        let (top, done) = (self.cg.new_label(), self.cg.new_label());
        self.cg.place_label(&top);
        for (i, value) in k.values.iter().enumerate() {
            match value {
                _ if !rounds[i] => {}
                Lanes::Load(a) if s == 8 => {
                    let mem = element(self, *a, 0, true);
                    self.emit(&format!("movupd {}, {mem}", x(i)));
                }
                Lanes::Load(a) => {
                    let (first, second) = (element(self, *a, 0, false), element(self, *a, 1, false));
                    self.emit(&format!("movsd {}, {first}", x(i)));
                    self.emit(&format!("movhpd {}, {second}", x(i)));
                }
                Lanes::Bin(op, a, b) => bin(self, i, *op, *a, *b),
                _ => unreachable!("a value that changes is read or worked out"),
            }
            // (the stores the loop makes once it has the values so far, in its order: never before a
            // read the loop makes first)
            for (&(array, v), &at) in k.stores.iter().zip(&k.store_at) {
                if at != i + 1 {
                    continue;
                }
                if s == 8 {
                    let mem = element(self, array, 0, true);
                    self.emit(&format!("movupd {mem}, {}", x(v)));
                } else {
                    let (first, second) = (element(self, array, 0, false), element(self, array, 1, false));
                    self.emit(&format!("movlpd {first}, {}", x(v)));
                    self.emit(&format!("movhpd {second}, {}", x(v)));
                }
            }
        }
        self.emit(&format!("add r11, {}", 2 * s));
        self.emit(&format!("add {}, 2", self.r(k.counter, 4)));
        for (n, last) in k.lasts.iter().enumerate() {
            let last = match last {
                Op::R(v) => self.r(*v, 8).to_string(),
                Op::I(c) => c.to_string(),
            };
            self.emit(&format!("cmp r11, {last}"));
            if n + 1 == k.lasts.len() {
                self.emit(&format!("jle {top}"));
            } else {
                self.emit(&format!("jg {done}"));
            }
        }
        self.cg.place_label(&done);
    }

    /// A pass of bubble sort's (`Kernel::pass`), counted in r11: the one of each two neighbours
    /// that goes on is carried in xmm0 from round to round (the greater for `Cc::G`), the other
    /// written where the first was; xmm2 adds up the swaps (each round's comparison, -1 where
    /// they're swapped, taken from it), from the fold's value. After the last round the carried
    /// one is written where the counter stops.
    fn pass_kernel(&mut self, k: &Kernel, cc: Cc) {
        let addr = &k.arrays[0];
        let (base, disp) = match &addr.base {
            Base::Reg(v) => (self.r(*v, 8).to_string(), addr.disp),
            Base::Slot(slot) => ("rsp".to_string(), addr.disp + self.place_of(*slot)),
            Base::Incoming(_) | Base::Symbol(_) => unreachable!("a pass's array starts from a register or the frame"),
        };
        let element = |emit: &Self, plus: i64| emit.cg.d.dword(&CodeGen::memory(&base, Some(("r11", 4)), disp + plus));
        let last = match k.lasts[0] {
            Op::R(v) => self.r(v, 4).to_string(),
            Op::I(c) => c.to_string(),
        };
        let fold = &k.folds[0];
        let (stays, goes) = if cc == Cc::G { ("vpminsd", "vpmaxsd") } else { ("vpmaxsd", "vpminsd") };
        let swapped = if cc == Cc::G { "vpcmpgtd xmm4, xmm0, xmm1" } else { "vpcmpgtd xmm4, xmm1, xmm0" };
        let (top, done) = (self.cg.new_label(), self.cg.new_label());
        self.emit(&format!("vmovd xmm2, {}", self.r(fold.from, 4)));
        self.emit(&format!("movsxd r11, {}", self.r(k.counter, 4)));
        self.emit(&format!("cmp r11d, {last}"));
        self.emit(&format!("jge {done}"));
        self.emit(&format!("vmovd xmm0, {}", element(self, 0)));
        self.emit("align 16");
        self.cg.place_label(&top);
        self.emit(&format!("vmovd xmm1, {}", element(self, 4)));
        self.emit(&format!("{stays} xmm3, xmm0, xmm1"));
        self.emit(swapped);
        self.emit(&format!("{goes} xmm0, xmm0, xmm1"));
        self.emit(&format!("vmovd {}, xmm3", element(self, 0)));
        self.emit("vpsubd xmm2, xmm2, xmm4");
        self.emit("inc r11");
        self.emit(&format!("cmp r11d, {last}"));
        self.emit(&format!("jl {top}"));
        self.emit(&format!("vmovd {}, xmm0", element(self, 0)));
        self.cg.place_label(&done);
        self.emit(&format!("mov {}, r11d", self.r(k.counter_out, 4)));
        self.emit(&format!("vmovd {}, xmm2", self.r(fold.to, 4)));
    }

    fn kernel(&mut self, k: &Kernel) {
        if let Some(cc) = k.pass {
            self.pass_kernel(k, cc);
            return;
        }
        if k.float {
            self.float_kernel(k);
            return;
        }
        let cpu = self.cg.cpu;
        let width = vector_bytes(cpu);
        let size = k.size;
        let syntax = self.cg.d.syntax;
        // (MASM wants the size of a vector in memory)
        let sized = |mem: String| match (syntax, width) {
            (Syntax::Masm, 16) => format!("xmmword ptr {mem}"),
            (Syntax::Masm, 32) => format!("ymmword ptr {mem}"),
            (Syntax::Masm, _) => format!("zmmword ptr {mem}"),
            _ => mem,
        };
        let moving = match (cpu, size) {
            (Cpu::Sse2, _) => "movdqu",
            (Cpu::Avx2, _) => "vmovdqu",
            (Cpu::Avx512, 1) => "vmovdqu8",
            (Cpu::Avx512, _) => "vmovdqu32",
        };
        // (how many bytes from the counter's elements those read are: see `turns`)
        let moved = std::cell::Cell::new(0);
        // the lanes a fold adds up in, and what goes to the variable (`movd`, `movq`)
        let lane = if size == 8 { 8 } else { 4 };
        let move_word = match (cpu, lane) {
            (Cpu::Sse2, 8) => "movq",
            (Cpu::Sse2, _) => "movd",
            (_, 8) => "vmovq",
            _ => "vmovd",
        };
        let element = |emit: &Self, n: usize| {
            let addr = &k.arrays[n];
            let (base, disp) = match &addr.base {
                Base::Reg(v) => (emit.r(*v, 8).to_string(), addr.disp),
                Base::Slot(slot) => ("rsp".to_string(), addr.disp + emit.place_of(*slot)),
                Base::Incoming(_) | Base::Symbol(_) => unreachable!("a kernel's array starts from a register or the frame"),
            };
            sized(CodeGen::memory(&base, Some(("r11", i64::from(size))), disp + moved.get()))
        };
        let reg = |n: usize| VectorCode::reg(width, n);
        let mut code = VectorCode { cpu, lines: Vec::new() };
        // which values change from round to round
        let mut rounds = vec![false; k.values.len()];
        for (i, value) in k.values.iter().enumerate() {
            rounds[i] = match value {
                Lanes::Load(_) | Lanes::Counter => true,
                Lanes::Splat(_) => false,
                Lanes::Bin(_, a, b) | Lanes::Mask { a, b, .. } | Lanes::Ones { a, b, .. } => rounds[*a] || rounds[*b],
                Lanes::Shift { a, .. } | Lanes::Not(a) => rounds[*a],
            };
        }
        let value = |emit: &Self, code: &mut VectorCode, i: usize| match &k.values[i] {
            Lanes::Load(array) => code.line(format!("{moving} {}, {}", reg(i), element(emit, *array))),
            Lanes::Splat(Op::I(0)) => code.zero(i),
            Lanes::Splat(Op::I(c)) if size == 8 => {
                code.line(format!("mov r11, {c}"));
                code.splat_wide(width, i, "r11");
            }
            Lanes::Splat(Op::R(v)) if size == 8 => code.splat_wide(width, i, emit.r(*v, 8)),
            Lanes::Splat(Op::I(c)) => {
                // (a byte in each of the four of a lane)
                let c = if size == 1 { (c & 255) * 0x0101_0101 } else { *c } as u32 as i32;
                if c == 0 {
                    code.zero(i);
                } else {
                    code.line(format!("mov r11d, {c}"));
                    code.splat(width, i, "r11d");
                }
            }
            Lanes::Splat(Op::R(v)) => {
                if size == 1 {
                    code.line(format!("movzx r11d, {}", emit.r(*v, 1)));
                    code.line("imul r11d, r11d, 16843009".to_string());
                    code.splat(width, i, "r11d");
                } else {
                    code.splat(width, i, emit.r(*v, 4));
                }
            }
            Lanes::Counter => {
                code.splat(width, i, emit.r(k.counter, 4));
                code.line(format!("lea r11, {}", CodeGen::memory(&emit.cg.d.function_symbol(LANE_NUMBERS), None, 0)));
                match cpu {
                    Cpu::Sse2 => {
                        code.line("movdqu xmm15, [r11]".to_string());
                        code.line(format!("paddd xmm{i}, xmm15"));
                    }
                    _ => code.line(format!("vpaddd {0}, {0}, {1}", reg(i), sized("[r11]".to_string()))),
                }
            }
            Lanes::Bin(op, a, b) => code.bin(*op, size, width, i, *a, *b),
            Lanes::Shift { left, a, by } => {
                let word = if *left { "pslld" } else { "psrad" };
                match cpu {
                    Cpu::Sse2 => {
                        code.copy(i, *a);
                        code.line(format!("{word} xmm{i}, {by}"));
                    }
                    _ => code.line(format!("v{word} {}, {}, {by}", reg(i), reg(*a))),
                }
            }
            Lanes::Not(a) => {
                code.ones(width);
                code.bin(VBin::Xor, size, width, i, *a, 15);
            }
            Lanes::Mask { cc, a, b } => code.mask(*cc, width, i, *a, *b),
            Lanes::Ones { cc, a, b, one } => code.byte_ones(*cc, width, i, *a, *b, *one),
        };
        // before the rounds: what stays the same, the counter's step, and the folds' first values
        // (a sum starts from the variable's value in its first lane)
        for i in 0..k.values.len() {
            if !rounds[i] || k.values[i] == Lanes::Counter {
                value(self, &mut code, i);
            }
        }
        if k.values.contains(&Lanes::Counter) {
            code.line(format!("mov r11d, {}", k.lanes));
            code.splat(width, 13, "r11d");
        }
        let first_fold = k.values.len();
        for (n, fold) in k.folds.iter().enumerate() {
            let acc = first_fold + n;
            match fold.how {
                Fold::Sum | Fold::Bytes => code.line(format!("{move_word} xmm{acc}, {}", self.r(fold.from, lane))),
                Fold::Max | Fold::Min => code.splat(width, acc, self.r(fold.from, 4)),
                Fold::Any(_) => code.bin(VBin::Xor, 4, width, acc, acc, acc),
            }
        }
        code.line(format!("movsxd r11, {}", self.r(k.counter, 4)));
        let (top, done) = (self.cg.new_label(), self.cg.new_label());
        // one round's work, `turn` rounds on from the counter, folded into that turn's registers
        let folding = |emit: &Self, code: &mut VectorCode, turn: usize| {
            let start = code.lines.len();
            for i in 0..k.values.len() {
                if rounds[i] && k.values[i] != Lanes::Counter {
                    value(emit, code, i);
                }
            }
            for (n, fold) in k.folds.iter().enumerate() {
                let acc = first_fold + turn * k.folds.len() + n;
                let op = fold_op(fold.how);
                if fold.how == Fold::Bytes {
                    // (each 8 bytes' sum, below 2^12, in the lower of two lanes)
                    code.zero(15);
                    match cpu {
                        Cpu::Sse2 => code.line(format!("psadbw xmm15, xmm{}", fold.value)),
                        _ => code.line(format!("vpsadbw {0}, {0}, {1}", reg(15), reg(fold.value))),
                    }
                    code.bin(op, 4, width, acc, acc, 15);
                    continue;
                }
                code.bin(op, lane, width, acc, acc, fold.value);
            }
            code.read_in_place(start);
        };
        // a loop that only folds: several rounds in one turn, each with registers of its own to
        // fold into (one round's fold needn't wait for the one before it), while that many are
        // left; r11 is then ahead by the turn's other rounds, so that one comparison tells
        // (not for the shorter code)
        let turns = if !self.f.small && k.stores.is_empty() && !k.folds.is_empty() && !k.values.contains(&Lanes::Counter) {
            ((KERNEL_REGISTERS - k.values.len()) / k.folds.len()).min(4)
        } else {
            1
        };
        if turns > 1 {
            let ahead = (turns as i64 - 1) * k.lanes;
            for turn in 1..turns {
                for (n, fold) in k.folds.iter().enumerate() {
                    let acc = first_fold + turn * k.folds.len() + n;
                    match fold.how {
                        // (the greatest or least starts as the first turn's does)
                        Fold::Max | Fold::Min if cpu == Cpu::Sse2 => code.copy(acc, first_fold + n),
                        Fold::Max | Fold::Min => code.line(format!("vmovdqa{} {}, {}", if width == 64 { "32" } else { "" }, reg(acc), reg(first_fold + n))),
                        _ => code.zero(acc),
                    }
                }
            }
            code.line(format!("add r11, {ahead}"));
            let (big, small) = (self.cg.new_label(), self.cg.new_label());
            let ends: Vec<String> = k.lasts.iter().map(|last| match last {
                Op::R(v) => self.r(*v, 8).to_string(),
                Op::I(c) => c.to_string(),
            }).collect();
            for last in &ends {
                code.line(format!("cmp r11, {last}"));
                code.line(format!("jg {small}"));
            }
            for line in std::mem::take(&mut code.lines) {
                self.emit(&line);
            }
            self.emit("align 16");
            self.cg.place_label(&big);
            // (the lines this turn's will be 512 bytes on: the processor fetches ahead on its own, but
            // these rounds catch up with it. Measured: a tenth faster where the numbers are in the
            // second cache or further, a twenty-fifth slower where they're in the first)
            let bytes = turns as i64 * k.lanes * i64::from(size);
            let mut read: Vec<usize> = k.values.iter().filter_map(|v| if let Lanes::Load(n) = v { Some(*n) } else { None }).collect();
            read.dedup();
            if bytes % 64 == 0 && read.len() == 1 {
                for line in 0..bytes / 64 {
                    let addr = &k.arrays[read[0]];
                    let (base, disp) = match &addr.base {
                        Base::Reg(v) => (self.r(*v, 8).to_string(), addr.disp),
                        Base::Slot(slot) => ("rsp".to_string(), addr.disp + self.place_of(*slot)),
                        Base::Incoming(_) | Base::Symbol(_) => unreachable!("a kernel's array starts from a register or the frame"),
                    };
                    let at = CodeGen::memory(&base, Some(("r11", i64::from(size))), disp - ahead * i64::from(size) + 512 + 64 * line);
                    code.line(format!("prefetcht0 {}", self.sized(1, &at)));
                }
            }
            for turn in 0..turns {
                moved.set((turn as i64 * k.lanes - ahead) * i64::from(size));
                folding(self, &mut code, turn);
            }
            moved.set(0);
            code.line(format!("add r11, {}", turns as i64 * k.lanes));
            for (n, last) in ends.iter().enumerate() {
                code.line(format!("cmp r11, {last}"));
                code.line(if n + 1 == ends.len() { format!("jle {big}") } else { format!("jg {small}") });
            }
            for line in std::mem::take(&mut code.lines) {
                self.emit(&line);
            }
            self.cg.place_label(&small);
            for turn in 1..turns {
                for (n, fold) in k.folds.iter().enumerate() {
                    code.bin(fold_op(fold.how), lane, width, first_fold + n, first_fold + n, first_fold + turn * k.folds.len() + n);
                }
            }
            code.line(format!("sub r11, {ahead}"));
            for last in &ends {
                code.line(format!("cmp r11, {last}"));
                code.line(format!("jg {done}"));
            }
        }
        let lines = std::mem::take(&mut code.lines);
        for line in lines {
            self.emit(&line);
        }
        self.cg.place_label(&top);
        if k.stores.is_empty() {
            folding(self, &mut code, 0);
        } else {
            for i in 0..k.values.len() {
                if rounds[i] && k.values[i] != Lanes::Counter {
                    value(self, &mut code, i);
                }
            }
            for &(array, v) in &k.stores {
                code.line(format!("{moving} {}, {}", element(self, array), reg(v)));
            }
            for (n, fold) in k.folds.iter().enumerate() {
                let acc = first_fold + n;
                if fold.how == Fold::Bytes {
                    code.zero(15);
                    match cpu {
                        Cpu::Sse2 => code.line(format!("psadbw xmm15, xmm{}", fold.value)),
                        _ => code.line(format!("vpsadbw {0}, {0}, {1}", reg(15), reg(fold.value))),
                    }
                }
                let (from, lane) = if fold.how == Fold::Bytes { (15, 4) } else { (fold.value, lane) };
                code.bin(fold_op(fold.how), lane, width, acc, acc, from);
            }
        }
        if let Some(i) = k.values.iter().position(|v| *v == Lanes::Counter) {
            code.bin(VBin::Add, 4, width, i, i, 13);
        }
        code.line(format!("add r11, {}", k.lanes));
        let lines = std::mem::take(&mut code.lines);
        for line in lines {
            self.emit(&line);
        }
        for (n, last) in k.lasts.iter().enumerate() {
            let last = match last {
                Op::R(v) => self.r(*v, 8).to_string(),
                Op::I(c) => c.to_string(),
            };
            self.emit(&format!("cmp r11, {last}"));
            if n + 1 == k.lasts.len() {
                self.emit(&format!("jle {top}"));
            } else {
                self.emit(&format!("jg {done}"));
            }
        }
        self.cg.place_label(&done);
        // after them: the folds' values put together, and the counter where the rounds got to
        for (n, fold) in k.folds.iter().enumerate() {
            let acc = first_fold + n;
            code.across(fold_op(fold.how), lane, width, acc);
            code.line(format!("{move_word} {}, xmm{acc}", self.r(fold.to, lane)));
        }
        code.line(format!("mov {}, r11d", self.r(k.counter_out, 4)));
        if cpu != Cpu::Sse2 {
            // (what comes after uses SSE's encodings, which are slow while the upper halves of
            // the registers hold anything)
            code.line("vzeroupper".to_string());
        }
        let lines = std::mem::take(&mut code.lines);
        for line in lines {
            self.emit(&line);
        }
        if k.values.contains(&Lanes::Counter) {
            self.cg.lane_numbers = true;
        }
    }

    /// Register `r` = the number `c` (`whole`: as 64 bits).
    /// `dst` = `a / by` or (`rem`) `a % by`, for `by` a power of two or its negative (`Ins::DivBy`),
    /// with shifts where the two registers are (r11 helping where they're the same): a negative
    /// number is made larger by the divisor less one first, so that the quotient rounds toward
    /// zero (`x / 2`: `x` plus its sign bit), and the remainder takes that back.
    fn divide_by(&mut self, rem: bool, dst: V, a: V, by: i64, positive: bool, small: bool) {
        let by = i64::from(by as i32);
        let d = by.unsigned_abs();
        if !d.is_power_of_two() {
            return self.divide_by_magic(rem, dst, a, by as i32, positive, small);
        }
        let (mask, k) = (d - 1, d.trailing_zeros());
        let (x, x8) = (self.r(a, 4).to_string(), self.r(a, 8).to_string());
        let to = self.r(dst, 4).to_string();
        let copy = |emit: &mut Self| {
            if to != x {
                emit.emit(&format!("mov {to}, {x}"));
            }
        };
        match (rem, positive) {
            (true, _) if d == 1 => self.emit(&format!("xor {to}, {to}")),
            (false, _) if d == 1 => copy(self),
            (true, true) => {
                copy(self);
                self.emit(&format!("and {to}, {mask}"));
            }
            (false, true) => {
                copy(self);
                self.emit(&format!("sar {to}, {k}"));
            }
            (true, false) => {
                // r11 = the divisor less one if `a` is negative, else 0
                self.emit(&format!("mov r11d, {x}"));
                self.emit("sar r11d, 31");
                self.emit(&format!("shr r11d, {}", 32 - k));
                if to == x {
                    self.emit(&format!("add {to}, r11d"));
                } else {
                    self.emit(&format!("lea {to}, [{x8}+r11]"));
                }
                self.emit(&format!("and {to}, {mask}"));
                self.emit(&format!("sub {to}, r11d"));
            }
            (false, false) if k == 1 => {
                if to == x {
                    self.emit(&format!("mov r11d, {x}"));
                    self.emit("shr r11d, 31");
                    self.emit(&format!("add {to}, r11d"));
                } else {
                    self.emit(&format!("mov {to}, {x}"));
                    self.emit(&format!("shr {to}, 31"));
                    self.emit(&format!("add {to}, {x}"));
                }
                self.emit(&format!("sar {to}, 1"));
            }
            (false, false) => {
                if to == x {
                    self.emit(&format!("lea r11d, [{x8}+{mask}]"));
                    self.emit(&format!("test {x}, {x}"));
                    self.emit(&format!("cmovs {to}, r11d"));
                } else {
                    self.emit(&format!("lea {to}, [{x8}+{mask}]"));
                    self.emit(&format!("test {x}, {x}"));
                    self.emit(&format!("cmovns {to}, {x}"));
                }
                self.emit(&format!("sar {to}, {k}"));
            }
        }
        if by < 0 && !rem {
            self.emit(&format!("neg {to}"));
        }
    }

    /// `dst` = `a / d` or (`rem`) `a % d`, for `d` not a power of two, without `idiv`: the top half
    /// of `a` times `magic(d)`'s multiplier, `a` added or taken away when the multiplier's sign
    /// isn't `d`'s, shifted right, and 1 more when that's negative (to round toward zero; not
    /// needed when `a` isn't negative and `d` is positive). The remainder is `a` less the quotient
    /// times `d`. Worked out in eax and edx, `a` kept in r11 if it's in one of them.
    fn divide_by_magic(&mut self, rem: bool, dst: V, a: V, d: i32, positive: bool, small: bool) {
        // (`a` from 0 to 2^25 - 1, `d` above 0: the quotient is `a` times a number below 2^31,
        // shifted right, nothing added or taken back; see `small_magic`)
        if let Some((m, k)) = (small && d > 1).then(|| small_magic(d as u64, SMALL_DIVIDEND)).flatten() {
            let mut x = self.r(a, 4).to_string();
            if (x == "eax" || x == "edx") && rem {
                self.emit(&format!("mov r11d, {x}"));
                x = "r11d".to_string();
            }
            // (all 64 bits of rax: `a`, its upper half 0)
            self.emit(&format!("mov eax, {x}"));
            self.emit(&format!("imul rax, rax, {m}"));
            self.emit(&format!("shr rax, {k}"));
            if rem {
                self.emit(&format!("imul edx, eax, {d}"));
                let to = self.r(dst, 4).to_string();
                if to == x {
                    self.emit(&format!("sub {to}, edx"));
                } else if to == "edx" {
                    self.emit("neg edx");
                    self.emit(&format!("add edx, {x}"));
                } else {
                    self.emit(&format!("mov {to}, {x}"));
                    self.emit(&format!("sub {to}, edx"));
                }
            } else if self.reg[dst] != RAX {
                self.emit(&format!("mov {}, eax", self.r(dst, 4)));
            }
            return;
        }
        if let Some((m, s)) = wide_division(i64::from(d), small) {
            // (`a` is in neither rax nor rdx: see `Graph::build`)
            let x = self.r(a, 4).to_string();
            self.emit(&format!("movsxd rax, {x}"));
            if !positive {
                self.emit(&format!("mov edx, {x}"));
                self.emit("sar edx, 31");
            }
            self.emit(&format!("mov r11, {m}"));
            self.emit("imul rax, r11");
            self.emit(&format!("sar rax, {s}"));
            if !positive {
                self.emit("sub eax, edx");
            }
            if rem {
                self.emit(&format!("imul edx, eax, {d}"));
                let to = self.r(dst, 4).to_string();
                if to == x {
                    self.emit(&format!("sub {to}, edx"));
                } else if to == "edx" {
                    self.emit("neg edx");
                    self.emit(&format!("add edx, {x}"));
                } else {
                    self.emit(&format!("mov {to}, {x}"));
                    self.emit(&format!("sub {to}, edx"));
                }
            } else if self.reg[dst] != RAX {
                self.emit(&format!("mov {}, eax", self.r(dst, 4)));
            }
            return;
        }
        let (m, s) = magic(d);
        let adjust = (d > 0 && m < 0) || (d < 0 && m > 0);
        // (dividing by a positive number, the quotient's sign is `a`'s: what's added to round
        // toward zero is worked out from `a` in edx while the multiplication runs, not after it)
        let sign = d > 0 && !positive;
        let mut x = self.r(a, 4).to_string();
        // (`a` is read again after eax and edx are written only to adjust, for the sign or for the
        // remainder)
        if (x == "eax" || x == "edx") && (adjust || rem || sign) {
            self.emit(&format!("mov r11d, {x}"));
            x = "r11d".to_string();
        }
        self.emit(&format!("movsxd rax, {x}"));
        if sign {
            self.emit(&format!("mov edx, {x}"));
            self.emit("sar edx, 31");
        }
        self.emit(&format!("imul rax, rax, {m}"));
        if adjust {
            self.emit("sar rax, 32");
            self.emit(&format!("{} eax, {x}", if d > 0 { "add" } else { "sub" }));
            if s > 0 {
                self.emit(&format!("sar eax, {s}"));
            }
        } else {
            self.emit(&format!("sar rax, {}", 32 + s));
        }
        if sign {
            self.emit("sub eax, edx");
        } else if d < 0 {
            self.emit("mov edx, eax");
            self.emit("shr edx, 31");
            self.emit("add eax, edx");
        }
        if rem {
            // `a` less the quotient times `d`, made where the result goes
            self.emit(&format!("imul edx, eax, {d}"));
            let to = self.r(dst, 4).to_string();
            if to == x {
                self.emit(&format!("sub {to}, edx"));
            } else if to == "edx" {
                self.emit("neg edx");
                self.emit(&format!("add edx, {x}"));
            } else {
                self.emit(&format!("mov {to}, {x}"));
                self.emit(&format!("sub {to}, edx"));
            }
            return;
        }
        if self.reg[dst] != RAX {
            self.emit(&format!("mov {}, eax", self.r(dst, 4)));
        }
    }

    fn number(&mut self, r: u8, c: i64, whole: bool) {
        if c == 0 {
            self.emit(&format!("xor {0}, {0}", name(r, 4)));
        } else if c == -1 && self.f.small {
            // (for the shorter code, -1 is `or` with -1: 3 or 4 bytes where `mov` takes 5 to 7; the
            // flags it sets are read by nothing, as `xor`'s aren't)
            self.emit(&format!("or {}, -1", name(r, if whole { 8 } else { 4 })));
        } else if self.f.small && ((1..=127).contains(&c) || (whole && (-128..0).contains(&c))) {
            // (and a small number by way of the stack: `push 5` / `pop rcx`, 3 bytes where `mov
            // ecx, 5` takes 5 and `mov rcx, -11` 7; sign-extended to 64 bits, so below 0 only where
            // all 64 are wanted)
            self.emit(&format!("push {c}"));
            self.emit(&format!("pop {}", name(r, 8)));
        } else if !whole || u32::try_from(c).is_ok() {
            self.emit(&format!("mov {}, {c}", name(r, 4)));
        } else {
            self.emit(&format!("mov {}, {c}", name(r, 8)));
        }
    }

    /// Moves between registers that happen all at once: (to, from, how). A register that's
    /// written and still to be read is read first; registers that trade places are exchanged.
    fn moves(&mut self, mut moves: Vec<(u8, u8, Move)>) {
        let mut extended = Vec::new();
        moves.retain(|(to, from, how)| {
            if to == from && *how == Move::Extended {
                extended.push(*to);
            }
            to != from
        });
        while !moves.is_empty() {
            if let Some(i) = (0..moves.len()).find(|&i| !moves.iter().any(|m| m.1 == moves[i].0)) {
                let (to, from, how) = moves.remove(i);
                match how {
                    Move::Whole => self.emit(&format!("mov {}, {}", name(to, 8), name(from, 8))),
                    Move::Half => self.emit(&format!("mov {}, {}", name(to, 4), name(from, 4))),
                    Move::Extended => self.emit(&format!("movsxd {}, {}", name(to, 8), name(from, 4))),
                }
                continue;
            }
            let (to, from, how) = moves.remove(0);
            self.emit(&format!("xchg {}, {}", name(to, 8), name(from, 8)));
            if how == Move::Extended {
                extended.push(to);
            }
            // (what was in `to` is in `from` now)
            for m in &mut moves {
                if m.1 == to {
                    m.1 = from;
                }
            }
            moves.retain(|(to, from, how)| {
                if to == from && *how == Move::Extended {
                    extended.push(*to);
                }
                to != from
            });
        }
        for r in extended {
            self.emit(&format!("movsxd {}, {}", name(r, 8), name(r, 4)));
        }
    }

    /// The comparison's instruction.
    fn compare(&mut self, wide: bool, cmp: &Cmp) {
        let size = if wide { 8 } else { 4 };
        match cmp {
            Cmp::Regs(a, Op::I(0)) => self.emit(&format!("test {0}, {0}", self.r(*a, size))),
            Cmp::Regs(a, Op::I(c)) => self.emit(&format!("cmp {}, {c}", self.r(*a, size))),
            Cmp::Regs(a, Op::R(b)) => self.emit(&format!("cmp {}, {}", self.r(*a, size), self.r(*b, size))),
            Cmp::Left(addr, size, Op::I(c)) => self.emit(&format!("cmp {}, {c}", self.sized(*size, &self.mem(addr)))),
            Cmp::Left(addr, size, Op::R(b)) => self.emit(&format!("cmp {}, {}", self.sized(*size, &self.mem(addr)), self.r(*b, *size))),
            Cmp::Right(a, addr) => self.emit(&format!("cmp {}, {}", self.r(*a, size), self.sized(size, &self.mem(addr)))),
            // (a bit of 64: the number's register as 64 bits too, which `bt` reads modulo 64)
            Cmp::Bit(a, Op::R(n)) => self.emit(&format!("bt {}, {}", self.r(*a, size), self.r(*n, size))),
            Cmp::Bit(a, Op::I(n)) => self.emit(&format!("bt {}, {}", self.r(*a, size), n & (i64::from(size) * 8 - 1))),
            // (a byte's bits with the byte's register, shorter)
            Cmp::Test(a, bits) if (0..256).contains(bits) => self.emit(&format!("test {}, {bits}", self.r(*a, 1))),
            Cmp::Test(a, bits) => self.emit(&format!("test {}, {bits}", self.r(*a, 4))),
            Cmp::Byte(a, c) => self.emit(&format!("cmp {}, {c}", self.r(*a, 1))),
            Cmp::Float(a, b) => self.emit(&format!("ucomisd {}, {}", self.r(*a, 8), self.r(*b, 8))),
        }
    }

    fn ins(&mut self, ins: &Ins) {
        let xmm0_zero = std::mem::take(&mut self.xmm0_zero);
        match ins {
            Ins::Vector(k) => self.kernel(k),
            Ins::Params(list) => {
                let arrived = list.iter().filter(|(v, _)| self.reg[*v] != NONE);
                let moves = arrived.clone().filter(|(v, _)| !self.f.float[*v]).map(|(v, from)| (self.reg[*v], *from, if self.f.wide[*v] { Move::Whole } else { Move::Half })).collect();
                let float_moves = arrived.filter(|(v, _)| self.f.float[*v]).map(|(v, from)| (self.reg[*v], *from)).collect();
                self.moves(moves);
                self.float_moves(float_moves);
            }
            Ins::Mov { dst, src } => match src {
                // (a number only read as a byte: that byte, `mov al, 46`, 2 bytes where `mov eax`
                // takes 5; what the rest of the register holds is never read)
                Op::I(c) if *c != 0 && self.bytes[*dst] => self.emit(&format!("mov {}, {}", self.r(*dst, 1), c & 0xff)),
                Op::I(c) => self.number(self.reg[*dst], *c, self.f.wide[*dst]),
                Op::R(src) if self.reg[*src] != self.reg[*dst] => {
                    let size = if self.f.wide[*dst] { 8 } else { 4 };
                    self.emit(&format!("mov {}, {}", self.r(*dst, size), self.r(*src, size)));
                }
                Op::R(_) => {}
            },
            // (an int's: in the register's lower half, which clears the upper)
            Ins::Lea { dst, addr } => self.emit(&format!("lea {}, {}", self.r(*dst, if self.f.wide[*dst] { 8 } else { 4 }), self.mem(addr))),
            Ins::Load { dst, addr, size, signed } => {
                let mem = self.sized(*size, &self.mem(addr));
                match size {
                    8 => self.emit(&format!("mov {}, {mem}", self.r(*dst, 8))),
                    4 if self.f.wide[*dst] && *signed => self.emit(&format!("movsxd {}, {mem}", self.r(*dst, 8))),
                    4 => self.emit(&format!("mov {}, {mem}", self.r(*dst, 4))),
                    _ => self.emit(&format!("{} {}, {mem}", if *signed { "movsx" } else { "movzx" }, self.r(*dst, 4))),
                }
            }
            Ins::Store { addr, src, size } => {
                let mem = self.sized(*size, &self.mem(addr));
                match src {
                    Op::R(src) => self.emit(&format!("mov {mem}, {}", self.r(*src, *size))),
                    // (8 bytes that aren't a 32-bit number sign-extended go through r11)
                    Op::I(c) if *size == 8 && !fits(*c) => {
                        self.emit(&format!("mov r11, {c}"));
                        self.emit(&format!("mov {mem}, r11"));
                    }
                    // (the shorter code: 0 is `and` with 0, -1 `or` with -1, a byte for the number
                    // where `mov` takes 2 or 4; the flags they set are read by nothing: a
                    // comparison is always made right before what reads it)
                    Op::I(0) if self.f.small && *size >= 2 => self.emit(&format!("and {mem}, 0")),
                    Op::I(-1) if self.f.small && *size >= 2 => self.emit(&format!("or {mem}, -1")),
                    Op::I(c) => {
                        let c = match size {
                            1 => c & 0xFF,
                            2 => c & 0xFFFF,
                            _ => *c,
                        };
                        self.emit(&format!("mov {mem}, {c}"));
                    }
                }
            }
            Ins::Bin { op, wide, dst, a, b } => self.bin(*op, *wide, *dst, *a, b),
            // (rdi first: the address may be in rcx or rax; rsi then, the same way)
            Ins::Fill { to, from, bytes } => {
                let moves: Vec<(u8, u8, Move)> = std::iter::once((RDI, self.reg[*to], Move::Whole)).chain(from.map(|f| (RSI, self.reg[f], Move::Whole))).collect();
                self.moves(moves);
                let (count, op) = match (from, bytes % 8, bytes % 4) {
                    (None, 0, _) => (bytes / 8, "rep stosq"),
                    (None, _, 0) => (bytes / 4, "rep stosd"),
                    (None, ..) => (*bytes, "rep stosb"),
                    (Some(_), 0, _) => (bytes / 8, "rep movsq"),
                    (Some(_), _, 0) => (bytes / 4, "rep movsd"),
                    (Some(_), ..) => (*bytes, "rep movsb"),
                };
                self.emit(&format!("mov ecx, {count}"));
                if from.is_none() {
                    self.emit("xor eax, eax");
                }
                self.emit(op);
            }
            Ins::Move16 { to, from } => {
                // (MASM and FASM want the size of a place that's a global's)
                let syntax = self.cg.d.syntax;
                let sized = |mem: String| match syntax {
                    Syntax::Masm => format!("xmmword ptr {mem}"),
                    Syntax::Fasm => format!("dqword {mem}"),
                    Syntax::Nasm => mem,
                };
                match from {
                    Some(from) => self.emit(&format!("movups xmm0, {}", sized(self.mem(from)))),
                    None if xmm0_zero => {}
                    None => self.emit("xorps xmm0, xmm0"),
                }
                self.emit(&format!("movups {}, xmm0", sized(self.mem(to))));
                self.xmm0_zero = from.is_none();
            }
            Ins::BinMem { op, wide, dst, a, addr } => {
                let size = if *wide { 8 } else { 4 };
                let mem = self.sized(size, &self.mem(addr));
                let (d, word) = (self.r(*dst, size), op.word());
                let mut made_of = Vec::new();
                addr.uses(&mut made_of);
                if self.reg[*dst] == self.reg[*a] {
                    self.emit(&format!("{word} {d}, {mem}"));
                } else if made_of.iter().all(|v| self.reg[*v] != self.reg[*dst]) {
                    self.emit(&format!("mov {d}, {}", self.r(*a, size)));
                    self.emit(&format!("{word} {d}, {mem}"));
                } else {
                    // (dst's register is part of the address: what's there is read first)
                    self.emit(&format!("mov {}, {mem}", name(R11, size)));
                    self.emit(&format!("mov {d}, {}", self.r(*a, size)));
                    self.emit(&format!("{word} {d}, {}", name(R11, size)));
                }
            }
            Ins::MemBin { op, size, addr, src } => {
                let mem = self.sized(*size, &self.mem(addr));
                match (op, src) {
                    (BinOp::Add, Op::I(1)) | (BinOp::Sub, Op::I(-1)) => self.emit(&format!("inc {mem}")),
                    (BinOp::Add, Op::I(-1)) | (BinOp::Sub, Op::I(1)) => self.emit(&format!("dec {mem}")),
                    (_, Op::I(c)) => {
                        // (as a number of the place's size)
                        let c = match size {
                            1 => i64::from(*c as i8),
                            2 => i64::from(*c as i16),
                            _ => *c,
                        };
                        self.emit(&format!("{} {mem}, {c}", op.word()));
                    }
                    (_, Op::R(src)) => self.emit(&format!("{} {mem}, {}", op.word(), self.r(*src, *size))),
                }
            }
            Ins::Ctz { wide, dst, a } => {
                let size = if *wide { 8 } else { 4 };
                self.emit(&format!("tzcnt {}, {}", self.r(*dst, size), self.r(*a, size)));
            }
            Ins::Un { neg, dst, a } => {
                let size = if self.f.wide[*dst] && self.f.wide[*a] { 8 } else { 4 };
                if self.reg[*dst] != self.reg[*a] {
                    self.emit(&format!("mov {}, {}", self.r(*dst, size), self.r(*a, size)));
                }
                self.emit(&format!("{} {}", if *neg { "neg" } else { "not" }, self.r(*dst, size)));
            }
            Ins::Shift { left, wide, dst, a, count } => {
                let size = if *wide { 8 } else { 4 };
                let shift = if *left { "shl" } else { "sar" };
                if let Op::R(count) = count
                    && self.reg[*count] != RCX
                {
                    self.emit(&format!("mov ecx, {}", self.r(*count, 4)));
                }
                if self.reg[*dst] != self.reg[*a] {
                    self.emit(&format!("mov {}, {}", self.r(*dst, size), self.r(*a, size)));
                }
                match count {
                    Op::I(c) => self.emit(&format!("{shift} {}, {c}", self.r(*dst, size))),
                    Op::R(_) => self.emit(&format!("{shift} {}, cl", self.r(*dst, size))),
                }
            }
            Ins::Div { rem, dst, a, b } => {
                if self.reg[*a] != RAX {
                    self.emit(&format!("mov eax, {}", self.r(*a, 4)));
                }
                self.emit("cdq");
                self.emit(&format!("idiv {}", self.r(*b, 4))); // eax = quotient (toward zero), edx = remainder
                let result = if *rem { RDX } else { RAX };
                if self.reg[*dst] != result {
                    self.emit(&format!("mov {}, {}", self.r(*dst, 4), name(result, 4)));
                }
            }
            Ins::ShiftZeros { dst, a, count } => {
                if let Op::R(count) = count
                    && self.reg[*count] != RCX
                {
                    self.emit(&format!("mov ecx, {}", self.r(*count, 4)));
                }
                if self.reg[*dst] != self.reg[*a] {
                    self.emit(&format!("mov {}, {}", self.r(*dst, 8), self.r(*a, 8)));
                }
                match count {
                    Op::I(c) => self.emit(&format!("shr {}, {c}", self.r(*dst, 8))),
                    Op::R(_) => self.emit(&format!("shr {}, cl", self.r(*dst, 8))),
                }
            }
            Ins::MulHigh { signed, dst, a, b } => {
                if self.reg[*a] != RAX {
                    self.emit(&format!("mov rax, {}", self.r(*a, 8)));
                }
                self.emit(&format!("{} {}", if *signed { "imul" } else { "mul" }, self.r(*b, 8)));
                if self.reg[*dst] != RDX {
                    self.emit(&format!("mov {}, rdx", self.r(*dst, 8)));
                }
            }
            Ins::DivWide { rem, signed, dst, a, b } => {
                if self.reg[*a] != RAX {
                    self.emit(&format!("mov rax, {}", self.r(*a, 8)));
                }
                self.emit(if *signed { "cqo" } else { "xor edx, edx" });
                self.emit(&format!("{} {}", if *signed { "idiv" } else { "div" }, self.r(*b, 8)));
                let result = if *rem { RDX } else { RAX };
                if self.reg[*dst] != result {
                    self.emit(&format!("mov {}, {}", self.r(*dst, 8), name(result, 8)));
                }
            }
            Ins::DivBy { rem, dst, a, by, positive, small } => self.divide_by(*rem, *dst, *a, *by, *positive, *small),
            Ins::DivRem { quot, rem, a, b } => {
                if self.reg[*a] != RAX {
                    self.emit(&format!("mov eax, {}", self.r(*a, 4)));
                }
                self.emit("cdq");
                self.emit(&format!("idiv {}", self.r(*b, 4)));
                self.moves(vec![(self.reg[*quot], RAX, Move::Half), (self.reg[*rem], RDX, Move::Half)]);
            }
            // (the comparison first: a move leaves the flags as they are)
            Ins::Adc { dst, a, cmp, wide, sub } => {
                self.compare(*wide, cmp);
                if self.reg[*dst] != self.reg[*a] {
                    self.emit(&format!("mov {}, {}", self.r(*dst, 4), self.r(*a, 4)));
                }
                let d = self.r(*dst, 4);
                self.emit(&if *sub { format!("sbb {d}, -1") } else { format!("adc {d}, 0") });
            }
            // (the comparison first: moves leave the flags as they are)
            Ins::Cmov { cc, wide, cmp, dst, yes, no, long } => {
                self.compare(*wide, cmp);
                let size = if *long { 8 } else { 4 };
                if self.reg[*dst] == self.reg[*yes] {
                    self.emit(&format!("cmov{} {}, {}", cc.negated().letters(), self.r(*dst, size), self.r(*no, size)));
                } else {
                    if self.reg[*dst] != self.reg[*no] {
                        self.emit(&format!("mov {}, {}", self.r(*dst, size), self.r(*no, size)));
                    }
                    self.emit(&format!("cmov{} {}, {}", cc.letters(), self.r(*dst, size), self.r(*yes, size)));
                }
            }
            Ins::Set { cc, wide, dst, cmp } => {
                // (cleared first where that's possible: shorter than widening the byte after)
                let mut compared = Vec::new();
                cmp.uses(&mut compared);
                let apart = compared.iter().all(|v| self.reg[*v] != self.reg[*dst]);
                let low = self.f.low.contains(dst);
                if apart && !low {
                    self.emit(&format!("xor {0}, {0}", self.r(*dst, 4)));
                }
                self.compare(*wide, cmp);
                self.emit(&format!("set{} {}", cc.letters(), self.r(*dst, 1)));
                if !apart && !low {
                    self.emit(&format!("movzx {}, {}", self.r(*dst, 4), self.r(*dst, 1)));
                }
            }
            // (one that can't be below 0: its 32 bits, the upper half 0, which writing the lower
            // half makes it; nothing where it's there already)
            Ins::Ext { dst, src } if self.natural[*src] && !self.f.wide[*src] => {
                if self.reg[*dst] != self.reg[*src] || self.unclean[*src] {
                    self.emit(&format!("mov {}, {}", self.r(*dst, 4), self.r(*src, 4)));
                }
            }
            Ins::Ext { dst, src } => self.emit(&format!("movsxd {}, {}", self.r(*dst, 8), self.r(*src, 4))),
            // (into an int only read as its lowest byte: the same byte, in the same register or
            // copied whole)
            Ins::Narrow { size: 1, dst, src, .. } if self.bytes[*dst] => {
                if self.reg[*dst] != self.reg[*src] {
                    self.emit(&format!("mov {}, {}", self.r(*dst, 4), self.r(*src, 4)));
                }
            }
            Ins::Narrow { signed, size, dst, src } => self.emit(&format!("{} {}, {}", if *signed { "movsx" } else { "movzx" }, self.r(*dst, 4), self.r(*src, *size))),
            Ins::Range { dst, src, len, at, checked } => {
                // (an index in range is the same number as 32 bits and as 64, once the upper half
                // is 0: writing the lower half clears it)
                let index = self.r(*dst, 4);
                if self.reg[*dst] != self.reg[*src] || self.unclean[*src] || self.f.wide[*src] {
                    self.emit(&format!("mov {index}, {}", self.r(*src, 4)));
                }
                if !*checked {
                    return;
                }
                self.emit(&format!("cmp {index}, {len}"));
                if self.cg.trap_now {
                    // (a trap: what's reported is the array's length and where the index is written,
                    // as one piece of data, as `range_errors` has it)
                    let length: Vec<String> = (*len as i32).to_le_bytes().iter().map(u8::to_string).collect();
                    let site = self.cg.literal(&format!("{}, {}", length.join(", "), common::encode_string(at)));
                    self.trap("ae", "b", super::TRAP_RANGE, self.reg[*dst], site);
                    return;
                }
                let fail = self.cg.new_label();
                self.emit(&format!("jae {fail}"));
                self.cg.range_fails.push((fail, *len, at.clone(), (index != "eax").then(|| index.to_string())));
            }
            Ins::Utf8 { dst, src, slot } => {
                if self.reg[*src] != RAX {
                    self.emit(&format!("mov eax, {}", self.r(*src, 4)));
                }
                self.emit(&format!("lea r11, {}", self.mem(&Addr::slot(*slot))));
                let labels = [(); 5].map(|_| self.cg.new_label());
                let d = self.cg.d;
                for line in common::utf8_encode("eax", "al", "r11", "ecx", "cl", |m| d.byte(m), labels) {
                    match line.strip_suffix(':') {
                        Some(label) => self.cg.place_label(label),
                        None => self.emit(&line),
                    }
                }
                self.emit(&format!("mov {}, r11", self.r(*dst, 8)));
            }
            Ins::Zero { src, at } => {
                self.emit(&format!("test {0}, {0}", self.r(*src, 4)));
                if self.cg.trap_now {
                    let message = self.cg.string_literal(&format!("error: division by zero at {at}\\n"));
                    self.trap("z", "nz", super::TRAP_ZERO, 0, message);
                    return;
                }
                let fail = self.cg.new_label();
                self.emit(&format!("jz {fail}"));
                self.cg.zero_fails.push((fail, at.clone()));
            }
            // ---- floats ----
            Ins::FConst { dst, bits } => {
                let d = self.r(*dst, 8);
                if *bits == 0 {
                    self.emit(&format!("xorpd {d}, {d}"));
                } else {
                    // (its 8 bytes in the program's data, read by one `movsd`: 8 bytes of code
                    // where `mov r11, n` / `movq` take 15, as C compilers do)
                    let lit = self.cg.numbers(&[*bits]);
                    let mem = self.cg.qword(&format!("[{lit}]"));
                    self.emit(&format!("movsd {d}, {mem}"));
                }
            }
            Ins::FMov { dst, src } => {
                if self.reg[*dst] != self.reg[*src] {
                    self.emit(&format!("movapd {}, {}", self.r(*dst, 8), self.r(*src, 8)));
                }
            }
            Ins::FLoad { dst, addr, single } => {
                let mem = self.mem(addr);
                if *single {
                    self.emit(&format!("cvtss2sd {}, {}", self.r(*dst, 8), self.sized(4, &mem)));
                } else {
                    self.emit(&format!("movsd {}, {}", self.r(*dst, 8), self.sized(8, &mem)));
                }
            }
            Ins::FStore { addr, src, single } => {
                let mem = self.mem(addr);
                if *single {
                    self.emit(&format!("cvtsd2ss {XMM_SCRATCH}, {}", self.r(*src, 8)));
                    self.emit(&format!("movss {}, {XMM_SCRATCH}", self.sized(4, &mem)));
                } else {
                    self.emit(&format!("movsd {}, {}", self.sized(8, &mem), self.r(*src, 8)));
                }
            }
            Ins::FBin { op, dst, a, b, single } => {
                let (d, x, y) = (self.r(*dst, 8), self.r(*a, 8), self.r(*b, 8));
                let word = op.word();
                if self.reg[*dst] == self.reg[*a] {
                    self.emit(&format!("{word} {d}, {y}"));
                } else if self.cg.cpu >= Cpu::Avx2 {
                    // (AVX's three operands: no copy first)
                    self.emit(&format!("v{word} {d}, {x}, {y}"));
                } else if self.reg[*dst] != self.reg[*b] {
                    self.emit(&format!("movapd {d}, {x}"));
                    self.emit(&format!("{word} {d}, {y}"));
                } else if matches!(op, FOp::Add | FOp::Mul | FOp::Bits) {
                    // (dst is where `b` is: the same sum or product the other way round)
                    self.emit(&format!("{word} {d}, {x}"));
                } else {
                    self.emit(&format!("movapd {XMM_SCRATCH}, {x}"));
                    self.emit(&format!("{word} {XMM_SCRATCH}, {y}"));
                    self.emit(&format!("movapd {d}, {XMM_SCRATCH}"));
                }
                if *single {
                    self.emit(&format!("cvtsd2ss {d}, {d}"));
                    self.emit(&format!("cvtss2sd {d}, {d}"));
                }
            }
            // (the sign bit flipped, or cleared: a mask of it, or of every other bit, from the
            // program's data into the scratch register, and `xorpd` or `andpd` with it)
            Ins::FNeg { dst, a } | Ins::FAbs { dst, a } | Ins::FHead { dst, a } | Ins::FPower { dst, a } => {
                let (bits, op) = match ins {
                    Ins::FNeg { .. } => (1u64 << 63, "xorpd"),
                    Ins::FAbs { .. } => (!(1u64 << 63), "andpd"),
                    Ins::FPower { .. } => (0xFFFu64 << 52, "andpd"),
                    _ => (!0u64 << 32, "andpd"),
                };
                // (the mask for both halves, which the operation reads itself)
                if self.reg[*dst] == self.reg[*a] || self.f.small {
                    if self.reg[*dst] != self.reg[*a] {
                        self.emit(&format!("movapd {}, {}", self.r(*dst, 8), self.r(*a, 8)));
                    }
                    let mask = self.two(&Two::Bits(bits));
                    self.emit(&format!("{op} {}, {mask}", self.r(*dst, 8)));
                } else {
                    let lit = self.cg.numbers(&[bits]);
                    let mem = self.cg.qword(&format!("[{lit}]"));
                    // (the mask where the result goes: no copy)
                    self.emit(&format!("movsd {}, {mem}", self.r(*dst, 8)));
                    self.emit(&format!("{op} {}, {}", self.r(*dst, 8), self.r(*a, 8)));
                }
            }
            // (in the register it goes to: `sqrtsd` keeps the register's upper bytes, and would
            // wait for another's)
            Ins::FSqrt { dst, a } => {
                let d = self.r(*dst, 8);
                if self.reg[*dst] != self.reg[*a] {
                    self.emit(&format!("movapd {d}, {}", self.r(*a, 8)));
                }
                self.emit(&format!("sqrtsd {d}, {d}"));
            }
            Ins::FFromInt { dst, src } => {
                let d = self.r(*dst, 8);
                // (cleared first: cvtsi2sd keeps the register's upper bytes, and would wait for them)
                self.emit(&format!("xorpd {d}, {d}"));
                self.emit(&format!("cvtsi2sd {d}, {}", self.r(*src, 4)));
            }
            Ins::FToInt { dst, src } => self.emit(&format!("cvttsd2si {}, {}", self.r(*dst, 4), self.r(*src, 8))),
            Ins::FBits { dst, src, high } => {
                if *high {
                    let d = self.r(*dst, 8);
                    self.emit(&format!("movq {d}, {}", self.r(*src, 8)));
                    self.emit(&format!("shr {d}, 32"));
                } else {
                    self.emit(&format!("movd {}, {}", self.r(*dst, 4), self.r(*src, 8)));
                }
            }
            Ins::FRaw { dst, src } | Ins::FOfRaw { dst, src } => self.emit(&format!("movq {}, {}", self.r(*dst, 8), self.r(*src, 8))),
            Ins::FSteps { dst, a } => {
                let (d, x) = (self.r(*dst, 8).to_string(), self.r(*a, 8).to_string());
                if d != x && self.cg.cpu >= Cpu::Avx2 {
                    self.emit(&format!("vpsllq {d}, {x}, 42"));
                } else {
                    if d != x {
                        self.emit(&format!("movapd {d}, {x}"));
                    }
                    self.emit(&format!("psllq {d}, 42"));
                }
            }
            Ins::FMantissa { dst, a, bits } => {
                let (d, x) = (self.r(*dst, 8).to_string(), self.r(*a, 8).to_string());
                if d == x {
                    let mask = self.two(&Two::Bits((1u64 << bits) - 1));
                    self.emit(&format!("andpd {d}, {mask}"));
                } else {
                    let mask = self.fmem(&FMem::Bits((1u64 << bits) - 1));
                    self.emit(&format!("movsd {d}, {mask}"));
                    self.emit(&format!("andpd {d}, {x}"));
                }
                let one = self.two(&Two::Bits(1023u64 << 52));
                self.emit(&format!("orpd {d}, {one}"));
            }
            Ins::AddWide { dst, a, number } => {
                let (d, x) = (self.r(*dst, 8).to_string(), self.r(*a, 8).to_string());
                if d != x {
                    self.emit(&format!("mov {d}, {x}"));
                }
                let lit = self.cg.numbers(&[*number]);
                let mem = self.cg.qword(&format!("[{lit}]"));
                self.emit(&format!("add {d}, {mem}"));
            }
            Ins::FExponent { dst, a } => {
                let (d, x) = (self.r(*dst, 8).to_string(), self.r(*a, 8).to_string());
                if d != x && self.cg.cpu >= Cpu::Avx2 {
                    self.emit(&format!("vpsrlq {d}, {x}, 52"));
                } else {
                    if d != x {
                        self.emit(&format!("movapd {d}, {x}"));
                    }
                    self.emit(&format!("psrlq {d}, 52"));
                }
                self.emit(&format!("cvtdq2pd {d}, {d}"));
            }
            Ins::FBinMem { op, dst, a, b, single } => {
                // (a sum of whole numbers reads 16 bytes: a number twice, or a row of a table that starts where 16 do)
                let mem = match (op, b) {
                    (FOp::Bits, FMem::Bits(bits)) => self.two(&Two::Bits(*bits)),
                    (FOp::Bits, FMem::At(addr)) => {
                        let mem = self.mem(addr);
                        self.sized(16, &mem)
                    }
                    _ => self.fmem(b),
                };
                let d = self.r(*dst, 8);
                if self.reg[*dst] != self.reg[*a] && self.cg.cpu >= Cpu::Avx2 {
                    self.emit(&format!("v{} {d}, {}, {mem}", op.word(), self.r(*a, 8)));
                } else {
                    if self.reg[*dst] != self.reg[*a] {
                        self.emit(&format!("movapd {d}, {}", self.r(*a, 8)));
                    }
                    self.emit(&format!("{} {d}, {mem}", op.word()));
                }
                if *single {
                    self.emit(&format!("cvtsd2ss {d}, {d}"));
                    self.emit(&format!("cvtss2sd {d}, {d}"));
                }
            }
            Ins::FMulSubMem { op, dst, a, b, c } => {
                let (d, x, y, mem) = (self.r(*dst, 8), self.r(*a, 8), self.r(*b, 8), self.fmem(c));
                let other = if d == y { x } else { y };
                if d != self.r(*a, 8) && d != self.r(*b, 8) {
                    self.emit(&format!("movapd {d}, {}", self.r(*a, 8)));
                }
                self.emit(&format!("vf{op}213sd {d}, {other}, {mem}"));
            }
            // (132: the first times the third, and the second)
            Ins::FMulMemSub { op, dst, a, b, c } => {
                let (d, x, z, mem) = (self.r(*dst, 8), self.r(*a, 8), self.r(*c, 8), self.fmem(b));
                if d == x {
                    self.emit(&format!("vf{op}132sd {d}, {z}, {mem}"));
                } else {
                    if d != z {
                        self.emit(&format!("movapd {d}, {z}"));
                    }
                    self.emit(&format!("vf{op}231sd {d}, {x}, {mem}"));
                }
            }
            Ins::FMulSub { op, dst, a, b, c } => {
                let (d, x, y, z) = (self.r(*dst, 8), self.r(*a, 8), self.r(*b, 8), self.r(*c, 8));
                // (213: the first times the second less the third; 231: the others' product less
                // the first; the first is written)
                if d == x {
                    self.emit(&format!("vf{op}213sd {d}, {y}, {z}"));
                } else if d == y {
                    self.emit(&format!("vf{op}213sd {d}, {x}, {z}"));
                } else {
                    if d != z {
                        self.emit(&format!("movapd {d}, {z}"));
                    }
                    self.emit(&format!("vf{op}231sd {d}, {x}, {y}"));
                }
            }
            Ins::Pair { op, dst, a, b } => {
                let (d, x, y) = (self.r(*dst, 8), self.r(*a, 8), self.two(b));
                let either = !ordered(op);
                if d == x {
                    self.emit(&format!("{op} {d}, {y}"));
                } else if self.cg.cpu >= Cpu::Avx2 {
                    self.emit(&format!("v{op} {d}, {x}, {y}"));
                } else if d != y {
                    self.emit(&format!("movapd {d}, {x}"));
                    self.emit(&format!("{op} {d}, {y}"));
                } else if either {
                    self.emit(&format!("{op} {d}, {x}"));
                } else {
                    self.emit(&format!("movapd {XMM_SCRATCH}, {x}"));
                    self.emit(&format!("{op} {XMM_SCRATCH}, {y}"));
                    self.emit(&format!("movapd {d}, {XMM_SCRATCH}"));
                }
            }
            // (see `FMulSub`; 132: the first times the third, and the second)
            Ins::PairMulSub { op, dst, a, b, c } => {
                let (d, x, y, z) = (self.r(*dst, 8), self.r(*a, 8), self.two(b), self.two(c));
                if matches!(b, Two::Bits(_)) {
                    if d == x && !matches!(c, Two::Bits(_)) {
                        self.emit(&format!("vf{op}132pd {d}, {z}, {y}"));
                    } else {
                        if d != z {
                            self.emit(&format!("movapd {d}, {z}"));
                        }
                        self.emit(&format!("vf{op}231pd {d}, {x}, {y}"));
                    }
                } else if d == x {
                    self.emit(&format!("vf{op}213pd {d}, {y}, {z}"));
                } else if d == y {
                    self.emit(&format!("vf{op}213pd {d}, {x}, {z}"));
                } else if matches!(c, Two::Bits(_)) {
                    self.emit(&format!("movapd {d}, {x}"));
                    self.emit(&format!("vf{op}213pd {d}, {y}, {z}"));
                } else {
                    if d != z {
                        self.emit(&format!("movapd {d}, {z}"));
                    }
                    self.emit(&format!("vf{op}231pd {d}, {x}, {y}"));
                }
            }
            Ins::PairSqrt { dst, a } => self.emit(&format!("sqrtpd {}, {}", self.r(*dst, 8), self.r(*a, 8))),
            Ins::PairConst { dst, bits } => {
                let mem = self.two(&Two::Bits(*bits));
                self.emit(&format!("movapd {}, {mem}", self.r(*dst, 8)));
            }
            Ins::PairOf { dst, first, second } => {
                let (d, x, y) = (self.r(*dst, 8), self.r(*first, 8), self.r(*second, 8));
                if d == x {
                    self.emit(&format!("unpcklpd {d}, {y}"));
                } else if d != y {
                    self.emit(&format!("movapd {d}, {x}"));
                    self.emit(&format!("unpcklpd {d}, {y}"));
                } else {
                    self.emit(&format!("movapd {XMM_SCRATCH}, {x}"));
                    self.emit(&format!("unpcklpd {XMM_SCRATCH}, {y}"));
                    self.emit(&format!("movapd {d}, {XMM_SCRATCH}"));
                }
            }
            // (never `d` == `y` alone: see `Graph::build`)
            Ins::PairPick { dst, a, b, pick } => {
                let (d, x, y) = (self.r(*dst, 8), self.r(*a, 8), self.r(*b, 8));
                if d != x {
                    self.emit(&format!("movapd {d}, {x}"));
                }
                match pick {
                    3 => self.emit(&format!("unpckhpd {d}, {y}")),
                    // (which of the first in the low bit, which of the second in the next, as `pick` has them)
                    pick => self.emit(&format!("shufpd {d}, {y}, {pick}")),
                }
            }
            Ins::PairMask { dst, a, b } => {
                self.emit(&format!("movaps {XMM_SCRATCH}, {}", self.r(*a, 8)));
                self.emit(&format!("shufps {XMM_SCRATCH}, {}, 221", self.r(*b, 8)));
                self.emit(&format!("movmskps {}, {XMM_SCRATCH}", self.r(*dst, 4)));
            }
            Ins::PairStore { addr, src } => {
                let to = self.mem(addr);
                let to = self.sized(16, &to);
                self.emit(&format!("movups {to}, {}", self.r(*src, 8)));
            }
            Ins::PairZero { src, at } => {
                let fail = self.cg.new_label();
                self.emit(&format!("pshufd {XMM_SCRATCH}, {}, 238", self.r(*src, 8)));
                self.emit(&format!("orpd {XMM_SCRATCH}, {}", self.r(*src, 8)));
                self.emit(&format!("ucomisd {XMM_SCRATCH}, {XMM_SCRATCH}"));
                self.emit(&format!("jp {fail}"));
                self.cg.zero_fails.push((fail, at.clone()));
            }
            Ins::PairLoad { dst, first, second } if first.base == second.base && first.index == second.index && second.disp == first.disp + 8 => {
                let from = self.mem(first);
                let from = self.sized(16, &from);
                self.emit(&format!("movups {}, {from}", self.r(*dst, 8)));
            }
            Ins::PairLoad { dst, first, second } => {
                let (x, y) = (self.mem(first), self.mem(second));
                self.emit(&format!("movsd {}, {}", self.r(*dst, 8), self.sized(8, &x)));
                self.emit(&format!("movhpd {}, {}", self.r(*dst, 8), self.sized(8, &y)));
            }
            Ins::ExponentRow { dst, a, by, at } => {
                let d = self.r(*dst, 8).to_string();
                self.emit(&format!("pshufd {d}, {}, 85", self.r(*a, 8)));
                self.emit(&format!("psrld {d}, 20"));
                self.emit(&format!("cvtdq2pd {d}, {d}"));
                let lit = self.cg.numbers(by);
                let row = self.mem(at);
                for (op, mem) in [("mulpd", format!("[{lit}]")), ("addpd", row)] {
                    let mem = match self.cg.d.syntax {
                        Syntax::Masm => format!("xmmword ptr {mem}"),
                        Syntax::Fasm => format!("dqword {mem}"),
                        Syntax::Nasm => mem,
                    };
                    self.emit(&format!("{op} {d}, {mem}"));
                }
            }
            Ins::PairSecond { dst, a } => self.emit(&format!("pshufd {}, {}, 238", self.r(*dst, 8), self.r(*a, 8))),
            Ins::FWords { dst, hi, lo } => {
                let d = self.r(*dst, 8);
                match lo {
                    None => {
                        self.emit(&format!("movd {d}, {}", self.r(*hi, 4)));
                        self.emit(&format!("psllq {d}, 32"));
                    }
                    Some(lo) => {
                        // (xmm15: the scratch vector register)
                        self.emit(&format!("movd {d}, {}", self.r(*lo, 4)));
                        self.emit(&format!("movd xmm15, {}", self.r(*hi, 4)));
                        self.emit(&format!("punpckldq {d}, xmm15"));
                    }
                }
            }
            Ins::FRound { dst, src } => {
                let d = self.r(*dst, 8);
                self.emit(&format!("cvtsd2ss {d}, {}", self.r(*src, 8)));
                self.emit(&format!("cvtss2sd {d}, {d}"));
            }
            Ins::FSet { cc, dst, a, b } => {
                // ucomisd sets CF and ZF as an unsigned comparison does, and CF, ZF and PF for a NaN
                let (x, y) = (self.r(*a, 8), self.r(*b, 8));
                let (first, second, set) = match cc {
                    Cc::L => (y, x, "seta"),
                    Cc::Le => (y, x, "setae"),
                    Cc::G => (x, y, "seta"),
                    Cc::Ge => (x, y, "setae"),
                    Cc::E => (x, y, "sete"),
                    _ => (x, y, "setne"),
                };
                let d8 = self.r(*dst, 1);
                self.emit(&format!("ucomisd {first}, {second}"));
                self.emit(&format!("{set} {d8}"));
                match cc {
                    Cc::E => {
                        self.emit("setnp r11b");
                        self.emit(&format!("and {d8}, r11b"));
                    }
                    Cc::Ne => {
                        self.emit("setp r11b");
                        self.emit(&format!("or {d8}, r11b"));
                    }
                    _ => {}
                }
                self.emit(&format!("movzx {}, {d8}", self.r(*dst, 4)));
            }
            Ins::FSigned { dst, a, of } => {
                let lit = self.cg.numbers(&[1u64 << 63]);
                let mem = self.cg.qword(&format!("[{lit}]"));
                let d = self.r(*dst, 8);
                self.emit(&format!("movsd {XMM_SCRATCH}, {mem}"));
                self.emit(&format!("andpd {XMM_SCRATCH}, {}", self.r(*of, 8)));
                if self.reg[*dst] != self.reg[*a] {
                    self.emit(&format!("movapd {d}, {}", self.r(*a, 8)));
                }
                self.emit(&format!("xorpd {d}, {XMM_SCRATCH}"));
            }
            // the greater or the less of two: `maxsd` and `minsd` give their second operand where the two
            // are equal or one's a NaN, as `x < y ? y : x` does x and `x < y ? x : y` y
            Ins::FSelect { cc: Cc::L | Cc::G, dst, a, b, yes, no } if self.reg[*a] != self.reg[*b] && ((yes, no) == (a, b) || (yes, no) == (b, a)) => {
                let least = (yes == a) == matches!(ins, Ins::FSelect { cc: Cc::L, .. });
                let op = if least { "minsd" } else { "maxsd" };
                let (d, first, second) = (self.r(*dst, 8), self.r(*yes, 8), self.r(*no, 8));
                if self.reg[*dst] == self.reg[*yes] {
                    self.emit(&format!("{op} {d}, {second}"));
                } else if self.cg.cpu >= Cpu::Avx2 {
                    self.emit(&format!("v{op} {d}, {first}, {second}"));
                } else if self.reg[*dst] == self.reg[*no] {
                    self.emit(&format!("movapd {XMM_SCRATCH}, {first}"));
                    self.emit(&format!("{op} {XMM_SCRATCH}, {second}"));
                    self.emit(&format!("movapd {d}, {XMM_SCRATCH}"));
                } else {
                    self.emit(&format!("movapd {d}, {first}"));
                    self.emit(&format!("{op} {d}, {second}"));
                }
            }
            Ins::FSelect { cc, dst, a, b, yes, no } => {
                // the mask: all ones where the comparison holds (`cmpsd`'s are false for a NaN but
                // for "not equal" and the "not less" ones, as C's comparisons are); where `dst`
                // is `no`, the mask of the opposite comparison, and the two the other way around
                let flip = self.reg[*dst] == self.reg[*no];
                let (first, second, predicate) = match (cc, flip) {
                    (Cc::L, false) => (a, b, 1),
                    (Cc::L, true) => (a, b, 5),
                    (Cc::Le, false) => (a, b, 2),
                    (Cc::Le, true) => (a, b, 6),
                    (Cc::G, false) => (b, a, 1),
                    (Cc::G, true) => (b, a, 5),
                    (Cc::Ge, false) => (b, a, 2),
                    (Cc::Ge, true) => (b, a, 6),
                    (Cc::E, false) | (Cc::Ne, true) => (a, b, 0),
                    _ => (a, b, 4),
                };
                let (kept, other) = if flip { (no, yes) } else { (yes, no) };
                let d = self.r(*dst, 8);
                if self.reg[*yes] == self.reg[*no] {
                    if self.reg[*dst] != self.reg[*yes] {
                        self.emit(&format!("movapd {d}, {}", self.r(*yes, 8)));
                    }
                    return;
                }
                self.emit(&format!("movapd {XMM_SCRATCH}, {}", self.r(*first, 8)));
                self.emit(&format!("cmpsd {XMM_SCRATCH}, {}, {predicate}", self.r(*second, 8)));
                if self.reg[*dst] != self.reg[*kept] {
                    self.emit(&format!("movapd {d}, {}", self.r(*kept, 8)));
                }
                self.emit(&format!("andpd {d}, {XMM_SCRATCH}"));
                self.emit(&format!("andnpd {XMM_SCRATCH}, {}", self.r(*other, 8)));
                self.emit(&format!("orpd {d}, {XMM_SCRATCH}"));
            }
            Ins::FZero { src, at } => {
                // (a NaN isn't 0)
                let (fail, fine) = (self.cg.new_label(), self.cg.new_label());
                self.emit(&format!("xorpd {XMM_SCRATCH}, {XMM_SCRATCH}"));
                self.emit(&format!("ucomisd {}, {XMM_SCRATCH}", self.r(*src, 8)));
                self.emit(&format!("jp {fine}"));
                self.emit(&format!("je {fail}"));
                self.cg.place_label(&fine);
                self.cg.zero_fails.push((fail, at.clone()));
            }
            Ins::Prefetch { addr } => self.emit(&format!("prefetcht0 {}", self.sized(1, &self.mem(addr)))),
            Ins::Null { src, at } => {
                self.emit(&format!("test {0}, {0}", self.r(*src, 8)));
                if self.cg.trap_now {
                    let site = self.cg.string_literal(at);
                    self.trap("z", "nz", super::TRAP_NULL, 0, site);
                    return;
                }
                let fail = self.cg.new_label();
                self.emit(&format!("jz {fail}"));
                self.cg.null_fails.push((fail, at.clone()));
            }
            Ins::Call { symbol, args, kept, ret, variadic } => {
                let is_float = |i: usize| kept[i].is_some_and(|(_, _, float)| float) || matches!(args[i].0, Op::R(v) if self.f.float[v]);
                let floats: Vec<bool> = (0..args.len()).map(is_float).collect();
                let places = arg_places(self.windows, &floats);
                // an argument kept in the frame, into register `to`
                let from_frame = |emit: &Self, to: u8, slot: usize, wide: bool, whole: bool, float: bool| {
                    let at = emit.mem(&Addr::slot(slot));
                    match (float, wide, whole) {
                        (true, ..) => format!("movsd {}, {}", name(to, 8), emit.sized(8, &at)),
                        (false, true, _) => format!("mov {}, {}", name(to, 8), emit.sized(8, &at)),
                        (false, false, true) => format!("movsxd {}, {}", name(to, 8), emit.sized(4, &at)),
                        (false, false, false) => format!("mov {}, {}", name(to, 4), emit.sized(4, &at)),
                    }
                };
                // the arguments passed on the stack: above the 32 bytes a Windows callee may use
                let shadow = if self.windows { 32 } else { 0 };
                for (i, (arg, whole)) in args.iter().enumerate() {
                    let ArgAt::Stack(place) = places[i] else { continue };
                    let mem = CodeGen::memory("rsp", None, shadow + 8 * place as i64);
                    if let Some((slot, wide, float)) = kept[i] {
                        if float {
                            let load = from_frame(self, XMM + 15, slot, wide, *whole, true);
                            self.emit(&load);
                            self.emit(&format!("movsd {}, {XMM_SCRATCH}", self.sized(8, &mem)));
                            continue;
                        }
                        let load = from_frame(self, R11, slot, wide, *whole, false);
                        self.emit(&load);
                        let size = if wide || *whole { 8 } else { 4 };
                        self.emit(&format!("mov {}, {}", self.sized(size, &mem), name(R11, size)));
                        continue;
                    }
                    match arg {
                        // (for the shorter code, 0 is `and` with 0 and -1 `or` with -1: 5 bytes
                        // where `mov` takes 8; the flags they set are read by nothing)
                        Op::I(c @ (0 | -1)) if self.f.small => {
                            let size = if *whole { 8 } else { 4 };
                            self.emit(&format!("{} {}, {c}", if *c == 0 { "and" } else { "or" }, self.sized(size, &mem)));
                        }
                        // (a number passed as 32 bits: those 4 bytes, as an int's register's are)
                        Op::I(c) if !*whole => self.emit(&format!("mov {}, {c}", self.sized(4, &mem))),
                        Op::I(c) => self.emit(&format!("mov {}, {c}", self.sized(8, &mem))),
                        Op::R(v) if self.f.float[*v] => self.emit(&format!("movsd {}, {}", self.sized(8, &mem), self.r(*v, 8))),
                        Op::R(v) if self.f.wide[*v] => self.emit(&format!("mov {}, {}", self.sized(8, &mem), self.r(*v, 8))),
                        Op::R(v) if *whole => {
                            self.emit(&format!("movsxd r11, {}", self.r(*v, 4)));
                            self.emit(&format!("mov {}, r11", self.sized(8, &mem)));
                        }
                        Op::R(v) => self.emit(&format!("mov {}, {}", self.sized(4, &mem), self.r(*v, 4))),
                    }
                }
                // those in registers, all at once (ints and floats apart); then the numbers and
                // what's kept in the frame (nothing is read from registers from then on)
                let mut moves = Vec::new();
                let mut float_moves = Vec::new();
                for (i, (arg, whole)) in args.iter().enumerate() {
                    let (ArgAt::Reg(to), None, Op::R(v)) = (places[i], kept[i], arg) else { continue };
                    if self.f.float[*v] {
                        float_moves.push((to, self.reg[*v]));
                        continue;
                    }
                    let how = if self.f.wide[*v] {
                        Move::Whole
                    } else if *whole {
                        Move::Extended
                    } else {
                        Move::Half
                    };
                    moves.push((to, self.reg[*v], how));
                }
                self.moves(moves);
                self.float_moves(float_moves);
                for (i, (arg, whole)) in args.iter().enumerate() {
                    let ArgAt::Reg(to) = places[i] else { continue };
                    match (kept[i], arg) {
                        (Some((slot, wide, float)), _) => {
                            let load = from_frame(self, to, slot, wide, *whole, float);
                            self.emit(&load);
                        }
                        (None, Op::I(c)) => self.number(to, *c, *whole),
                        (None, Op::R(_)) => {}
                    }
                }
                // a variadic function (printf) on Windows reads a float from the int register of its
                // place too; on System V it's told in al how many vector registers hold arguments
                if *variadic && self.windows {
                    for (i, at) in places.iter().enumerate() {
                        if let ArgAt::Reg(r) = at
                            && *r >= XMM
                        {
                            self.emit(&format!("movq {}, {}", WIN_ARGS[i], name(*r, 8)));
                        }
                    }
                }
                if *variadic && !self.windows {
                    let used = places.iter().filter(|at| matches!(at, ArgAt::Reg(r) if *r >= XMM)).count();
                    if used == 0 {
                        self.emit("xor eax, eax");
                    } else {
                        self.emit(&format!("mov eax, {used}"));
                    }
                }
                // (a call the function then returns from: the frame given back, then a jump to the
                // function, which returns to this one's caller)
                if self.in_tail {
                    for (r, at) in self.saved_xmm.clone() {
                        self.emit(&format!("movups {}, {}", name(r, 8), CodeGen::memory("rsp", None, at)));
                    }
                    if self.frame > 0 {
                        self.emit(&format!("add rsp, {}", self.frame));
                    }
                    for r in self.saved.clone().into_iter().rev() {
                        self.emit(&format!("pop {}", name(r, 8)));
                    }
                    self.emit(&format!("jmp {symbol}"));
                    return;
                }
                self.emit(&format!("call {symbol}"));
                if let Some(ret) = ret
                    && self.reg[*ret] != NONE
                {
                    if self.f.float[*ret] {
                        if self.reg[*ret] != XMM {
                            self.emit(&format!("movapd {}, xmm0", self.r(*ret, 8)));
                        }
                    } else if self.reg[*ret] != RAX {
                        let size = if self.f.wide[*ret] { 8 } else { 4 };
                        self.emit(&format!("mov {}, {}", self.r(*ret, size), name(RAX, size)));
                    }
                }
            }
        }
    }

    /// Moves between vector registers that happen all at once (to, from), as `moves` does them
    /// for the others: the one in the way of a cycle goes through the scratch register.
    fn float_moves(&mut self, mut moves: Vec<(u8, u8)>) {
        moves.retain(|(to, from)| to != from);
        while !moves.is_empty() {
            if let Some(i) = (0..moves.len()).find(|&i| !moves.iter().any(|m| m.1 == moves[i].0)) {
                let (to, from) = moves.remove(i);
                self.emit(&format!("movapd {}, {}", name(to, 8), name(from, 8)));
                continue;
            }
            // a cycle: the first one's source to the scratch register, read from there instead
            let from = moves[0].1;
            self.emit(&format!("movapd {XMM_SCRATCH}, {}", name(from, 8)));
            for m in &mut moves {
                if m.1 == from {
                    m.1 = XMM + 15;
                }
            }
        }
    }
    fn bin(&mut self, op: BinOp, wide: bool, dst: V, a: V, b: &Op) {
        let size = if wide { 8 } else { 4 };
        let (d, x) = (self.r(dst, size), self.r(a, size));
        let together = self.reg[dst] == self.reg[a];
        let word = op.word();
        match (op, b) {
            (BinOp::Add | BinOp::Sub, Op::I(c)) => {
                let c = if op == BinOp::Sub { c.wrapping_neg() } else { *c };
                if wide && c == 1 << 31 {
                    // (-2^31 fits in an instruction, 2^31 doesn't)
                    if !together {
                        self.emit(&format!("mov {d}, {x}"));
                    }
                    self.emit(&format!("sub {d}, -2147483648"));
                } else if !together {
                    // (the sum of a register and a number, into another register)
                    if c == 0 {
                        self.emit(&format!("mov {d}, {x}"));
                    } else {
                        self.emit(&format!("lea {d}, {}", CodeGen::memory(self.r(a, 8), None, c)));
                    }
                } else if c == 1 {
                    self.emit(&format!("inc {d}"));
                } else if c == -1 {
                    self.emit(&format!("dec {d}"));
                } else if c == 128 {
                    self.emit(&format!("sub {d}, -128")); // (-128 fits in a byte, 128 doesn't)
                } else if c < 0 && c != -128 && c != i64::from(i32::MIN) {
                    self.emit(&format!("sub {d}, {}", -c));
                } else if c != 0 {
                    self.emit(&format!("add {d}, {c}"));
                }
            }
            (BinOp::Mul, Op::I(c)) => {
                if *c > 1 && (*c as u64).is_power_of_two() && *c <= 1 << 30 {
                    if !together {
                        self.emit(&format!("mov {d}, {x}"));
                    }
                    self.emit(&format!("shl {d}, {}", c.trailing_zeros()));
                } else if matches!(c, 3 | 5 | 9) {
                    self.emit(&format!("lea {d}, [{0}+{0}*{1}]", self.r(a, 8), c - 1));
                } else if !self.f.small
                    && *c >= 7
                    && *c < 1 << 30
                    && let Some((k, word)) = [((*c + 1) as u64, "sub"), ((*c - 1) as u64, "add")].into_iter().find(|(n, _)| n.is_power_of_two()).map(|(n, word)| (n.trailing_zeros(), word))
                {
                    // `x * 31` is `(x << 5) - x`, `x * 33` `(x << 5) + x`: 2 cycles where `imul`
                    // takes 3, which counts where each round waits for the last (a hash)
                    let r11 = if size == 8 { "r11" } else { "r11d" };
                    if together {
                        self.emit(&format!("mov {r11}, {x}"));
                        self.emit(&format!("shl {d}, {k}"));
                        self.emit(&format!("{word} {d}, {r11}"));
                    } else {
                        self.emit(&format!("mov {d}, {x}"));
                        self.emit(&format!("shl {d}, {k}"));
                        self.emit(&format!("{word} {d}, {x}"));
                    }
                } else {
                    self.emit(&format!("imul {d}, {x}, {c}"));
                }
            }
            (_, Op::I(c)) => {
                if !together {
                    self.emit(&format!("mov {d}, {x}"));
                }
                self.emit(&format!("{word} {d}, {c}"));
            }
            (_, Op::R(other)) => {
                let y = self.r(*other, size);
                if together {
                    self.emit(&format!("{word} {d}, {y}"));
                } else if self.reg[dst] != self.reg[*other] {
                    if op == BinOp::Add {
                        self.emit(&format!("lea {d}, [{}+{}]", self.r(a, 8), self.r(*other, 8)));
                    } else {
                        self.emit(&format!("mov {d}, {x}"));
                        self.emit(&format!("{word} {d}, {y}"));
                    }
                } else if op == BinOp::Sub {
                    // dst is where `b` is: b - a, negated
                    self.emit(&format!("sub {d}, {x}"));
                    self.emit(&format!("neg {d}"));
                } else {
                    self.emit(&format!("{word} {d}, {x}"));
                }
            }
        }
    }

    /// The function's end: its result in rax, the frame gone, the registers it saved back.
    fn leave(&mut self, result: Option<V>) {
        if let Some(result) = result
            && self.reg[result] != NONE
            && self.reg[result] != self.result_register(result)
        {
            if self.f.float[result] {
                self.emit(&format!("movapd xmm0, {}", self.r(result, 8)));
            } else {
                let size = if self.f.wide[result] { 8 } else { 4 };
                self.emit(&format!("mov {}, {}", name(RAX, size), self.r(result, size)));
            }
        }
        // (the vector registers kept for the caller, back: see unction)
        for (r, at) in self.saved_xmm.clone() {
            self.emit(&format!("movups {}, {}", name(r, 8), CodeGen::memory("rsp", None, at)));
        }
        if self.frame == 8 {
            self.emit("pop rcx"); // (shorter than adding 8 to rsp; nothing is in rcx)
        } else if self.frame > 0 {
            self.emit(&format!("add rsp, {}", self.frame));
        }
        for r in self.saved.clone().into_iter().rev() {
            self.emit(&format!("pop {}", name(r, 8)));
        }
        self.emit("ret");
    }

    /// Where a function's result goes: rax, or xmm0 for a float.
    fn result_register(&self, v: V) -> u8 {
        if self.f.float[v] { XMM } else { RAX }
    }

    /// Whether block `b` ends in a call the function then returns from, with nothing or with what
    /// the call gave: a tail call, made a jump (see `in_tail`). Its arguments all go in registers
    /// (the stack's above the return address are the caller's).
    fn tail_call(&self, b: B) -> bool {
        tail_call(self.f, self.windows, self.frame == 0 && self.saved.is_empty() && self.saved_xmm.is_empty(), b)
    }

    /// Whether going to block `b` is just returning: then a `ret` stands for the jump.
    fn returns_at(&self, b: B) -> bool {
        let block = &self.f.blocks[b];
        block.ins.is_empty() && self.frame == 0 && self.saved.is_empty() && self.saved_xmm.is_empty() && matches!(block.term, Term::Ret(v) if v.is_none_or(|v| self.reg[v] == self.result_register(v) || self.reg[v] == NONE))
    }

    fn body(&mut self) {
        let f = self.f;
        // the blocks jumped to get labels
        let mut labels: Vec<Option<String>> = vec![None; f.blocks.len()];
        for (i, &b) in f.order.iter().enumerate() {
            let next = f.order.get(i + 1).copied();
            let jumped: Vec<B> = match &f.blocks[b].term {
                Term::Jmp(to) => vec![*to],
                Term::Br { yes, no, .. } if Some(*yes) == next => vec![*no],
                Term::Br { yes, no, .. } => vec![*yes, *no],
                _ => Vec::new(),
            };
            for to in jumped {
                if Some(to) != next && labels[to].is_none() {
                    labels[to] = Some(self.cg.new_label());
                }
            }
        }
        // (a loop's first block starts at a multiple of 16 bytes, for the faster code: the
        // processor fetches and caches instructions by 16 and 32 bytes, and a short loop across
        // such a line takes more rounds of it, as gcc and clang do)
        let at: HashMap<B, usize> = f.order.iter().enumerate().map(|(i, b)| (*b, i)).collect();
        let mut heads = vec![false; f.blocks.len()];
        // (a block out of the way that goes back to where it's from makes no loop)
        if !f.small {
            for (i, &b) in f.order.iter().enumerate().filter(|(_, b)| !rare(&f.blocks[**b])) {
                for to in f.blocks[b].term.targets() {
                    if at.get(&to).is_some_and(|&j| j <= i) {
                        heads[to] = true;
                    }
                }
            }
        }
        // (a block reached only through calls made jumps isn't made: what returned after them)
        let tails: Vec<bool> = (0..f.blocks.len()).map(|b| self.tail && self.tail_call(b)).collect();
        let mut reached = vec![false; f.blocks.len()];
        let mut todo = vec![f.order[0]];
        while let Some(b) = todo.pop() {
            if std::mem::replace(&mut reached[b], true) || tails[b] {
                continue;
            }
            todo.extend(f.blocks[b].term.targets());
        }
        // (where each loop's blocks end, laid out from its first: the last that goes back to it)
        let mut aligned_to: Option<usize> = None;
        let mut loop_end: Vec<usize> = (0..f.order.len()).collect();
        if !f.small {
            for (k, &b) in f.order.iter().enumerate().filter(|(_, b)| !rare(&f.blocks[**b])) {
                for to in f.blocks[b].term.targets() {
                    if let Some(&i) = at.get(&to)
                        && i <= k
                    {
                        loop_end[i] = loop_end[i].max(k);
                    }
                }
            }
        }
        for (i, &b) in f.order.iter().enumerate() {
            if !reached[b] {
                continue;
            }
            let next = f.order[i + 1..].iter().copied().find(|n| reached[*n]);
            let block = &f.blocks[b];
            // (not one a loop's block before it goes on into: the `nop`s would be run each round)
            let into = i > 0 && heads[f.order[i - 1]] && f.blocks[f.order[i - 1]].term.targets().contains(&b);
            // (a loop that fits in 64 bytes, the line the processor caches instructions by, starts
            // where all of it does: one that crosses into the next line runs slower, by a fifth
            // in Sorts' bubble sort; so even one gone on into from a loop around it, whose rounds
            // then run the `nop`s once each. NASM raises the section's alignment to match; the
            // others' sections are aligned by 16)
            // (nothing inside a loop made to start a line, whose blocks then follow without gaps)
            let inside = aligned_to.is_some_and(|end| i <= end);
            let whole = heads[b] && !inside && !into && self.cg.d.syntax == crate::backend::dialect::Syntax::Nasm && {
                let mut end = loop_end[i];
                let mut p = i;
                while p <= end {
                    end = end.max(loop_end[p]);
                    p += 1;
                }
                // (about 4 bytes an instruction, none for a copy to the register it's in, nor an
                // index's range known; and 5 for a block's test and jump, 7 where it then jumps
                // again, 2 for a jump, none for a block that goes on into the next)
                let made = |ins: &Ins| !matches!(ins, Ins::Mov { dst, src: Op::R(from) } if self.reg[*dst] == self.reg[*from]) && !matches!(ins, Ins::Range { checked: false, .. });
                let jumps = |p: usize| {
                    let next = f.order[p + 1..].iter().copied().find(|n| reached[*n]);
                    match &f.blocks[f.order[p]].term {
                        Term::Jmp(to) if Some(*to) == next => 0,
                        Term::Jmp(_) => 2,
                        Term::Br { yes, no, .. } if next.is_some_and(|n| n == *yes || n == *no) => 5,
                        _ => 7,
                    }
                };
                let bytes: usize = (i..=end.min(f.order.len() - 1)).map(|p| 4 * f.blocks[f.order[p]].ins.iter().filter(|ins| made(ins)).count() + jumps(p)).sum();
                (bytes <= 64).then(|| aligned_to = Some(end)).is_some()
            };
            if whole {
                self.emit("align 64");
            } else if heads[b] && !into && !inside {
                self.emit("align 16");
            }
            if let Some(label) = &labels[b] {
                self.cg.place_label(label);
            }
            // (a call the function returns from is a jump, and the block ends there)
            let tail = tails[b];
            self.xmm0_zero = false;
            let mut done = false;
            for (k, ins) in block.ins.iter().enumerate() {
                if std::mem::take(&mut done) {
                    continue;
                }
                // (a double's high word shifted right, and then added to: one shift for both. The add's 32 bits
                // leave nothing of the sign above them)
                if let (Ins::FBits { dst: high, src, high: true }, Some(Ins::Shift { left: false, wide: false, dst, a, count: Op::I(by) }), Some(Ins::Bin { op: BinOp::Add | BinOp::Sub, wide: false, dst: sum, a: of, b: Op::I(_) })) =
                    (ins, block.ins.get(k + 1), block.ins.get(k + 2))
                    && a == high
                    && of == dst
                    && (0..32).contains(by)
                    && [*dst, *sum].iter().all(|v| self.reg[*v] == self.reg[*high])
                {
                    let d = self.r(*high, 8);
                    self.emit(&format!("movq {d}, {}", self.r(*src, 8)));
                    self.emit(&format!("sar {d}, {}", 32 + by));
                    done = true;
                    continue;
                }
                self.in_tail = tail && k + 1 == block.ins.len();
                self.ins(ins);
                self.in_tail = false;
            }
            if tail {
                continue;
            }
            // (the same two floats the block before compared as it ended, and only it goes here: the flags
            // still say how)
            let compared = std::mem::take(&mut self.compared);
            let go = |emit: &mut Self, to: B| {
                if Some(to) == next {
                    return;
                }
                if emit.returns_at(to) {
                    emit.emit("ret");
                } else if let Term::Ret(v) = emit.f.blocks[to].term
                    && !emit.f.small
                    && emit.f.blocks[to].ins.is_empty()
                    && emit.saved.len() + emit.saved_xmm.len() <= 3
                {
                    // (for the faster code, a short way out is made again, not jumped to)
                    emit.leave(v);
                } else {
                    emit.emit(&format!("jmp {}", labels[to].as_ref().expect("a block jumped to has a label")));
                }
            };
            match &block.term {
                Term::Open | Term::Never => {}
                Term::Jmp(to) => go(self, *to),
                Term::Br { cc, wide, cmp, yes, no } => {
                    // (`dec r` / `test r, r` / `jne`: `inc`, `dec`, `add` and `sub` leave the flags
                    // saying whether `r` is 0, as `test` would)
                    let flagged = matches!(cc, Cc::E | Cc::Ne)
                        && matches!((cmp, block.ins.last()), (Cmp::Regs(x, Op::I(0)), Some(Ins::Bin { op: BinOp::Add | BinOp::Sub, wide: w, dst, a, b: Op::I(c) }))
                            if self.reg[*x] == self.reg[*dst] && self.reg[*dst] == self.reg[*a] && *c != 0 && w == wide);
                    let floats = if let Cmp::Float(a, b) = cmp { Some((self.reg[*a], self.reg[*b])) } else { None };
                    let flagged = flagged || (floats.is_some() && floats == compared && block.ins.is_empty() && labels[b].is_none());
                    if !flagged {
                        self.compare(*wide, cmp);
                    }
                    self.compared = floats;
                    if Some(*yes) == next {
                        self.emit(&format!("j{} {}", cc.negated().letters(), labels[*no].as_ref().expect("a block jumped to has a label")));
                    } else {
                        self.emit(&format!("j{} {}", cc.letters(), labels[*yes].as_ref().expect("a block jumped to has a label")));
                        go(self, *no);
                    }
                }
                Term::Ret(v) => self.leave(*v),
            }
        }
    }
}

/// A step of a loop's usual way round (see `usual_way`).
#[derive(Clone)]
enum Step {
    Do(Ins),
    /// The usual way goes on unless the comparison holds (`leaves`), or unless it doesn't. Where it
    /// left for a call of the math library and came back, that's before step `back`; else it left the
    /// loop.
    Unless { cc: Cc, wide: bool, cmp: Cmp, leaves: bool, back: Option<usize> },
}

/// A loop's usual way round, from its first block back to it, where it calls nothing: a math function's first
/// stage is in the loop, and what's behind it, seldom needed, is on a way aside.
struct Usual {
    steps: Vec<Step>,
    /// the loop's blocks, and those outside that go to its first
    body: HashSet<B>,
    outside: Vec<B>,
    /// the last block
    last: B,
}

/// The usual way round the loop whose first block is `head`, if there's one of steps two rounds of
/// which can be mixed: they only work values out, or read memory that nothing on the way writes.
fn usual_way(f: &Func, head: B) -> Option<Usual> {
    let mut preds: HashMap<B, Vec<B>> = HashMap::default();
    for &b in &f.order {
        for to in f.blocks[b].term.targets() {
            preds.entry(to).or_default().push(b);
        }
    }
    // (as `hoist` finds a loop)
    let mut around = HashSet::from_iter([head]);
    let mut todo = vec![f.order[0]];
    while let Some(b) = todo.pop() {
        if around.insert(b) {
            todo.extend(f.blocks[b].term.targets());
        }
    }
    let mut body = HashSet::from_iter([head]);
    let mut todo: Vec<B> = preds.get(&head)?.iter().copied().filter(|p| !around.contains(p)).collect();
    while let Some(b) = todo.pop() {
        if body.insert(b) {
            todo.extend(preds.get(&b).into_iter().flatten().copied());
        }
    }
    let outside: Vec<B> = preds[&head].iter().copied().filter(|p| around.contains(p) && *p != head && !body.contains(p)).collect();
    if outside.is_empty() || head == f.order[0] {
        return None;
    }
    let math = |symbol: &str| symbol.find("__sf_").is_some_and(|at| crate::frontend::runtime::math(&symbol[at..]));
    // where a block that only calls the math library goes back to
    let aside = |b: B| match &f.blocks[b].term {
        Term::Jmp(to) if b != head && body.contains(to) => {
            let mut called = false;
            let fine = f.blocks[b].ins.iter().all(|ins| match ins {
                Ins::Call { symbol, .. } => {
                    called = true;
                    math(symbol)
                }
                other => other.pure() || matches!(other, Ins::FLoad { .. } | Ins::Load { .. }),
            });
            (fine && called).then_some(*to)
        }
        _ => None,
    };
    let mut steps = Vec::new();
    let mut starts: HashMap<B, usize> = HashMap::default();
    let mut left: Vec<(usize, B)> = Vec::new();
    let mut b = head;
    loop {
        if starts.insert(b, steps.len()).is_some() || steps.len() > 300 {
            return None;
        }
        for ins in &f.blocks[b].ins {
            let fine = match ins {
                Ins::Cmov { .. } | Ins::DivBy { .. } => false,
                Ins::FLoad { .. } | Ins::Load { .. } => true,
                other => other.pure(),
            };
            if !fine {
                return None;
            }
            steps.push(Step::Do(ins.clone()));
        }
        match &f.blocks[b].term {
            Term::Jmp(to) if *to == head => break,
            Term::Jmp(to) if body.contains(to) => b = *to,
            Term::Br { cc, wide, cmp, yes, no } => {
                if !matches!(cmp, Cmp::Regs(..) | Cmp::Bit(..) | Cmp::Test(..) | Cmp::Byte(..) | Cmp::Float(..)) {
                    return None;
                }
                let (leaves, on, back) = match (body.contains(yes), body.contains(no)) {
                    (false, true) => (true, *no, None),
                    (true, false) => (false, *yes, None),
                    (true, true) => match (aside(*yes), aside(*no)) {
                        (Some(back), None) => (true, *no, Some(back)),
                        (None, Some(back)) => (false, *yes, Some(back)),
                        _ => return None,
                    },
                    _ => return None,
                };
                if let Some(back) = back {
                    left.push((steps.len(), back));
                }
                steps.push(Step::Unless { cc: *cc, wide: *wide, cmp: cmp.clone(), leaves, back: None });
                if on == head {
                    if back.is_some() {
                        return None;
                    }
                    break;
                }
                b = on;
            }
            _ => return None,
        }
    }
    if left.is_empty() {
        return None;
    }
    for (at, to) in left {
        let start = *starts.get(&to).filter(|start| **start > at)?;
        if let Step::Unless { back, .. } = &mut steps[at] {
            *back = Some(start);
        }
    }
    Some(Usual { steps, body, outside, last: b })
}

/// Two rounds of a loop at once: each operation on floats is done for both by one instruction on two
/// doubles, where the second round's doesn't wait for the first's (a sum still adds one after the other, in
/// order). For loops that call the math library: its first stages take the time, and what they give is
/// the nearest double however it's worked out. A round that must go aside (the first stage couldn't
/// tell, or the loop ends) is left to the loop as it was, which starts it again: nothing a pair of rounds
/// works out is kept until both are done.
///
/// The blocks of the loops it did so are given: what's left of them as they were.
fn two_rounds(f: &mut Func, without: &HashSet<B>) -> HashSet<B> {
    let mut paired = HashSet::default();
    if f.small {
        return paired;
    }
    for head in f.heads.clone().into_iter().rev() {
        if f.order.contains(&head)
            && !without.contains(&head)
            && let Some(usual) = usual_way(f, head)
        {
            f.pairing = head;
            let body = usual.body.clone();
            pair_rounds(f, head, usual);
            // (the loop's first block is another then)
            if !f.heads.contains(&head) {
                paired.extend(body);
            }
        }
    }
    paired
}

/// Where the exponent of a double (`Ins::FExponent`) is multiplied by two numbers and a double of a table's
/// row added to each, the two side by side in memory (the logarithms' ln 2 in two parts, and their rows'),
/// both at once. (Only the first stages of math.sf have such exponents, and their rows start where 16
/// bytes do.)
fn exponents(f: &mut Func) {
    let (_, writes) = counts(f);
    let mut any = false;
    // (the rows' doubles, read by themselves)
    let mut rows = Vec::new();
    for b in f.order.clone() {
        let ins = &f.blocks[b].ins;
        if !ins.iter().any(|i| matches!(i, Ins::FExponent { .. })) {
            continue;
        }
        let mut made: HashMap<V, usize> = HashMap::default();
        for (at, i) in ins.iter().enumerate() {
            made.extend(i.defs().into_iter().filter(|d| writes[*d] == 1).map(|d| (d, at)));
        }
        let of = |v: V| made.get(&v).map(|at| &ins[*at]);
        let number = |v: V| match of(v) {
            Some(Ins::FConst { bits, .. }) => Some(*bits),
            _ => None,
        };
        // each `k c + row`: where, k, c, and the row's address
        let sums: Vec<(usize, V, V, u64, Addr)> = ins
            .iter()
            .enumerate()
            .filter_map(|(at, i)| {
                let (dst, product, row) = match i {
                    Ins::FBin { op: FOp::Add, dst, a, b, single: false } => match of(*a) {
                        Some(Ins::FBin { op: FOp::Mul, a: k, b: c, single: false, .. }) => (*dst, (*k, *c), *b),
                        _ => return None,
                    },
                    Ins::FMulSub { op: "madd", dst, a, b, c } => (*dst, (*a, *b), *c),
                    _ => return None,
                };
                let (k, c) = if matches!(of(product.0), Some(Ins::FExponent { .. })) { product } else { (product.1, product.0) };
                match (of(k), number(c), of(row)) {
                    (Some(Ins::FExponent { .. }), Some(c), Some(Ins::FLoad { addr, single: false, .. })) if writes[dst] == 1 => Some((at, dst, k, c, addr.clone())),
                    _ => None,
                }
            })
            .collect();
        let pair = sums.iter().find_map(|one| {
            let next = Addr { disp: one.4.disp + 8, ..one.4.clone() };
            sums.iter().find(|two| two.2 == one.2 && two.4 == next).map(|two| (one.clone(), two.clone()))
        });
        let Some((one, two)) = pair else { continue };
        let Some(Ins::FExponent { a, .. }) = of(one.2) else { continue };
        let first = one.0.min(two.0);
        // (the row's address is there before the first of the two)
        let mut needs = Vec::new();
        one.4.uses(&mut needs);
        if one.4.disp % 16 != 0 || needs.iter().any(|v| writes[*v] != 1 || made.get(v).is_some_and(|at| *at > first)) {
            continue;
        }
        let a = *a;
        rows.extend(ins.iter().filter_map(|i| match i {
            Ins::FLoad { dst, addr, single: false } if *addr == one.4 || *addr == two.4 => Some(*dst),
            _ => None,
        }));
        let both = f.fresh_float(true);
        let ins = &mut f.blocks[b].ins;
        ins.remove(one.0.max(two.0));
        ins.splice(first..=first, [Ins::ExponentRow { dst: both, a, by: [one.3, two.3], at: one.4 }, Ins::PairSecond { dst: two.1, a: both }, Ins::FMov { dst: one.1, src: both }]);
        any = true;
    }
    // (what made each by itself)
    if any {
        let (reads, _) = counts(f);
        for b in f.order.clone() {
            f.blocks[b].ins.retain(|i| !matches!(i, Ins::FLoad { dst, .. } if rows.contains(dst) && reads[*dst] == 0));
        }
    }
    while any {
        let live = faint(f);
        any = remove_dead(f, &live);
    }
}

/// Doubles that beside what the function works out are only given to the function it ends with where that
/// couldn't tell (math's first stages, whose argument the second takes) wait for it in a general register,
/// not in one of Windows' six vector registers a function may change. Returns whether there were any.
/// (Not for a function that's called as often: they'd be there later.)
fn parked(f: &mut Func, quick: impl Fn(&str) -> bool) -> bool {
    let (reads, writes) = counts(f);
    let first = f.order[0];
    let last_call = |f: &Func, b: B| {
        let block = &f.blocks[b];
        let ends = match block.term {
            Term::Ret(_) => true,
            Term::Jmp(to) => f.blocks[to].ins.is_empty() && matches!(f.blocks[to].term, Term::Ret(_)),
            _ => false,
        };
        b != first && ends && matches!(block.ins.last(), Some(Ins::Call { symbol, .. }) if !quick(symbol))
    };
    let ways: Vec<B> = f.order.iter().copied().filter(|b| last_call(f, *b)).collect();
    let given = |f: &Func, v: V| -> u32 { ways.iter().map(|b| f.blocks[*b].ins.last().map_or(0, |call| call.uses().iter().filter(|u| **u == v).count() as u32)).sum() };
    let mut any = false;
    let mut at = 0;
    while at < f.blocks[first].ins.len() {
        at += 1;
        for v in f.blocks[first].ins[at - 1].defs() {
            if v >= writes.len() || !f.float[v] || f.pairs.contains_key(&v) || writes[v] != 1 {
                continue;
            }
            let calls = given(f, v);
            let elsewhere = ways.iter().any(|b| {
                let ins = &f.blocks[*b].ins;
                ins[..ins.len() - 1].iter().any(|i| i.uses().contains(&v)) || f.blocks[*b].term.uses().contains(&v)
            });
            if calls == 0 || calls == reads[v] || elsewhere {
                continue;
            }
            let raw = f.fresh(true, false);
            f.blocks[first].ins.insert(at, Ins::FRaw { dst: raw, src: v });
            at += 1;
            for b in &ways {
                let end = f.blocks[*b].ins.len() - 1;
                if f.blocks[*b].ins[end].uses().contains(&v) {
                    let back = f.fresh_float(false);
                    for u in f.blocks[*b].ins[end].uses_mut() {
                        if *u == v {
                            *u = back;
                        }
                    }
                    f.blocks[*b].ins.insert(end, Ins::FOfRaw { dst: back, src: raw });
                }
            }
            any = true;
        }
    }
    any
}

/// A first stage's last step, `up = h + (l + e); if h + (l - e) >= up { return up; }`, where it isn't worked out
/// for two rounds at once: `h + l`, one addition sooner for what waits for the result. It lies between the two
/// sums, which are the same double, so it is that double.
fn sooner_sums(f: &mut Func, paired: &HashSet<B>) {
    let (_, writes) = counts(f);
    let mut made: HashMap<V, Ins> = HashMap::default();
    let mut from: HashMap<B, u32> = HashMap::default();
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            made.extend(ins.defs().into_iter().filter(|d| writes[*d] == 1).map(|d| (d, ins.clone())));
        }
        f.blocks[b].term.targets().into_iter().for_each(|to| *from.entry(to).or_default() += 1);
    }
    let sum = |v: V, minus: bool| match made.get(&v) {
        Some(Ins::FBin { op: FOp::Add, a, b, single: false, .. }) if !minus => Some((*a, *b)),
        Some(Ins::FBin { op: FOp::Sub, a, b, single: false, .. }) if minus => Some((*a, *b)),
        _ => None,
    };
    for b in f.order.clone().into_iter().filter(|b| !paired.contains(b)) {
        let Term::Br { cc: Cc::Ae, cmp: Cmp::Float(low, up), yes, .. } = f.blocks[b].term else { continue };
        let (Some((h, more)), Some((h2, less))) = (sum(up, false), sum(low, false)) else { continue };
        let (Some((l, e)), Some((l2, e2))) = (sum(more, false), sum(less, true)) else { continue };
        if h != h2 || l != l2 || e != e2 || from.get(&yes) != Some(&1) || writes[h] != 1 || writes[l] != 1 {
            continue;
        }
        let Some(at) = f.blocks[yes].ins.iter().position(|ins| ins.uses().contains(&up)) else { continue };
        let sooner = f.fresh_float(false);
        for v in f.blocks[yes].ins[at..].iter_mut().flat_map(Ins::uses_mut) {
            if *v == up {
                *v = sooner;
            }
        }
        for v in f.blocks[yes].term.uses_mut() {
            if *v == up {
                *v = sooner;
            }
        }
        f.blocks[yes].ins.insert(at, Ins::FBin { op: FOp::Add, dst: sooner, a: h, b: l, single: false });
    }
}

/// An exponential's last step (`__sf_rounded`, (T + q T) 2^m) in floats where it isn't worked out for two
/// rounds at once: P + q P, with P = T 2^m ready long before q is, so what waits for the result has it after a
/// multiplication and an addition. In whole numbers it takes fewer instructions but comes later: z after those
/// two, then its bits to a general register, three steps and back. The test of z's bits stays, and nothing
/// waits for it. The double is the same: the test said that the sum rounds to it however it's worked out.
fn soon_rounded(f: &mut Func, paired: &HashSet<B>, fused: bool) {
    if f.small {
        return;
    }
    let (_, writes) = counts(f);
    let mut made: HashMap<V, (B, usize)> = HashMap::default();
    for &b in &f.order {
        for (at, ins) in f.blocks[b].ins.iter().enumerate() {
            made.extend(ins.defs().into_iter().filter(|d| writes[*d] == 1).map(|d| (d, (b, at))));
        }
    }
    let ins_of = |f: &Func, v: V| made.get(&v).map(|(b, at)| f.blocks[*b].ins[*at].clone());
    for b in f.order.clone().into_iter().filter(|b| !paired.contains(b)) {
        let mut at = 0;
        while at < f.blocks[b].ins.len() {
            at += 1;
            // `dst` = (kk << 43) + the row's third number + (z >> 8), z = q T + a number
            let Ins::FOfRaw { dst, src } = f.blocks[b].ins[at - 1] else { continue };
            let Some(Ins::Bin { op: BinOp::Add, a: sum, b: Op::R(last), .. }) = ins_of(f, src) else { continue };
            let Some(Ins::AddWide { a: last, .. }) = ins_of(f, last) else { continue };
            let Some(Ins::Shift { left: false, a: raw, count: Op::I(9), .. }) = ins_of(f, last) else { continue };
            let Some(Ins::Bin { op: BinOp::Add, a: up, b: Op::R(rest), .. }) = ins_of(f, sum) else { continue };
            let Some(Ins::Shift { left: true, a: kk, count: Op::I(42), .. }) = ins_of(f, up) else { continue };
            let Some(Ins::Load { addr: Addr { base: Base::Reg(row), index: None, disp: 16384, .. }, size: 8, .. }) = ins_of(f, rest) else { continue };
            let Some(Ins::FRaw { src: z, .. }) = ins_of(f, raw) else { continue };
            let (l, off) = match ins_of(f, z) {
                Some(Ins::FBin { op: FOp::Add, a, b, single: false, .. }) => (a, b),
                _ => continue,
            };
            let Some(Ins::FBin { op: FOp::Mul, a: x, b: y, single: false, .. }) = ins_of(f, l) else { continue };
            let first = |v: V| matches!(ins_of(f, v), Some(Ins::FLoad { addr: Addr { base: Base::Reg(from), index: None, disp: 0, .. }, single: false, .. }) if from == row);
            let (q, t) = if first(y) {
                (x, y)
            } else if first(x) {
                (y, x)
            } else {
                continue;
            };
            let (m, up, bits, raw) = (f.fresh(true, false), f.fresh(true, false), f.fresh(true, false), f.fresh(true, false));
            let (power, part) = (f.fresh_float(false), f.fresh_float(false));
            // (kk's steps and `STEPS_OFF` are there from the test of its range: with that taken off, the row's
            // third number is T's bits less what the steps' own low ones add)
            let steps = made.iter().find_map(|(v, (b, at))| match &f.blocks[*b].ins[*at] {
                Ins::AddWide { a, number, .. } if *a == kk && number.wrapping_add(6755399441055744.0f64.to_bits()) == STEPS_OFF as u64 => Some(*v),
                _ => None,
            });
            let mut new = match steps {
                Some(steps) => vec![
                    Ins::Shift { left: true, wide: true, dst: up, a: steps, count: Op::I(42) },
                    Ins::Load { dst: bits, addr: Addr::at(Base::Reg(row), 16384), size: 8, signed: false },
                ],
                None => vec![
                    Ins::Shift { left: false, wide: true, dst: m, a: kk, count: Op::I(10) },
                    Ins::Shift { left: true, wide: true, dst: up, a: m, count: Op::I(52) },
                    Ins::Load { dst: bits, addr: Addr::at(Base::Reg(row), 0), size: 8, signed: false },
                ],
            };
            new.push(Ins::Bin { op: BinOp::Add, wide: true, dst: raw, a: up, b: Op::R(bits) });
            new.push(Ins::FOfRaw { dst: power, src: raw });
            if fused {
                new.push(Ins::FMulSub { op: "madd", dst, a: q, b: power, c: power });
                // (and z, for the test alone)
                let (zb, zat) = made[&z];
                f.blocks[zb].ins[zat] = Ins::FMulSub { op: "madd", dst: z, a: q, b: t, c: off };
            } else {
                new.push(Ins::FBin { op: FOp::Mul, dst: part, a: q, b: power, single: false });
                new.push(Ins::FBin { op: FOp::Add, dst, a: part, b: power, single: false });
            }
            f.blocks[b].ins.splice(at - 1..at, new);
            // (a read whose value nothing needs isn't dropped by itself; the places in `made` don't hold after this)
            if counts(f).0[rest] == 1 {
                let sum_block = made[&sum].0;
                let gone = |ins: &Ins| ins.defs().iter().any(|d| *d == rest || *d == sum || *d == src);
                f.blocks[made[&rest].0].ins.retain(|ins| !gone(ins));
                f.blocks[sum_block].ins.retain(|ins| !gone(ins));
                f.blocks[b].ins.retain(|ins| !gone(ins));
            }
            // (the row's index before that sum, not waiting for it: kk's bits aren't needed after it)
            if let Some(steps) = steps {
                let low: Vec<V> = f.order.iter().flat_map(|b| &f.blocks[*b].ins).filter_map(|i| match i {
                    Ins::Mov { dst, src: Op::R(from) } if *from == kk && writes[*dst] == 1 => Some(*dst),
                    _ => None,
                }).collect();
                for low in low {
                    let masks = |i: &Ins| matches!(i, Ins::Bin { op: BinOp::And, wide: false, a, b: Op::I(1023), .. } if *a == low);
                    let masked = f.order.iter().flat_map(|b| &f.blocks[*b].ins).filter(|i| masks(i)).count() as u32;
                    if masked == counts(f).0[low] {
                        for b in f.order.clone() {
                            f.blocks[b].ins.retain(|i| !matches!(i, Ins::Mov { dst, .. } if *dst == low));
                        }
                        for b in f.order.clone() {
                            if let Some(at) = f.blocks[b].ins.iter().position(|i| i.defs().contains(&steps)) {
                                f.blocks[b].ins.insert(at, Ins::Mov { dst: low, src: Op::R(kk) });
                            }
                        }
                    }
                }
            }
            loop {
                let live = faint(f);
                if !remove_dead(f, &live) {
                    break;
                }
            }
            return soon_rounded(f, paired, fused);
        }
    }
}

/// The two rounds' steps, renamed: each register is written once.
struct Rounds {
    /// the step (its place in the round, and which round) that gives each register its value
    made: HashMap<V, (usize, usize)>,
    /// the registers that hold a number
    numbers: HashMap<V, u64>,
    /// the register of each step done for both rounds at once
    done: HashMap<usize, V>,
    /// the second double of a pair, on its own, and two on their own as a pair
    seconds: HashMap<V, V>,
    both: HashMap<(V, V), V>,
    /// what's worked out once, before the loop
    before: Vec<Ins>,
    /// the code being written, by block
    ins: Vec<Ins>,
}

impl Rounds {
    /// Register `v` as one double (or int).
    fn one(&mut self, f: &mut Func, v: V) -> V {
        let Some((step, round)) = self.made.get(&v) else { return v };
        let Some(pair) = self.done.get(step).copied() else { return v };
        if *round == 0 {
            return pair;
        }
        *self.seconds.entry(pair).or_insert_with(|| {
            let dst = f.fresh_float(false);
            self.ins.push(Ins::PairSecond { dst, a: pair });
            dst
        })
    }

    /// The pair of `a` in the first round and `b` in the second.
    fn pair(&mut self, f: &mut Func, a: V, b: V) -> V {
        if let (Some((s, 0)), Some((t, 1))) = (self.made.get(&a), self.made.get(&b))
            && s == t
            && let Some(pair) = self.done.get(s)
        {
            return *pair;
        }
        if let Some(pair) = self.both.get(&(a, b)) {
            return *pair;
        }
        let dst = f.fresh_pair();
        if let (Some(x), Some(y)) = (self.numbers.get(&a), self.numbers.get(&b))
            && x == y
        {
            self.ins.push(Ins::PairConst { dst, bits: *x });
        } else if a == b && !self.made.contains_key(&a) {
            self.before.push(Ins::PairOf { dst, first: a, second: a });
        } else {
            let (first, second) = (self.one(f, a), self.one(f, b));
            self.ins.push(Ins::PairOf { dst, first, second });
        }
        self.both.insert((a, b), dst);
        dst
    }

    fn two(&mut self, f: &mut Func, a: V, b: V) -> Two {
        match (self.numbers.get(&a), self.numbers.get(&b)) {
            (Some(x), Some(y)) if x == y => Two::Bits(*x),
            _ => Two::Reg(self.pair(f, a, b)),
        }
    }
}

/// Whether the index in register `v` is one of a table's whatever the round's numbers are: bits of a
/// number, masked (by `by` at most), and what's worked out from only that.
fn masked(steps: &[Step], v: V, depth: usize) -> bool {
    let mut found = false;
    for step in steps {
        let Step::Do(ins) = step else { continue };
        if !ins.defs().contains(&v) {
            continue;
        }
        let from = match ins {
            Ins::Bin { op: BinOp::And, b: Op::I(0..=4095), .. } => {
                found = true;
                continue;
            }
            Ins::Shift { left: true, a, count: Op::I(0..=4), .. } | Ins::Bin { op: BinOp::Mul, a, b: Op::I(1..=8), .. } | Ins::Ext { src: a, .. } | Ins::Mov { src: Op::R(a), .. } | Ins::Range { checked: false, src: a, .. } => *a,
            Ins::Lea { addr: Addr { base: Base::Reg(a), index: Some((i, _)), disp: 0 }, .. } if a == i => *a,
            _ => return false,
        };
        if depth == 0 || !masked(steps, from, depth - 1) {
            return false;
        }
        found = true;
    }
    found
}

fn pair_rounds(f: &mut Func, head: B, usual: Usual) {
    let steps = &usual.steps;
    let n = steps.len();
    let (_, writes) = counts(f);
    // the numbers, and the registers that hold one of the math library's tables' address
    let mut numbers = HashMap::default();
    let mut tables: HashSet<V> = HashSet::default();
    let table = |symbol: &str| symbol.contains("__sf_g___sf_");
    for &b in &f.order {
        for ins in &f.blocks[b].ins {
            match ins {
                Ins::FConst { dst, bits } if writes[*dst] == 1 => {
                    numbers.insert(*dst, *bits);
                }
                Ins::Lea { dst, addr: Addr { base: Base::Symbol(symbol), index: None, disp: 0 } } if writes[*dst] == 1 && table(symbol) => {
                    tables.insert(*dst);
                }
                _ => {}
            }
        }
    }
    // whether step `at` reads a table of the math library, wherever its index comes from
    let in_table = |addr: &Addr| {
        let from_table = |addr: &Addr| match &addr.base {
            Base::Symbol(symbol) => table(symbol),
            Base::Reg(v) => tables.contains(v),
            _ => false,
        } && addr.index.is_none_or(|(i, _)| masked(steps, i, 6));
        if from_table(addr) {
            return true;
        }
        // (a row's address)
        let Addr { base: Base::Reg(row), index: None, .. } = addr else { return false };
        let mut rows = steps.iter().filter_map(|step| match step {
            Step::Do(ins) if ins.defs().contains(row) => Some(ins),
            _ => None,
        });
        match (rows.next(), rows.next()) {
            (Some(Ins::Lea { addr, .. }), None) => from_table(addr),
            _ => false,
        }
    };
    let free: Vec<bool> = steps.iter().map(|step| !matches!(step, Step::Do(Ins::Load { addr, .. } | Ins::FLoad { addr, .. }) if !in_table(addr))).collect();

    // the two rounds' steps, each register written once
    let mut names: HashMap<V, V> = HashMap::default();
    let mut rounds = Rounds { made: HashMap::default(), numbers, done: HashMap::default(), seconds: HashMap::default(), both: HashMap::default(), before: Vec::new(), ins: Vec::new() };
    let mut all: Vec<Option<Step>> = Vec::with_capacity(2 * n);
    let mut originals: Vec<V> = Vec::new();
    for round in 0..2 {
        for (at, step) in steps.iter().enumerate() {
            let mut step = step.clone();
            match &mut step {
                Step::Unless { cmp, .. } => {
                    let mut uses = Vec::new();
                    cmp.uses_mut(&mut uses);
                    uses.into_iter().for_each(|u| *u = names.get(u).copied().unwrap_or(*u));
                }
                Step::Do(ins) => {
                    ins.uses_mut().into_iter().for_each(|u| *u = names.get(u).copied().unwrap_or(*u));
                    if round == 0 {
                        originals.extend(ins.defs());
                    }
                    if let Ins::FMov { dst, src } = ins {
                        names.insert(*dst, *src);
                        all.push(None);
                        continue;
                    }
                    for d in ins.defs_mut() {
                        let new = f.fresh(f.wide[*d], false);
                        f.float[new] = f.float[*d];
                        if f.low.contains(d) {
                            f.low.insert(new);
                        }
                        names.insert(*d, new);
                        rounds.made.insert(new, (at, round));
                        *d = new;
                    }
                    if let Ins::FConst { dst, bits } = ins {
                        rounds.numbers.insert(*dst, *bits);
                    }
                }
            }
            all.push(Some(step));
        }
    }
    originals.sort_unstable();
    originals.dedup();

    // what each step waits for: the ones that make what it reads, and for a read of the program's own
    // memory, the tests it's behind (a table's row is there whatever the test says)
    let node = |(at, round): (usize, usize)| round * n + at;
    let mut waits: Vec<Vec<usize>> = Vec::with_capacity(2 * n);
    for (i, step) in all.iter().enumerate() {
        let (round, at) = (i / n, i % n);
        let mut uses = Vec::new();
        match step {
            Some(Step::Do(ins)) => uses = ins.uses(),
            Some(Step::Unless { cmp, .. }) => cmp.uses(&mut uses),
            None => {}
        }
        let mut list: Vec<usize> = uses.iter().filter_map(|u| rounds.made.get(u)).map(|m| node(*m)).collect();
        if step.is_some() && !free[at] {
            for (j, test) in all.iter().enumerate().take(i) {
                if let Some(Step::Unless { back, .. }) = test
                    && match back {
                        None => true,
                        Some(back) => j / n == round && *back > at,
                    }
                {
                    list.push(j);
                }
            }
        }
        waits.push(list);
    }
    // the steps done for both at once: those of floats whose second doesn't wait for the first
    let words = (2 * n).div_ceil(64);
    let mut behind: Vec<Bits> = Vec::with_capacity(2 * n);
    for list in &waits {
        let mut bits = vec![0u64; words];
        for &w in list {
            put(&mut bits, w);
            bits.iter_mut().zip(&behind[w]).for_each(|(b, more)| *b |= more);
        }
        behind.push(bits);
    }
    let mut together: Vec<bool> = (0..n)
        .map(|at| {
            !has(&behind[n + at], at)
                && match &steps[at] {
                    Step::Do(ins) => matches!(
                        ins,
                        Ins::FBin { single: false, .. } | Ins::FBinMem { single: false, b: FMem::Bits(_), .. } | Ins::FNeg { .. } | Ins::FAbs { .. } | Ins::FHead { .. } | Ins::FSteps { .. } | Ins::FPower { .. } | Ins::FSqrt { .. } | Ins::FMantissa { .. } | Ins::FMulSub { .. }
                    ) || matches!(ins, Ins::FLoad { single: false, .. }) && free[at],
                    Step::Unless { .. } => false,
                }
        })
        .collect();
    // (not one that takes no pair and gives none to another)
    loop {
        let mut near = vec![false; n];
        for (i, list) in waits.iter().enumerate() {
            for &w in list {
                if together[i % n] && together[w % n] {
                    near[i % n] = true;
                    near[w % n] = true;
                }
            }
        }
        let next: Vec<bool> = together.iter().zip(&near).map(|(t, near)| *t && *near).collect();
        if next == together {
            break;
        }
        together = next;
    }
    if together.iter().zip(steps).filter(|(t, step)| **t && !matches!(step, Step::Do(Ins::FLoad { .. }))).count() < 8 {
        return;
    }

    // in an order that has each after what it waits for, else as they were
    let live = has_live(f, usual.last);
    let unit = |i: usize| if together[i % n] { i % n } else { i };
    let mut ways: Vec<HashSet<usize>> = vec![HashSet::default(); 2 * n];
    let mut left = vec![0usize; 2 * n];
    for (i, list) in waits.iter().enumerate() {
        for &w in list {
            if unit(w) != unit(i) && ways[unit(w)].insert(unit(i)) {
                left[unit(i)] += 1;
            }
        }
    }
    let end = 2 * n - 1;
    let ends_in_test = matches!(all[end], Some(Step::Unless { .. }));
    let mut ready: std::collections::BTreeSet<(usize, usize)> = (0..2 * n).filter(|i| unit(*i) == *i && left[*i] == 0).map(|i| (i % n, i / n)).collect();
    let mut order = Vec::new();
    while let Some((at, round)) = ready.pop_first() {
        let i = round * n + at;
        order.push(i);
        for &to in &ways[i] {
            left[to] -= 1;
            if left[to] == 0 {
                ready.insert((to % n, to / n));
            }
        }
    }
    if order.len() != (0..2 * n).filter(|i| unit(*i) == *i).count() {
        return;
    }

    // the code
    let weight = f.blocks[head].weight;
    let new_block = |f: &mut Func| {
        f.blocks.push(Block { ins: Vec::new(), term: Term::Open, weight });
        f.blocks.len() - 1
    };
    let first = new_block(f);
    let mut written = vec![first];
    let mut at_block = first;
    for i in order {
        let (at, round) = (i % n, i / n);
        if i == end && ends_in_test {
            continue;
        }
        let Some(step) = all[i].clone() else { continue };
        match step {
            Step::Unless { cc, wide, mut cmp, leaves, .. } => {
                let mut uses = Vec::new();
                cmp.uses_mut(&mut uses);
                for u in uses {
                    *u = rounds.one(f, *u);
                }
                let next = new_block(f);
                written.push(next);
                f.blocks[at_block].ins = std::mem::take(&mut rounds.ins);
                f.blocks[at_block].term = Term::Br { cc, wide, cmp, yes: if leaves { head } else { next }, no: if leaves { next } else { head } };
                at_block = next;
            }
            Step::Do(mut ins) if !together[at] => {
                for u in ins.uses_mut() {
                    *u = rounds.one(f, *u);
                }
                rounds.ins.push(ins);
            }
            Step::Do(ins) => {
                debug_assert_eq!(round, 0);
                let Some(Step::Do(other)) = all[n + at].clone() else { unreachable!("a step done for both is in both") };
                let mask = |op, a: V, b: V, bits, f: &mut Func, rounds: &mut Rounds| {
                    let a = rounds.pair(f, a, b);
                    (op, a, Two::Bits(bits))
                };
                let (op, a, b) = match (ins, other) {
                    (Ins::FBin { op, a, b, .. }, Ins::FBin { a: a2, b: b2, .. }) => {
                        let word = match op {
                            FOp::Add => "addpd",
                            FOp::Sub => "subpd",
                            FOp::Mul => "mulpd",
                            FOp::Div => "divpd",
                            FOp::Bits => "paddq",
                        };
                        // (a number second, where it's read from memory)
                        let turned = matches!(op, FOp::Add | FOp::Mul | FOp::Bits) && matches!(rounds.numbers.get(&a), Some(x) if rounds.numbers.get(&a2) == Some(x));
                        let ((a, a2), (b, b2)) = if turned { ((b, b2), (a, a2)) } else { ((a, a2), (b, b2)) };
                        let x = rounds.pair(f, a, a2);
                        (word, x, rounds.two(f, b, b2))
                    }
                    (Ins::FBinMem { op, a, b: FMem::Bits(bits), .. }, Ins::FBinMem { a: a2, .. }) => {
                        let word = match op {
                            FOp::Add => "addpd",
                            FOp::Sub => "subpd",
                            FOp::Mul => "mulpd",
                            FOp::Div => "divpd",
                            FOp::Bits => "paddq",
                        };
                        mask(word, a, a2, bits, f, &mut rounds)
                    }
                    (Ins::FNeg { a, .. }, Ins::FNeg { a: a2, .. }) => mask("xorpd", a, a2, 1u64 << 63, f, &mut rounds),
                    (Ins::FAbs { a, .. }, Ins::FAbs { a: a2, .. }) => mask("andpd", a, a2, !(1u64 << 63), f, &mut rounds),
                    (Ins::FHead { a, .. }, Ins::FHead { a: a2, .. }) => mask("andpd", a, a2, !0u64 << 32, f, &mut rounds),
                    (Ins::FPower { a, .. }, Ins::FPower { a: a2, .. }) => mask("andpd", a, a2, 0xFFFu64 << 52, f, &mut rounds),
                    (Ins::FSteps { a, .. }, Ins::FSteps { a: a2, .. }) => mask("psllq", a, a2, 42, f, &mut rounds),
                    (Ins::FMantissa { a, bits: last, .. }, Ins::FMantissa { a: a2, .. }) => {
                        let (op, a, b) = mask("andpd", a, a2, (1u64 << last) - 1, f, &mut rounds);
                        let bare = f.fresh_pair();
                        rounds.ins.push(Ins::Pair { op, dst: bare, a, b });
                        ("orpd", bare, Two::Bits(1023u64 << 52))
                    }
                    (Ins::FSqrt { a, .. }, Ins::FSqrt { a: a2, .. }) => {
                        let a = rounds.pair(f, a, a2);
                        let dst = f.fresh_pair();
                        rounds.ins.push(Ins::PairSqrt { dst, a });
                        rounds.done.insert(at, dst);
                        continue;
                    }
                    (Ins::FMulSub { op, a, b, c, .. }, Ins::FMulSub { a: a2, b: b2, c: c2, .. }) => {
                        let turned = rounds.numbers.contains_key(&a);
                        let ((a, a2), (b, b2)) = if turned { ((b, b2), (a, a2)) } else { ((a, a2), (b, b2)) };
                        let x = rounds.pair(f, a, a2);
                        let y = rounds.two(f, b, b2);
                        // (one number at most is read from memory)
                        let z = if matches!(y, Two::Bits(_)) { Two::Reg(rounds.pair(f, c, c2)) } else { rounds.two(f, c, c2) };
                        let dst = f.fresh_pair();
                        rounds.ins.push(Ins::PairMulSub { op, dst, a: x, b: y, c: z });
                        rounds.done.insert(at, dst);
                        continue;
                    }
                    (Ins::FLoad { addr, .. }, Ins::FLoad { addr: second, .. }) => {
                        let dst = f.fresh_pair();
                        rounds.ins.push(Ins::PairLoad { dst, first: addr, second });
                        rounds.done.insert(at, dst);
                        continue;
                    }
                    _ => unreachable!("a step done for both is the same in both"),
                };
                let dst = f.fresh_pair();
                rounds.ins.push(Ins::Pair { op, dst, a, b });
                rounds.done.insert(at, dst);
            }
        }
    }
    // both rounds are done: what they leave is kept (read into new registers first where one of
    // those kept is another's new value)
    let mut kept: Vec<(V, V)> = Vec::new();
    for v in originals.iter().copied().filter(|v| live[*v]) {
        let new = rounds.one(f, names[&v]);
        if new != v {
            kept.push((v, new));
        }
    }
    let last = match all[end].clone() {
        Some(Step::Unless { cc, wide, mut cmp, .. }) => {
            let mut uses = Vec::new();
            cmp.uses_mut(&mut uses);
            for u in uses {
                *u = rounds.one(f, *u);
            }
            Some((cc, wide, cmp))
        }
        _ => None,
    };
    let copy = |f: &Func, dst: V, src: V| if f.float[dst] { Ins::FMov { dst, src } } else { Ins::Mov { dst, src: Op::R(src) } };
    let over: HashSet<V> = kept.iter().map(|(v, _)| *v).collect();
    let tested: Vec<V> = last.iter().flat_map(|(_, _, cmp)| {
        let mut uses = Vec::new();
        cmp.uses(&mut uses);
        uses
    }).collect();
    if tested.iter().any(|v| over.contains(v)) {
        // (what the loop's test reads is written over: not a loop worth more care)
        f.blocks.truncate(first);
        return;
    }
    for (_, new) in &mut kept {
        if over.contains(new) {
            let aside = f.fresh(f.wide[*new], false);
            f.float[aside] = f.float[*new];
            let ins = copy(f, aside, *new);
            rounds.ins.push(ins);
            *new = aside;
        }
    }
    for (v, new) in kept {
        let ins = copy(f, v, new);
        rounds.ins.push(ins);
    }
    f.blocks[at_block].ins = std::mem::take(&mut rounds.ins);
    f.blocks[at_block].term = match (last, &f.blocks[usual.last].term) {
        (Some((cc, wide, cmp)), Term::Br { yes, no, .. }) => {
            let (yes, no) = (*yes, *no);
            Term::Br { cc, wide, cmp, yes: if yes == head { first } else { yes }, no: if no == head { first } else { no } }
        }
        _ => Term::Jmp(first),
    };
    // the loop is entered through the pairs, and goes back to them after a round of its own
    let start = if rounds.before.is_empty() {
        first
    } else {
        f.blocks.push(Block { ins: std::mem::take(&mut rounds.before), term: Term::Jmp(first), weight: (weight / 8).max(1) });
        let before = f.blocks.len() - 1;
        written.insert(0, before);
        before
    };
    let turn = |term: &mut Term, to: B| match term {
        Term::Jmp(b) if *b == head => *b = to,
        Term::Br { yes, no, .. } => {
            for b in [yes, no] {
                if *b == head {
                    *b = to;
                }
            }
        }
        _ => {}
    };
    for &b in &usual.outside {
        turn(&mut f.blocks[b].term, start);
    }
    for &b in &usual.body {
        turn(&mut f.blocks[b].term, first);
        f.blocks[b].weight = (f.blocks[b].weight / 8).max(1);
    }
    let place = f.order.iter().position(|b| *b == head).expect("the loop is in the function");
    f.order.splice(place..place, written);
    for h in &mut f.heads {
        if *h == head {
            *h = first;
        }
    }
}

/// Which registers are read after block `b`.
fn has_live(f: &Func, b: B) -> Vec<bool> {
    let live = liveness(f);
    (0..f.wide.len()).map(|v| has(&live[b], v)).collect()
}

/// The last changes to `f`'s code before its registers are chosen.
fn finish(f: &mut Func) {
    fuse(f);
    bit_tests(f);
    forward_stores(f);
    // (and again: addresses worked out that nothing reads now that places are named directly)
    loop {
        let live = faint(f);
        if !remove_dead(f, &live) {
            break;
        }
    }
    // (a value read back where the round before wrote it: read once, see `carried_loads`)
    if !f.small {
        carried_loads(f);
    }
    write_only(f);
    dead_stores(f);
    known_zero(f);
    narrowed_twice(f);
    merge_stores(f);
    if parity(f) {
        f.clean();
    }
    carries(f);
    or_tests(f);
    chains(f);
    leas(f);
    low_bytes(f);
    latches(f);
    two_way_loops(f);
    tail_copies(f);
    shared_tails(f);
    sink_stores(f);
    same_blocks(f);
    divisions(f);
    float_divisions(f);
}

/// Make function `name`'s code (see the top of this file). It must be `supported`.
pub(super) fn function(cg: &mut CodeGen, name: &str, params: &[(String, Type)], return_type: &Type, body: &[IRNode]) {
    let os = cg.d.target.os;
    let windows = os == Os::Windows;

    let mut f = Lower::new(cg, name, params, return_type, body).finish(body);
    f.clean();
    // (`-O0`: made fast, what's cheap to find left out)
    if cg.opt < Opt::O1 {
        constants(&mut f, &cg.tables);
        f.clean();
        narrowed_twice(&mut f);
        merge_copies(&mut f);
        direct_places(&mut f);
        reuse(&mut f);
        fuse(&mut f);
        bit_tests(&mut f);
        leas(&mut f);
        loop {
            let live = faint(&f);
            if !remove_dead(&mut f, &live) {
                break;
            }
        }
        let reg = allocate(&mut f, os).unwrap_or_else(|_| panic!("internal error: a function made without pairs of doubles has some"));
        return emitted(cg, f, reg, name, windows);
    }
    if fields_not_null(&mut f) {
        f.clean();
    }
    for _ in 0..8 {
        if !(constants(&mut f, &cg.tables) | thread(&mut f) | known_tests(&mut f) | set_branches(&mut f)) {
            break;
        }
        f.clean();
    }
    addresses_not_null(&mut f);
    hoist(&mut f);
    folded_addresses(&mut f);
    // (each value kept in a register through a loop is read before it and written after it: not
    // for the shorter code)
    if !f.small {
        // (a copy of a place's address that nothing reads would keep the place in memory)
        loop {
            let live = faint(&f);
            if !remove_dead(&mut f, &live) {
                break;
            }
        }
        direct_places(&mut f);
        promote(&mut f, &cg.private_globals, &cg.touched_globals, None);
    }
    // (values never read go first: a register cleared and then given a value is written once,
    // and copies of it are seen through)
    loop {
        let live = faint(&f);
        if !remove_dead(&mut f, &live) {
            break;
        }
    }
    // (a branch whose two ways now meet with nothing done on either is gone, and what it
    // compared with it: `if i < n { i = n; }` of a loop that only counted, `i` never read)
    let branches = f.order.iter().filter(|b| matches!(f.blocks[**b].term, Term::Br { .. })).count();
    f.clean();
    if f.order.iter().filter(|b| matches!(f.blocks[**b].term, Term::Br { .. })).count() < branches {
        loop {
            let live = faint(&f);
            if !remove_dead(&mut f, &live) {
                break;
            }
        }
    }
    narrowed_twice(&mut f);
    merge_copies(&mut f);
    if f.small {
        copies_seen_through(&mut f);
    }
    numbers_stored(&mut f);
    direct_places(&mut f);
    checked_again(&mut f);
    reuse(&mut f);
    // (and again, for the faster code: a pointer read from a place that `promote` or
    // `direct_places` found no pointer reaches is the same in every round now, and so are its
    // checks)
    if !f.small {
        hoist(&mut f);
    }
    if sines_and_cosines(&mut f) {
        let name = runtime::shared_symbol("sincos", cg.d.target, cg.cpu);
        if !cg.c_functions.contains(&name) {
            cg.c_functions.push(name);
        }
    }
    // (with each value read once, tests of the same register are seen to be the same)
    known_tests(&mut f);
    byte_tests(&mut f);
    // (`-O1`: a loop is made as it's written, a round at a time)
    let together = cg.opt >= Opt::O2;
    // (four rounds of a loop that waits for a sum multiplied in each)
    if together {
        sums::four_rounds(&mut f);
    }
    // (two rounds of a loop at once, if the registers they need are there)
    let alone = f.clone();
    let mut without: HashSet<B> = HashSet::default();
    let reg = loop {
        let mut paired = Default::default();
        if together {
            abreast::abreast(&mut f, &without);
            paired = two_rounds(&mut f, &without);
            twos::in_twos(&mut f, &without, &paired);
        }
        soon_rounded(&mut f, &paired, cg.cpu >= Cpu::Avx2);
        if !f.small && runtime::math(name) {
            sooner_sums(&mut f, &paired);
        }
        if !f.small && runtime::is_runtime(name) {
            rows_read(&mut f);
        }
        if !f.small {
            exponents(&mut f);
        }
        let before = (windows && !f.small).then(|| f.clone());
        finish(&mut f);
        match allocate(&mut f, os) {
            Ok(reg) => {
                // (fewer registers to give back, where doubles can wait elsewhere for the slower way)
                let kept = |reg: &[u8]| float_preference(os).iter().chain(preference(os)).filter(|r| callee_saved(os) & bit(**r) != 0 && reg.contains(r)).count();
                if let Some(mut other) = before
                    && kept(&reg) > 0
                    && parked(&mut other, |symbol| !runtime::is_runtime(symbol.trim_start_matches(&cg.d.function_symbol(""))) || runtime::small(symbol.trim_start_matches(&cg.d.function_symbol(""))))
                {
                    finish(&mut other);
                    if let Ok(new) = allocate(&mut other, os)
                        && kept(&new) < kept(&reg)
                        && other.slots.len() <= f.slots.len()
                    {
                        f = other;
                        break new;
                    }
                }
                break reg;
            }
            Err(loops) => {
                assert!(loops.iter().any(|b| without.insert(*b)), "internal error: a loop made without pairs of doubles has some");
                f = alone.clone();
            }
        }
    };

    emitted(cg, f, reg, name, windows);
}

/// Write function `name`'s code `f`, its values in registers `reg`.
fn emitted(cg: &mut CodeGen, mut f: Func, reg: Vec<u8>, name: &str, windows: bool) {
    let os = cg.d.target.os;
    // the frame, from rsp up: the room its calls need (the arguments they pass on the stack,
    // above the 32 bytes a Windows callee may use), then what's kept in memory
    // (a function that never returns gives no register back)
    let returns = f.order.iter().any(|b| matches!(f.blocks[*b].term, Term::Ret(_)));
    // (and rdi and rsi where `rep stos` / `rep movsb` use them)
    let fills: u32 = f.order.iter().flat_map(|b| &f.blocks[*b].ins).fold(0, |m, ins| match ins {
        Ins::Fill { from, .. } => m | bit(RDI) | if from.is_some() { bit(RSI) } else { 0 },
        _ => m,
    });
    let saved: Vec<u8> = preference(os).iter().copied().filter(|r| returns && callee_saved(os) & bit(*r) != 0 && (reg.contains(r) || fills & bit(*r) != 0)).collect();
    let tail = name != "main" && escaping_places(&f).is_empty();
    let named = slots_named(&f);
    let bare = !named.contains(&true) && saved.is_empty() && !(returns && float_preference(os).iter().any(|r| callee_saved(os) & bit(*r) != 0 && reg.contains(r)));
    // (a call made a jump needs no room: the caller's is above the return address)
    let stays = |b: &B| {
        let calls = f.blocks[*b].ins.iter().filter(|ins| matches!(ins, Ins::Call { .. })).count();
        calls > usize::from(tail && tail_call(&f, windows, bare, *b))
    };
    let calls = f.calls && f.order.iter().any(stays);
    let mut frame = if calls { f.outgoing + if windows { 32 } else { 0 } } else { 0 };
    // (the places named most for their size first: those nearest rsp take a byte for where they
    // are in each instruction that names them, not four, and an array's elements are reached from
    // where it starts, wherever that is; ties the smallest first; nothing in the frame needs
    // 16-byte alignment)
    // (one nothing names, its values all in registers, has no place)
    let mut slot_at = vec![NO_PLACE; f.slots.len()];
    let mut uses = vec![0i64; f.slots.len()];
    for b in f.order.clone() {
        for ins in &mut f.blocks[b].ins {
            for addr in ins.addrs_mut() {
                if let Base::Slot(s) = addr.base {
                    uses[s] += 1;
                }
            }
        }
    }
    let pairs_kept = !f.pairs.is_empty() && f.slots.iter().zip(&named).any(|(size, named)| *named && *size == PAIR);
    let mut by_size: Vec<usize> = (0..f.slots.len()).filter(|slot| named[*slot]).collect();
    by_size.sort_by(|a, b| (uses[*b] * f.slots[*a]).cmp(&(uses[*a] * f.slots[*b])).then(f.slots[*a].cmp(&f.slots[*b])));
    // (pairs of doubles where a multiple of 16 is, see `Two::At`)
    by_size.sort_by_key(|slot| f.slots[*slot] != PAIR);
    if pairs_kept {
        frame = (frame + 15) / 16 * 16;
    }
    for slot in by_size {
        slot_at[slot] = frame;
        frame += f.slots[slot];
    }
    // (the callee-saved vector registers it uses: 16 bytes each in the frame)
    let mut saved_xmm = Vec::new();
    for r in float_preference(os) {
        if returns && callee_saved(os) & bit(*r) != 0 && reg.contains(r) {
            saved_xmm.push((*r, 0));
        }
    }
    // (the first two in the 32 bytes above the return address that every caller leaves for it, the
    // rest in the frame; each where 16 bytes start, as one that crosses the end of 64 is slow to read back)
    let framed = saved_xmm.len() > 2;
    // (for the shorter code, all below the frame's own places, where those take more than 128 bytes: what's
    // further from rsp takes 3 bytes more to name)
    let low = if calls { f.outgoing + if windows { 32 } else { 0 } } else { 0 };
    let below = f.small && !saved_xmm.is_empty() && frame + 8 * saved.len() as i64 + 16 * saved_xmm.len() as i64 > 128;
    if below {
        let taken = 16 * saved_xmm.len() as i64;
        for at in slot_at.iter_mut().filter(|at| **at != NO_PLACE) {
            *at += taken;
        }
        frame += taken;
    } else if framed {
        frame = (frame + 15) / 16 * 16;
    }
    for (_, at) in saved_xmm.iter_mut().skip(if below { usize::MAX } else { 2 }) {
        *at = frame;
        frame += 16;
    }
    // (rsp is a multiple of 16 at each call: it's 8 short of one on entry)
    if (calls || framed || pairs_kept) && (8 + 8 * saved.len() as i64 + frame) % 16 != 0 {
        frame += 8;
    }
    for (i, (_, at)) in saved_xmm.iter_mut().take(2).enumerate() {
        *at = frame + 8 * saved.len() as i64 + 8 + 16 * i as i64;
    }
    if below {
        for (i, (_, at)) in saved_xmm.iter_mut().enumerate() {
            *at = low + 16 * i as i64;
        }
    }

    let symbol = cg.d.function_symbol(name);
    // (math's functions, called again and again, start where the processor starts reading)
    if !f.small && crate::frontend::runtime::first_stage(name) {
        cg.emit("align 16");
    }
    cg.out.push_str(&cg.d.function_start(&symbol));
    for r in &saved {
        cg.emit(&format!("push {}", self::name(*r, 8)));
    }
    if frame == 8 {
        cg.emit("push rax"); // (shorter than taking 8 from rsp)
    } else if frame > 0 {
        // (on Windows a frame bigger than a page is touched a page at a time first)
        let label = cg.new_label();
        let (probes, taken) = common::stack_probes_x64(cg.d.target, frame as u32, &label, |m| cg.d.dword(m));
        for probe in probes {
            if probe.ends_with(':') {
                cg.place_label(probe.trim_end_matches(':'));
            } else {
                cg.emit(&probe);
            }
        }
        if frame > i64::from(taken) {
            cg.emit(&format!("sub rsp, {}", frame - i64::from(taken)));
        }
    }
    for (r, at) in &saved_xmm {
        cg.emit(&format!("movups {}, {}", CodeGen::memory("rsp", None, *at), self::name(*r, 8)));
    }
    rare_last(&mut f);
    let unclean = unclean(&f);
    let natural = not_negative(&f);
    let bytes = if f.small { byte_only(&f) } else { vec![false; f.wide.len()] };
    Emit { cg, f: &f, reg: &reg, unclean, natural, slot_at, frame, saved, saved_xmm, compared: None, windows, tail, in_tail: false, xmm0_zero: false, bytes }.body();
    cg.range_errors();
    cg.out.push_str(&cg.d.function_end(&symbol));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dividing by multiplying gives what `idiv` does, for every divisor that isn't a power of two
    /// from -1000 to 1000 and some larger ones, and numbers from all over the ints.
    #[test]
    fn dividing_by_multiplying() {
        let mut divisors: Vec<i32> = (-1000..=1000).collect();
        divisors.extend([1_000_003, -1_000_003, 641, 6_700_417, i32::MAX, i32::MIN + 1, 1 << 30 | 1, -(1 << 30) - 1]);
        let mut numbers: Vec<i32> = (-3000..=3000).collect();
        numbers.extend([i32::MIN, i32::MIN + 1, i32::MAX, i32::MAX - 1, 1 << 30, -(1 << 30)]);
        let mut x: u32 = 12345;
        for _ in 0..2000 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            numbers.push(x as i32);
        }
        for d in divisors.into_iter().filter(|d| !d.unsigned_abs().is_power_of_two() && *d != 0) {
            for &n in &numbers {
                assert_eq!(divided_by_magic(n, d), n.wrapping_div(d), "{n} / {d}");
            }
        }
    }
}
