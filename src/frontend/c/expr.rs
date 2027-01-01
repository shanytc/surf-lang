//! C's expressions, read and worked out at once: what one does (`x = 1`, `p++`) goes before the statement it's in, in the
//! order C gives it, and what's left is a value with nothing else to it.

use std::sync::Arc;

use super::lex::{w, Tok, K, P};
use super::types::*;
use super::value::*;
use super::{Problem, Reader, Sym, R, St};
use crate::frontend::clib;
use crate::frontend::lower::CALL_CODE;
use crate::frontend::{Expr, IRNode, Literal, Part, Token, Type};

/// How tightly a sign between two values binds.
pub fn level(t: &Tok) -> Option<(u8, P)> {
    if t.k != K::Punct {
        return None;
    }
    const LEVELS: [(P, u8); 18] = [
        (P::OrOr, 1), (P::AndAnd, 2), (P::Or, 3), (P::Xor, 4), (P::And, 5), (P::Eq, 6), (P::Ne, 6), (P::Lt, 7), (P::Gt, 7), (P::Le, 7), (P::Ge, 7),
        (P::Shl, 8), (P::Shr, 8), (P::Add, 9), (P::Sub, 9), (P::Mul, 10), (P::Div, 10), (P::Rem, 10),
    ];
    LEVELS.iter().find(|(p, _)| *p as u32 == t.v).map(|(p, level)| (*level, *p))
}

/// The value of a whole number as written, whether it's written as one without a sign, and how many `l`s it has.
pub fn whole_number(text: &str) -> Option<(u64, bool, u8)> {
    let lower = text.to_ascii_lowercase().replace('\'', "");
    let (digits, base) = match lower.as_bytes() {
        [b'0', b'x', ..] => (&lower[2..], 16),
        [b'0', b'b', ..] => (&lower[2..], 2),
        [b'0', _, ..] => (&lower[1..], 8),
        _ => (&lower[..], 10),
    };
    let end = digits.find(|c: char| !c.is_digit(if base == 16 { 16 } else { 10 })).unwrap_or(digits.len());
    let (digits, suffix) = digits.split_at(end);
    // (`0u`: the 0 is all there is of it)
    let n = if digits.is_empty() && base == 8 { 0 } else { u64::from_str_radix(digits, base).ok()? };
    let (unsigned, longs) = match suffix {
        "" => (false, 0),
        "u" => (true, 0),
        "l" => (false, 1),
        "ul" | "lu" => (true, 1),
        "ll" | "i64" => (false, 2),
        "ull" | "llu" | "ui64" => (true, 2),
        _ => return None,
    };
    Some((n, unsigned, longs))
}

