//! 128-bit whole numbers worked out in 64 bits where that's all it takes. Numbers with and without a sign put together are
//! 128 bits by their types (`x % n` of a `u64` and an int): the same value, whatever they hold, but few of them need
//! more than 64. From what each side can be (see `Lowering::span`), or because only the low 64 bits are asked for, most
//! are an instruction on 64 bits.

use super::*;

const SIGNED: (i128, i128) = (i64::MIN as i128, i64::MAX as i128);
const UNSIGNED: (i128, i128) = (0, u64::MAX as i128);

fn within(span: (i128, i128), room: (i128, i128)) -> bool {
    span.0 >= room.0 && span.1 <= room.1
}

impl Lowering<'_> {
    /// The least and the greatest number a value of type `ty` can be, for a whole number of up to 64 bits.
    fn span_of(ty: &Ty) -> Option<(i128, i128)> {
        Some(match ty {
            Ty::Bool => (0, 1),
            Ty::U8 => (0, 0xFF),
            Ty::I8 => (-0x80, 0x7F),
            Ty::U16 => (0, 0xFFFF),
            Ty::I16 => (-0x8000, 0x7FFF),
            Ty::Char => (0, 0x10_FFFF),
            Ty::Int => (i128::from(i32::MIN), i128::from(i32::MAX)),
            Ty::U32 => (0, i128::from(u32::MAX)),
            Ty::I64 => SIGNED,
            Ty::U64 => UNSIGNED,
            _ => return None,
        })
    }

    /// The least and the greatest number `e` can be, from its type and how it's worked out. `None` where that's not known, or
    /// is more than 64 bits hold.
    fn span(&self, e: &Expr) -> Option<(i128, i128)> {
        let ty = self.types.of(e);
        let by_type = Self::span_of(&ty);
        let made = self.span_made(e, &ty);
        // (what doesn't fit in the type goes around in it)
        match (made, by_type) {
            (Some(made), Some(room)) if within(made, room) => Some(made),
            (Some(made), None) if ty == Ty::I128 && (within(made, SIGNED) || within(made, UNSIGNED)) => Some(made),
            (_, room) => room,
        }
    }

    fn span_made(&self, e: &Expr, ty: &Ty) -> Option<(i128, i128)> {
        if let Some(n) = Self::written(e) {
            return Some((n, n));
        }
        if !(ty.is_integer() || *ty == Ty::Char) {
            return None;
        }
        match e {
            Expr::At { expr, .. } => self.span_made(expr, ty),
            Expr::Cast { expr, .. } if self.types.of(expr).is_integer() => self.span(expr),
            Expr::Binary { left, op, right } => {
                let (a, b) = (self.span(left)?, self.span(right)?);
                let corners = |f: &dyn Fn(i128, i128) -> Option<i128>| -> Option<(i128, i128)> {
                    let all = [f(a.0, b.0)?, f(a.0, b.1)?, f(a.1, b.0)?, f(a.1, b.1)?];
                    Some((*all.iter().min()?, *all.iter().max()?))
                };
                match op {
                    Token::Plus => corners(&|x, y| x.checked_add(y)),
                    Token::Minus => corners(&|x, y| x.checked_sub(y)),
                    Token::Star => corners(&|x, y| x.checked_mul(y)),
                    Token::IntDiv if b.0 > 0 => corners(&|x, y| x.checked_div(y)),
                    Token::Percent => {
                        let most = b.0.abs().max(b.1.abs()) - 1;
                        Some((if a.0 >= 0 { 0 } else { a.0.max(-most) }, a.1.min(most).max(0)))
                    }
                    Token::Shr if b.0 >= 0 && b.1 < 64 => corners(&|x, y| Some(x >> y)),
                    Token::Ampersand if a.0 >= 0 && b.0 >= 0 => Some((0, a.1.min(b.1))),
                    Token::Ampersand if a.0 >= 0 => Some((0, a.1)),
                    Token::Ampersand if b.0 >= 0 => Some((0, b.1)),
                    Token::Pipe | Token::Caret if a.0 >= 0 && b.0 >= 0 => Some((0, (a.1.max(b.1) + 1).checked_next_power_of_two_signed()? - 1)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// `e`, of 128 bits by its type, with its low 64 bits right: a number of 64 bits, worked out with no more where that's
    /// possible.
    fn low_64(&mut self, e: &Expr) -> Expr {
        let ty = self.types.of(e);
        if ty != Ty::I128 {
            let to = if ty.is_unsigned() { Ty::U64 } else { Ty::I64 };
            return self.convert(e, &to);
        }
        match self.in_64(e) {
            Some((value, _)) => value,
            None => self.expr(e),
        }
    }

    /// `e`, an `i128` by its type, worked out in 64 bits: its low 64 (all there is to it where `span` says so), and the type
    /// that has them. `None` where that takes more.
    pub(super) fn in_64(&mut self, e: &Expr) -> Option<(Expr, Ty)> {
        if let Some(n) = Self::written(e) {
            let ty = if within((n, n), SIGNED) { Ty::I64 } else { Ty::U64 };
            return Some((self.wide_constant(n, &ty), ty));
        }
        let of = |span: Option<(i128, i128)>| if span.is_some_and(|s| !within(s, SIGNED)) { Ty::U64 } else { Ty::I64 };
        match e {
            Expr::At { expr, at } if matches!(&**expr, Expr::Binary { op: Token::IntDiv | Token::Percent, .. }) => self.divided_64(expr, at),
            Expr::At { expr, .. } => self.in_64(expr),
            Expr::Cast { expr, ty: Type::I128 } if self.types.of(expr).is_integer() => {
                let ty = of(self.span(expr));
                Some((self.low_64(expr), ty))
            }
            Expr::Binary { op: Token::IntDiv | Token::Percent, .. } => self.divided_64(e, ""),
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus | Token::Star | Token::Ampersand | Token::Pipe | Token::Caret), right } => {
                let (l, r) = self.types.sides(left, right);
                if !l.is_integer() || !r.is_integer() {
                    return None;
                }
                let ty = of(self.span(e));
                let (a, b) = (self.low_64(left), self.low_64(right));
                let out = self.wide_temp();
                let name = match op {
                    Token::Plus => "add",
                    Token::Minus => "sub",
                    Token::Star => "mul",
                    Token::Ampersand => "and",
                    Token::Pipe => "or",
                    _ => "xor",
                };
                Some((self.wide(name, &ty, vec![a, b, out]), ty))
            }
            Expr::Binary { left, op: Token::Shr, right } => {
                let span = self.span(left)?;
                if !within(self.span(right)?, (0, 63)) {
                    return None;
                }
                let ty = of(Some(span));
                let (a, count) = (self.low_64(left), self.convert(right, &Ty::Int));
                let out = self.wide_temp();
                Some((self.wide("shr", &ty, vec![a, count, out, int(i64::from(ty == Ty::I64))]), ty))
            }
            _ => None,
        }
    }

    /// A division or a remainder (`e`, written at `at`) of numbers that 64 bits hold.
    fn divided_64(&mut self, e: &Expr, at: &str) -> Option<(Expr, Ty)> {
        let Expr::Binary { left, op, right } = e else { return None };
        let (a, b) = (self.span(left)?, self.span(right)?);
        let rest = *op == Token::Percent;
        let ty = if within(a, UNSIGNED) && within(b, UNSIGNED) {
            Ty::U64
        } else if within(a, SIGNED) && within(b, SIGNED) && a.0 > SIGNED.0 {
            Ty::I64
        } else if rest && within(a, UNSIGNED) && within(b, SIGNED) {
            // (what's left has the first's sign, none: that of the second makes no difference)
            Ty::U64
        } else {
            return None;
        };
        let message = Expr::Literal(Literal::String(format!("error: division by zero at {at}\\n").into()));
        let x = self.low_64(left);
        let mut y = self.low_64(right);
        if ty == Ty::U64 && b.0 < 0 {
            // (its size: turned over and one more if it's below 0, `(y ^ s) - s` with all of `s` its sign)
            let i64s = &Ty::I64;
            let (nothing, kept) = (self.wide_constant(0, i64s), self.wide_kept(i64s));
            let sign = |l: &mut Self| {
                let out = l.wide_temp();
                l.wide("shr", i64s, vec![kept.clone(), int(63), out, int(1)])
            };
            let y_kept = self.wide("or", i64s, vec![y, nothing, kept.clone()]);
            let (first, out) = (sign(self), self.wide_temp());
            let turned = self.wide("xor", i64s, vec![y_kept, first, out]);
            let (second, out) = (sign(self), self.wide_temp());
            y = self.wide("sub", i64s, vec![turned, second, out]);
        }
        let out = self.wide_temp();
        Some((self.wide("div", &ty, vec![x, y, out, int(i64::from(ty == Ty::I64)), int(i64::from(rest)), message]), ty))
    }

    /// Whether the value of `e`, an `i128` by its type, is one 64 bits hold: the type of 64 that does.
    fn all_in_64(&self, e: &Expr) -> Option<Ty> {
        self.span(e).map(|span| if within(span, SIGNED) { Ty::I64 } else { Ty::U64 })
    }

    /// `e`, an `i128` by its type, as a value of type `to`, if that takes no more than 64 bits to work out: for a whole number
    /// of up to 64 the low ones are enough; for any other all of it has to be in them.
    pub(super) fn converted_from_64(&mut self, e: &Expr, to: &Ty) -> Option<Expr> {
        let whole = to.is_integer() && to.parts() <= 2;
        if !whole && self.all_in_64(e).is_none() {
            return None;
        }
        let (value, ty) = self.in_64(e)?;
        Some(self.converted(value, &ty, to))
    }

    /// The type of 64 bits (or an int) `left` and `right`, one with a sign and one without, are compared as: one that holds
    /// both.
    pub(super) fn compared_as(&self, left: &Expr, right: &Expr) -> Option<Ty> {
        let (a, b) = (self.span(left)?, self.span(right)?);
        if within(a, SIGNED) && within(b, SIGNED) {
            Some(Ty::I64)
        } else if within(a, UNSIGNED) && within(b, UNSIGNED) {
            Some(Ty::U64)
        } else {
            None
        }
    }
}

/// The next power of 2 at or above a number above 0.
trait PowerOfTwo {
    fn checked_next_power_of_two_signed(self) -> Option<i128>;
}
impl PowerOfTwo for i128 {
    fn checked_next_power_of_two_signed(self) -> Option<i128> {
        u128::try_from(self).ok()?.checked_next_power_of_two().and_then(|n| i128::try_from(n).ok())
    }
}
