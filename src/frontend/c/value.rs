//! What an expression of C is worked out to: numbers known now, variables, places in memory; and what's made of them for
//! the rest of the compiler.

use std::sync::Arc;

use super::types::*;
use super::{Reader, St};
use crate::frontend::lower::{COPY, FN_ADDRESS};
use crate::frontend::names::Name;
use crate::frontend::{Expr, IRNode, Literal, Part, Token, Type};

/// Where an address starts from.
#[derive(Clone, Debug)]
pub enum Base {
    /// a variable, of this type; whether it's one of the file (which stays where it is)
    Var(Name, Ty, bool),
    /// a function, by its word
    Function(u32),
    /// where an address worked out points, and to what, for the rest of the compiler
    At(Expr, Type),
    /// a text written in the program
    Text(Arc<Vec<u8>>),
    /// address 0
    Zero,
}

/// An address: so many bytes after where it starts from.
#[derive(Clone, Debug)]
pub struct Addr {
    pub base: Base,
    pub off: i64,
}

#[derive(Clone, Debug)]
pub enum V {
    /// a whole number (or an address written as one), or a float, known now
    Int(i64),
    Float(f64),
    /// a value
    Val(Expr),
    /// 1 or 0: whether something is so
    Truth(Expr),
    /// a variable that's a number or an address
    Var(Name),
    /// a place in memory: a number, a struct, an array, a function
    Mem(Addr),
    /// a bit field: the number it's in, its first bit, how many
    Bits(Addr, u8, u8),
    /// a number or an address in memory that's `volatile`, or (true) `_Atomic`: read and written each time the program says so
    Shared(Addr, bool),
    /// an address
    Ptr(Addr),
    /// `void`
    Nothing,
}

/// An expression: its value, its type, where it's written.
#[derive(Clone, Debug)]
pub struct E {
    pub v: V,
    pub ty: Ty,
    pub at: u32,
}

pub fn int(n: i64) -> Expr {
    Expr::Literal(Literal::Int(n))
}

pub fn var(name: Name) -> Expr {
    Expr::Variable(name)
}

pub fn cast(e: Expr, ty: Type) -> Expr {
    Expr::Cast { expr: Part::new(e), ty }
}

pub fn unary(op: Token, e: Expr) -> Expr {
    Expr::Unary { op, expr: Part::new(e) }
}

pub fn binary(left: Expr, op: Token, right: Expr) -> Expr {
    Expr::Binary { left: Part::new(left), op, right: Part::new(right) }
}

pub fn bytes() -> Type {
    Type::Pointer(Box::new(Type::U8))
}

pub fn pointer(to: Type) -> Type {
    Type::Pointer(Box::new(to))
}

/// Whether `yes` says so of `e` or anything in it.
pub fn any(e: &Expr, yes: &dyn Fn(&Expr) -> bool) -> bool {
    yes(e)
        || match e {
            Expr::Binary { left, right, .. } => any(left, yes) || any(right, yes),
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::At { expr, .. } => any(expr, yes),
            Expr::Call { args, .. } => args.iter().any(|a| any(a, yes)),
            Expr::Ternary { cond, then, otherwise } => any(cond, yes) || any(then, yes) || any(otherwise, yes),
            _ => false,
        }
}

pub fn calls(e: &Expr) -> bool {
    any(e, &|e| matches!(e, Expr::Call { name, .. } if name != FN_ADDRESS))
}

