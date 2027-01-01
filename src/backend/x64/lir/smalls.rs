//! Loops over bytes and 16-bit numbers, in vector registers: 16 bytes a round with SSE2, 32 with AVX2.
//!
//! What's worked out of them is worked out with ints (`(a[i] + b[i] + 1) >> 1` of two bytes needs 9 bits), so one element at
//! a time makes each 32 bits wide first. Here each number is known to be between two others, and the lanes are only as wide
//! as those need: the loop is planned with lanes of an element's size, then of twice that, then of four times.
//!
//! ```text
//! as wide as an element     what has an instruction of its own there: averages (`pavgb`), the greater (`pmaxub`), distances and
//!                           their sum (`psadbw`), and all that only the low bits of come out of (`+ - & | ^`)
//! wider                     a vector read is two of them, the elements at even places (`pand` with 0x00ff) and those at odd ones
//!                           (`psrlw` by 8): no unpacking and packing again, which one or two parts of the processor do, and which AVX2
//!                           does within halves only. Written, they're put back together: even | odd << 8
//! ```
//!
//! What a lane holds is always the number's low bits. An operation that needs more (a comparison, `>>`) is done where the
//! number is known to be one the lane holds whole, with a sign or without; else the lanes are too narrow.
use crate::frontend::names::Name;
use super::*;
use std::rc::Rc;

const INT: (i64, i64) = (i32::MIN as i64, i32::MAX as i64);

/// A fold of elements into the greatest or the least of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Most {
    pub word: &'static str,
    /// a lane's bytes, and whether they have a sign
    pub size: u8,
    pub signed: bool,
    pub greatest: bool,
    /// what the lanes start with, over 32 bits
    pub start: i32,
    /// what's added to what's found: the lanes have it less by that
    pub plus: i64,
}

/// A number worked out for each element: its lanes, in as many vectors as an element's size goes into a lane's, and what it's
/// between.
#[derive(Clone, Debug)]
pub(super) struct Small {
    pub parts: Vec<usize>,
    pub low: i64,
    pub high: i64,
    from: Option<Rc<From>>,
}

/// What a number was worked out from, where that has another way to be done.
#[derive(Clone, Debug)]
enum From {
    Sum(Small, Small),
    Less(Small, Small),
    Times(Small, Small),
    /// how far apart they are
    Apart(Small, Small),
}

/// The lanes a comparison holds in: every bit set there, or with `not`, in the others. None if the lanes can't tell, though what's
/// picked by it may still have an instruction (`of`: what's compared).
#[derive(Clone, Debug)]
pub(super) struct Where {
    parts: Option<Vec<usize>>,
    not: bool,
    of: Option<(Cc, Small, Small)>,
}

pub(super) struct Narrow<'l, 'e, 'x, 'y> {
    lower: &'l Lower<'x, 'y>,
    pub plan: Plan<'e>,
    changed: &'l HashSet<Name>,
    /// the bytes of an element, and of a lane
    pub held: u8,
    pub lane: u8,
    pub avx: bool,
    /// the variables of the loop's own, with what each was last given
    temps: Vec<(&'e str, Small)>,
    /// what's the same all through the loop
    steady: Vec<(String, Small)>,
}

/// What numbers of type `ty` are between, if it's one of 32 bits or fewer.
fn span(ty: &Ty) -> Option<(i64, i64)> {
    Some(match ty {
        Ty::Bool => (0, 1),
        Ty::U8 => (0, 255),
        Ty::I8 => (-128, 127),
        Ty::U16 => (0, 65535),
        Ty::I16 => (-32768, 32767),
        Ty::Int | Ty::U32 | Ty::Char => INT,
        _ => return None,
    })
}

/// The bytes of an element of type `ty`, if it's one of the small ones.
fn small_size(ty: &Ty) -> Option<u8> {
    match ty {
        Ty::Bool | Ty::U8 | Ty::I8 => Some(1),
        Ty::U16 | Ty::I16 => Some(2),
        _ => None,
    }
}

/// The bytes of an element of the arrays that `body`, a loop's, reads: of the small ones, or ints.
pub(super) fn held(types: &Types, body: &[IRNode]) -> Option<u8> {
    let mut held = None;
    for_exprs(body, &mut |e| {
        crate::backend::common::walk_expr(e, &mut |e| {
            if let Expr::Unary { op: Token::Star, expr } = e {
                held = held.or(element_size(&stored(types, expr)));
            }
        })
    });
    held
}

fn element_size(ty: &Ty) -> Option<u8> {
    small_size(ty).or((*ty == Ty::Int).then_some(4))
}

impl Small {
    pub fn made(parts: Vec<usize>, low: i64, high: i64) -> Small {
        Small { parts, low, high, from: None }
    }
}

impl<'l, 'e, 'x, 'y> Narrow<'l, 'e, 'x, 'y> {
    pub fn new(lower: &'l Lower<'x, 'y>, plan: Plan<'e>, changed: &'l HashSet<Name>, held: u8, lane: u8) -> Self {
        Narrow { lower, plan, changed, held, lane, avx: lower.cg.cpu != Cpu::Sse2, temps: Vec::new(), steady: Vec::new() }
    }

    fn bits(&self) -> u32 {
        u32::from(self.lane) * 8
    }

    fn vectors(&self) -> usize {
        usize::from(self.lane / self.held)
    }

    pub(super) fn put(&mut self, value: LanesOf<&'e Expr>) -> usize {
        lanes::valued(&mut self.plan, value)
    }

    pub(super) fn op(&mut self, word: &'static str, a: usize, b: usize) -> usize {
        self.put(LanesOf::Plain(word, a, b))
    }

    pub(super) fn by(&mut self, word: &'static str, a: usize, by: u32) -> usize {
        self.put(LanesOf::By(word, a, by as u8))
    }

    /// The low bits of `c` in every lane.
    pub(super) fn each(&mut self, c: i64) -> usize {
        let c = match self.lane {
            1 => (c as u8 as u32).wrapping_mul(0x0101_0101),
            2 => (c as u16 as u32).wrapping_mul(0x0001_0001),
            _ => c as u32,
        };
        self.put(LanesOf::Number(i64::from(c as i32)))
    }