/// A float as written: its value, and whether it's a `float`.
fn float_number(text: &str) -> Option<(f64, Ty)> {
    let lower = text.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix("0x") {
        let (mantissa, power) = hex.split_once('p')?;
        let (power, ty) = match power.strip_suffix(['f', 'l']) {
            Some(rest) => (rest, if power.ends_with('f') { FLOAT } else { LDOUBLE }),
            None => (power, DOUBLE),
        };
        let (whole, part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let mut x = 0f64;
        for c in whole.chars().chain(part.chars()) {
            x = x * 16.0 + f64::from(c.to_digit(16)?);
        }
        return Some((x * 2f64.powi(power.parse::<i32>().ok()? - 4 * part.len() as i32), ty));
    }
    let (digits, ty) = match lower.as_bytes().last() {
        Some(b'f') => (&lower[..lower.len() - 1], FLOAT),
        Some(b'l') => (&lower[..lower.len() - 1], LDOUBLE),
        _ => (&lower[..], DOUBLE),
    };
    if ty == FLOAT {
        return digits.parse::<f32>().ok().map(|x| (f64::from(x), ty));
    }
    digits.parse::<f64>().ok().map(|x| (x, ty))
}

/// The bytes between the quotes of a text or character, its escapes read; `wide`: how many bytes each of its characters has.
pub fn unquoted(spelling: &[u8]) -> (Vec<u8>, usize) {
    let start = spelling.iter().position(|b| matches!(b, b'"' | b'\'')).unwrap_or(0);
    let wide = match &spelling[..start] {
        b"L" => super::WCHAR,
        b"u" => 2,
        b"U" => 4,
        _ => 1,
    };
    let s = &spelling[start + 1..spelling.len() - 1];
    let mut out = Vec::with_capacity(s.len() + 1);
    let put = |out: &mut Vec<u8>, c: u32| match wide {
        1 => out.push(c as u8),
        n => out.extend_from_slice(&c.to_le_bytes()[..n]),
    };
    let mut i = 0;
    while i < s.len() {
        if s[i] != b'\\' {
            if wide == 1 || s[i] < 0x80 {
                put(&mut out, u32::from(s[i]));
                i += 1;
            } else {
                let len = (2..=4).find(|n| s.get(i..i + n).is_some_and(|b| std::str::from_utf8(b).is_ok()));
                let Some(len) = len else {
                    put(&mut out, u32::from(s[i]));
                    i += 1;
                    continue;
                };
                let c = std::str::from_utf8(&s[i..i + len]).ok().and_then(|t| t.chars().next()).unwrap_or('?');
                character(&mut out, c, wide);
                i += len;
            }
            continue;
        }
        i += 1;
        let c = s.get(i).copied().unwrap_or(b'\\');
        i += 1;
        let digits = |from: usize, most: usize, base: u32| s[from.min(s.len())..].iter().take(most).take_while(|b| (**b as char).is_digit(base)).count();
        let number = |from: usize, n: usize, base: u32| s[from..from + n].iter().fold(0u32, |all, b| all.wrapping_mul(base).wrapping_add((*b as char).to_digit(base).unwrap_or(0)));
        let code = match c {
            b'n' => 10,
            b't' => 9,
            b'r' => 13,
            b'a' => 7,
            b'b' => 8,
            b'f' => 12,
            b'v' => 11,
            b'e' => 27,
            b'0'..=b'7' => {
                let n = digits(i - 1, 3, 8);
                let code = number(i - 1, n, 8);
                i += n - 1;
                code
            }
            b'x' => {
                let n = digits(i, usize::MAX, 16);
                let code = number(i, n, 16);
                i += n;
                code
            }
            b'u' | b'U' => {
                let n = digits(i, if c == b'u' { 4 } else { 8 }, 16);
                let code = number(i, n, 16);
                i += n;
                character(&mut out, char::from_u32(code).unwrap_or('?'), wide);
                continue;
            }
            c => u32::from(c),
        };
        put(&mut out, code);
    }
    (out, wide)
}

/// Character `c` in a text whose characters have `wide` bytes each.
fn character(out: &mut Vec<u8>, c: char, wide: usize) {
    match wide {
        1 => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        2 => c.encode_utf16(&mut [0; 2]).iter().for_each(|u| out.extend_from_slice(&u.to_le_bytes())),
        _ => out.extend_from_slice(&(c as u32).to_le_bytes()),
    }
}

/// What a character written in the program is, as an int.
pub fn char_value(spelling: &[u8]) -> Option<i64> {
    let (bytes, wide) = unquoted(spelling);
    if wide > 1 {
        let mut all = [0; 4];
        all[..wide].copy_from_slice(bytes.get(..wide)?);
        return Some(i64::from(u32::from_le_bytes(all)));
    }
    match bytes[..] {
        [] => None,
        [one] => Some(i64::from(one as i8)),
        _ => Some(i64::from(bytes.iter().fold(0i32, |all, b| all << 8 | i32::from(*b)))),
    }
}

impl Reader<'_> {
    /// An expression, commas in it too.
    pub fn expression(&mut self) -> R<E> {
        self.within_own(|r| {
            let mut e = r.assignment()?;
            while r.eat(P::Comma) {
                r.unused(e);
                e = r.assignment()?;
            }
            Ok(e)
        })
    }

    /// An expression whose value is a condition: 1 or 0. What it does is done before, all of it.
    pub fn condition(&mut self) -> R<Expr> {
        let e = self.expression()?;
        let e = self.decayed(e);
        if !self.types.is_scalar(e.ty) {
            return Err(self.wrong(e.at, format!("a condition is a number or an address, not `{}`", self.type_name(e.ty))));
        }
        let truth = self.truth(&e);
        let e = self.settled(E { v: V::Truth(truth), ty: INT, at: e.at });
        Ok(match e.v {
            V::Truth(x) => x,
            _ => {
                let value = self.value(&e);
                binary(value, Token::BangEqual, int(0))
            }
        })
    }

    /// A whole number known now (an array's size, a `case`).
    pub fn constant(&mut self) -> R<i64> {
        let at = self.tok().at;
        let e = self.choice()?;
        match e.v {
            V::Int(n) if self.types.is_integer(e.ty) => Ok(n),
            _ => Err(self.wrong(at, "this has to be a whole number that's known when the program is built")),
        }
    }

    pub fn assignment(&mut self) -> R<E> {
        let left = self.choice()?;
        let t = self.tok();
        if t.k != K::Punct || !(P::Set as u32..=P::ShrSet as u32).contains(&t.v) {
            return Ok(left);
        }
        self.i += 1;
        // (what's on the right is used, whatever's done with what's on the left)
        self.depth += 1;
        let right = self.assignment();
        self.depth -= 1;
        let right = right?;
        if t.is(P::Set) {
            self.changeable(&left, t.at)?;
            let right = self.given(right, left.ty, "assigned")?;
            return Ok(self.assigned(left, right));
        }
        let op = match t.v {
            v if v == P::AddSet as u32 => P::Add,
            v if v == P::SubSet as u32 => P::Sub,
            v if v == P::MulSet as u32 => P::Mul,
            v if v == P::DivSet as u32 => P::Div,
            v if v == P::RemSet as u32 => P::Rem,
            v if v == P::AndSet as u32 => P::And,
            v if v == P::OrSet as u32 => P::Or,
            v if v == P::XorSet as u32 => P::Xor,
            v if v == P::ShlSet as u32 => P::Shl,
            _ => P::Shr,
        };
        self.changeable(&left, t.at)?;
        let left = self.steady(left);
        if let V::Shared(_, true) = left.v {
            return Ok(self.atomic_step(op, &left, right, t.at)?.1);
        }
        let new = self.arithmetic(op, left.clone(), right, t.at)?;
        let new = self.converted(new, left.ty);
        Ok(self.assigned(left, new))
    }

    /// `right`, of `left`'s type, is written to it; what that gives.
    fn assigned(&mut self, left: E, right: E) -> E {
        let left = self.steady(left);
        if let V::Shared(..) = left.v {
            // (what's written, not what's there then)
            let unused = self.ends_here();
            let right = if unused { right } else { self.kept(right) };
            self.write(&left, &right);
            return if unused { self.e(V::Nothing, VOID, left.at) } else { right };
        }
        // (`a = b = c`: what's written is worked out once)
        let simple = matches!(right.v, V::Int(_) | V::Float(_)) || matches!(&right.v, V::Var(_)) || self.types.in_memory(left.ty);
        let again = !simple && !matches!(left.v, V::Var(_)) && !self.ends_here();
        let right = if again { self.kept(right) } else { right };
        self.write(&left, &right);
        match right.v {
            V::Int(_) | V::Float(_) if !matches!(left.v, V::Bits(..)) => right,
            V::Var(_) if again => right,
            _ => left,
        }
    }

    /// Whether nothing's made of the value of what was just read: the statement, or this part of it, ends here.
    pub fn ends_here(&self) -> bool {
        let t = self.tok();
        self.statement && self.depth == 0 && (t.is(P::Semi) || t.is(P::Comma) || t.is(P::RParen))
    }

    fn changeable(&mut self, e: &E, at: u32) -> R<()> {
        if matches!(e.v, V::Var(_) | V::Bits(..) | V::Shared(..)) || matches!(e.v, V::Mem(_)) && !self.types.is_array(e.ty) && !self.types.is_function(e.ty) {
            return Ok(());
        }
        Err(self.wrong(at, "what's on the left isn't something a value can be put in"))
    }

    /// `e`, given to something of type `to`: converted, if C does that by itself.
    pub fn given(&mut self, e: E, to: Ty, how: &str) -> R<E> {
        let to = self.types.plain(to);
        let e = self.decayed(e);
        let at = e.at;
        if e.ty == to {
            return Ok(e);
        }
        let types = &self.types;
        let fits = if types.is_record(to) || types.is_record(e.ty) {
            types.same(e.ty, to)
        } else if types.is_pointer(to) {
            // (from another address or a number: what compilers only warn of)
            types.is_pointer(e.ty) || types.is_integer(e.ty)
        } else {
            types.is_scalar(e.ty) && !(types.is_float(to) && types.is_pointer(e.ty)) || to == VOID
        };
        if !fits {
            return Err(self.wrong(at, format!("a `{}` can't be {how} to a `{}`", self.type_name(e.ty), self.type_name(to))));
        }
        Ok(self.converted(e, to))
    }

    /// `a ? b : c`, or anything that binds tighter.
    pub fn choice(&mut self) -> R<E> {
        self.within_own(|r| r.choice_of())
    }

    fn choice_of(&mut self) -> R<E> {
        let cond = self.binary(1)?;
        if !self.tok().is(P::Question) {
            return Ok(cond);
        }
        let at = self.tok().at;
        self.i += 1;
        let cond = self.decayed(cond);
        if !self.types.is_scalar(cond.ty) {
            return Err(self.wrong(cond.at, format!("a condition is a number or an address, not `{}`", self.type_name(cond.ty))));
        }
        let cond = self.settled(cond);
        let truth = self.truth(&cond);
        self.depth += 1;
        let outer = std::mem::take(&mut self.out);
        // (GNU's `a ?: b`: a itself)
        let itself = self.tok().is(P::Colon);
        let yes = if itself { Ok(cond.clone()) } else { self.expression() };
        let yes = yes.map(|e| self.decayed(e)).map(|e| self.settled(e));
        let yes_out = std::mem::take(&mut self.out);
        let read = match yes {
            Ok(yes) => self.want(P::Colon).and_then(|()| self.choice()).map(|no| (yes, no)),
            Err(e) => Err(e),
        };
        let read = read.map(|(yes, no)| {
            let no = self.decayed(no);
            (yes, self.settled(no))
        });
        let no_out = std::mem::replace(&mut self.out, outer);
        self.depth -= 1;
        let (yes, no) = read?;
        let types = &self.types;
        let ty = if types.is_number(yes.ty) && types.is_number(no.ty) {
            types.common(yes.ty, no.ty)
        } else if yes.ty == VOID || no.ty == VOID {
            VOID
        } else if types.is_pointer(yes.ty) && types.is_pointer(no.ty) {
            // (a null is of the other's type; `void *` wins else)
            let null = |e: &E| matches!(e.v, V::Int(0));
            if null(&yes) || !null(&no) && types.target(no.ty) == Some(VOID) { no.ty } else { yes.ty }
        } else if types.is_pointer(yes.ty) {
            yes.ty
        } else if types.is_pointer(no.ty) || types.same(yes.ty, no.ty) {
            no.ty
        } else {
            return Err(self.wrong(at, format!("the two sides of `:` don't go together: `{}` and `{}`", self.type_name(yes.ty), self.type_name(no.ty))));
        };
        // (known now)
        if let Expr::Literal(Literal::Int(n)) = truth {
            let (e, out) = if n != 0 { (yes, yes_out) } else { (no, no_out) };
            self.out.extend(out);
            return Ok(self.converted(e, ty));
        }
        let mut side = |e: E, out: Vec<St>| {
            let outer = std::mem::replace(&mut self.out, out);
            let e = self.converted(e, ty);
            (e, std::mem::replace(&mut self.out, outer))
        };
        if ty == VOID {
            // (`converted` lets go of what a side does: it's done here)
            let mut part = |e: E, out: Vec<St>| {
                let outer = std::mem::replace(&mut self.out, out);
                self.unused(e);
                std::mem::replace(&mut self.out, outer)
            };
            let (yes, no) = (part(yes, yes_out), part(no, no_out));
            if !yes.is_empty() || !no.is_empty() {
                self.out.push(St::If(truth, yes, no));
            }
            return Ok(self.e(V::Nothing, VOID, at));
        }
        let ((yes, mut yes_out), (no, mut no_out)) = (side(yes, yes_out), side(no, no_out));
        let record = self.types.in_memory(ty);
        if yes_out.is_empty() && no_out.is_empty() {
            let (a, b) = (self.value(&yes), self.value(&no));
            let chosen = Expr::Ternary { cond: Part::new(truth), then: Part::new(a), otherwise: Part::new(b) };
            let v = if record {
                let of = self.types.pointee(ty);
                V::Mem(Addr { base: Base::At(chosen, of), off: 0 })
            } else {
                V::Val(chosen)
            };
            return Ok(self.e(v, ty, at));
        }
        let holds = if record { pointer(self.types.pointee(ty)) } else { self.types.ir(ty) };
        let name = self.temp(holds);
        let (a, b) = (self.value(&yes), self.value(&no));
        yes_out.push(St::Node(IRNode::Assign { name, value: a }));
        no_out.push(St::Node(IRNode::Assign { name, value: b }));
        self.out.push(St::If(truth, yes_out, no_out));
        let v = if record {
            let of = self.types.pointee(ty);
            V::Mem(Addr { base: Base::At(var(name), of), off: 0 })
        } else {
            V::Var(name)
        };
        Ok(self.e(v, ty, at))
    }

    fn binary(&mut self, least: u8) -> R<E> {
        self.within_own(|r| r.binary_of(least))
    }

    fn binary_of(&mut self, least: u8) -> R<E> {
        let mut a = self.unary()?;
        loop {
            let t = self.tok();
            let Some((level, op)) = level(&t).filter(|(level, _)| *level >= least) else { return Ok(a) };
            self.i += 1;
            if matches!(op, P::AndAnd | P::OrOr) {
                a = self.both(a, op, level, t.at)?;
                continue;
            }
            self.depth += 1;
            let b = self.binary(level + 1);
            self.depth -= 1;
            a = self.arithmetic(op, a, b?, t.at)?;
        }
    }

    /// `a && b`, `a || b`: b only if a doesn't say it all.
    fn both(&mut self, a: E, op: P, level: u8, at: u32) -> R<E> {
        let and = op == P::AndAnd;
        let a = self.decayed(a);
        if !self.types.is_scalar(a.ty) {
            return Err(self.wrong(a.at, format!("`{}` isn't a condition", self.type_name(a.ty))));
        }
        let left = self.truth(&a);
        let a = self.settled(E { v: V::Truth(left), ty: INT, at: a.at });
        let left = self.truth(&a);
        let outer = std::mem::take(&mut self.out);
        self.depth += 1;
        let b = self.binary(level + 1).map(|b| self.decayed(b));
        self.depth -= 1;
        let read = match b {
            Ok(b) if !self.types.is_scalar(b.ty) => Err(self.wrong(b.at, format!("`{}` isn't a condition", self.type_name(b.ty)))),
            Ok(b) => {
                let truth = self.truth(&b);
                let b = self.settled(E { v: V::Truth(truth), ty: INT, at });
                Ok(self.truth(&b))
            }
            Err(e) => Err(e),
        };
        let mut out = std::mem::replace(&mut self.out, outer);
        let right = read?;
        if let Expr::Literal(Literal::Int(n)) = left {
            // (the left says it all, or nothing)
            if (n != 0) != and {
                return Ok(self.e(V::Int(i64::from(!and)), INT, at));
            }
            self.out.extend(out);
            let v = if let Expr::Literal(Literal::Int(n)) = right { V::Int(n) } else { V::Truth(right) };
            return Ok(self.e(v, INT, at));
        }
        if out.is_empty() {
            return Ok(self.e(V::Truth(binary(left, if and { Token::AndAnd } else { Token::OrOr }, right)), INT, at));
        }
        let name = self.temp(Type::Int);
        self.put(IRNode::Assign { name, value: int(i64::from(!and)) });
        out.push(St::Node(IRNode::Assign { name, value: cast(right, Type::Int) }));
        let (yes, no) = if and { (out, Vec::new()) } else { (Vec::new(), out) };
        self.out.push(St::If(left, yes, no));
        Ok(self.e(V::Var(name), INT, at))
    }

    /// `a op b`, for a sign between two values other than `&&` and `||`.
    pub fn arithmetic(&mut self, op: P, a: E, b: E, at: u32) -> R<E> {
        let (a, b) = (self.decayed(a), self.decayed(b));
        if self.types.lanes(a.ty).is_some() || self.types.lanes(b.ty).is_some() {
            return self.vector_arithmetic(op, a, b, at);
        }
        let (pa, pb) = (self.types.is_pointer(a.ty), self.types.is_pointer(b.ty));
        let compares = matches!(op, P::Eq | P::Ne | P::Lt | P::Gt | P::Le | P::Ge);
        let token = match op {
            P::Add => Token::Plus,
            P::Sub => Token::Minus,
            P::Mul => Token::Star,
            P::Div => Token::Slash,
            P::Rem => Token::Percent,
            P::And => Token::Ampersand,
            P::Or => Token::Pipe,
            P::Xor => Token::Caret,
            P::Shl => Token::Shl,
            P::Shr => Token::Shr,
            P::Eq => Token::EqualEqual,
            P::Ne => Token::BangEqual,
            P::Lt => Token::Less,
            P::Gt => Token::Greater,
            P::Le => Token::LessEqual,
            _ => Token::GreaterEqual,
        };
        let no = |r: &Self| {
            let sign = super::lex::sign_text(op as u32);
            r.wrong(at, format!("`{sign}` doesn't work on a `{}` and a `{}`", r.type_name(a.ty), r.type_name(b.ty)))
        };
        if pa || pb {
            if compares && (pa || self.types.is_integer(a.ty)) && (pb || self.types.is_integer(b.ty)) {
                if let (V::Int(x), V::Int(y)) = (&a.v, &b.v) {
                    let (x, y) = (*x as u64, *y as u64);
                    return Ok(self.e(V::Int(i64::from(compared(op, x.cmp(&y)))), INT, at));
                }
                // (what's somewhere isn't nowhere)
                let there = |e: &E| matches!(&e.v, V::Ptr(Addr { base: Base::Var(..) | Base::Function(_) | Base::Text(_), .. }));
                if there(&a) && matches!(b.v, V::Int(0)) || there(&b) && matches!(a.v, V::Int(0)) {
                    return Ok(self.e(V::Int(i64::from(op == P::Ne)), INT, at));
                }
                let any = self.types.pointer(VOID);
                let (a, b) = (self.converted(a, any), self.converted(b, any));
                let (a, b) = (self.value(&a), self.value(&b));
                return Ok(self.e(V::Truth(binary(a, token, b)), INT, at));
            }
            if op == P::Add && pa && self.types.is_integer(b.ty) || op == P::Sub && pa && self.types.is_integer(b.ty) {
                return self.moved(a, b, op == P::Sub, at);
            }
            if op == P::Add && pb && self.types.is_integer(a.ty) {
                return self.moved(b, a, false, at);
            }
            if op == P::Sub && pa && pb {
                let to = self.types.target(a.ty).unwrap_or(VOID);
                let size = if to == VOID { 1 } else { self.types.size(to).unwrap_or(1).max(1) };
                if let (V::Ptr(x), V::Ptr(y)) = (&a.v, &b.v) {
                    let same = match (&x.base, &y.base) {
                        (Base::Var(x, ..), Base::Var(y, ..)) => x == y,
                        (Base::Zero, Base::Zero) => true,
                        (Base::At(x, _), Base::At(y, _)) => x.is_same(y) && !calls(x),
                        _ => false,
                    };
                    if same {
                        return Ok(self.e(V::Int((x.off - y.off) / size), self.difference, at));
                    }
                }
                let ty = self.difference;
                let (a, b) = (self.converted(a, ty), self.converted(b, ty));
                let apart = binary(self.value(&a), Token::Minus, self.value(&b));
                let count = if size == 1 {
                    apart
                } else if size.count_ones() == 1 {
                    binary(apart, Token::Shr, int(i64::from(size.trailing_zeros())))
                } else {
                    binary(apart, Token::IntDiv, self.number(size, ty))
                };
                return Ok(self.e(V::Val(count), ty, at));
            }
            return Err(no(self));
        }
        if !self.types.is_number(a.ty) || !self.types.is_number(b.ty) {
            return Err(no(self));
        }
        let whole = self.types.is_integer(a.ty) && self.types.is_integer(b.ty);
        if !whole && matches!(op, P::Rem | P::And | P::Or | P::Xor | P::Shl | P::Shr) {
            return Err(no(self));
        }
        if matches!(op, P::Shl | P::Shr) {
            let ty = self.types.promoted(a.ty);
            let a = self.converted(a, ty);
            let bits = self.types.size(ty).unwrap_or(4) * 8;
            if let (V::Int(x), V::Int(n)) = (&a.v, &b.v) {
                let n = (*n & (bits - 1)) as u32;
                let shifted = match (op, self.types.is_unsigned(ty)) {
                    (P::Shl, _) => x << n,
                    (_, true) => (*x as u64 >> n) as i64,
                    _ => x >> n,
                };
                return Ok(self.e(V::Int(self.types.wrap(shifted, ty)), ty, at));
            }
            // (by how many, as an int)
            let by = self.converted(b, INT);
            let (a, by) = (self.value(&a), self.value(&by));
            return Ok(self.e(V::Val(binary(a, token, by)), ty, at));
        }
        let ty = self.types.common(a.ty, b.ty);
        let (a, b) = (self.converted(a, ty), self.converted(b, ty));
        let result = if compares { INT } else { ty };
        match (&a.v, &b.v) {
            (V::Int(x), V::Int(y)) => {
                let (x, y) = (*x, *y);
                let unsigned = self.types.is_unsigned(ty);
                let n = match op {
                    P::Add => x.wrapping_add(y),
                    P::Sub => x.wrapping_sub(y),
                    P::Mul => x.wrapping_mul(y),
                    P::Div | P::Rem if y == 0 => return Err(self.wrong(at, "a division by zero")),
                    P::Div if unsigned => (x as u64 / y as u64) as i64,
                    P::Rem if unsigned => (x as u64 % y as u64) as i64,
                    P::Div => x.wrapping_div(y),
                    P::Rem => x.wrapping_rem(y),
                    P::And => x & y,
                    P::Or => x | y,
                    P::Xor => x ^ y,
                    _ => i64::from(compared(op, if unsigned { (x as u64).cmp(&(y as u64)) } else { x.cmp(&y) })),
                };
                return Ok(self.e(V::Int(self.types.wrap(n, result)), result, at));
            }
            (V::Float(x), V::Float(y)) => {
                let (x, y) = (*x, *y);
                let single = |z: f64| if ty == FLOAT { f64::from(z as f32) } else { z };
                let v = match op {
                    P::Add => V::Float(single(x + y)),
                    P::Sub => V::Float(single(x - y)),
                    P::Mul => V::Float(single(x * y)),
                    P::Div => V::Float(single(x / y)),
                    P::Eq => V::Int(i64::from(x == y)),
                    P::Ne => V::Int(i64::from(x != y)),
                    P::Lt => V::Int(i64::from(x < y)),
                    P::Gt => V::Int(i64::from(x > y)),
                    P::Le => V::Int(i64::from(x <= y)),
                    _ => V::Int(i64::from(x >= y)),
                };
                return Ok(self.e(v, result, at));
            }
            // (nothing to do)
            (_, V::Int(0)) if matches!(op, P::Add | P::Sub | P::Or | P::Xor) => return Ok(a),
            (_, V::Int(1)) if matches!(op, P::Mul | P::Div) => return Ok(a),
            (V::Int(0), _) if matches!(op, P::Add | P::Or | P::Xor) => return Ok(b),
            (V::Int(1), _) if op == P::Mul => return Ok(b),
            _ => {}
        }
        // (`(a < b) == 0` and `!= 0`)
        if let (V::Truth(x), V::Int(0)) = (&a.v, &b.v)
            && matches!(op, P::Eq | P::Ne)
        {
            let v = if op == P::Ne { V::Truth(x.clone()) } else { V::Truth(binary(cast(x.clone(), Type::Int), Token::EqualEqual, int(0))) };
            return Ok(self.e(v, INT, at));
        }
        let token = if whole && op == P::Div { Token::IntDiv } else { token };
        let (a, b) = (self.value(&a), self.value(&b));
        let made = binary(a, token, b);
        Ok(self.e(if compares { V::Truth(made) } else { V::Val(made) }, result, at))
    }

    /// Address `p`, `n` further (or `back`).
    pub fn moved(&mut self, p: E, n: E, back: bool, at: u32) -> R<E> {
        let to = self.types.target(p.ty).unwrap_or(VOID);
        let size = match self.types.kind(to) {
            Kind::Function { .. } => 1,
            _ if to == VOID => 1,
            _ => match self.types.size(to) {
                Some(size) => size,
                None => return Err(self.wrong(at, format!("how big a `{}` is isn't known here", self.type_name(to)))),
            },
        };
        let ty = p.ty;
        if let V::Int(n) = n.v {
            let mut a = self.held(&p);
            a.off = a.off.wrapping_add(if back { n.wrapping_mul(size).wrapping_neg() } else { n.wrapping_mul(size) });
            let v = if let Base::Zero = a.base { V::Int(a.off) } else { V::Ptr(a) };
            return Ok(self.e(v, ty, at));
        }
        // (a number without a sign isn't taken for a negative one)
        let n = match n.ty {
            UINT | ULONG | ULLONG => {
                let wide = LLONG;
                self.converted(n, wide)
            }
            _ => n,
        };
        let n = self.value(&n);
        let of = self.types.pointee(to);
        let start = self.value(&p);
        let plus = if back { Token::Minus } else { Token::Plus };
        let there = if size == 0 { start } else { binary(start, plus, n) };
        Ok(self.e(V::Ptr(Addr { base: Base::At(there, of), off: 0 }), ty, at))
    }

    /// What address `e` points to.
    pub fn pointed(&mut self, e: E, at: u32) -> R<E> {
        let e = self.decayed(e);
        let Kind::Pointer(to) = *self.types.kind(e.ty) else {
            return Err(self.wrong(at, format!("this is a `{}`, not an address", self.type_name(e.ty))));
        };
        if to == VOID {
            return Ok(self.e(V::Nothing, VOID, at));
        }
        let a = self.held(&e);
        Ok(self.place(a, to, at))
    }

    // ---- one value ----

    pub fn unary(&mut self) -> R<E> {
        let t = self.tok();
        match t.k {
            K::Punct => {}
            K::Ident if matches!(t.v, w::SIZEOF | w::ALIGNOF) => return self.size_of(),
            K::Ident if t.v == w::EXTENSION => {
                self.i += 1;
                return self.unary();
            }
            _ => return self.postfix(),
        }
        let sign = |p: P| t.is(p);
        if sign(P::LParen) {
            if self.starts_type(&self.toks[self.i + 1]) {
                self.i += 1;
                let ty = self.type_name_here()?;
                self.want(P::RParen)?;
                if self.tok().is(P::LBrace) {
                    let e = self.compound(ty, t.at)?;
                    return self.suffixes(e);
                }
                let ty = self.types.plain(ty);
                self.depth += 1;
                let e = self.unary();
                self.depth -= 1;
                let e = self.decayed(e?);
                if ty == VOID {
                    self.unused(e);
                    return Ok(self.e(V::Nothing, VOID, t.at));
                }
                // (a vector as another of the same size: the same bits)
                let vectors = self.types.lanes(ty).is_some() && self.types.lanes(e.ty).is_some() && self.types.size(ty) == self.types.size(e.ty);
                if !vectors && !self.types.is_scalar(ty) && !self.types.same(ty, e.ty) || !self.types.is_scalar(e.ty) && !self.types.is_record(e.ty) {
                    return Err(self.wrong(t.at, format!("a `{}` can't be turned into a `{}`", self.type_name(e.ty), self.type_name(ty))));
                }
                // (a value now, not a place)
                let e = self.converted(e, ty);
                return Ok(match e.v {
                    V::Var(name) => self.e(V::Val(var(name)), ty, t.at),
                    v => self.e(v, ty, t.at),
                });
            }
            return self.postfix();
        }
        if sign(P::Inc) || sign(P::Dec) {
            self.i += 1;
            let e = self.unary()?;
            return self.stepped(e, sign(P::Dec), true, t.at);
        }
        if !(sign(P::And) || sign(P::Mul) || sign(P::Add) || sign(P::Sub) || sign(P::Tilde) || sign(P::Not)) {
            return self.postfix();
        }
        self.i += 1;
        self.depth += 1;
        let e = self.unary();
        self.depth -= 1;
        let e = e?;
        if sign(P::And) {
            return match e.v {
                V::Mem(a) => {
                    let ty = self.types.pointer(e.ty);
                    Ok(self.e(V::Ptr(a), ty, t.at))
                }
                V::Var(name) => {
                    let ty = self.types.pointer(e.ty);
                    let global = self.is_global(&name);
                    Ok(self.e(V::Ptr(Addr { base: Base::Var(name, e.ty, global), off: 0 }), ty, t.at))
                }
                V::Shared(a, atomic) => {
                    let of = self.types.as_shared(e.ty, atomic);
                    let ty = self.types.pointer(of);
                    Ok(self.e(V::Ptr(a), ty, t.at))
                }
                V::Nothing => Ok(e),
                _ => Err(self.wrong(t.at, "this has no address: it isn't kept anywhere")),
            };
        }
        if sign(P::Mul) {
            return self.pointed(e, t.at);
        }
        let e = self.decayed(e);
        if self.types.lanes(e.ty).is_some() {
            let op = if sign(P::Not) { P::Not } else if sign(P::Sub) { P::Sub } else if sign(P::Tilde) { P::Tilde } else { P::Add };
            return self.vector_unary(op, e, t.at);
        }
        if sign(P::Not) {
            if !self.types.is_scalar(e.ty) {
                return Err(self.wrong(t.at, format!("`!` doesn't work on a `{}`", self.type_name(e.ty))));
            }
            let truth = self.truth(&e);
            let v = match truth {
                Expr::Literal(Literal::Int(n)) => V::Int(i64::from(n == 0)),
                Expr::Binary { left, op: Token::BangEqual, right } => V::Truth(Expr::Binary { left, op: Token::EqualEqual, right }),
                Expr::Binary { left, op: Token::EqualEqual, right } => V::Truth(Expr::Binary { left, op: Token::BangEqual, right }),
                other => V::Truth(binary(cast(other, Type::Int), Token::EqualEqual, int(0))),
            };
            return Ok(self.e(v, INT, t.at));
        }
        if !self.types.is_number(e.ty) || sign(P::Tilde) && !self.types.is_integer(e.ty) {
            let sign = super::lex::sign_text(t.v);
            return Err(self.wrong(t.at, format!("`{sign}` doesn't work on a `{}`", self.type_name(e.ty))));
        }
        let ty = self.types.promoted(e.ty);
        let small = self.types.ir(e.ty) != self.types.ir(ty);
        let e = self.converted(e, ty);
        if sign(P::Add) {
            return Ok(match e.v {
                V::Var(name) => self.e(V::Val(var(name)), ty, t.at),
                _ => e,
            });
        }
        let v = match e.v {
            V::Int(n) => V::Int(self.types.wrap(if sign(P::Sub) { n.wrapping_neg() } else { !n }, ty)),
            V::Float(x) => V::Float(-x),
            _ => {
                let value = self.value(&e);
                let value = if small { cast(value, Type::Int) } else { value };
                V::Val(match (sign(P::Sub), self.types.is_float(ty)) {
                    (true, true) => unary(Token::Minus, value),
                    (true, false) => binary(self.number(0, ty), Token::Minus, value),
                    _ => binary(value, Token::Caret, self.number(self.types.wrap(-1, ty), ty)),
                })
            }
        };
        Ok(self.e(v, ty, t.at))
    }

    /// `++e`, `e++` and the two with `--`.
    fn stepped(&mut self, e: E, down: bool, first: bool, at: u32) -> R<E> {
        self.changeable(&e, at)?;
        let e = self.steady(e);
        let one = self.e(V::Int(1), INT, at);
        if let V::Shared(_, atomic) = e.v {
            let op = if down { P::Sub } else { P::Add };
            let (old, new) = if atomic {
                self.atomic_step(op, &e, one, at)?
            } else {
                let old = self.kept(e.clone());
                let new = self.arithmetic(op, old.clone(), one, at)?;
                let new = self.converted(new, e.ty);
                let new = self.kept(new);
                self.write(&e, &new);
                (old, new)
            };
            return Ok(if first { new } else { old });
        }
        let old = match &e.v {
            // (its value, read before)
            V::Var(name) => self.e(V::Val(var(*name)), e.ty, at),
            _ => e.clone(),
        };
        let new = self.arithmetic(if down { P::Sub } else { P::Add }, old, one, at)?;
        let new = self.converted(new, e.ty);
        if first || self.ends_here() {
            self.write(&e, &new);
            return Ok(e);
        }
        if let V::Var(name) = &e.v
            && self.is_private(name)
        {
            let value = self.value(&new);
            self.after.push(IRNode::Assign { name: *name, value });
            return Ok(e);
        }
        // (its value now, in a variable of its own: another may see it changed)
        let ty = self.types.ir(e.ty);
        let name = self.temp(ty);
        let value = self.value(&e);
        self.put(IRNode::Assign { name, value });
        let kept = self.e(V::Var(name), e.ty, at);
        let one = self.e(V::Int(1), INT, at);
        let new = self.arithmetic(if down { P::Sub } else { P::Add }, kept.clone(), one, at)?;
        let new = self.converted(new, e.ty);
        self.write(&e, &new);
        Ok(kept)
    }

    fn size_of(&mut self) -> R<E> {
        let t = self.tok();
        self.i += 1;
        let ty = if self.tok().is(P::LParen) && self.starts_type(&self.toks[self.i + 1]) {
            self.i += 1;
            let ty = self.type_name_here()?;
            self.want(P::RParen)?;
            if self.tok().is(P::LBrace) { self.unevaluated(|r| r.compound(ty, t.at).map(|e| e.ty))? } else { ty }
        } else {
            self.unevaluated(|r| r.unary().map(|e| e.ty))?
        };
        let n = if t.v == w::ALIGNOF {
            self.types.align(ty)
        } else {
            match self.types.size(ty) {
                Some(n) => n,
                // (GNU: 1 for these)
                None if ty == VOID || self.types.is_function(ty) => 1,
                None => return Err(self.wrong(t.at, format!("how big a `{}` is isn't known here", self.type_name(ty)))),
            }
        };
        Ok(self.e(V::Int(n), self.size_type, t.at))
    }

    /// What `read` reads, only for its type: nothing of what it does is.
    fn unevaluated<T>(&mut self, read: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let aside = self.put_aside();
        let made = read(self);
        self.take_back(aside);
        made
    }

    fn postfix(&mut self) -> R<E> {
        let e = self.primary()?;
        self.suffixes(e)
    }

    /// `[i]`, `.x`, `->x`, `(...)`, `++` and `--` after `e`.
    fn suffixes(&mut self, e: E) -> R<E> {
        let mut e = e;
        loop {
            let t = self.tok();
            if t.k != K::Punct {
                return Ok(e);
            }
            if t.is(P::LBracket) {
                self.i += 1;
                self.depth += 1;
                let n = self.expression();
                self.depth -= 1;
                let n = n?;
                self.want(P::RBracket)?;
                let row = self.row(e);
                let there = self.arithmetic(P::Add, row, n, t.at)?;
                e = self.pointed(there, t.at)?;
            } else if t.is(P::Dot) || t.is(P::Arrow) {
                self.i += 1;
                if t.is(P::Arrow) {
                    e = self.pointed(e, t.at)?;
                }
                let name = self.name()?;
                if !self.types.is_record(e.ty) {
                    let help = if self.types.is_pointer(e.ty) { Some("an address' fields are read with `->`") } else { None };
                    let mut problem = Problem::new(t.at, format!("a `{}` has no fields", self.type_name(e.ty)));
                    problem.help = help.map(str::to_string);
                    return Err(Box::new(problem));
                }
                let Some(f) = self.types.field(e.ty, name) else {
                    let known = self.types.size(e.ty).is_some();
                    let what = if known { "has no field" } else { "isn't known here, so nor is its field" };
                    return Err(self.wrong(t.at, format!("`{}` {what} `{}`", self.type_name(e.ty), self.words.text(name))));
                };
                let V::Mem(mut a) = e.v else { return Err(self.wrong(t.at, "this has no fields")) };
                a.off += f.at;
                e = match (f.bits, self.types.shares(e.ty)) {
                    (Some((first, bits)), _) => self.e(V::Bits(a, first, bits), self.types.plain(f.ty), t.at),
                    // (a field of a `volatile` struct is one)
                    (None, Some(_)) => {
                        let ty = self.types.as_shared(f.ty, false);
                        self.place(a, ty, t.at)
                    }
                    (None, None) => self.place(a, f.ty, t.at),
                };
            } else if t.is(P::LParen) {
                self.i += 1;
                e = self.call(e, t.at)?;
            } else if t.is(P::Inc) || t.is(P::Dec) {
                self.i += 1;
                e = self.stepped(e, t.is(P::Dec), false, t.at)?;
            } else {
                return Ok(e);
            }
        }
    }

    /// The arguments of a call of `f`, after the `(`, and the call.
    fn call(&mut self, f: E, at: u32) -> R<E> {
        let mut of = f.ty;
        if let Kind::Pointer(to) = *self.types.kind(of) {
            of = to;
        }
        let Kind::Function { returns, params, variadic, open } = self.types.kind(of).clone() else {
            return Err(self.wrong(at, format!("a `{}` can't be called", self.type_name(f.ty))));
        };
        // (which one: known, or an address)
        let known = match &f.v {
            V::Mem(Addr { base: Base::Function(word), off: 0 }) | V::Ptr(Addr { base: Base::Function(word), off: 0 }) => Some(*word),
            _ => None,
        };
        let f = if known.is_none() {
            let f = self.decayed(f);
            Some(self.settled(f))
        } else {
            None
        };
        let own = known.is_none_or(|word| self.is_ours(word));
        self.depth += 1;
        let (words, mut few) = (self.words, None);
        if let Some(word) = known.filter(|word| !own && super::bytes::is_one(words.text(*word))) {
            few = Some((word, Vec::with_capacity(3)));
        }
        let read = self.arguments(&params, variadic, open, own, known.is_none(), few.as_mut().map(|(_, args)| args), at);
        self.depth -= 1;
        let (mut args, mut rest) = read?;
        if let Some((word, given)) = few
            && let Some(e) = self.few_bytes(words.text(word), &given, returns, at)?
        {
            return Ok(e);
        }
        if let Some(word) = known.filter(|_| !own) {
            let words = self.words;
            if let Some(e) = self.print_call(words.text(word), &mut args, &mut rest, at)? {
                return Ok(e);
            }
            if self.sorts
                && words.text(word) == "qsort"
                && let Some((size, by)) = super::sorts::known(&args)
            {
                self.sorted.insert((size, by));
                args.truncate(2);
                self.put(IRNode::Call { name: super::sorts::sorter(size, &by), args });
                return Ok(self.e(V::Nothing, VOID, at));
            }
        }
        // (one whose address is known only: as C's rules have it for all, see `Reader::function_address`)
        if variadic && own && !(self.windows && known.is_none()) {
            let slots = if rest.is_empty() { cast(int(0), bytes()) } else { self.slots(rest) };
            args.push(slots);
        } else {
            args.extend(rest.iter().map(|e| self.passed(e)));
        }
        // (few bytes, or as many as the program finds out: Surf's own, see `include/copies.c`)
        let of_number = |e: &Expr| if let Expr::Cast { expr, ty: Type::I64 | Type::U64 } = e && let Expr::Literal(Literal::Int(n)) = **expr { Some(n) } else { None };
        let few = known.map(|word| self.words.text(word)).filter(|name| match *name {
            "memcpy" => args.last().is_some_and(|n| of_number(n).is_none()),
            "memcmp" => args.last().is_some_and(|n| of_number(n).is_none_or(|n| (0..=32).contains(&n))),
            _ => false,
        });
        let few = few.filter(|_| self.copies && !own);
        // (to a function of Windows' or C's, a number of 64 bits known now goes as an address does: whole, in a register)
        if known.is_some_and(|word| !own && few.is_none() && !self.words.text(word).starts_with("__sf_")) {
            for arg in &mut args {
                if let Expr::Cast { expr, ty: Type::I64 | Type::U64 } = &*arg
                    && let Expr::Literal(Literal::Int(n @ 0..=0x7fff_ffff)) = **expr
                {
                    *arg = cast(int(n), bytes());
                }
            }
        }
        // (a struct comes back as a number, or to where the first argument says)
        let number = self.types.as_number(returns);
        let record = number.is_none() && self.types.in_memory(returns);
        if !self.windows && !own && (number.is_some() || record || params.iter().any(|p| self.types.in_memory(*p))) {
            return Err(self.wrong(at, "a struct given to one of the system's functions, or given back by it, isn't supported on Linux yet"));
        }
        let mut result = None;
        if record {
            let temp = self.area(returns);
            let a = Addr { base: Base::Var(temp, returns, false), off: 0 };
            let of = self.types.pointee(returns);
            let there = self.address(&a, &of);
            args.insert(0, there);
            result = Some(V::Mem(a));
        }
        if known.is_none() && !record && self.types.size(returns) == Some(16) {
            let of = self.types.ir(returns);
            let name = self.temp(of);
            args.push(cast(unary(Token::Ampersand, var(name)), bytes()));
            result = Some(V::Var(name));
        }
        let back = number.unwrap_or(returns);
        let gives = if record {
            bytes()
        } else if result.is_some() {
            Type::Void
        } else {
            self.types.ir(back)
        };
        let doubles = known.filter(|_| !own).and_then(|word| clib::of_doubles(self.words.text(word)));
        let (name, by_address) = match (known, doubles) {
            // (`sinf`: `sin`'s value as a float)
            (Some(_), Some(name)) => {
                args = args.into_iter().map(|a| if name == "strtod" { a } else { cast(a, Type::Float) }).collect();
                self.doubles.insert(name);
                (name.into(), false)
            }
            (Some(_), None) if few.is_some() => {
                self.formatter |= super::bytes::USED;
                (format!("__surf_{}{}", few.unwrap_or_default(), clib::OWN).into(), false)
            }
            (Some(word), None) => (self.function_name(word, at)?, false),
            (None, _) => (CALL_CODE.into(), true),
        };
        // (Windows' and C's own functions, and those called by address, give a 64-bit number as an address is given)
        let wide = matches!(gives, Type::I64 | Type::U64) && (by_address || !own);
        if by_address {
            let code = self.value(&f.expect("called by address"));
            args.insert(0, if code_type(&code) { code } else { cast(code, bytes()) });
            args.insert(0, Expr::Sizeof(if wide { bytes() } else { gives.clone() }));
        }
        if let Some(v) = result {
            self.put(IRNode::Call { name, args });
            return Ok(self.e(v, returns, at));
        }
        if returns == VOID {
            self.put(IRNode::Call { name, args });
            return Ok(self.e(V::Nothing, VOID, at));
        }
        let made = Expr::Call { name, args };
        let made = if wide || !own && gives == Type::F32 {
            cast(made, gives)
        } else if (by_address || !own) && matches!(gives, Type::U8 | Type::I8 | Type::U16 | Type::I16 | Type::U32) {
            // (only its low bits are said to be right)
            cast(cast(made, Type::Int), gives)
        } else {
            made
        };
        let made = self.e(V::Val(made), back, at);
        if number.is_none() {
            return Ok(made);
        }
        let there = Addr { base: Base::Var(self.area(returns), returns, false), off: 0 };
        let to = self.place(there.clone(), back, at);
        self.write(&to, &made);
        Ok(self.e(V::Mem(there), returns, at))
    }

    /// The arguments up to the `)`: those the function names (also as they were read, in `each`, if that's asked for), and the rest.
    fn arguments(&mut self, params: &[Ty], variadic: bool, open: bool, own: bool, by_address: bool, mut each: Option<&mut Vec<E>>, at: u32) -> R<(Vec<Expr>, Vec<E>)> {
        let (mut args, mut rest) = (Vec::with_capacity(params.len() + 2), Vec::new());
        if !self.eat(P::RParen) {
            loop {
                let e = self.assignment()?;
                match params.get(args.len()) {
                    Some(ty) => {
                        let e = self.given(e, *ty, "given")?;
                        if let Some(each) = &mut each {
                            each.push(e.clone());
                        }
                        let arg = if self.types.in_memory(*ty) {
                            self.handed(&e)
                        } else if by_address && self.types.size(*ty) == Some(16) {
                            // (a number of 16 bytes: where it is, as `lower` has functions take it)
                            let (value, of) = (self.value(&e), self.types.ir(*ty));
                            let name = self.temp(of);
                            self.put(IRNode::Assign { name, value });
                            cast(unary(Token::Ampersand, var(name)), bytes())
                        } else {
                            self.passed_as(&e, own)
                        };
                        args.push(arg);
                    }
                    None if variadic || open => {
                        let e = self.decayed(e);
                        let ty = if e.ty == FLOAT { DOUBLE } else { self.types.promoted(e.ty) };
                        let e = self.converted(e, ty);
                        if self.types.size(e.ty) == Some(16) && !self.types.in_memory(e.ty) {
                            return Err(self.wrong(e.at, "a number of 128 bits can't be given to a function that takes `...` yet"));
                        }
                        if e.ty == VOID {
                            return Err(self.wrong(e.at, "nothing is given here: this has no value"));
                        }
                        rest.push(e);
                    }
                    None => {
                        let n = params.len();
                        return Err(self.wrong(e.at, format!("too many arguments: the function takes {n}")));
                    }
                }
                if !self.eat(P::Comma) {
                    break;
                }
            }
            self.want(P::RParen)?;
        }
        if args.len() < params.len() {
            let (n, given) = (params.len(), args.len());
            return Err(self.wrong(at, format!("too few arguments: the function takes {n}, {given} given")));
        }
        Ok((args, rest))
    }

    /// `e` as an argument of a function that's `own` or not.
    fn passed_as(&mut self, e: &E, own: bool) -> Expr {
        if own { self.value(e) } else { self.passed(e) }
    }

    /// `e` as an argument of a function of C's or Windows'.
    pub fn passed(&mut self, e: &E) -> Expr {
        if let V::Ptr(Addr { base: Base::Text(text), off: 0 }) = &e.v
            && let Some(text) = written(text)
        {
            return Expr::Literal(Literal::String(text));
        }
        if self.types.in_memory(e.ty) {
            return self.handed(e);
        }
        self.value(e)
    }

    /// Struct `e` as a function is given it: the number its bytes are, or where a copy of it is (see `Types::as_number`).
    fn handed(&mut self, e: &E) -> Expr {
        let Some(number) = self.types.as_number(e.ty) else { return self.copied(e) };
        let a = match &e.v {
            V::Mem(a) => a.clone(),
            _ => {
                let a = Addr { base: Base::Var(self.area(e.ty), e.ty, false), off: 0 };
                let to = self.e(V::Mem(a.clone()), e.ty, e.at);
                self.write(&to, e);
                a
            }
        };
        let part = self.place(a, number, e.at);
        self.value(&part)
    }

    /// The address of a copy of struct `e`, for a function to have as its own.
    fn copied(&mut self, e: &E) -> Expr {
        let of = self.types.pointee(e.ty);
        if let V::Mem(a @ Addr { base: Base::Var(name, ..), off: 0 }) = &e.v
            && self.is_fresh(name)
        {
            let a = a.clone();
            return self.address(&a, &of);
        }
        let name = self.area(e.ty);
        let a = Addr { base: Base::Var(name, e.ty, false), off: 0 };
        let to = self.e(V::Mem(a.clone()), e.ty, e.at);
        self.write(&to, e);
        self.address(&a, &of)
    }

    /// The arguments a function's `...` stands for, in memory one after another, 8 bytes each: where they are.
    pub fn slots(&mut self, rest: Vec<E>) -> Expr {
        let ty = self.types.array(LLONG, Some(rest.len() as i64));
        let name = self.area(ty);
        for (i, e) in rest.into_iter().enumerate() {
            let a = Addr { base: Base::Var(name, ty, false), off: 8 * i as i64 };
            let (e, of) = if let Some(number) = self.types.as_number(e.ty) {
                let value = self.handed(&e);
                (E { v: V::Val(value), ty: number, at: e.at }, number)
            } else if self.types.in_memory(e.ty) {
                let there = self.copied(&e);
                let of = self.types.pointer(VOID);
                (E { v: V::Val(cast(there, bytes())), ty: of, at: e.at }, of)
            } else {
                let of = e.ty;
                (e, of)
            };
            let to = E { v: V::Mem(a), ty: of, at: e.at };
            self.write(&to, &e);
        }
        let a = Addr { base: Base::Var(name, ty, false), off: 0 };
        self.address(&a, &Type::U8)
    }

    fn primary(&mut self) -> R<E> {
        let t = self.tok();
        self.i += 1;
        match t.k {
            K::Number => self.written_number(t),
            K::Char => {
                let spelling = self.words.bytes(t.v);
                let Some(n) = char_value(spelling) else { return Err(self.wrong(t.at, "there's no character between these quotes")) };
                let ty = match spelling[0] {
                    b'L' => self.wchar,
                    b'u' => USHORT,
                    b'U' => UINT,
                    _ => INT,
                };
                Ok(self.e(V::Int(n), ty, t.at))
            }
            K::Text => {
                self.i -= 1;
                let (text, of) = self.joined_text()?;
                let size = self.types.size(of).unwrap_or(1);
                let ty = self.types.array(of, Some(text.len() as i64 / size));
                Ok(self.e(V::Mem(Addr { base: Base::Text(Arc::new(text)), off: 0 }), ty, t.at))
            }
            K::Punct if t.is(P::LParen) => {
                if self.tok().is(P::LBrace) {
                    return self.within_own(|r| r.statement_value(t.at));
                }
                self.depth += 1;
                let e = self.expression();
                self.depth -= 1;
                let e = e?;
                self.want(P::RParen)?;
                Ok(e)
            }
            K::Ident if t.v >= w::LAST_KEYWORD => self.named(t),
            _ => {
                self.i -= 1;
                Err(self.unexpected("a value"))
            }
        }
    }

    fn written_number(&mut self, t: Tok) -> R<E> {
        let text = self.words.text(t.v);
        let hex = text.starts_with("0x") || text.starts_with("0X");
        let float = text.contains('.') || if hex { text.contains(['p', 'P']) } else { text.contains(['e', 'E']) && !text.starts_with("0b") };
        if float {
            return match float_number(text) {
                Some((x, ty)) => Ok(self.e(V::Float(x), ty, t.at)),
                None => Err(self.wrong(t.at, format!("`{text}` isn't a number"))),
            };
        }
        let Some((n, unsigned, longs)) = whole_number(text) else {
            return Err(self.wrong(t.at, format!("`{text}` isn't a number that fits in 64 bits")));
        };
        let decimal = !text.starts_with('0');
        let candidates = [INT, UINT, LONG, ULONG, LLONG, ULLONG];
        let ty = candidates.into_iter().skip(2 * longs as usize).find(|ty| {
            let is_unsigned = self.types.is_unsigned(*ty);
            if unsigned && !is_unsigned || !unsigned && is_unsigned && decimal {
                return false;
            }
            let bits = self.types.size(*ty).unwrap_or(4) as u32 * 8 - u32::from(!is_unsigned);
            bits >= 64 || n >> bits == 0
        });
        Ok(self.e(V::Int(n as i64), ty.unwrap_or(ULLONG), t.at))
    }

    /// The texts written here, one after another, as one, with the 0 at its end; and what it's an array of.
    pub fn joined_text(&mut self) -> R<(Vec<u8>, Ty)> {
        let (mut text, mut wide) = unquoted(self.words.bytes(self.tok().v));
        let mut first = self.words.bytes(self.tok().v)[0];
        self.i += 1;
        while self.tok().k == K::Text {
            let spelling = self.words.bytes(self.tok().v);
            let (more, its) = unquoted(spelling);
            if its == wide {
                text.extend(more);
            } else {
                // (one of them is wide: all are)
                let widen = |bytes: Vec<u8>, to: usize| {
                    let mut out = Vec::new();
                    String::from_utf8_lossy(&bytes).chars().for_each(|c| character(&mut out, c, to));
                    out
                };
                if its > wide {
                    text = widen(text, its);
                    (wide, first) = (its, spelling[0]);
                    text.extend(more);
                } else {
                    text.extend(widen(more, wide));
                }
            }
            self.i += 1;
        }
        text.extend(std::iter::repeat_n(0, wide));
        let of = match (wide, first) {
            (1, _) => CHAR,
            (_, b'L') => self.wchar,
            (2, _) => USHORT,
            _ => UINT,
        };
        Ok((text, of))
    }

    /// What a name is: a variable, a function, an `enum`'s number, or one of the compiler's own functions.
    fn named(&mut self, t: Tok) -> R<E> {
        match self.find(t.v) {
            Some(Sym::Var { name, ty, global }) => {
                if self.types.in_memory(ty) || self.types.is_function(ty) {
                    Ok(self.e(V::Mem(Addr { base: Base::Var(name, ty, global), off: 0 }), ty, t.at))
                } else if self.types.shares(ty).is_some() {
                    Ok(self.place(Addr { base: Base::Var(name, ty, global), off: 0 }, ty, t.at))
                } else {
                    Ok(self.e(V::Var(name), ty, t.at))
                }
            }
            // (a struct a function takes: where its copy of it is)
            Some(Sym::Held { name, ty }) => {
                let of = self.types.pointee(ty);
                Ok(self.e(V::Mem(Addr { base: Base::At(var(name), of), off: 0 }), ty, t.at))
            }
            Some(Sym::Const(n, ty)) => Ok(self.e(V::Int(n), ty, t.at)),
            Some(Sym::Function { ty, .. }) => Ok(self.e(V::Mem(Addr { base: Base::Function(t.v), off: 0 }), ty, t.at)),
            Some(Sym::Typedef(_)) => Err(self.wrong(t.at, format!("`{}` is a type, not a value", self.words.text(t.v)))),
            None => self.built_in(t),
        }
    }

    fn built_in(&mut self, t: Tok) -> R<E> {
        let name = self.words.text(t.v);
        match t.v {
            w::FUNC | w::FUNCTION if self.function_word != 0 => {
                let mut text = self.words.bytes(self.function_word).to_vec();
                text.push(0);
                let ty = self.types.array(CHAR, Some(text.len() as i64));
                return Ok(self.e(V::Mem(Addr { base: Base::Text(Arc::new(text)), off: 0 }), ty, t.at));
            }
            _ if !self.tok().is(P::LParen) => {}
            _ if Self::is_atomic_function(name) => return self.atomic_function(name, t.at),
            _ if matches!(name, "__builtin_convertvector" | "__builtin_shuffle") => {
                if let Some(e) = self.vector_function(name, t.at)? {
                    return Ok(e);
                }
            }
            w::VA_START => {
                self.i += 1;
                let list = self.assignment()?;
                if self.eat(P::Comma) {
                    self.unevaluated(|r| r.assignment())?;
                }
                self.want(P::RParen)?;
                let Some(rest) = self.rest else { return Err(self.wrong(t.at, "`va_start` works only in a function that takes `...`")) };
                let value = self.e(V::Val(var(rest)), list.ty, t.at);
                self.write(&list, &value);
                return Ok(self.e(V::Nothing, VOID, t.at));
            }
            w::VA_ARG => {
                self.i += 1;
                let list = self.assignment()?;
                self.want(P::Comma)?;
                let ty = self.type_name_here()?;
                self.want(P::RParen)?;
                let list = self.steady(list);
                let now = self.kept(list.clone());
                let eight = self.e(V::Int(8), INT, t.at);
                let next = self.moved(now.clone(), eight, false, t.at)?;
                self.write(&list, &next);
                let ty_there = self.types.pointer(ty);
                if self.types.in_memory(ty) && self.types.as_number(ty).is_none() {
                    // (a struct's place)
                    let twice = self.types.pointer(ty_there);
                    let there = self.converted(now, twice);
                    let there = self.pointed(there, t.at)?;
                    return self.pointed(there, t.at);
                }
                let there = self.converted(now, ty_there);
                return self.pointed(there, t.at);
            }
            w::VA_COPY => {
                self.i += 1;
                let to = self.assignment()?;
                self.want(P::Comma)?;
                let from = self.assignment()?;
                self.want(P::RParen)?;
                let from = self.converted(from, to.ty);
                self.write(&to, &from);
                return Ok(self.e(V::Nothing, VOID, t.at));
            }
            w::VA_END => {
                self.i += 1;
                self.unevaluated(|r| r.assignment())?;
                self.want(P::RParen)?;
                return Ok(self.e(V::Nothing, VOID, t.at));
            }
            w::OFFSETOF => {
                self.i += 1;
                let ty = self.type_name_here()?;
                self.want(P::Comma)?;
                let ty_there = self.types.pointer(ty);
                let mut e = self.e(V::Int(0), ty_there, t.at);
                e = self.pointed(e, t.at)?;
                // (`f`, `f.g[3]`: as after a `.`)
                let name = self.name()?;
                let Some(f) = self.types.field(e.ty, name) else {
                    return Err(self.wrong(t.at, format!("`{}` has no field `{}`", self.type_name(e.ty), self.words.text(name))));
                };
                if let V::Mem(a) = &mut e.v {
                    a.off += f.at;
                }
                e.ty = f.ty;
                let e = self.suffixes(e)?;
                self.want(P::RParen)?;
                let V::Mem(Addr { base: Base::Zero, off }) = e.v else { return Err(self.wrong(t.at, "this field's place isn't known")) };
                return Ok(self.e(V::Int(off), self.size_type, t.at));
            }
            w::EXPECT => {
                self.i += 1;
                let e = self.assignment()?;
                self.want(P::Comma)?;
                self.unevaluated(|r| r.assignment())?;
                self.want(P::RParen)?;
                return Ok(e);
            }
            w::UNREACHABLE => {
                self.i += 1;
                self.want(P::RParen)?;
                return Ok(self.e(V::Nothing, VOID, t.at));
            }
            w::INF | w::NAN => {
                self.i += 1;
                while !self.eat(P::RParen) {
                    self.i += 1;
                }
                return Ok(self.e(V::Float(if t.v == w::INF { f64::INFINITY } else { f64::NAN }), DOUBLE, t.at));
            }
            _ => {}
        }
        let (what, help) = if self.tok().is(P::LParen) {
            ("function", Some("declare it first (`int f(int x);`), or include the header that does"))
        } else {
            ("variable", None)
        };
        let mut problem = Problem::new(t.at, format!("cannot find {what} `{name}`"));
        problem.help = help.map(str::to_string);
        Err(Box::new(problem))
    }

    /// GNU's `({ ...; x; })`: the statements done, and the last one's value.
    fn statement_value(&mut self, at: u32) -> R<E> {
        self.i += 1;
        let e = self.settled_block()?;
        self.want(P::RParen)?;
        Ok(e.unwrap_or_else(|| self.e(V::Nothing, VOID, at)))
    }
}

/// Whether `e` is an address to bytes already.
fn code_type(e: &Expr) -> bool {
    matches!(e, Expr::Cast { ty: Type::Pointer(to), .. } if **to == Type::U8)
}

fn compared(op: P, order: std::cmp::Ordering) -> bool {
    match op {
        P::Eq => order.is_eq(),
        P::Ne => order.is_ne(),
        P::Lt => order.is_lt(),
        P::Gt => order.is_gt(),
        P::Le => order.is_le(),
        _ => order.is_ge(),
    }
}