/// A text's bytes as the rest of the compiler keeps a text written in a program; None for one with a 0 in it.
pub fn written(text: &[u8]) -> Option<Name> {
    // (its end is a 0)
    let text = text.strip_suffix(&[0])?;
    if text.contains(&0) {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    for part in text.utf8_chunks() {
        for c in part.valid().chars() {
            match c {
                '\n' => out.push_str("\\n"),
                '\t' => out.push_str("\\t"),
                '\r' => out.push_str("\\r"),
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                c if (c as u32) < 32 || c as u32 == 127 => out.push_str(&format!("\\x{:02x}", c as u32)),
                c => out.push(c),
            }
        }
        for b in part.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    Some(out.into())
}

/// The bytes `text` stands for, which `written` made.
pub fn read_back(text: &str) -> Vec<u8> {
    let (text, mut out) = (text.as_bytes(), Vec::with_capacity(text.len()));
    let mut i = 0;
    while i < text.len() {
        let (byte, size) = match text[i..] {
            [b'\\', b'x', high, low, ..] => {
                let digit = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
                (digit(high) << 4 | digit(low), 4)
            }
            [b'\\', c, ..] => (if c == b'n' { b'\n' } else if c == b't' { b'\t' } else if c == b'r' { b'\r' } else { c }, 2),
            [c, ..] => (c, 1),
            [] => break,
        };
        out.push(byte);
        i += size;
    }
    out
}

impl Reader<'_> {
    pub fn e(&self, v: V, ty: Ty, at: u32) -> E {
        E { v, ty, at }
    }

    /// A whole number of type `ty`.
    pub fn number(&self, n: i64, ty: Ty) -> Expr {
        if self.types.is_pointer(ty) {
            let n = if n as i32 as i64 == n { int(n) } else { cast(int(n), Type::I64) };
            return cast(n, self.types.ir(ty));
        }
        match self.types.ir(ty) {
            Type::I64 => cast(int(n), Type::I64),
            Type::U64 => cast(int(n), Type::U64),
            Type::U32 => cast(int(n), Type::U32),
            ty @ (Type::I128 | Type::U128) => cast(cast(int(n), Type::I64), ty),
            _ => int(n),
        }
    }

    /// Address `a`, as that of a `to`.
    pub fn address(&mut self, a: &Addr, to: &Type) -> Expr {
        let want = || pointer(to.clone());
        let (start, of) = match &a.base {
            Base::Var(name, ty, _) => {
                let of = self.types.ir(*ty);
                let here = unary(Token::Ampersand, var(*name));
                if self.types.in_memory(*ty) { (cast(here, bytes()), Type::U8) } else { (here, of) }
            }
            Base::Function(word) => {
                let name = self.function_address(*word);
                (Expr::Call { name: FN_ADDRESS.into(), args: vec![Expr::Literal(Literal::String(name))] }, Type::U8)
            }
            Base::At(e, of) => (e.clone(), of.clone()),
            Base::Text(text) => match written(text) {
                Some(text) => (cast(Expr::Literal(Literal::String(text)), bytes()), Type::U8),
                None => {
                    let name = self.text_global(text);
                    (cast(unary(Token::Ampersand, var(name)), bytes()), Type::U8)
                }
            },
            Base::Zero => {
                let ty = self.types.pointer(VOID);
                return cast(self.number(a.off, ty), want());
            }
        };
        if a.off == 0 {
            return if of == *to { start } else { cast(start, want()) };
        }
        let size = self.type_size(&of);
        if of == *to && size > 0 && a.off % size == 0 {
            return binary(start, Token::Plus, int(a.off / size));
        }
        let start = if of == Type::U8 { start } else { cast(start, bytes()) };
        let there = binary(start, Token::Plus, int(a.off));
        if *to == Type::U8 { there } else { cast(there, want()) }
    }

    fn type_size(&self, ty: &Type) -> i64 {
        match ty {
            Type::U8 | Type::I8 | Type::Bool => 1,
            Type::I16 | Type::U16 => 2,
            Type::Int | Type::U32 | Type::F32 | Type::Char => 4,
            Type::Array(of, n) => self.type_size(of) * *n as i64,
            Type::I128 | Type::U128 => 16,
            _ => 8,
        }
    }

    /// The value of `e` (of a struct: its address).
    pub fn value(&mut self, e: &E) -> Expr {
        match &e.v {
            V::Int(n) if self.types.is_float(e.ty) => self.float(*n as f64, e.ty),
            V::Int(n) => self.number(*n, e.ty),
            V::Float(x) => self.float(*x, e.ty),
            V::Val(x) => x.clone(),
            V::Truth(x) => cast(x.clone(), Type::Int),
            V::Var(name) => var(*name),
            V::Mem(a) => match *self.types.kind(e.ty) {
                Kind::Basic => {
                    let ty = self.types.ir(e.ty);
                    unary(Token::Star, self.address(a, &ty))
                }
                Kind::Pointer(to) => {
                    let to = self.types.pointee(to);
                    let there = unary(Token::Star, self.address(a, &bytes()));
                    if to == Type::U8 { there } else { cast(there, pointer(to)) }
                }
                _ => {
                    let ty = self.types.pointee(e.ty);
                    self.address(a, &ty)
                }
            },
            V::Shared(a, _) => {
                let a = a.clone();
                self.load(&a, e.ty)
            }
            V::Bits(a, first, bits) => {
                let (a, first, bits) = (a.clone(), i64::from(*first), i64::from(*bits));
                let unit = self.types.promoted(e.ty);
                let all = self.types.size(unit).unwrap_or(4) * 8;
                let of = self.types.ir(e.ty);
                let whole = unary(Token::Star, self.address(&a, &of));
                let unsigned = self.types.is_unsigned(e.ty);
                let ty = self.types.ir(unit);
                if unsigned {
                    let whole = if of == ty { whole } else { cast(whole, ty.clone()) };
                    let down = if first == 0 { whole } else { binary(whole, Token::Shr, int(first)) };
                    let own = self.types.size(e.ty).unwrap_or(4) * 8;
                    if first + bits == own {
                        return down;
                    }
                    let mask = self.number(self.types.wrap(((1u64 << bits) - 1) as i64, unit), unit);
                    binary(down, Token::Ampersand, mask)
                } else {
                    let whole = if of == ty { whole } else { cast(whole, ty) };
                    let up = binary(whole, Token::Shl, int(all - first - bits));
                    binary(up, Token::Shr, int(all - bits))
                }
            }
            V::Ptr(a) => match *self.types.kind(e.ty) {
                Kind::Pointer(to) => {
                    let to = self.types.pointee(to);
                    self.address(a, &to)
                }
                // (an address as a number)
                _ => {
                    let there = self.address(a, &Type::U8);
                    let ty = self.types.ir(e.ty);
                    cast(there, ty)
                }
            },
            V::Nothing => int(0),
        }
    }

    fn float(&self, x: f64, ty: Ty) -> Expr {
        let x = Expr::Literal(Literal::Float(x));
        if ty == FLOAT { cast(x, Type::F32) } else { x }
    }

    /// Whether `e` isn't 0.
    pub fn truth(&mut self, e: &E) -> Expr {
        match &e.v {
            V::Truth(x) => x.clone(),
            V::Int(n) => int(i64::from(*n != 0)),
            V::Float(x) => int(i64::from(*x != 0.0)),
            V::Ptr(Addr { base: Base::Var(..) | Base::Function(_) | Base::Text(_), .. }) => int(1),
            _ => {
                let value = self.value(e);
                let zero = if self.types.is_float(e.ty) {
                    self.float(0.0, e.ty)
                } else if self.types.is_pointer(e.ty) {
                    let ty = self.types.ir(e.ty);
                    cast(int(0), ty)
                } else {
                    self.number(0, self.types.promoted(e.ty))
                };
                binary(value, Token::BangEqual, zero)
            }
        }
    }

    /// `e` as a value: an array as the address of its first, a function as its address.
    pub fn decayed(&mut self, e: E) -> E {
        if let V::Shared(a, _) = &e.v {
            let read = self.load(a, e.ty);
            return E { v: V::Val(read), ..e };
        }
        match (*self.types.kind(e.ty)).clone() {
            Kind::Array(of, _) => {
                let ty = self.types.pointer(of);
                match e.v {
                    V::Mem(a) => E { v: V::Ptr(a), ty, at: e.at },
                    v => E { v, ty, at: e.at },
                }
            }
            Kind::Function { .. } => {
                let ty = self.types.pointer(e.ty);
                match e.v {
                    V::Mem(Addr { base: Base::At(x, _), off: 0 }) => E { v: V::Val(x), ty, at: e.at },
                    V::Mem(a) => E { v: V::Ptr(a), ty, at: e.at },
                    v => E { v, ty, at: e.at },
                }
            }
            _ => e,
        }
    }

    /// `e` as one of type `to`, as C turns a value into another type.
    pub fn converted(&mut self, e: E, to: Ty) -> E {
        let to = self.types.plain(to);
        let e = self.decayed(e);
        if e.ty == to {
            // (a bit field or a variable is of its type already)
            return e;
        }
        let at = e.at;
        if to == VOID {
            return E { v: V::Nothing, ty: VOID, at };
        }
        if self.types.in_memory(to) || self.types.in_memory(e.ty) {
            return E { ty: to, ..e };
        }
        if to == BOOL {
            return match &e.v {
                V::Int(n) => E { v: V::Int(i64::from(*n != 0)), ty: to, at },
                V::Float(x) => E { v: V::Int(i64::from(*x != 0.0)), ty: to, at },
                _ => {
                    let truth = self.truth(&e);
                    E { v: V::Val(cast(cast(truth, Type::Int), Type::U8)), ty: to, at }
                }
            };
        }
        let (from_float, to_float) = (self.types.is_float(e.ty), self.types.is_float(to));
        let (from_pointer, to_pointer) = (self.types.is_pointer(e.ty), self.types.is_pointer(to));
        // (what's known now)
        match &e.v {
            V::Int(n) if matches!(to, INT128 | UINT128) => {
                let wide = if self.types.is_unsigned(e.ty) { Type::U64 } else { Type::I64 };
                return E { v: V::Val(cast(cast(int(*n), wide), self.types.ir(to))), ty: to, at };
            }
            V::Float(x) if matches!(to, INT128 | UINT128) => return E { v: V::Val(cast(Expr::Literal(Literal::Float(*x)), self.types.ir(to))), ty: to, at },
            V::Int(n) => {
                let v = if to_float {
                    let x = if self.types.is_unsigned(e.ty) { *n as u64 as f64 } else { *n as f64 };
                    let single = if self.types.is_unsigned(e.ty) { *n as u64 as f32 } else { *n as f32 };
                    V::Float(if to == FLOAT { f64::from(single) } else { x })
                } else if to_pointer {
                    V::Int(*n)
                } else {
                    V::Int(self.types.wrap(*n, to))
                };
                return E { v, ty: to, at };
            }
            V::Float(x) => {
                let v = if to_float {
                    V::Float(if to == FLOAT { f64::from(*x as f32) } else { *x })
                } else if *x >= i64::MAX as f64 && self.types.is_unsigned(to) {
                    V::Int(self.types.wrap(*x as u64 as i64, to))
                } else {
                    V::Int(self.types.wrap(*x as i64, to))
                };
                return E { v, ty: to, at };
            }
            V::Ptr(a) if to_pointer || self.types.size(to) == Some(8) && !to_float => {
                if let (Base::Zero, false) = (&a.base, to_pointer) {
                    return E { v: V::Int(a.off), ty: to, at };
                }
                return E { v: V::Ptr(a.clone()), ty: to, at };
            }
            _ => {}
        }
        if from_pointer && to_pointer {
            let (a, b) = (self.types.ir(e.ty), self.types.ir(to));
            // (a variable stays one: what's read of it is the same)
            let value = self.value(&e);
            return E { v: V::Val(if a == b { value } else { cast(value, b) }), ty: to, at };
        }
        let value = self.value(&e);
        let to_ir = self.types.ir(to);
        let v = if to_pointer {
            let wide = if self.types.ir(e.ty) == Type::I64 { value } else { cast(value, Type::I64) };
            cast(wide, to_ir)
        } else if from_pointer {
            let wide = cast(value, Type::I64);
            if to_ir == Type::I64 { wide } else { cast(wide, to_ir) }
        } else if self.types.ir(e.ty) == to_ir {
            value
        } else if to == INT && self.types.promoted(e.ty) == INT {
            // (a smaller number in arithmetic is an int as it is)
            return E { v: V::Val(value), ty: to, at };
        } else if from_float && !to_float && self.types.size(to) < Some(4) {
            cast(cast(value, Type::Int), to_ir)
        } else {
            cast(value, to_ir)
        };
        E { v: V::Val(v), ty: to, at }
    }

    // ---- places ----

    /// What's at address `a`, a `ty`.
    pub fn place(&mut self, a: Addr, ty: Ty, at: u32) -> E {
        // (one of 16 bytes can't be read at once: as any other)
        let wide = self.types.size(ty) == Some(16) && !self.types.in_memory(ty);
        let ty = if wide { self.types.plain(ty) } else { ty };
        if let Some(atomic) = self.types.shares(ty)
            && !self.types.in_memory(ty)
        {
            return E { v: V::Shared(a, atomic), ty: self.types.plain(ty), at };
        }
        if let Base::Var(name, of, _) = &a.base
            && a.off == 0
            && !self.types.in_memory(*of)
            && self.types.ir(*of) == self.types.ir(ty)
            && !self.types.in_memory(ty)
        {
            return E { v: V::Var(*name), ty, at };
        }
        E { v: V::Mem(a), ty, at }
    }

    /// The address `e`, a pointer, holds.
    pub fn held(&mut self, e: &E) -> Addr {
        match &e.v {
            V::Ptr(a) => a.clone(),
            V::Int(n) => Addr { base: Base::Zero, off: *n },
            _ => {
                let to = self.types.target(e.ty).unwrap_or(VOID);
                let of = self.types.pointee(to);
                Addr { base: Base::At(self.value(e), of), off: 0 }
            }
        }
    }

    /// The place `e`, to be read and written more than once: with nothing in its address that does something.
    pub fn steady(&mut self, e: E) -> E {
        let hold = |a: &Addr| matches!(&a.base, Base::At(x, _) if calls(x));
        match e.v {
            V::Mem(a) if hold(&a) => {
                let a = self.kept_address(a);
                E { v: V::Mem(a), ..e }
            }
            V::Bits(a, first, bits) if hold(&a) => {
                let a = self.kept_address(a);
                E { v: V::Bits(a, first, bits), ..e }
            }
            V::Shared(a, atomic) if hold(&a) => {
                let a = self.kept_address(a);
                E { v: V::Shared(a, atomic), ..e }
            }
            _ => e,
        }
    }

    /// Address `a`, kept in a variable.
    pub fn kept_address(&mut self, a: Addr) -> Addr {
        let Addr { base: Base::At(x, of), off } = a else { return a };
        let name = self.temp(pointer(of.clone()));
        self.put(IRNode::Assign { name, value: x });
        Addr { base: Base::At(var(name), of), off }
    }

    /// `value`, a value of the place's type, is written to it.
    pub fn write(&mut self, place: &E, value: &E) {
        if let V::Shared(a, atomic) = &place.v {
            return self.store(a, place.ty, value, *atomic);
        }
        let node = match &place.v {
            V::Var(name) => IRNode::Assign { name: *name, value: self.value(value) },
            V::Mem(a) if self.types.in_memory(place.ty) => {
                let size = self.types.size(place.ty).unwrap_or(0);
                if size == 0 {
                    return;
                }
                let of = super::types::area(size as usize);
                let to = self.address(a, &of);
                let from = self.value(value);
                IRNode::Call { name: COPY.into(), args: vec![to, cast(from, pointer(Type::Float)), int(size)] }
            }
            V::Mem(a) => {
                let of = if self.types.is_pointer(place.ty) { bytes() } else { self.types.ir(place.ty) };
                let dst = unary(Token::Star, self.address(a, &of));
                let mut value = self.value(value);
                if of == bytes() && self.types.ir(place.ty) != bytes() {
                    value = cast(value, bytes());
                }
                IRNode::Store { dst, value }
            }
            V::Bits(a, first, bits) => {
                let (first, bits) = (u32::from(*first), u32::from(*bits));
                let unit = self.types.promoted(place.ty);
                let of = self.types.ir(place.ty);
                let mask = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
                let dst = unary(Token::Star, self.address(a, &of));
                let value = self.converted(value.clone(), unit);
                let new = match value.v {
                    V::Int(n) => self.number(self.types.wrap(((n as u64 & mask) << first) as i64, unit), unit),
                    _ => {
                        let value = self.value(&value);
                        let low = binary(value, Token::Ampersand, self.number(self.types.wrap(mask as i64, unit), unit));
                        if first == 0 { low } else { binary(low, Token::Shl, int(i64::from(first))) }
                    }
                };
                let ty = self.types.ir(unit);
                let old = if of == ty { dst.clone() } else { cast(dst.clone(), ty) };
                let others = binary(old, Token::Ampersand, self.number(self.types.wrap(!(mask << first) as i64, unit), unit));
                let mut all = binary(others, Token::Pipe, new);
                if of != self.types.ir(unit) {
                    all = cast(all, of);
                }
                IRNode::Store { dst, value: all }
            }
            _ => return,
        };
        self.put(node);
    }

    pub fn put(&mut self, node: IRNode) {
        self.out.push(St::Node(node));
    }

    /// `e`'s value, kept in a new variable.
    pub fn kept(&mut self, e: E) -> E {
        let e = self.decayed(e);
        match &e.v {
            V::Int(_) | V::Float(_) | V::Nothing => return e,
            V::Ptr(Addr { base: Base::Var(..) | Base::Function(_) | Base::Text(_) | Base::Zero, .. }) => return e,
            V::Mem(a) if self.types.in_memory(e.ty) => {
                let a = self.kept_address(a.clone());
                return E { v: V::Mem(a), ..e };
            }
            _ => {}
        }
        let value = self.value(&e);
        let ty = if matches!(e.v, V::Truth(_)) { Type::Int } else { self.types.ir(e.ty) };
        let name = self.temp(ty);
        self.put(IRNode::Assign { name, value });
        E { v: V::Var(name), ..e }
    }

    /// All that's to be done after what's been read (`p` in `*p++` made one more) is done here, and `e` is what it was before.
    pub fn settled(&mut self, e: E) -> E {
        if self.after.len() <= self.after_from {
            return e;
        }
        let after = self.after.split_off(self.after_from);
        let changed: Vec<Name> = after.iter().filter_map(|n| if let IRNode::Assign { name, .. } = n { Some(*name) } else { None }).collect();
        let e = if self.reads(&e, &changed) { self.kept(e) } else { e };
        for node in after {
            self.put(node);
        }
        e
    }

    fn reads(&self, e: &E, names: &[Name]) -> bool {
        let reads = |x: &Expr| any(x, &|x| matches!(x, Expr::Variable(name) if names.contains(name)));
        match &e.v {
            V::Val(x) | V::Truth(x) => reads(x) || calls(x),
            V::Var(name) => names.contains(name),
            V::Mem(a) | V::Bits(a, ..) | V::Ptr(a) => match &a.base {
                Base::At(x, _) => reads(x),
                Base::Var(name, ..) => names.contains(name),
                _ => false,
            },
            V::Shared(..) => true,
            V::Int(_) | V::Float(_) | V::Nothing => false,
        }
    }

    /// `e` isn't used: only what it does is kept.
    pub fn unused(&mut self, e: E) {
        // (a `volatile` one is read all the same)
        let e = if let V::Shared(..) = e.v { self.decayed(e) } else { e };
        if let V::Val(x) | V::Truth(x) | V::Mem(Addr { base: Base::At(x, _), .. }) = e.v {
            self.done(x);
        }
        self.flush();
    }

    /// What `x` does, without its value.
    fn done(&mut self, x: Expr) {
        if !calls(&x) {
            return;
        }
        match x {
            Expr::Call { name, args } if name != FN_ADDRESS => self.put(IRNode::Call { name, args }),
            Expr::Cast { expr, .. } | Expr::Unary { expr, .. } => self.done(expr.take()),
            Expr::Binary { left, op, right } if !matches!(op, Token::AndAnd | Token::OrOr) => {
                self.done(left.take());
                self.done(right.take());
            }
            Expr::Ternary { cond, then, otherwise } => {
                let outer = std::mem::take(&mut self.out);
                self.done(then.take());
                let yes = std::mem::take(&mut self.out);
                self.done(otherwise.take());
                let no = std::mem::replace(&mut self.out, outer);
                self.out.push(St::If(cond.take(), yes, no));
            }
            Expr::Binary { left, op, right } => {
                let outer = std::mem::take(&mut self.out);
                self.done(right.take());
                let then = std::mem::replace(&mut self.out, outer);
                let (yes, no) = if op == Token::AndAnd { (then, Vec::new()) } else { (Vec::new(), then) };
                self.out.push(St::If(left.take(), yes, no));
            }
            x => self.put(IRNode::Eval(x)),
        }
    }
}