    /// `pand` and the like, or the one for lanes of this size of `words` (of 1, 2 and 4 bytes).
    fn word(&self, words: [&'static str; 3]) -> &'static str {
        words[usize::from(self.lane / 2)]
    }

    pub(super) fn number(&mut self, c: i64) -> Small {
        let part = self.each(c);
        Small { parts: vec![part; self.vectors()], low: c, high: c, from: None }
    }

    /// A number between `low` and `high`: one past what an int holds comes round, and may be any.
    fn made(parts: Vec<usize>, low: i64, high: i64, from: Option<From>) -> Small {
        let fits = low >= INT.0 && high <= INT.1;
        // (a product's still that, to add up: a sum's as good come round)
        let from = from.filter(|from| fits || matches!(from, From::Times(..))).map(Rc::new);
        let (low, high) = if fits { (low, high) } else { INT };
        Small { parts, low, high, from }
    }

    pub(super) fn signed(&self, x: &Small) -> bool {
        x.low >= -(1 << (self.bits() - 1)) && x.high < 1 << (self.bits() - 1)
    }

    pub(super) fn unsigned(&self, x: &Small) -> bool {
        x.low >= 0 && x.high < 1 << self.bits()
    }

    fn pairs(&mut self, word: &'static str, a: &[usize], b: &[usize]) -> Vec<usize> {
        a.iter().zip(b).map(|(a, b)| self.op(word, *a, *b)).collect()
    }

    fn sum(&mut self, a: Small, b: Small) -> Small {
        let parts = self.pairs(self.word(["paddb", "paddw", "paddd"]), &a.parts, &b.parts);
        Self::made(parts, a.low + b.low, a.high + b.high, Some(From::Sum(a, b)))
    }

    fn less(&mut self, a: Small, b: Small) -> Small {
        let parts = self.pairs(self.word(["psubb", "psubw", "psubd"]), &a.parts, &b.parts);
        Self::made(parts, a.low - b.high, a.high - b.low, Some(From::Less(a, b)))
    }

    fn times(&mut self, a: Small, b: Small) -> Option<Small> {
        let ends = [a.low * b.low, a.low * b.high, a.high * b.low, a.high * b.high];
        let (low, high) = (ends.iter().copied().min()?, ends.iter().copied().max()?);
        // (by a power of 2, and nothing that adds them up two by two)
        if let Some((x, by)) = [(&a, &b), (&b, &a)].iter().find(|(_, y)| y.low == y.high && y.low > 0 && y.low & (y.low - 1) == 0).map(|(x, y)| ((*x).clone(), y.low.trailing_zeros()))
            && by < self.bits()
        {
            return Some(Self::made(self.up(&x, by), low, high, Some(From::Times(a, b))));
        }
        let parts = match self.lane {
            1 => return None,
            2 => self.pairs("pmullw", &a.parts, &b.parts),
            // (their low halves multiplied, and the upper ones, one of which is 0)
            _ if [&a, &b].iter().all(|x| x.low >= -32768 && x.high < 32768) => {
                let other = if a.low >= 0 || b.low >= 0 {
                    b.parts.clone()
                } else {
                    let low = self.each(0xffff);
                    b.parts.iter().map(|b| self.op("pand", *b, low)).collect()
                };
                self.pairs("pmaddwd", &a.parts, &other)
            }
            // (each half's product: the lower 16 bits, and the upper ones above them)
            _ if !self.avx && [&a, &b].iter().all(|x| x.low >= 0 && x.high < 65536) => {
                let (less, more) = (self.pairs("pmullw", &a.parts, &b.parts), self.pairs("pmulhuw", &a.parts, &b.parts));
                let more: Vec<usize> = more.iter().map(|p| self.by("pslld", *p, 16)).collect();
                self.pairs("por", &less, &more)
            }
            _ if self.avx => a.parts.iter().zip(&b.parts).map(|(a, b)| self.put(LanesOf::Bin(VBin::Mul, *a, *b))).collect(),
            _ => return None,
        };
        Some(Self::made(parts, low, high, Some(From::Times(a, b))))
    }

    /// `x`'s lanes moved left by `by` bits, fewer than a lane has.
    fn up(&mut self, x: &Small, by: u32) -> Vec<usize> {
        if by == 0 {
            return x.parts.clone();
        }
        let left = self.word(["psllw", "psllw", "pslld"]);
        let parts: Vec<usize> = x.parts.iter().map(|p| self.by(left, *p, by)).collect();
        if self.lane != 1 {
            return parts;
        }
        // (the bits that came from the byte below)
        let mask = self.each(255 << by);
        parts.iter().map(|p| self.op("pand", *p, mask)).collect()
    }

    /// `x` with each lane's top bit turned round: without a sign, in the order those with one have.
    pub(super) fn turned(&mut self, x: &Small) -> Vec<usize> {
        let sign = 1i64 << (self.bits() - 1);
        if x.low == x.high {
            let part = self.each(x.low ^ sign);
            return vec![part; x.parts.len()];
        }
        let sign = self.each(sign);
        x.parts.iter().map(|p| self.op("pxor", *p, sign)).collect()
    }

    /// `x` as a number of `size` bytes: its low bits.
    fn cut(&mut self, x: Small, size: u8, signed: bool) -> Small {
        let bits = u32::from(size) * 8;
        let (low, high) = if signed { (-(1i64 << (bits - 1)), (1i64 << (bits - 1)) - 1) } else { (0, (1i64 << bits) - 1) };
        if x.low >= low && x.high <= high {
            return x;
        }
        let parts = if self.bits() <= bits {
            x.parts
        } else if signed {
            let by = self.bits() - bits;
            let (left, right) = (self.word(["", "psllw", "pslld"]), self.word(["", "psraw", "psrad"]));
            x.parts.iter().map(|p| self.by(left, *p, by)).collect::<Vec<_>>().iter().map(|p| self.by(right, *p, by)).collect()
        } else {
            let mask = self.each(high);
            x.parts.iter().map(|p| self.op("pand", *p, mask)).collect()
        };
        Small { parts, low, high, from: None }
    }

    /// `x` as a variable, or an element, of type `ty` has it.
    fn as_type(&mut self, x: Small, ty: &Ty) -> Option<Small> {
        Some(match ty {
            Ty::Int | Ty::U32 => x,
            Ty::U8 => self.cut(x, 1, false),
            Ty::I8 => self.cut(x, 1, true),
            Ty::U16 => self.cut(x, 2, false),
            Ty::I16 => self.cut(x, 2, true),
            Ty::Bool if x.low >= 0 && x.high <= 1 => x,
            _ => return None,
        })
    }

    /// The elements at `address`: the vector as it is, or parted.
    fn read(&mut self, address: &'e Expr) -> Option<Small> {
        let ty = stored(self.lower.cg.types, address);
        if element_size(&ty) != Some(self.held) {
            return None;
        }
        let (low, high) = span(&ty)?;
        let array = self.lower.array_of(address, self.held, false, &mut self.plan, self.changed)?;
        self.plan.late.push((array, self.plan.stores.len()));
        let whole = self.put(LanesOf::Load(array));
        let (n, bits) = (self.vectors() as u32, u32::from(self.held) * 8);
        if n == 1 {
            return Some(Small { parts: vec![whole], low, high, from: None });
        }
        let (left, right, bare) = (self.word(["", "psllw", "pslld"]), self.word(["", "psraw", "psrad"]), self.word(["", "psrlw", "psrld"]));
        let mut parts = Vec::new();
        for k in 0..n {
            parts.push(if low < 0 {
                let up = if k + 1 == n { whole } else { self.by(left, whole, (n - 1 - k) * bits) };
                self.by(right, up, (n - 1) * bits)
            } else {
                let down = if k == 0 { whole } else { self.by(bare, whole, k * bits) };
                if k + 1 == n {
                    down
                } else {
                    let mask = self.each((1 << bits) - 1);
                    self.op("pand", down, mask)
                }
            });
        }
        Some(Small { parts, low, high, from: None })
    }

    /// `x`'s low bits, an element's, as one vector to write.
    fn whole(&mut self, x: &Small) -> usize {
        let (n, bits) = (self.vectors(), u32::from(self.held) * 8);
        if n == 1 {
            return x.parts[0];
        }
        let left = self.word(["", "psllw", "pslld"]);
        let clean = x.low >= 0 && x.high < 1 << bits;
        let mut all: Option<usize> = None;
        for (k, part) in x.parts.iter().enumerate() {
            let up = k as u32 * bits;
            let placed = if k + 1 == n {
                // (moved right by as much just before: what's to be there is there already)
                match self.plan.values[*part] {
                    LanesOf::By("psrlw" | "psraw" | "psrld" | "psrad", from, by) if u32::from(by) == up => {
                        let mask = self.each(-1 << up);
                        self.op("pand", from, mask)
                    }
                    _ => self.by(left, *part, up),
                }
            } else {
                let part = if clean {
                    *part
                } else {
                    let mask = self.each((1 << bits) - 1);
                    self.op("pand", *part, mask)
                };
                if k == 0 { part } else { self.by(left, part, up) }
            };
            all = Some(match all {
                Some(all) => self.op("por", all, placed),
                None => placed,
            });
        }
        all.expect("a part at least")
    }

    /// `a cc b`, in the lanes.
    fn compared(&mut self, cc: Cc, a: Small, b: Small) -> Where {
        // (a difference and 0: what it's the difference of)
        let nought = |x: &Small| x.low == 0 && x.high == 0;
        if nought(&b)
            && let Some(From::Less(x, y)) = a.from.as_deref()
        {
            return self.compared(cc, x.clone(), y.clone());
        }
        if nought(&a)
            && let Some(From::Less(x, y)) = b.from.as_deref()
        {
            return self.compared(cc, y.clone(), x.clone());
        }
        let of = Some((cc, a.clone(), b.clone()));
        if matches!(cc, Cc::E | Cc::Ne) {
            let near = a.high.max(b.high) - a.low.min(b.low) < 1 << self.bits();
            let parts = near.then(|| self.pairs(self.word(["pcmpeqb", "pcmpeqw", "pcmpeqd"]), &a.parts, &b.parts));
            return Where { parts, not: cc == Cc::Ne, of };
        }
        // (at least a number: above the one before)
        let least = if self.signed(&a) && self.signed(&b) { -(1 << (self.bits() - 1)) } else { 0 };
        let most = least + (1i64 << self.bits()) - 1;
        let (cc, a, b) = match cc {
            Cc::Ge if b.low == b.high && b.low > least => (Cc::G, a, self.number(b.low - 1)),
            Cc::Le if b.low == b.high && b.low < most => (Cc::L, a, self.number(b.low + 1)),
            _ => (cc, a, b),
        };
        let (x, y) = if self.signed(&a) && self.signed(&b) {
            (a.parts, b.parts)
        } else if self.unsigned(&a) && self.unsigned(&b) {
            (self.turned(&a), self.turned(&b))
        } else {
            return Where { parts: None, not: false, of };
        };
        let word = self.word(["pcmpgtb", "pcmpgtw", "pcmpgtd"]);
        let (x, y, not) = match cc {
            Cc::G => (x, y, false),
            Cc::Le => (x, y, true),
            Cc::L => (y, x, false),
            _ => (y, x, true),
        };
        Where { parts: Some(self.pairs(word, &x, &y)), not, of }
    }

    /// Where `cond` holds.
    pub(super) fn holds(&mut self, cond: &'e Expr) -> Option<Where> {
        match cond {
            Expr::At { expr, .. } => self.holds(expr),
            Expr::Cast { expr, ty: Type::Bool | Type::Int } if truth(expr) => self.holds(expr),
            Expr::Unary { op: Token::Bang, expr } => {
                let there = self.holds(expr)?;
                Some(Where { parts: there.parts, not: !there.not, of: None })
            }
            Expr::Binary { left, op: op @ (Token::AndAnd | Token::OrOr), right } => {
                let a = self.holds(left)?;
                let before = (self.plan.values.len(), self.plan.nulls.len());
                let b = self.holds(right)?;
                if !Lower::may_ask(&self.plan, before) {
                    return None;
                }
                let (x, y) = (a.parts?, b.parts?);
                // (either: not where neither)
                let either = *op == Token::OrOr;
                let (word, x, y, not) = match (a.not ^ either, b.not ^ either) {
                    (false, false) => ("pand", x, y, false),
                    (true, false) => ("pandn", x, y, false),
                    (false, true) => ("pandn", y, x, false),
                    (true, true) => ("por", x, y, true),
                };
                Some(Where { parts: Some(self.pairs(word, &x, &y)), not: not ^ either, of: None })
            }
            Expr::Binary { left, op, right } if is_comparison(op) => {
                let (a, b) = (self.value(left)?, self.value(right)?);
                // (an unsigned int above the greatest with a sign is seen as one below 0)
                if [(left, &a), (right, &b)].iter().any(|(e, x)| self.lower.cg.types.of(e).resolved() == Ty::U32 && x.low < 0) {
                    return None;
                }
                Some(self.compared(Cc::of(op), a, b))
            }
            // (a flag, or a number that isn't 0)
            _ => {
                let a = self.value(cond)?;
                let nought = self.number(0);
                Some(self.compared(Cc::Ne, a, nought))
            }
        }
    }

    /// The mask's lanes themselves.
    fn set(&mut self, there: Where) -> Option<Vec<usize>> {
        let parts = there.parts?;
        if !there.not {
            return Some(parts);
        }
        let all = self.each(-1);
        Some(parts.iter().map(|p| self.op("pxor", *p, all)).collect())
    }

    /// `x` where the comparison holds, 0 elsewhere.
    pub(super) fn only(&mut self, there: Where, x: Small) -> Option<Small> {
        let word = if there.not { "pandn" } else { "pand" };
        let parts = self.pairs(word, &there.parts?, &x.parts);
        Some(Small { parts, low: x.low.min(0), high: x.high.max(0), from: None })
    }

    /// The greater of `a` and `b`, or the less, if there's an instruction for it.
    fn greater(&mut self, a: &Small, b: &Small, greatest: bool) -> Option<Small> {
        let (low, high) = if greatest { (a.low.max(b.low), a.high.max(b.high)) } else { (a.low.min(b.low), a.high.min(b.high)) };
        let top = (1i64 << self.bits()) - 1;
        // (a sum of two that goes no further than the greatest the lane holds, a difference no further than 0)
        for (x, end) in [(a, b), (b, a)] {
            let parts = match x.from.as_deref() {
                Some(From::Sum(p, q)) if !greatest && self.lane < 4 && end.low == top && end.high == top && self.unsigned(p) && self.unsigned(q) => {
                    let (p, q) = (p.parts.clone(), q.parts.clone());
                    self.pairs(self.word(["paddusb", "paddusw", ""]), &p, &q)
                }
                Some(From::Less(p, q)) if greatest && self.lane < 4 && end.low == 0 && end.high == 0 && self.unsigned(p) && self.unsigned(q) => {
                    let (p, q) = (p.parts.clone(), q.parts.clone());
                    self.pairs(self.word(["psubusb", "psubusw", ""]), &p, &q)
                }
                _ => continue,
            };
            return Some(Small { parts, low, high, from: None });
        }
        let word = if self.signed(a) && self.signed(b) {
            match (self.lane, greatest) {
                (1, true) if self.avx => "pmaxsb",
                (1, false) if self.avx => "pminsb",
                (2, true) => "pmaxsw",
                (2, false) => "pminsw",
                (4, true) if self.avx => "pmaxsd",
                (4, false) if self.avx => "pminsd",
                _ => return None,
            }
        } else if self.unsigned(a) && self.unsigned(b) {
            match (self.lane, greatest) {
                (1, true) => "pmaxub",
                (1, false) => "pminub",
                (2, true) if self.avx => "pmaxuw",
                (2, false) if self.avx => "pminuw",
                // (what `a` has more than `b`, added to `b` or taken from `a`)
                (2, _) => {
                    let more = self.pairs("psubusw", &a.parts, &b.parts);
                    let parts = if greatest { self.pairs("paddw", &more, &b.parts) } else { self.pairs("psubw", &a.parts, &more) };
                    return Some(Small { parts, low, high, from: None });
                }
                _ => return None,
            }
        } else {
            return None;
        };
        let parts = self.pairs(word, &a.parts, &b.parts);
        Some(Small { parts, low, high, from: None })
    }

    /// How far `a` is from `b`, if the lanes hold both whole.
    fn apart(&mut self, a: &Small, b: &Small) -> Option<Small> {
        let high = (a.high - b.low).max(b.high - a.low);
        let from = Some(Rc::new(From::Apart(a.clone(), b.clone())));
        let (x, y) = if self.unsigned(a) && self.unsigned(b) && self.lane < 4 {
            (a.parts.clone(), b.parts.clone())
        } else if self.signed(a) && self.signed(b) && self.lane == 2 {
            let (more, less) = (self.pairs("pmaxsw", &a.parts, &b.parts), self.pairs("pminsw", &a.parts, &b.parts));
            return Some(Small { parts: self.pairs("psubw", &more, &less), low: 0, high, from });
        } else if self.signed(a) && self.signed(b) && self.lane == 1 {
            (self.turned(a), self.turned(b))
        } else {
            return None;
        };
        // (what each has more than the other: one of them nothing)
        let word = self.word(["psubusb", "psubusw", ""]);
        let (more, less) = (self.pairs(word, &x, &y), self.pairs(word, &y, &x));
        Some(Small { parts: self.pairs("por", &more, &less), low: 0, high, from })
    }

    /// `then` where the comparison holds, `otherwise` elsewhere.
    fn picked(&mut self, there: Where, then: Small, otherwise: Small) -> Option<Small> {
        if then.parts == otherwise.parts {
            return Some(Small { low: then.low.min(otherwise.low), high: then.high.max(otherwise.high), ..then });
        }
        if let Some((cc @ (Cc::G | Cc::Ge | Cc::L | Cc::Le), a, b)) = &there.of {
            let above = matches!(cc, Cc::G | Cc::Ge);
            for (x, y, greatest) in [(a, b, above), (b, a, !above)] {
                if then.parts == x.parts && otherwise.parts == y.parts {
                    if let Some(found) = self.greater(a, b, greatest) {
                        return Some(found);
                    }
                }
            }
            // (`d < 0 ? -d : d`)
            if let (Some(From::Less(p, q)), Some(From::Less(r, s))) = (then.from.as_deref(), otherwise.from.as_deref())
                && p.parts == s.parts
                && q.parts == r.parts
            {
                let (more, less) = if above { (a, b) } else { (b, a) };
                if more.parts == p.parts && less.parts == q.parts
                    && let Some(found) = self.apart(p, q)
                {
                    return Some(found);
                }
            }
        }
        let parts = there.parts?;
        let (then, otherwise) = if there.not { (otherwise, then) } else { (then, otherwise) };
        let (low, high) = (then.low.min(otherwise.low), then.high.max(otherwise.high));
        let nought = |x: &Small| x.low == 0 && x.high == 0;
        let made = if nought(&otherwise) {
            self.pairs("pand", &parts, &then.parts)
        } else if nought(&then) {
            self.pairs("pandn", &parts, &otherwise.parts)
        } else {
            let (some, rest) = (self.pairs("pand", &parts, &then.parts), self.pairs("pandn", &parts, &otherwise.parts));
            self.pairs("por", &some, &rest)
        };
        Some(Small { parts: made, low, high, from: None })
    }

    /// `x >> by`.
    fn down(&mut self, x: Small, by: u32) -> Option<Small> {
        if by == 0 {
            return Some(x);
        }
        let (low, high) = (x.low >> by, x.high >> by);
        // (`(a + b + 1) >> 1`)
        if by == 1
            && self.lane < 4
            && let Some(parts) = self.average(&x)
        {
            return Some(Small { parts, low, high, from: None });
        }
        let word = if self.unsigned(&x) {
            self.word(["psrlw", "psrlw", "psrld"])
        } else if self.signed(&x) && self.lane > 1 {
            self.word(["", "psraw", "psrad"])
        } else {
            return None;
        };
        let mut parts: Vec<usize> = x.parts.iter().map(|p| self.by(word, *p, by)).collect();
        if self.lane == 1 {
            // (the bits that came from the byte above)
            let mask = self.each(255 >> by);
            parts = parts.iter().map(|p| self.op("pand", *p, mask)).collect();
        }
        Some(Small { parts, low, high, from: None })
    }

    /// Half of `x`, the sum of two numbers the lanes hold, or that and 1.
    fn average(&mut self, x: &Small) -> Option<Vec<usize>> {
        fn terms(x: &Small, out: &mut Vec<Small>) {
            match x.from.as_deref() {
                Some(From::Sum(a, b)) if out.len() < 4 => {
                    terms(a, out);
                    terms(b, out);
                }
                _ => out.push(x.clone()),
            }
        }
        let mut all = Vec::new();
        terms(x, &mut all);
        let one = all.iter().position(|x| x.low == 1 && x.high == 1).map(|n| all.remove(n)).is_some();
        let [a, b] = &all[..] else { return None };
        let word = self.word(["pavgb", "pavgw", ""]);
        let turn = if self.unsigned(a) && self.unsigned(b) {
            false
        } else if self.signed(a) && self.signed(b) {
            true
        } else {
            return None;
        };
        let (p, q) = if turn { (self.turned(a), self.turned(b)) } else { (a.parts.clone(), b.parts.clone()) };
        let mut parts = self.pairs(word, &p, &q);
        if !one {
            // (rounded up where one was odd and the other wasn't)
            let ones = self.each(1);
            let odd = self.pairs("pxor", &p, &q);
            let odd: Vec<usize> = odd.iter().map(|p| self.op("pand", *p, ones)).collect();
            parts = self.pairs(self.word(["psubb", "psubw", ""]), &parts, &odd);
        }
        if turn {
            let sign = self.each(1 << (self.bits() - 1));
            parts = parts.iter().map(|p| self.op("pxor", *p, sign)).collect();
        }
        Some(parts)
    }

    pub(super) fn value(&mut self, e: &'e Expr) -> Option<Small> {
        if let Expr::At { expr, .. } = e {
            return self.value(expr);
        }
        if let Some(c) = CodeGen::constant(e) {
            return Some(self.number(i64::from(c as i32)));
        }
        if let Expr::Variable(v) = e
            && let Some((_, x)) = self.temps.iter().find(|(t, _)| t == v)
        {
            return Some(x.clone());
        }
        if !self.lower.is_ptr(e) && self.lower.invariant(e, self.changed) {
            let shown = format!("{e:?}");
            if let Some((_, x)) = self.steady.iter().find(|(s, _)| *s == shown) {
                return Some(x.clone());
            }
            let (mut low, mut high) = span(&self.lower.cg.types.of(e).resolved())?;
            if let Some((least, most)) = self.lower.interval(e) {
                (low, high) = (low.max(least), high.min(most));
            }
            self.plan.values.push(LanesOf::Splat(e));
            let x = Small { parts: vec![self.plan.values.len() - 1; self.vectors()], low, high, from: None };
            self.steady.push((shown, x.clone()));
            return Some(x);
        }
        match e {
            Expr::Unary { op: Token::Star, expr } => self.read(expr),
            Expr::Cast { expr, ty: Type::Int | Type::U32 } => self.value(expr),
            Expr::Cast { expr, ty: Type::Bool } if truth(expr) => self.value(expr),
            Expr::Cast { expr, ty } => {
                let x = self.value(expr)?;
                let (size, signed) = match ty {
                    Type::U8 => (1, false),
                    Type::I8 => (1, true),
                    Type::U16 => (2, false),
                    Type::I16 => (2, true),
                    _ => return None,
                };
                Some(self.cut(x, size, signed))
            }
            Expr::Unary { op: Token::Minus, expr } => {
                let x = self.value(expr)?;
                if let Some(From::Less(a, b)) = x.from.as_deref() {
                    return Some(self.less(b.clone(), a.clone()));
                }
                let nought = self.number(0);
                Some(self.less(nought, x))
            }
            Expr::Unary { op: Token::Tilde, expr } => {
                let x = self.value(expr)?;
                let all = self.each(-1);
                let parts = x.parts.iter().map(|p| self.op("pxor", *p, all)).collect();
                Some(Small { parts, low: -1 - x.high, high: -1 - x.low, from: None })
            }
            _ if truth(e) => {
                let there = self.holds(e)?;
                let one = self.number(1);
                self.only(there, one)
            }
            Expr::Binary { left, op: op @ (Token::Shl | Token::Shr), right } => {
                let by = (CodeGen::constant(right)? & 31) as u32;
                let x = self.value(left)?;
                if *op == Token::Shr {
                    if self.lower.cg.types.of(left).resolved() == Ty::U32 && x.low < 0 {
                        return None;
                    }
                    return self.down(x, by);
                }
                if by >= self.bits() {
                    return None;
                }
                Some(Self::made(self.up(&x, by), x.low << by, x.high << by, None))
            }
            Expr::Binary { left, op, right } => {
                if self.lower.is_ptr(left) || self.lower.is_ptr(right) || !matches!(self.lower.cg.types.of(e).resolved(), Ty::Int | Ty::U32) {
                    return None;
                }
                let (a, b) = (self.value(left)?, self.value(right)?);
                match op {
                    Token::Plus => Some(self.sum(a, b)),
                    Token::Minus => Some(self.less(a, b)),
                    Token::Star => self.times(a, b),
                    Token::Ampersand | Token::Pipe | Token::Caret => {
                        let word = match op {
                            Token::Ampersand => "pand",
                            Token::Pipe => "por",
                            _ => "pxor",
                        };
                        let parts = self.pairs(word, &a.parts, &b.parts);
                        // (as many bits as the wider has)
                        let bits = [&a, &b].iter().map(|x| 64 - x.low.max(!x.low).max(x.high.max(!x.high)).leading_zeros()).max()?;
                        let (low, high) = match op {
                            Token::Ampersand if a.low >= 0 || b.low >= 0 => (0, if a.low < 0 { b.high } else if b.low < 0 { a.high } else { a.high.min(b.high) }),
                            _ if a.low >= 0 && b.low >= 0 => (0, (1 << bits) - 1),
                            _ => (-(1 << bits), (1 << bits) - 1),
                        };
                        Some(Small { parts, low, high, from: None })
                    }
                    _ => None,
                }
            }
            Expr::Ternary { cond, then, otherwise } => {
                let there = self.holds(cond)?;
                let (from, nulls) = (self.plan.values.len(), self.plan.nulls.len());
                let (a, b) = (self.value(then)?, self.value(otherwise)?);
                if !Lower::harmless(&self.plan, from) || self.plan.nulls.len() != nulls {
                    return None;
                }
                self.picked(there, a, b)
            }
            Expr::Call { name, args } => match (callee(self.lower.cg, name), &args[..]) {
                ("max" | "min" | "__sf_max_int" | "__sf_min_int", [a, b]) => {
                    let greatest = callee(self.lower.cg, name).contains("max");
                    let (a, b) = (self.value(a)?, self.value(b)?);
                    let there = self.compared(if greatest { Cc::G } else { Cc::L }, a.clone(), b.clone());
                    self.picked(there, a, b)
                }
                ("__sf_abs_int", [x]) => {
                    let x = self.value(x)?;
                    let nought = self.number(0);
                    let other = match x.from.as_deref() {
                        Some(From::Less(a, b)) => self.less(b.clone(), a.clone()),
                        _ => self.less(nought.clone(), x.clone()),
                    };
                    let there = self.compared(Cc::L, x.clone(), nought);
                    self.picked(there, other, x)
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// One vector whose lanes of 4 bytes add up to all of `parts`'.
    pub(super) fn joined(&mut self, parts: Vec<usize>, word: &'static str) -> usize {
        parts.into_iter().reduce(|a, b| self.op(word, a, b)).expect("a part at least")
    }

    /// The numbers' sum, in lanes of 4 bytes: a vector of them, and what was added to each number, or taken from it, if
    /// anything was (see `totals::After`).
    fn total(&mut self, x: &Small) -> Option<(usize, Option<(u32, bool)>)> {
        let from = x.from.clone();
        if self.lane == 4 {
            return Some((self.joined(x.parts.clone(), "paddd"), None));
        }
        if self.lane == 2
            && let Some(From::Times(a, b)) = from.as_deref()
        {
            // (each two multiplied and added)
            if self.signed(a) && self.signed(b) {
                let parts = self.pairs("pmaddwd", &a.parts, &b.parts);
                return Some((self.joined(parts, "paddd"), None));
            }
            if self.unsigned(a) && self.unsigned(b) {
                let (low, high) = (self.pairs("pmullw", &a.parts, &b.parts), self.pairs("pmulhuw", &a.parts, &b.parts));
                let mut parts = self.pairs("punpcklwd", &low, &high);
                parts.extend(self.pairs("punpckhwd", &low, &high));
                return Some((self.joined(parts, "paddd"), None));
            }
        }
        if self.lane == 2 && (self.signed(x) || self.unsigned(x)) {
            let ones = self.each(1);
            let (parts, more) = if self.signed(x) { (x.parts.clone(), None) } else { (self.turned(x), Some((15, true))) };
            let parts = parts.iter().map(|p| self.op("pmaddwd", *p, ones)).collect();
            return Some((self.joined(parts, "paddd"), more));
        }
        if self.lane == 1 {
            if let Some(From::Apart(a, b)) = from.as_deref() {
                let (a, b) = if self.unsigned(a) && self.unsigned(b) { (a.parts[0], b.parts[0]) } else { (self.turned(a)[0], self.turned(b)[0]) };
                return Some((self.op("psadbw", a, b), None));
            }
            if self.unsigned(x) || self.signed(x) {
                let (part, more) = if self.unsigned(x) { (x.parts[0], None) } else { (self.turned(x)[0], Some((7, false))) };
                let nought = self.each(0);
                return Some((self.op("psadbw", part, nought), more));
            }
        }
        // (what's too big for a lane, by what it's the sum or the difference of)
        let (a, b, word) = match from.as_deref() {
            Some(From::Sum(a, b)) => (a, b, "paddd"),
            Some(From::Less(a, b)) => (a, b, "psubd"),
            _ => return None,
        };
        match (self.total(a)?, self.total(b)?) {
            ((a, None), (b, None)) => Some((self.op(word, a, b), None)),
            _ => None,
        }
    }

    /// In how many lanes the comparison holds, added up in lanes of 4 bytes.
    fn many(&mut self, there: Where) -> Option<usize> {
        if self.lane == 1 {
            let ones = self.number(1);
            let ones = self.only(there, ones)?;
            return Some(self.total(&ones)?.0);
        }
        let parts = self.set(there)?;
        if self.lane == 2 {
            // (-1 times -1)
            let parts = self.pairs("pmaddwd", &parts, &parts);
            return Some(self.joined(parts, "paddd"));
        }
        let all = self.joined(parts, "paddd");
        let nought = self.each(0);
        Some(self.op("psubd", nought, all))
    }

    /// The fold that keeps the greatest of `x`, or the least, and the vector it takes in.
    fn most(&mut self, x: &Small, greatest: bool) -> Option<(Fold, usize)> {
        let signed = self.signed(x);
        if self.lane == 4 {
            let (how, op) = if greatest { (Fold::Max, VBin::Max) } else { (Fold::Min, VBin::Min) };
            let all = x.parts.clone().into_iter().reduce(|a, b| self.put(LanesOf::Bin(op, a, b)))?;
            return Some((how, all));
        }
        if !signed && !self.unsigned(x) {
            return None;
        }
        // (SSE2 has it for bytes without a sign and 16 bits with one)
        let has = self.avx || signed == (self.lane == 2);
        let (parts, seen_signed) = if has { (x.parts.clone(), signed) } else { (self.turned(x), !signed) };
        let word = match (self.lane, seen_signed, greatest) {
            (1, true, true) => "pmaxsb",
            (1, true, false) => "pminsb",
            (1, false, true) => "pmaxub",
            (1, false, false) => "pminub",
            (2, true, true) => "pmaxsw",
            (2, true, false) => "pminsw",
            (2, false, true) => "pmaxuw",
            _ => "pminuw",
        };
        let sign = 1i64 << (self.bits() - 1);
        let start = match (seen_signed, greatest) {
            (true, true) => -sign,
            (true, false) => sign - 1,
            (false, true) => 0,
            (false, false) => -1,
        };
        let start = if self.lane == 1 { (start as u8 as u32).wrapping_mul(0x0101_0101) } else { (start as u16 as u32).wrapping_mul(0x0001_0001) } as i32;
        let plus = if has { 0 } else if signed { -sign } else { sign };
        let all = self.joined(parts, word);
        Some((Fold::Most(Most { word, size: self.lane, signed: seen_signed, greatest, start, plus }), all))
    }

    /// The loop's body, statement by statement.
    pub(super) fn body(&mut self, body: &'e [IRNode]) -> Option<()> {
        let mut own: HashSet<&'e str> = HashSet::default();
        let mut folded: HashSet<&'e str> = HashSet::default();
        for node in body.iter().filter(|n| !marker(n)) {
            match node {
                IRNode::VarDecl(locals) if locals.iter().all(|l| l.init.is_none() && l.data.is_none() && span(&self.lower.cg.types.var(&l.name).resolved()).is_some()) => {
                    own.extend(locals.iter().map(|l| l.name.as_str()));
                }
                IRNode::Eval(Expr::Call { name, args }) if name == NONNULL => match &args[..] {
                    [p, Expr::Literal(Literal::String(at))] if self.lower.invariant(p, self.changed) => self.plan.nulls.push((p, at.as_str())),
                    _ => return None,
                },
                IRNode::Assign { name, value } if own.contains(name.as_str()) => self.give(name, value)?,
                IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, value } => {
                    if small_size(&stored(self.lower.cg.types, expr)) != Some(self.held) {
                        return None;
                    }
                    let x = self.value(value)?;
                    if stored(self.lower.cg.types, expr) == Ty::Bool && (x.low < 0 || x.high > 1) {
                        return None;
                    }
                    let whole = self.whole(&x);
                    let array = self.lower.array_of(expr, self.held, false, &mut self.plan, self.changed)?;
                    self.plan.stores.push((array, whole));
                }
                IRNode::If { cond, then_branch, else_branch } if then_branch.iter().any(|n| matches!(n, IRNode::Assign { name, .. } if own.contains(name.as_str()))) => {
                    let there = self.holds(cond)?;
                    let (from, nulls, before) = (self.plan.values.len(), self.plan.nulls.len(), self.temps.clone());
                    let mut ways = Vec::new();
                    for branch in [&then_branch[..], else_branch.as_deref().unwrap_or_default()] {
                        self.temps.clone_from(&before);
                        for node in branch.iter().filter(|n| !marker(n)) {
                            let IRNode::Assign { name, value } = node else { return None };
                            if !before.iter().any(|(t, _)| t == name) {
                                return None;
                            }
                            self.give(name, value)?;
                        }
                        ways.push(self.temps.clone());
                    }
                    if !Lower::harmless(&self.plan, from) || self.plan.nulls.len() != nulls {
                        return None;
                    }
                    self.temps = before;
                    for n in 0..self.temps.len() {
                        let (a, b) = (ways[0][n].1.clone(), ways[1][n].1.clone());
                        self.temps[n].1 = if a.parts == b.parts {
                            Small { low: a.low.min(b.low), high: a.high.max(b.high), ..a }
                        } else {
                            self.picked(there.clone(), a, b)?
                        };
                    }
                }
                IRNode::Assign { name, value } => {
                    let is_it = |e: &Expr| matches!(e, Expr::Variable(v) if v == name);
                    match value {
                        Expr::Binary { left, op: Token::Plus, right } if is_it(left) || is_it(right) => {
                            let x = self.value(if is_it(left) { right } else { left })?;
                            self.add(name, &x, &mut folded)?;
                        }
                        Expr::Binary { left, op: Token::Minus, right } if is_it(left) => {
                            let x = self.value(right)?;
                            let nought = self.number(0);
                            let x = self.less(nought, x);
                            self.add(name, &x, &mut folded)?;
                        }
                        Expr::Call { name: called, args } if matches!(callee(self.lower.cg, called), "max" | "min" | "__sf_max_int" | "__sf_min_int") && args.len() == 2 && args.iter().any(is_it) => {
                            let x = self.value(if is_it(&args[0]) { &args[1] } else { &args[0] })?;
                            let (how, of) = self.most(&x, callee(self.lower.cg, called).contains("max"))?;
                            self.fold(name, how, of, None, &mut folded)?;
                        }
                        _ => return None,
                    }
                }
                IRNode::If { cond, then_branch, else_branch: None } => {
                    let then: Vec<&IRNode> = then_branch.iter().filter(|n| !marker(n)).collect();
                    let [IRNode::Assign { name, value }] = then[..] else { return None };
                    let is_it = |e: &Expr| matches!(e, Expr::Variable(v) if v == name);
                    match (cond, value) {
                        // (how many, or a sum of some)
                        (_, Expr::Binary { left, op: Token::Plus, right }) if is_it(left) || is_it(right) => {
                            let there = self.holds(cond)?;
                            let added = if is_it(left) { right } else { left };
                            if CodeGen::constant(added) == Some(1) {
                                let of = self.many(there)?;
                                self.fold(name, Fold::Sum, of, None, &mut folded)?;
                            } else {
                                let (from, nulls) = (self.plan.values.len(), self.plan.nulls.len());
                                let x = self.value(added)?;
                                if !Lower::harmless(&self.plan, from) || self.plan.nulls.len() != nulls {
                                    return None;
                                }
                                let x = self.only(there, x)?;
                                self.add(name, &x, &mut folded)?;
                            }
                        }
                        (Expr::Binary { left, op, right }, _) => {
                            let greatest = match op {
                                Token::Greater | Token::GreaterEqual if is_it(right) && left.is_same(value) => true,
                                Token::Less | Token::LessEqual if is_it(left) && right.is_same(value) => true,
                                Token::Less | Token::LessEqual if is_it(right) && left.is_same(value) => false,
                                Token::Greater | Token::GreaterEqual if is_it(left) && right.is_same(value) => false,
                                _ => return None,
                            };
                            let x = self.value(value)?;
                            let (how, of) = self.most(&x, greatest)?;
                            self.fold(name, how, of, None, &mut folded)?;
                        }
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
        Some(())
    }

    /// `name = value`, one of the loop's own.
    fn give(&mut self, name: &'e str, value: &'e Expr) -> Option<()> {
        let x = self.value(value)?;
        let x = self.as_type(x, &self.lower.cg.types.var(name).resolved())?;
        match self.temps.iter_mut().find(|(t, _)| *t == name) {
            Some((_, was)) => *was = x,
            None => self.temps.push((name, x)),
        }
        Some(())
    }

    fn add(&mut self, name: &'e str, x: &Small, folded: &mut HashSet<&'e str>) -> Option<()> {
        let (of, more) = self.total(x)?;
        self.fold(name, Fold::Sum, of, more, folded)
    }

    fn fold(&mut self, name: &'e str, how: Fold, of: usize, more: Option<(u32, bool)>, folded: &mut HashSet<&'e str>) -> Option<()> {
        self.plan.folds.push((name, how, of));
        self.plan.after.push(totals::After { second: None, more });
        let fine = name != self.plan.counter && matches!(self.lower.vars.get(name), Some((Place::Reg(_), Ty::Int))) && folded.insert(name);
        fine.then_some(())
    }
}

impl Lower<'_, '_> {
    /// The loop with this condition, body and step as a kernel over bytes or 16-bit numbers (see the top of this file).
    pub(super) fn small_plan<'e>(&self, cond: &'e Option<Expr>, body: &'e [IRNode], step: &'e [IRNode]) -> Option<Plan<'e>> {
        if self.f.small {
            return None;
        }
        let (counter, limit, inclusive) = self.counted_up(cond, step)?;
        // (the size of what it reads or writes)
        let mut held = None;
        let mut see = |address: &Expr| held = held.or(small_size(&stored(self.cg.types, address)));
        for_exprs(body, &mut |e| {
            crate::backend::common::walk_expr(e, &mut |e| {
                if let Expr::Unary { op: Token::Star, expr } = e {
                    see(expr);
                }
            })
        });
        for node in body {
            if let IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, .. } = node {
                see(expr);
            }
        }
        let held = held?;
        let mut changed = HashSet::default();
        assigned_names(body, &mut changed);
        frames_touched(body, &mut changed);
        changed.insert(counter.clone());
        if self.is_ptr(limit) || !self.invariant(limit, &changed) {
            return None;
        }
        for lane in [1, 2, 4].into_iter().filter(|lane| *lane >= held) {
            let mut plan = Plan::new(counter, limit, inclusive);
            plan.size = held;
            let mut narrow = Narrow::new(self, plan, &changed, held, lane);
            if narrow.body(body).is_none() {
                continue;
            }
            let mut plan = narrow.plan;
            if plan.refs.is_empty() || plan.stores.is_empty() && plan.folds.is_empty() {
                return None;
            }
            plan.held = held;
            plan.turn_round(self.cg.cpu)?;
            plan.only_used();
            if !self.kept_apart(&plan) {
                continue;
            }
            (plan.size, plan.held, plan.lane) = (4, held, lane);
            return Some(plan);
        }
        None
    }

    /// `e`, a value that's the same all through a loop, over 32 bits in lanes of `lane` bytes.
    pub(super) fn repeated(&mut self, e: &Expr, lane: u8) -> Op {
        let value = self.expr(e);
        if lane == 4 {
            let v = self.reg(value, false);
            let dst = self.v(false);
            self.emit(Ins::Mov { dst, src: Op::R(v) });
            return Op::R(dst);
        }
        match self.narrow(value, false, lane) {
            Op::I(c) => Op::I(i64::from((c as u32).wrapping_mul(if lane == 1 { 0x0101_0101 } else { 0x0001_0001 }) as i32)),
            Op::R(v) => {
                let dst = self.v(false);
                self.emit(Ins::Bin { op: BinOp::Mul, wide: false, dst, a: v, b: Op::I(if lane == 1 { 0x0101_0101 } else { 0x0001_0001 }) });
                Op::R(dst)
            }
        }
    }

    /// A value over 32 bits as one over 64, twice the same.
    pub(super) fn doubled(&mut self, value: Op) -> Op {
        match value {
            Op::I(c) => Op::I(i64::from(c as u32).wrapping_mul(0x1_0000_0001)),
            Op::R(v) => {
                let (long, up, low, all) = (self.v(true), self.v(true), self.v(true), self.v(true));
                self.emit(Ins::Ext { dst: long, src: v });
                self.emit(Ins::Shift { left: true, wide: true, dst: up, a: long, count: Op::I(32) });
                self.emit(Ins::ShiftZeros { wide: true, dst: low, a: up, count: Op::I(32) });
                self.emit(Ins::Bin { op: BinOp::Or, wide: true, dst: all, a: up, b: Op::R(low) });
                Op::R(all)
            }
        }
    }

    /// Variable `v` = the greater (or less) of it and what a fold of `most` found, in `found`.
    pub(super) fn most_given(&mut self, v: V, found: V, most: Most) {
        let x = self.v(false);
        self.emit(Ins::Bin { op: BinOp::Add, wide: false, dst: x, a: found, b: Op::I(most.plus) });
        self.emit(Ins::Cmov { cc: if most.greatest { Cc::G } else { Cc::L }, wide: false, cmp: Cmp::Regs(x, Op::R(v)), dst: v, yes: x, no: v, long: false });
    }
}
