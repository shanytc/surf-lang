//! gcc's vectors (`typedef int v4 __attribute__((vector_size(16)))`): as many numbers in a row, worked on together. One is
//! kept as a struct is, with the numbers as its only field; what's done with it is done number by number.

use super::lex::P;
use super::types::*;
use super::value::*;
use super::{R, Reader};
use crate::frontend::{Expr, Token};

impl Reader<'_> {
    /// `ty` as a vector of so many bytes, if an attribute just read says so.
    pub fn as_vector(&mut self, ty: Ty) -> R<Ty> {
        let Some(bytes) = self.vector.take() else { return Ok(ty) };
        let at = self.toks[self.i.saturating_sub(1)].at;
        let of = self.types.plain(ty);
        let size = self.types.size(of).unwrap_or(0);
        if !self.types.is_number(of) || of == BOOL || size == 0 || bytes < size || bytes % size != 0 || bytes.count_ones() != 1 {
            return Err(self.wrong(at, format!("a vector of `{}`s can't have this size", self.type_name(ty))));
        }
        Ok(self.types.vector(of, bytes / size, self.windows))
    }

    /// The numbers of vector `e` as the array they are, if it's one.
    pub fn row(&mut self, e: E) -> E {
        let Some((of, n)) = self.types.lanes(e.ty) else { return e };
        let ty = self.types.array(of, Some(n));
        E { ty, ..e }
    }

    /// Number `i` of what's at `a`, a vector of `of`s.
    fn lane(&mut self, a: &Addr, of: Ty, i: i64, at: u32) -> E {
        let size = self.types.size(of).unwrap_or(1);
        self.place(Addr { base: a.base.clone(), off: a.off + i * size }, of, at)
    }

    /// Where vector `e` is, to be read more than once.
    fn lanes_at(&mut self, e: &E) -> R<Addr> {
        match &e.v {
            V::Mem(a) => Ok(self.kept_address(a.clone())),
            _ => Err(self.wrong(e.at, "this vector isn't kept anywhere")),
        }
    }

    /// A new vector of type `ty`, each of whose numbers `make` makes.
    fn made_of(&mut self, ty: Ty, at: u32, make: &mut dyn FnMut(&mut Self, i64) -> R<E>) -> R<E> {
        let Some((of, n)) = self.types.lanes(ty) else { return Err(self.wrong(at, format!("a `{}` isn't a vector", self.type_name(ty)))) };
        let name = self.area(ty);
        let a = Addr { base: Base::Var(name, ty, false), off: 0 };
        for i in 0..n {
            let value = make(self, i)?;
            let value = self.converted(value, of);
            let place = self.lane(&a, of, i, at);
            self.write(&place, &value);
        }
        Ok(self.e(V::Mem(a), ty, at))
    }

    /// `a op b`, one of them a vector: for each of its numbers. (A number with a vector is as one of so many of it; what's
    /// compared gives -1 or 0.)
    pub fn vector_arithmetic(&mut self, op: P, a: E, b: E, at: u32) -> R<E> {
        let (left, right) = (self.types.lanes(a.ty), self.types.lanes(b.ty));
        let (ty, (of, n)) = match (left, right) {
            (Some(x), _) => (a.ty, x),
            (_, Some(y)) => (b.ty, y),
            _ => return Err(self.wrong(at, "neither of these is a vector")),
        };
        if let (Some(x), Some(y)) = (left, right)
            && (x.1 != y.1 || self.types.size(x.0) != self.types.size(y.0) || self.types.is_float(x.0) != self.types.is_float(y.0))
        {
            return Err(self.wrong(at, format!("a `{}` and a `{}` don't have the same numbers", self.type_name(a.ty), self.type_name(b.ty))));
        }
        // (each side: a vector's place, or a number, as one of the vector's)
        let side = |r: &mut Self, e: E, is: bool| -> R<(Option<Addr>, E)> {
            if is {
                return Ok((Some(r.lanes_at(&e)?), e));
            }
            if !r.types.is_number(e.ty) {
                return Err(r.wrong(at, format!("a `{}` doesn't go with a vector", r.type_name(e.ty))));
            }
            let e = r.converted(e, of);
            Ok((None, r.kept(e)))
        };
        let (a, b) = (side(self, a, left.is_some())?, side(self, b, right.is_some())?);
        let (left, right) = (left.map_or(of, |l| l.0), right.map_or(of, |r| r.0));
        let compares = matches!(op, P::Eq | P::Ne | P::Lt | P::Gt | P::Le | P::Ge);
        let gives = if compares {
            let whole = match self.types.size(of) {
                Some(1) => SCHAR,
                Some(2) => SHORT,
                Some(4) => INT,
                _ => LLONG,
            };
            self.types.vector(whole, n, self.windows)
        } else {
            ty
        };
        self.made_of(gives, at, &mut |r, i| {
            let x = if let Some(x) = &a.0 { r.lane(x, left, i, at) } else { a.1.clone() };
            let y = if let Some(y) = &b.0 { r.lane(y, right, i, at) } else { b.1.clone() };
            let made = r.arithmetic(op, x, y, at)?;
            if !compares {
                return Ok(made);
            }
            let zero = r.e(V::Int(0), INT, at);
            let made = r.value(&made);
            let made = r.e(V::Val(made), INT, at);
            r.arithmetic(P::Sub, zero, made, at)
        })
    }

    /// `-v`, `~v`, `!v` of a vector.
    pub fn vector_unary(&mut self, op: P, e: E, at: u32) -> R<E> {
        let Some((of, _)) = self.types.lanes(e.ty) else { return Err(self.wrong(at, "this isn't a vector")) };
        let float = self.types.is_float(of);
        let whole = |r: &Self, n: i64| r.e(V::Int(n), INT, at);
        match op {
            P::Add => Ok(e),
            P::Not => {
                let zero = whole(self, 0);
                self.vector_arithmetic(P::Eq, e, zero, at)
            }
            P::Sub if !float => {
                let zero = whole(self, 0);
                self.vector_arithmetic(P::Sub, zero, e, at)
            }
            P::Sub => {
                let a = self.lanes_at(&e)?;
                self.made_of(e.ty, at, &mut |r, i| {
                    let x = r.lane(&a, of, i, at);
                    let x: Expr = r.value(&x);
                    Ok(r.e(V::Val(unary(Token::Minus, x)), of, at))
                })
            }
            _ if float => Err(self.wrong(at, "`~` doesn't work on a vector of floats")),
            _ => {
                let ones = whole(self, -1);
                self.vector_arithmetic(P::Xor, e, ones, at)
            }
        }
    }

    /// `__builtin_convertvector(v, T)`, `__builtin_shuffle(v, places)` and `__builtin_shuffle(v, w, places)`, from the `(` on.
    /// None if `name` is neither.
    pub fn vector_function(&mut self, name: &str, at: u32) -> R<Option<E>> {
        if !matches!(name, "__builtin_convertvector" | "__builtin_shuffle") {
            return Ok(None);
        }
        self.want(P::LParen)?;
        self.depth += 1;
        let first = self.assignment();
        self.depth -= 1;
        let first = first?;
        let Some((of, n)) = self.types.lanes(first.ty) else { return Err(self.wrong(at, format!("`{name}` works on a vector"))) };
        let a = self.lanes_at(&first)?;
        self.want(P::Comma)?;
        if name == "__builtin_convertvector" {
            let ty = self.type_name_here()?;
            self.want(P::RParen)?;
            if self.types.lanes(ty).is_none_or(|(_, m)| m != n) {
                return Err(self.wrong(at, format!("a `{}` doesn't have as many numbers as a `{}`", self.type_name(ty), self.type_name(first.ty))));
            }
            return self.made_of(ty, at, &mut |r, i| Ok(r.lane(&a, of, i, at))).map(Some);
        }
        let mut more = Vec::new();
        loop {
            self.depth += 1;
            let e = self.assignment();
            self.depth -= 1;
            more.push(e?);
            if !self.eat(P::Comma) {
                break;
            }
        }
        self.want(P::RParen)?;
        let places = more.pop().expect("one was read");
        let from = match more.pop() {
            Some(second) if self.types.same(second.ty, first.ty) => Some(self.lanes_at(&second)?),
            Some(_) => return Err(self.wrong(at, "the two vectors have to be of the same type")),
            None => None,
        };
        let Some((which, m)) = self.types.lanes(places.ty).filter(|(which, _)| self.types.is_integer(*which)) else {
            return Err(self.wrong(at, "which numbers to take is said by a vector of whole numbers"));
        };
        if m != n {
            return Err(self.wrong(at, "as many places as numbers have to be said"));
        }
        let p = self.lanes_at(&places)?;
        // (both in a row, for a place to be of either)
        let count = if from.is_some() { 2 * n } else { n };
        let row = self.types.array(of, Some(count));
        let all = self.area(row);
        let all = Addr { base: Base::Var(all, row, false), off: 0 };
        for i in 0..count {
            let x = if i < n { self.lane(&a, of, i, at) } else { self.lane(from.as_ref().expect("there are two"), of, i - n, at) };
            let x = self.decayed(x);
            let to = self.lane(&all, of, i, at);
            self.write(&to, &x);
        }
        self.made_of(first.ty, at, &mut |r, i| {
            let k = r.lane(&p, which, i, at);
            let k = r.converted(k, INT);
            let last = r.e(V::Int(count - 1), INT, at);
            let k = r.arithmetic(P::And, k, last, at)?;
            let start = r.e(V::Mem(all.clone()), row, at);
            let there = r.arithmetic(P::Add, start, k, at)?;
            r.pointed(there, at)
        })
        .map(Some)
    }
}
