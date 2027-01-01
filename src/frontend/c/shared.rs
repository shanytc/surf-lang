//! `volatile` and `_Atomic`: what's read and written in memory each time the program says so, an `_Atomic`'s changes as one
//! step that no other thread comes between; and gcc's functions for that, which `stdatomic.h` is made of.

use super::lex::P;
use super::types::*;
use super::value::*;
use super::{R, Reader};
use crate::frontend::{Expr, IRNode, Token, Type};

/// How a place changes: what's there is taken with `keep`, turned round with `flip`, and `add` added to it.
#[derive(Clone, Copy, PartialEq)]
enum Change {
    Set,
    Add,
    Sub,
    And,
    Or,
    Xor,
}

impl Reader<'_> {
    fn atomic_call(&self, name: &str, args: Vec<Expr>) -> Expr {
        Expr::Call { name: name.into(), args }
    }

    /// The address of variable `name`, as a 64-bit number's.
    fn wide_at(&self, name: crate::frontend::names::Name) -> Expr {
        cast(unary(Token::Ampersand, var(name)), pointer(Type::I64))
    }

    /// `e`, a value of 8 bytes, in a variable: its address.
    fn wide_kept(&mut self, e: &E) -> Expr {
        let ty = self.types.ir(e.ty);
        let value = self.value(e);
        let name = self.temp(ty);
        self.put(IRNode::Assign { name, value });
        self.wide_at(name)
    }

    /// `e`, of 4 bytes, as an int with the same bits; of fewer: as an int.
    fn bits_of(&mut self, e: &E) -> Expr {
        let value = self.value(e);
        if e.ty != FLOAT {
            return if self.types.ir(e.ty) == Type::Int { value } else { cast(value, Type::Int) };
        }
        let name = self.temp(Type::F32);
        self.put(IRNode::Assign { name, value });
        unary(Token::Star, cast(unary(Token::Ampersand, var(name)), pointer(Type::Int)))
    }

    /// The value of type `ty` that `bits`, an int, stands for.
    fn from_bits(&mut self, bits: Expr, ty: Ty) -> Expr {
        if ty == FLOAT {
            let name = self.temp(Type::Int);
            self.put(IRNode::Assign { name, value: bits });
            return unary(Token::Star, cast(unary(Token::Ampersand, var(name)), pointer(Type::F32)));
        }
        let of = self.types.ir(ty);
        if of == Type::Int { bits } else { cast(bits, of) }
    }

    fn small_mask(&self, ty: Ty) -> Expr {
        int(if self.types.size(ty) == Some(1) { 0xFF } else { 0xFFFF })
    }

    /// What's at `a`, a `ty`, read now.
    pub fn load(&mut self, a: &Addr, ty: Ty) -> Expr {
        match self.types.size(ty) {
            Some(8) if self.types.is_float(ty) => {
                let at = self.address(a, &Type::Float);
                self.atomic_call("__sf_atomic_load_f", vec![at])
            }
            Some(8) => {
                let at = self.address(a, &bytes());
                let read = self.atomic_call("__sf_atomic_load_ptr", vec![at]);
                let of = self.types.ir(ty);
                if of == bytes() { read } else { cast(read, of) }
            }
            Some(4) => {
                let at = self.address(a, &Type::Int);
                let read = self.atomic_call("__sf_atomic_load", vec![at]);
                self.from_bits(read, ty)
            }
            size => {
                let byte = size == Some(1);
                let at = self.address(a, if byte { &Type::U8 } else { &Type::U16 });
                let read = self.atomic_call(if byte { "__sf_atomic_load8" } else { "__sf_atomic_load16" }, vec![at]);
                self.from_bits(read, ty)
            }
        }
    }

    /// `value`, a `ty`, put at `a` now: where it's `atomic`, no other thread sees what's written before it after it.
    pub fn store(&mut self, a: &Addr, ty: Ty, value: &E, atomic: bool) {
        let node = match self.types.size(ty) {
            Some(8) if !atomic && self.types.is_float(ty) => {
                let value = self.value(value);
                IRNode::Call { name: "__sf_atomic_put_f".into(), args: vec![self.address(a, &Type::Float), value] }
            }
            Some(8) if !atomic => {
                let value = self.value(value);
                let value = if self.types.ir(ty) == bytes() { value } else { cast(value, bytes()) };
                IRNode::Call { name: "__sf_atomic_put_ptr".into(), args: vec![self.address(a, &bytes()), value] }
            }
            Some(8) => {
                let from = self.wide_kept(value);
                IRNode::Call { name: "__sf_atomic_store64".into(), args: vec![self.address(a, &Type::I64), from] }
            }
            Some(4) => {
                let bits = self.bits_of(value);
                let name = if atomic { "__sf_atomic_store" } else { "__sf_atomic_put" };
                IRNode::Call { name: name.into(), args: vec![self.address(a, &Type::Int), bits] }
            }
            size => {
                let bits = self.bits_of(value);
                let (name, of) = match (size == Some(1), atomic) {
                    (true, true) => ("__sf_atomic_store8", Type::U8),
                    (true, false) => ("__sf_atomic_put8", Type::U8),
                    (false, true) => ("__sf_atomic_store16", Type::U16),
                    (false, false) => ("__sf_atomic_put16", Type::U16),
                };
                IRNode::Call { name: name.into(), args: vec![self.address(a, &of), bits] }
            }
        };
        self.put(node);
    }

    /// What's at `a`, a `ty`, changed by `by` (a `ty`) in one step: what it was, in a variable.
    fn change(&mut self, a: &Addr, ty: Ty, how: Change, by: E, at: u32) -> R<E> {
        if self.types.is_float(ty) && how != Change::Set {
            return Err(self.wrong(at, "an `_Atomic` float changed in one step isn't supported yet"));
        }
        let of = self.types.ir(ty);
        let not = |e: Expr| binary(e, Token::Caret, int(-1));
        if self.types.size(ty) == Some(8) {
            let old = self.temp(of);
            let to = self.wide_at(old);
            let by = self.converted_bits(by, how);
            let place = self.address(a, &Type::I64);
            let node = match how {
                Change::Set | Change::Add | Change::Sub => {
                    let name = if how == Change::Set { "__sf_atomic_swap64" } else { "__sf_atomic_add64" };
                    let by = self.wide_kept(&by);
                    IRNode::Call { name: name.into(), args: vec![place, by, to] }
                }
                _ => {
                    let by = self.kept(by);
                    let ones = self.e(V::Int(-1), by.ty, at);
                    let none = self.e(V::Int(0), by.ty, at);
                    let (keep, flip) = match how {
                        Change::And => (by, none),
                        Change::Or => (self.arithmetic(P::Xor, by.clone(), ones, at)?, by),
                        _ => (ones, by),
                    };
                    let (keep, flip) = (self.wide_kept(&keep), self.wide_kept(&flip));
                    IRNode::Call { name: "__sf_atomic_bits64".into(), args: vec![place, keep, flip, to] }
                }
            };
            self.put(node);
            return Ok(self.e(V::Var(old), ty, at));
        }
        let small = self.types.size(ty) != Some(4);
        let by = self.kept(by);
        let by = self.bits_of(&by);
        let (keep, flip, add) = match how {
            Change::Set => (int(0), by, int(0)),
            Change::Add => (int(-1), int(0), by),
            Change::Sub => (int(-1), int(0), binary(int(0), Token::Minus, by)),
            Change::And => (by, int(0), int(0)),
            Change::Or => (not(by.clone()), by, int(0)),
            Change::Xor => (int(-1), by, int(0)),
        };
        let was = if small {
            let mask = self.small_mask(ty);
            let place = self.address(a, &Type::U8);
            self.atomic_call("__sf_atomic_small", vec![place, mask, keep, flip, add])
        } else {
            let place = self.address(a, &Type::Int);
            match how {
                Change::Set => self.atomic_call("__sf_atomic_swap", vec![place, flip]),
                Change::Add | Change::Sub => self.atomic_call("__sf_atomic_add", vec![place, add]),
                _ => self.atomic_call("__sf_atomic_bits", vec![place, keep, flip]),
            }
        };
        let was = self.from_bits(was, ty);
        let was = self.e(V::Val(was), ty, at);
        Ok(self.kept(was))
    }

    /// `by`, of 8 bytes, as what's added: its negative to take it away.
    fn converted_bits(&mut self, by: E, how: Change) -> E {
        if how != Change::Sub {
            return by;
        }
        let of = self.types.ir(by.ty);
        let value = self.value(&by);
        let less = binary(cast(int(0), Type::I64), Token::Minus, if of == Type::I64 { value } else { cast(value, Type::I64) });
        E { v: V::Val(less), ty: LLONG, at: by.at }
    }

    /// What's added to a `ty` for `by`: so many bytes for an address.
    fn step_of(&mut self, ty: Ty, by: E, at: u32) -> R<E> {
        if !self.types.is_pointer(ty) {
            return Ok(self.converted(by, ty));
        }
        let size = self.types.target(ty).and_then(|to| self.types.size(to)).unwrap_or(1);
        let by = self.converted(by, LLONG);
        let size = self.e(V::Int(size), LLONG, at);
        self.arithmetic(P::Mul, by, size, at)
    }

    /// `left op= right`, `left` an `_Atomic`: what it was before, and what it is after.
    pub fn atomic_step(&mut self, op: P, left: &E, right: E, at: u32) -> R<(E, E)> {
        let V::Shared(a, _) = &left.v else { return Err(self.wrong(at, "this isn't an `_Atomic`")) };
        let a = a.clone();
        let how = match op {
            P::Add => Change::Add,
            P::Sub => Change::Sub,
            P::And => Change::And,
            P::Or => Change::Or,
            P::Xor => Change::Xor,
            _ => return Err(self.wrong(at, "this isn't supported yet for an `_Atomic`: read it, and use `atomic_compare_exchange_weak`")),
        };
        let right = self.decayed(right);
        if !self.types.is_integer(right.ty) || left.ty == BOOL {
            return Err(self.wrong(at, "an `_Atomic` can only be changed by a whole number in one step so far"));
        }
        let by = self.converted(right.clone(), if self.types.is_pointer(left.ty) { LLONG } else { left.ty });
        let by = self.kept(by);
        let step = self.step_of(left.ty, by.clone(), at)?;
        let was = self.change(&a, left.ty, how, step, at)?;
        let new = self.arithmetic(op, was.clone(), by, at)?;
        let new = self.converted(new, left.ty);
        Ok((was, new))
    }

    /// Whether `name` is one of gcc's functions for this.
    pub fn is_atomic_function(name: &str) -> bool {
        name.starts_with("__atomic_") || name.starts_with("__sync_") || name.starts_with("__c11_atomic_fetch_")
    }

    /// A call of `name` (see `is_atomic_function`), read from its `(` on.
    pub fn atomic_function(&mut self, name: &str, at: u32) -> R<E> {
        self.want(P::LParen)?;
        self.depth += 1;
        let mut args = Vec::new();
        while !self.tok().is(P::RParen) {
            let e = self.assignment()?;
            let e = self.decayed(e);
            args.push(self.kept(e));
            if !self.eat(P::Comma) {
                break;
            }
        }
        self.depth -= 1;
        self.want(P::RParen)?;
        let nothing = self.e(V::Nothing, VOID, at);
        if matches!(name, "__atomic_thread_fence" | "__atomic_signal_fence" | "__sync_synchronize") {
            // (any locked instruction keeps all that's before it before all that's after it)
            let zero = self.e(V::Int(0), INT, at);
            let zero = self.value(&zero);
            let place = self.temp(Type::Int);
            self.put(IRNode::Assign { name: place, value: zero });
            self.put(IRNode::Call { name: "__sf_atomic_store".into(), args: vec![unary(Token::Ampersand, var(place)), int(0)] });
            return Ok(nothing);
        }
        let least = match name {
            "__atomic_load_n" | "__atomic_clear" | "__atomic_test_and_set" | "__sync_lock_release" => 1,
            "__atomic_compare_exchange_n" | "__sync_val_compare_and_swap" | "__sync_bool_compare_and_swap" => 3,
            _ => 2,
        };
        if args.len() < least {
            return Err(self.wrong(at, format!("`{name}` takes at least {least} values")));
        }
        let Some(to) = self.types.target(args[0].ty).filter(|_| self.types.is_pointer(args[0].ty)) else {
            return Err(self.wrong(at, format!("what `{name}` works on is given by its address")));
        };
        let mut ty = self.types.plain(to);
        if ty == VOID && matches!(name, "__atomic_clear" | "__atomic_test_and_set") {
            ty = UCHAR;
        }
        if !self.types.is_scalar(ty) {
            return Err(self.wrong(at, format!("`{name}` works on a number or an address, not a `{}`", self.type_name(ty))));
        }
        let a = self.held(&args[0]);
        let zero = self.e(V::Int(0), INT, at);
        match name {
            "__atomic_load_n" => {
                let read = self.load(&a, ty);
                let read = self.e(V::Val(read), ty, at);
                return Ok(self.kept(read));
            }
            "__atomic_store_n" => {
                let value = self.given(args[1].clone(), ty, "given")?;
                self.store(&a, ty, &value, true);
                return Ok(nothing);
            }
            "__atomic_clear" | "__sync_lock_release" => {
                let zero = self.converted(zero, ty);
                self.store(&a, ty, &zero, true);
                return Ok(nothing);
            }
            "__atomic_test_and_set" => {
                let one = self.e(V::Int(1), INT, at);
                let one = self.converted(one, ty);
                let was = self.change(&a, ty, Change::Set, one, at)?;
                return Ok(self.converted(was, BOOL));
            }
            "__atomic_exchange_n" | "__sync_lock_test_and_set" => {
                let value = self.given(args[1].clone(), ty, "given")?;
                return self.change(&a, ty, Change::Set, value, at);
            }
            "__atomic_compare_exchange_n" => {
                let there = self.pointed(args[1].clone(), at)?;
                let expected = self.converted(there.clone(), ty);
                let expected = self.kept(expected);
                let new = self.given(args[2].clone(), ty, "given")?;
                let was = self.exchanged(&a, ty, &expected, new, at)?;
                let same = self.arithmetic_same(was.clone(), expected, at)?;
                let same = self.kept(same);
                let was = self.converted(was, there.ty);
                self.write(&there, &was);
                return Ok(self.converted(same, BOOL));
            }
            "__sync_val_compare_and_swap" | "__sync_bool_compare_and_swap" => {
                let expected = self.given(args[1].clone(), ty, "given")?;
                let expected = self.kept(expected);
                let new = self.given(args[2].clone(), ty, "given")?;
                let was = self.exchanged(&a, ty, &expected, new, at)?;
                if name == "__sync_val_compare_and_swap" {
                    return Ok(was);
                }
                let same = self.arithmetic_same(was, expected, at)?;
                return Ok(self.converted(same, BOOL));
            }
            _ => {}
        }
        // (`__atomic_fetch_add`: what it was; `__atomic_add_fetch`: what it is; and the same of `__sync_`)
        let word = name.trim_start_matches("__c11_atomic_").trim_start_matches("__atomic_").trim_start_matches("__sync_");
        let (word, before) = match word.strip_prefix("fetch_and_").or_else(|| word.strip_prefix("fetch_")) {
            Some(word) => (word, true),
            None => (word.strip_suffix("_and_fetch").or_else(|| word.strip_suffix("_fetch")).unwrap_or(word), false),
        };
        let op = match word {
            "add" => P::Add,
            "sub" => P::Sub,
            "and" => P::And,
            "or" => P::Or,
            "xor" => P::Xor,
            _ => return Err(self.wrong(at, format!("`{name}` isn't supported yet"))),
        };
        // (gcc's own add bytes to an address; C's `atomic_fetch_add` as many of what's there)
        let bytes = self.types.is_pointer(ty) && !name.starts_with("__c11_");
        let left = self.e(V::Shared(a, true), if bytes { ULLONG } else { ty }, at);
        let (was, new) = self.atomic_step(op, &left, args[1].clone(), at)?;
        let e = if before { was } else { new };
        Ok(if bytes { self.converted(e, ty) } else { e })
    }

    fn arithmetic_same(&mut self, a: E, b: E, at: u32) -> R<E> {
        let (a, b) = (self.value(&a), self.value(&b));
        Ok(self.e(V::Truth(binary(a, Token::EqualEqual, b)), INT, at))
    }

    /// `new` put at `a`, a `ty`, if `expected` is there: what was there, in a variable.
    fn exchanged(&mut self, a: &Addr, ty: Ty, expected: &E, new: E, at: u32) -> R<E> {
        if self.types.is_float(ty) {
            return Err(self.wrong(at, "an `_Atomic` float compared and changed in one step isn't supported yet"));
        }
        let of = self.types.ir(ty);
        if self.types.size(ty) == Some(8) {
            let old = self.temp(of);
            let to = self.wide_at(old);
            let (expected, new) = (self.wide_kept(expected), self.wide_kept(&new));
            let place = self.address(a, &Type::I64);
            self.put(IRNode::Call { name: "__sf_atomic_cas64".into(), args: vec![place, expected, new, to] });
            return Ok(self.e(V::Var(old), ty, at));
        }
        let (expected, new) = (self.bits_of(expected), self.bits_of(&new));
        let was = if self.types.size(ty) == Some(4) {
            let place = self.address(a, &Type::Int);
            self.atomic_call("__sf_atomic_cas", vec![place, expected, new])
        } else {
            let mask = self.small_mask(ty);
            let place = self.address(a, &Type::U8);
            self.atomic_call("__sf_atomic_cas_small", vec![place, mask, expected, new])
        };
        let was = self.from_bits(was, ty);
        let was = self.e(V::Val(was), ty, at);
        Ok(self.kept(was))
    }
}
