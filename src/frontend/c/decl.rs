//! C's declarations: types, variables, functions, and what they start with.

use super::lex::{w, Tok, K, P};
use super::types::*;
use super::value::*;
use super::{Body, Global, Problem, Reader, Sym, R, Table};
use crate::frontend::lower::ZERO;
use crate::frontend::names::Name;
use crate::frontend::parser::GLOBAL_PREFIX;
use crate::frontend::{Expr, IRNode, Literal, Local, Token, Type};

/// How a declaration keeps what it declares.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keep {
    Plain,
    Typedef,
    Extern,
    Static,
}

/// A value something starts with, so many bytes after where it starts.
pub struct Item {
    pub off: i64,
    pub ty: Ty,
    pub bits: Option<(u8, u8)>,
    pub what: Start,
}

pub enum Start {
    Value(E),
    /// a text's bytes in an array of characters
    Text(Vec<u8>),
}

/// An address in what a global starts with: where it's kept, of what, and how far into that.
#[derive(Clone, Debug)]
pub struct Place {
    pub off: i64,
    pub of: Base,
    pub plus: i64,
}

impl Reader<'_> {
    /// Whether a type starts at token `t`.
    pub fn starts_type(&self, t: &Tok) -> bool {
        if t.k != K::Ident {
            return false;
        }
        if t.v < w::LAST_KEYWORD {
            return !matches!(
                t.v,
                w::BREAK | w::CASE | w::CONTINUE | w::DEFAULT | w::DO | w::ELSE | w::FOR | w::GOTO | w::IF | w::RETURN | w::SIZEOF | w::SWITCH | w::WHILE | w::ALIGNOF | w::GENERIC | w::EXTENSION | w::ASM | w::ASM_ | w::STATIC_ASSERT
            );
        }
        matches!(self.find(t.v), Some(Sym::Typedef(_)))
    }

    /// `__attribute__((...))`, `__declspec(...)`: whether they ask for no gaps, and how much they align to.
    fn attributes(&mut self) -> (bool, i64) {
        let (mut packed, mut align) = (false, 0);
        loop {
            let t = self.tok();
            if t.k != K::Ident || !matches!(t.v, w::ATTRIBUTE | w::DECLSPEC | w::EXTENSION | w::CDECL | w::STDCALL | w::ASM | w::ASM_) {
                return (packed, align);
            }
            self.i += 1;
            if !self.tok().is(P::LParen) {
                continue;
            }
            let mut depth = 0;
            loop {
                let t = self.tok();
                match t.k {
                    K::Punct if t.is(P::LParen) => depth += 1,
                    K::Punct if t.is(P::RParen) => depth -= 1,
                    K::Ident if matches!(t.v, w::PACKED | w::PACKED_) => packed = true,
                    K::Ident if matches!(t.v, w::ALIGNED | w::ALIGNED_ | w::ALIGN) => {
                        align = 16;
                        if self.toks[self.i + 1].is(P::LParen) && self.toks[self.i + 2].k == K::Number {
                            align = self.words.text(self.toks[self.i + 2].v).parse().unwrap_or(16);
                        }
                    }
                    K::Ident if matches!(self.words.text(t.v), "noinline" | "__noinline__") => self.says_apart = true,
                    K::Ident if matches!(self.words.text(t.v), "vector_size" | "__vector_size__") && self.toks[self.i + 1].is(P::LParen) => {
                        // (`sizeof(int) * 4` too; -1: not a size)
                        self.i += 2;
                        depth += 1;
                        self.vector = Some(self.constant().unwrap_or(-1));
                        continue;
                    }
                    K::End => return (packed, align),
                    _ => {}
                }
                self.i += 1;
                if depth == 0 {
                    break;
                }
            }
        }
    }

    /// The type a declaration starts with, and how what it declares is kept.
    pub fn specifiers(&mut self) -> R<(Keep, Ty, i64)> {
        let start = self.tok().at;
        let mut keep = Keep::Plain;
        let mut align = 0;
        let mut ty: Option<Ty> = None;
        let (mut volatile, mut atomic) = (false, false);
        // (how many times `long`, `short`, ... are written)
        let (mut longs, mut short, mut signed, mut unsigned, mut base) = (0, false, false, false, None);
        loop {
            let t = self.tok();
            if t.k != K::Ident {
                break;
            }
            match t.v {
                w::TYPEDEF => keep = Keep::Typedef,
                w::EXTERN => keep = Keep::Extern,
                w::STATIC => keep = Keep::Static,
                w::AUTO | w::REGISTER | w::CONST | w::CONST_ | w::CONST__ | w::RESTRICT | w::RESTRICT_ | w::RESTRICT__ | w::INLINE | w::INLINE_ | w::INLINE__
                | w::FORCEINLINE | w::NORETURN => {}
                w::VOLATILE | w::VOLATILE_ | w::VOLATILE__ => volatile = true,
                w::ATOMIC => {
                    atomic = true;
                    // (`_Atomic(int)`)
                    if self.toks[self.i + 1].is(P::LParen) {
                        self.i += 2;
                        ty = Some(self.type_name_here()?);
                        self.want(P::RParen)?;
                        continue;
                    }
                }
                w::THREAD_LOCAL => return Err(self.wrong(t.at, format!("`{}` isn't supported yet", self.words.text(t.v)))),
                w::ATTRIBUTE | w::DECLSPEC | w::EXTENSION | w::CDECL | w::STDCALL => {
                    align = self.attributes().1.max(align);
                    continue;
                }
                w::ALIGNAS => {
                    self.i += 1;
                    self.want(P::LParen)?;
                    let n = if self.starts_type(&self.tok()) {
                        let ty = self.type_name_here()?;
                        self.types.align(ty)
                    } else {
                        self.constant()?
                    };
                    align = n.max(align);
                    self.want(P::RParen)?;
                    continue;
                }
                w::LONG => longs += 1,
                w::SHORT => short = true,
                w::SIGNED | w::SIGNED_ => signed = true,
                w::UNSIGNED => unsigned = true,
                w::VOID => base = Some(VOID),
                w::BOOL => base = Some(BOOL),
                w::CHAR => base = Some(CHAR),
                w::INT => base = Some(base.unwrap_or(INT)),
                w::INT64 => longs = 2,
                w::INT_128 => base = Some(INT128),
                w::FLOAT => base = Some(FLOAT),
                w::DOUBLE => base = Some(DOUBLE),
                w::STRUCT | w::UNION => {
                    ty = Some(self.record()?);
                    continue;
                }
                w::ENUM => {
                    ty = Some(self.enumeration()?);
                    continue;
                }
                w::TYPEOF | w::TYPEOF_ => {
                    self.i += 1;
                    self.want(P::LParen)?;
                    ty = Some(if self.starts_type(&self.tok()) {
                        self.type_name_here()?
                    } else {
                        let aside = self.put_aside();
                        let e = self.expression();
                        self.take_back(aside);
                        e?.ty
                    });
                    self.want(P::RParen)?;
                    continue;
                }
                word if word >= w::LAST_KEYWORD => {
                    // (a type's name, unless there's a type already: then it's what's declared)
                    if ty.is_some() || base.is_some() || longs > 0 || short || signed || unsigned {
                        break;
                    }
                    match self.find(word) {
                        Some(Sym::Typedef(found)) => ty = Some(found),
                        _ => break,
                    }
                }
                _ => break,
            }
            self.i += 1;
        }
        let ty = match ty {
            Some(ty) => ty,
            None => {
                let pick = |plain: Ty| if unsigned { Ty(plain.0 + 1) } else { plain };
                match base {
                    Some(CHAR) => if unsigned { UCHAR } else if signed { SCHAR } else { CHAR },
                    Some(DOUBLE) if longs > 0 => LDOUBLE,
                    Some(INT128) => pick(INT128),
                    Some(other) if other != INT => other,
                    _ if short => pick(SHORT),
                    _ if longs == 1 => pick(LONG),
                    _ if longs > 1 => pick(LLONG),
                    None if !signed && !unsigned => {
                        let mut problem = *self.unexpected("a type");
                        problem.at = start;
                        if let K::Ident = self.tok().k {
                            problem.message = format!("cannot find the type `{}`", self.words.text(self.tok().v));
                        }
                        return Err(Box::new(problem));
                    }
                    _ => pick(INT),
                }
            }
        };
        let ty = self.as_vector(ty)?;
        if atomic && (self.types.in_memory(ty) || self.types.size(ty) == Some(16)) {
            return Err(self.wrong(start, format!("an `_Atomic` `{}` isn't supported yet", self.type_name(ty))));
        }
        let ty = if volatile || atomic { self.types.as_shared(ty, atomic) } else { ty };
        Ok((keep, ty, align))
    }

    /// `struct S { ... }`, `struct S`, and with `union`.
    fn record(&mut self) -> R<Ty> {
        let union = self.tok().v == w::UNION;
        self.i += 1;
        let (mut packed, mut align) = self.attributes();
        let t = self.tok();
        let tag = if t.k == K::Ident && t.v >= w::LAST_KEYWORD {
            self.i += 1;
            t.v
        } else {
            0
        };
        if !self.tok().is(P::LBrace) {
            if tag == 0 {
                return Err(self.unexpected("the struct's name or its fields"));
            }
            // (`struct S;`: one of its own here)
            let here = self.tok().is(P::Semi);
            if let Some(found) = if here { self.tag_here(tag) } else { self.find_tag(tag) } {
                return Ok(found);
            }
            let made = self.types.new_record(tag, union);
            self.add_tag(tag, made);
            return Ok(made);
        }
        let ty = match self.tag_here(tag).filter(|_| tag != 0) {
            Some(found) if self.types.is_open(found) => found,
            Some(found) if self.types.is_record(found) => return Err(self.wrong(t.at, format!("`{}` is declared twice", self.type_name(found)))),
            _ => {
                let made = self.types.new_record(tag, union);
                if tag != 0 {
                    self.add_tag(tag, made);
                }
                made
            }
        };
        self.i += 1;
        let mut fields: Vec<(u32, Ty, Option<i64>, i64)> = Vec::new();
        while !self.eat(P::RBrace) {
            if self.tok().k == K::Pack {
                self.pack = i64::from(self.tok().v);
                self.i += 1;
                continue;
            }
            if self.eat(P::Semi) {
                continue;
            }
            if self.tok().is_word(w::STATIC_ASSERT) {
                self.static_assert()?;
                continue;
            }
            let (_, base, aligned) = self.specifiers()?;
            if self.eat(P::Semi) {
                // (a struct without a name: its fields are this one's)
                if self.types.is_record(base) {
                    fields.push((0, base, None, aligned));
                }
                continue;
            }
            loop {
                let (name, field) = if self.tok().is(P::Colon) { (0, base) } else { self.declarator(base)? };
                let bits = if self.eat(P::Colon) { Some(self.constant()?) } else { None };
                let aligned = self.attributes().1.max(aligned);
                if bits.is_none() && self.types.size(field).is_none() && !matches!(self.types.kind(field), Kind::Array(_, None)) {
                    return Err(self.wrong(self.toks[self.i - 1].at, format!("a field can't be a `{}`: how big that is isn't known", self.type_name(field))));
                }
                fields.push((name, field, bits, aligned));
                if !self.eat(P::Comma) {
                    break;
                }
            }
            self.want(P::Semi)?;
        }
        let after = self.attributes();
        (packed, align) = (packed || after.0, align.max(after.1));
        let pack = if packed { 1 } else { self.pack };
        self.types.set_fields(ty, &fields, pack, self.windows);
        if align > 0 {
            self.types.set_align(ty, align);
        }
        Ok(ty)
    }

    /// `enum E { A, B = 5 }`: ints, each with a name.
    fn enumeration(&mut self) -> R<Ty> {
        self.i += 1;
        self.attributes();
        let t = self.tok();
        if t.k == K::Ident && t.v >= w::LAST_KEYWORD {
            self.i += 1;
            self.add_tag(t.v, INT);
        }
        if self.eat(P::LBrace) {
            let mut next = 0;
            while !self.eat(P::RBrace) {
                let name = self.name()?;
                self.attributes();
                if self.eat(P::Set) {
                    next = self.constant()?;
                }
                let ty = if next as i32 as i64 == next { INT } else if next as u32 as i64 == next { UINT } else { LLONG };
                self.add(name, Sym::Const(next, ty));
                next += 1;
                if !self.eat(P::Comma) {
                    self.want(P::RBrace)?;
                    break;
                }
            }
            self.attributes();
        }
        Ok(INT)
    }

    /// What's declared of type `base`: its name (0 for none) and its type (`*p`, `a[3]`, `(*f)(int)`).
    pub fn declarator(&mut self, base: Ty) -> R<(u32, Ty)> {
        let mut ty = base;
        loop {
            let t = self.tok();
            if self.eat(P::Mul) {
                ty = self.types.pointer(ty);
            } else if t.k == K::Ident && matches!(t.v, w::VOLATILE | w::VOLATILE_ | w::VOLATILE__ | w::ATOMIC) {
                self.i += 1;
                ty = self.types.as_shared(ty, t.v == w::ATOMIC);
            } else if t.k == K::Ident && matches!(t.v, w::CONST | w::CONST_ | w::CONST__ | w::RESTRICT | w::RESTRICT_ | w::RESTRICT__) {
                self.i += 1;
            } else if t.k == K::Ident && matches!(t.v, w::ATTRIBUTE | w::DECLSPEC | w::CDECL | w::STDCALL) {
                self.attributes();
            } else {
                break;
            }
        }
        let t = self.tok();
        if t.is(P::LParen) && !self.toks[self.i + 1].is(P::RParen) && (!self.starts_type(&self.toks[self.i + 1]) || self.toks[self.i + 1].is_word(w::CDECL) || self.toks[self.i + 1].is_word(w::STDCALL)) {
            // (what's in the `(...)` is of the type that what's after them makes)
            self.i += 1;
            while self.tok().k == K::Ident && matches!(self.tok().v, w::CDECL | w::STDCALL) {
                self.i += 1;
            }
            let inside = self.i;
            self.declarator(INT)?;
            self.want(P::RParen)?;
            let ty = self.after_name(ty, false)?;
            let end = std::mem::replace(&mut self.i, inside);
            let made = self.declarator(ty)?;
            self.i = end;
            return Ok(made);
        }
        let name = if t.k == K::Ident && t.v >= w::LAST_KEYWORD {
            self.i += 1;
            t.v
        } else {
            0
        };
        Ok((name, self.after_name(ty, false)?))
    }

    /// `[3]` and `(int, int)` after what's declared, a `ty`.
    fn after_name(&mut self, ty: Ty, param: bool) -> R<Ty> {
        let t = self.tok();
        if self.eat(P::LBracket) {
            while self.tok().k == K::Ident && matches!(self.tok().v, w::STATIC | w::CONST | w::RESTRICT | w::VOLATILE) {
                self.i += 1;
            }
            let n = if self.tok().is(P::RBracket) {
                None
            } else {
                let at = self.tok().at;
                let aside = self.put_aside();
                let e = self.assignment();
                self.take_back(aside);
                match e {
                    Ok(E { v: V::Int(n), ty, .. }) if self.types.is_integer(ty) => Some(n),
                    // (a parameter's: it's an address)
                    Ok(_) if self.in_params => None,
                    Ok(_) => {
                        let mut problem = *self.wrong(at, "an array's size has to be known when the program is built");
                        problem.help = Some("for one that's known while it runs, use `malloc(n * sizeof(int))`".into());
                        return Err(Box::new(problem));
                    }
                    Err(e) => return Err(e),
                }
            };
            self.want(P::RBracket)?;
            if n.is_some_and(|n| n < 0) {
                return Err(self.wrong(t.at, "an array can't have fewer than 0 values"));
            }
            let of = self.after_name(ty, param)?;
            return Ok(self.types.array(of, n));
        }
        if !self.eat(P::LParen) {
            self.attributes();
            return self.as_vector(ty);
        }
        // (its parameters' names are seen among them)
        let outer = std::mem::replace(&mut self.in_params, true);
        self.enter();
        let read = self.parameters();
        self.leave();
        self.in_params = outer;
        let (names, params, variadic, open) = read?;
        let returns = self.after_name(ty, param)?;
        self.param_names = names;
        Ok(self.types.function(returns, params, variadic, open))
    }

    #[allow(clippy::type_complexity)]
    fn parameters(&mut self) -> R<(Vec<u32>, Vec<Ty>, bool, bool)> {
        let (mut names, mut params) = (Vec::new(), Vec::new());
        if self.eat(P::RParen) {
            return Ok((names, params, false, true));
        }
        if self.tok().is_word(w::VOID) && self.toks[self.i + 1].is(P::RParen) {
            self.i += 2;
            return Ok((names, params, false, false));
        }
        loop {
            if self.eat(P::Dots) {
                self.want(P::RParen)?;
                return Ok((names, params, true, false));
            }
            let (_, base, _) = self.specifiers()?;
            let (name, ty) = self.declarator(base)?;
            self.attributes();
            let ty = match *self.types.kind(ty) {
                Kind::Array(of, _) => self.types.pointer(of),
                Kind::Function { .. } => self.types.pointer(ty),
                _ => ty,
            };
            if name != 0 {
                // (`int n, int a[n]`)
                self.add(name, Sym::Var { name: "".into(), ty, global: false });
            }
            names.push(name);
            params.push(ty);
            if !self.eat(P::Comma) {
                break;
            }
        }
        self.want(P::RParen)?;
        Ok((names, params, false, false))
    }

    /// A type as it's written in a cast or after `sizeof`: `int *`, `struct S[3]`.
    pub fn type_name_here(&mut self) -> R<Ty> {
        let (_, base, _) = self.specifiers()?;
        let (name, ty) = self.declarator(base)?;
        if name != 0 {
            return Err(self.wrong(self.toks[self.i - 1].at, "a type has no name here"));
        }
        Ok(ty)
    }

    pub fn static_assert(&mut self) -> R<()> {
        let at = self.tok().at;
        self.i += 1;
        self.want(P::LParen)?;
        let n = self.constant()?;
        let mut text = String::new();
        if self.eat(P::Comma) && self.tok().k == K::Text {
            let (mut bytes, _) = self.joined_text()?;
            bytes.pop();
            text = format!(": {}", String::from_utf8_lossy(&bytes));
        }
        self.want(P::RParen)?;
        self.want(P::Semi)?;
        if n == 0 { Err(self.wrong(at, format!("this isn't so{text}"))) } else { Ok(()) }
    }

    // ---- of the file ----

    /// A declaration in the file; a function's body is only kept for later.
    pub fn declaration(&mut self) -> R<()> {
        let t = self.tok();
        if t.k == K::Pack {
            self.pack = i64::from(t.v);
            self.i += 1;
            return Ok(());
        }
        if self.eat(P::Semi) {
            return Ok(());
        }
        if t.is_word(w::STATIC_ASSERT) {
            return self.static_assert();
        }
        self.says_apart = false;
        let (keep, base, align) = self.specifiers()?;
        if self.eat(P::Semi) {
            return Ok(());
        }
        let mut first = true;
        loop {
            let at = self.tok().at;
            self.param_names.clear();
            let (name, ty) = self.declarator(base)?;
            if name == 0 {
                return Err(self.unexpected("a name"));
            }
            self.attributes();
            if self.says_apart && self.types.is_function(ty) {
                self.apart.insert(name);
            }
            if first && self.types.is_function(ty) && self.tok().is(P::LBrace) {
                return self.function(name, ty, at);
            }
            first = false;
            self.file_variable(keep, name, ty, align, at)?;
            if !self.eat(P::Comma) {
                break;
            }
        }
        self.want(P::Semi)
    }

    fn function(&mut self, name: u32, ty: Ty, at: u32) -> R<()> {
        self.declare_function(name, ty, at)?;
        // (the program's own is taken, not Surf's)
        let again = self.own.contains(&name);
        if again && at < self.library {
            return Err(self.wrong(at, format!("the function `{}` is written twice", self.words.text(name))));
        }
        let start = self.i;
        // (its name's place)
        let at = self.toks[..start].iter().rfind(|t| t.k == K::Ident && t.v == name).map_or(at, |t| t.at);
        // (to the `}` that ends it)
        let mut depth = 0;
        let mut next = self.braces.partition_point(|at| (*at as usize) < start);
        loop {
            let Some(at) = self.braces.get(next) else { return Err(self.wrong(self.toks[start].at, "this `{` has no `}`")) };
            self.i = *at as usize + 1;
            next += 1;
            depth += if self.toks[*at as usize].is(P::LBrace) { 1 } else { -1 };
            if depth == 0 {
                break;
            }
        }
        if again {
            self.param_names.clear();
            return Ok(());
        }
        self.own.insert(name);
        self.bodies.push(Body { word: name, ty, params: std::mem::take(&mut self.param_names), start, end: self.i, at, pack: self.pack });
        Ok(())
    }

    fn declare_function(&mut self, name: u32, ty: Ty, at: u32) -> R<()> {
        if let Some(Sym::Function { ty: before, .. }) = self.find(name) {
            if !self.types.same(before, ty) {
                return Err(self.wrong(at, format!("`{}` is a `{}` here, and was declared as a `{}`", self.words.text(name), self.type_name(ty), self.type_name(before))));
            }
            // (`f()` says nothing of what it takes: the one that does is kept)
            if matches!(self.types.kind(ty), Kind::Function { open: true, .. }) {
                return Ok(());
            }
        }
        self.add(name, Sym::Function { ty });
        Ok(())
    }

    fn file_variable(&mut self, keep: Keep, name: u32, ty: Ty, align: i64, at: u32) -> R<()> {
        if keep == Keep::Typedef {
            self.add(name, Sym::Typedef(ty));
            return Ok(());
        }
        if self.types.is_function(ty) {
            return self.declare_function(name, ty, at);
        }
        let ir: Name = format!("{GLOBAL_PREFIX}{}", self.words.text(name)).into();
        self.global(ir, name, ty, keep == Keep::Extern, align, at)
    }

    /// Global variable `ir`, `name` in the program, and what it starts with if that's here.
    fn global(&mut self, ir: Name, name: u32, ty: Ty, elsewhere: bool, align: i64, at: u32) -> R<()> {
        if let Some(Sym::Var { ty: before, .. }) = self.symbol_here(name) {
            if !self.types.same(before, ty) {
                return Err(self.wrong(at, format!("`{}` is a `{}` here, and was declared as a `{}`", self.words.text(name), self.type_name(ty), self.type_name(before))));
            }
        }
        // (an array's size may be said by only one of its declarations)
        let known = |r: &Self, ty: Ty| r.types.size(ty).is_some();
        let index = match self.global_at.get(&ir) {
            Some(i) => *i,
            None => {
                self.globals.push(Global { name: ir, ty, bytes: None, places: Vec::new(), elsewhere: true, align, at });
                self.global_at.insert(ir, self.globals.len() - 1);
                self.globals.len() - 1
            }
        };
        if known(self, ty) || !known(self, self.globals[index].ty) {
            self.globals[index].ty = ty;
        }
        let ty = self.globals[index].ty;
        self.add(name, Sym::Var { name: ir, ty, global: true });
        if self.eat(P::Set) {
            if self.globals[index].bytes.is_some() {
                return Err(self.wrong(at, format!("`{}` starts with a value twice", self.words.text(name))));
            }
            if let Some((ty, end)) = self.long_table(ty) {
                self.tables.push(Table { global: index, ty, start: self.i, pack: self.pack });
                self.i = end;
                self.add(name, Sym::Var { name: ir, ty, global: true });
                let global = &mut self.globals[index];
                (global.bytes, global.ty, global.elsewhere) = (Some(Vec::new()), ty, false);
                return Ok(());
            }
            let mut items = Vec::new();
            let ty = self.start_values(ty, &mut items)?;
            self.add(name, Sym::Var { name: ir, ty, global: true });
            let size = self.types.size(ty).unwrap_or(0);
            let (bytes, places) = self.data(items, size)?;
            let global = &mut self.globals[index];
            (global.bytes, global.places, global.ty, global.elsewhere) = (Some(bytes), places, ty, false);
        } else if !elsewhere {
            self.globals[index].elsewhere = false;
        }
        Ok(())
    }

    /// Whether what a variable of type `ty` starts with, from here on, is long and may be read later, by another thread: its type,
    /// an array's size known, and where it ends.
    fn long_table(&mut self, ty: Ty) -> Option<(Ty, usize)> {
        /// Fewer tokens than this are read at once.
        const LONG: usize = 48;
        if self.file.is_some() || !self.tok().is(P::LBrace) {
            return None;
        }
        let mut depth = 0;
        let mut next = self.braces.partition_point(|at| (*at as usize) < self.i);
        let end = loop {
            let at = *self.braces.get(next)? as usize;
            next += 1;
            depth += if self.toks[at].is(P::LBrace) { 1 } else { -1 };
            if depth == 0 {
                break at;
            }
        };
        if end - self.i < LONG {
            return None;
        }
        if self.types.size(ty).is_some() {
            return Some((ty, end + 1));
        }
        // (`T a[] = {...}`: as many as there are between its commas, if each is one of its elements)
        let Kind::Array(of, None) = *self.types.kind(ty) else { return None };
        let whole = self.types.in_memory(of);
        let (mut count, mut depth, mut first) = (0, 0, true);
        for t in &self.toks[self.i + 1..end] {
            if t.k == K::Pack || first && (t.is(P::LBracket) || t.is(P::Dot) || t.is(P::Comma) || whole && !t.is(P::LBrace)) {
                return None;
            }
            count += i64::from(first);
            first = false;
            if t.k != K::Punct {
                continue;
            }
            match t {
                _ if t.is(P::LBrace) || t.is(P::LParen) || t.is(P::LBracket) => depth += 1,
                _ if t.is(P::RBrace) || t.is(P::RParen) || t.is(P::RBracket) => depth -= 1,
                _ if t.is(P::Comma) && depth == 0 => first = true,
                _ => {}
            }
        }
        // (one text in braces is an array of characters)
        if self.toks[self.i + 1].k == K::Text && self.types.is_integer(of) {
            return None;
        }
        Some((self.types.array(of, Some(count)), end + 1))
    }

    /// What's in `table`: its variable's bytes, and the addresses in them.
    pub fn table(&mut self, table: &Table) -> R<(Vec<u8>, Vec<Place>)> {
        (self.i, self.pack) = (table.start, table.pack);
        let mut items = Vec::new();
        let ty = self.start_values(table.ty, &mut items)?;
        let size = self.types.size(ty).unwrap_or(0);
        self.data(items, size)
    }

    // ---- in a function ----

    /// A declaration in a function.
    pub fn local_declaration(&mut self) -> R<()> {
        if self.tok().is_word(w::STATIC_ASSERT) {
            return self.static_assert();
        }
        let (keep, base, _) = self.specifiers()?;
        if self.eat(P::Semi) {
            return Ok(());
        }
        loop {
            let at = self.tok().at;
            let (name, ty) = self.declarator(base)?;
            if name == 0 {
                return Err(self.unexpected("a name"));
            }
            self.attributes();
            if keep == Keep::Typedef {
                self.add(name, Sym::Typedef(ty));
            } else if self.types.is_function(ty) {
                self.add(name, Sym::Function { ty });
            } else if keep == Keep::Extern {
                let ir: Name = format!("{GLOBAL_PREFIX}{}", self.words.text(name)).into();
                self.global(ir, name, ty, true, 0, at)?;
            } else if keep == Keep::Static {
                self.statics += 1;
                let ir: Name = self.hidden_global(Some(name));
                self.global(ir, name, ty, false, 0, at)?;
            } else {
                self.local(name, ty, at)?;
            }
            if !self.eat(P::Comma) {
                break;
            }
        }
        self.want(P::Semi)
    }

    fn local(&mut self, name: u32, ty: Ty, at: u32) -> R<()> {
        if self.symbol_here(name).is_some() {
            return Err(self.wrong(at, format!("`{}` is declared twice here", self.words.text(name))));
        }
        let ir = self.local_name(name);
        // (its own name is seen in what it starts with: `T *p = malloc(sizeof *p)`)
        self.add(name, Sym::Var { name: ir, ty, global: false });
        let mut ty = ty;
        if self.eat(P::Set) {
            if self.types.in_memory(ty) {
                let mut items = Vec::new();
                ty = self.start_values(ty, &mut items)?;
                self.add(name, Sym::Var { name: ir, ty, global: false });
                let a = Addr { base: Base::Var(ir, ty, false), off: 0 };
                self.start(a, ty, items, at)?;
            } else {
                let braced = self.eat(P::LBrace);
                let e = self.assignment()?;
                let e = self.given(e, ty, "given")?;
                if braced {
                    self.eat(P::Comma);
                    self.want(P::RBrace)?;
                }
                let place = self.e(V::Var(ir), self.types.plain(ty), at);
                self.write(&place, &e);
            }
            self.flush();
        } else if !self.types.in_memory(ty) && self.types.shares(ty).is_none() && self.types.size(ty).is_some_and(|size| size <= 8) && !self.addressed.contains(&name) {
            // (it's anything, by C's rules, and here 0: from here on, not from the function's start, so in a loop nothing of it
            // is kept from round to round; where it's always given a value first, that's all that's done)
            let zero = self.e(V::Int(0), INT, at);
            let zero = self.given(zero, ty, "given")?;
            let place = self.e(V::Var(ir), self.types.plain(ty), at);
            self.write(&place, &zero);
            self.flush();
        }
        if self.types.size(ty).is_none() {
            return Err(self.wrong(at, format!("how big `{}` is isn't known: it's a `{}`", self.words.text(name), self.type_name(ty))));
        }
        let holds = self.types.ir(ty);
        self.vars.push(Local { name: ir, ty: holds, init: None, data: None });
        Ok(())
    }

    /// What's after the `=` for something in memory of type `ty`: its values into `items`. Returns its type, an array's size known.
    fn start_values(&mut self, ty: Ty, items: &mut Vec<Item>) -> R<Ty> {
        let mut pending = None;
        let count = self.initial(ty, 0, items, &mut pending)?;
        Ok(match *self.types.kind(ty) {
            Kind::Array(of, None) => self.types.array(of, Some(count)),
            _ => ty,
        })
    }

    /// `(T){ ... }`: a value of type `ty` with no name.
    pub fn compound(&mut self, ty: Ty, at: u32) -> R<E> {
        let mut items = Vec::new();
        let ty = self.start_values(ty, &mut items)?;
        if self.function_word == 0 {
            // (in the file: a global with no name. A thread that reads a table leaves it to the one that reads the file)
            if self.file.is_some() {
                return Err(self.not_known(at));
            }
            self.statics += 1;
            let ir: Name = self.hidden_global(None);
            let size = self.types.size(ty).unwrap_or(0);
            let (bytes, places) = self.data(items, size)?;
            self.globals.push(Global { name: ir, ty, bytes: Some(bytes), places, elsewhere: false, align: 0, at });
            return Ok(self.place(Addr { base: Base::Var(ir, ty, true), off: 0 }, ty, at));
        }
        let name = if self.types.in_memory(ty) {
            self.area(ty)
        } else {
            let holds = self.types.ir(ty);
            self.temp(holds)
        };
        let a = Addr { base: Base::Var(name, ty, false), off: 0 };
        self.start(a.clone(), ty, items, at)?;
        Ok(self.place(a, ty, at))
    }

    /// Writes what `ty` at `a` starts with.
    fn start(&mut self, a: Addr, ty: Ty, items: Vec<Item>, at: u32) -> R<()> {
        let size = self.types.size(ty).unwrap_or(0);
        if let [Item { off: 0, ty: of, bits: None, what: Start::Value(_) }] = &items[..]
            && self.types.same(*of, ty)
        {
            let Some(Item { what: Start::Value(e), .. }) = items.into_iter().next() else { return Ok(()) };
            let place = self.place(a, ty, at);
            self.write(&place, &e);
            return Ok(());
        }
        // (many that are known: a table, copied)
        let known = |i: &Item| match &i.what {
            Start::Text(_) => true,
            Start::Value(e) => matches!(e.v, V::Int(_) | V::Float(_) | V::Ptr(Addr { base: Base::Var(_, _, true) | Base::Text(_) | Base::Function(_), .. })),
        };
        let zeros = |i: &Item| matches!(&i.what, Start::Value(E { v: V::Int(0), .. }));
        if size > 32 && items.iter().all(known) && items.iter().filter(|i| !zeros(i)).count() > 6 || items.iter().any(|i| matches!(&i.what, Start::Text(t) if t.len() > 16)) && items.iter().all(known) {
            self.statics += 1;
            let ir: Name = self.hidden_global(None);
            let (bytes, places) = self.data(items, size)?;
            self.globals.push(Global { name: ir, ty, bytes: Some(bytes), places, elsewhere: false, align: 0, at });
            let (to, from) = (self.e(V::Mem(a), ty, at), self.e(V::Mem(Addr { base: Base::Var(ir, ty, true), off: 0 }), ty, at));
            self.write(&to, &from);
            return Ok(());
        }
        let (mut next, mut gaps) = (0, false);
        for i in &items {
            gaps |= i.off != next || i.bits.is_some();
            next = i.off + match &i.what {
                Start::Text(t) => t.len() as i64,
                Start::Value(_) => self.types.size(i.ty).unwrap_or(0),
            };
        }
        let cleared = gaps || next != size;
        // (what a value does is done before anything's written: `a = {f(), a.x}`)
        if cleared && size > 0 {
            let there = self.address(&a, &Type::U8);
            self.put(IRNode::Call { name: ZERO.into(), args: vec![there, int(size)] });
        }
        for i in items {
            if cleared && zeros(&i) {
                continue;
            }
            let there = Addr { base: a.base.clone(), off: a.off + i.off };
            match i.what {
                Start::Value(e) => {
                    let place = match i.bits {
                        Some((first, bits)) => self.e(V::Bits(there, first, bits), i.ty, at),
                        None => self.e(V::Mem(there), i.ty, at),
                    };
                    self.write(&place, &e);
                }
                Start::Text(text) => {
                    // (a short one: as many bytes at once as there are)
                    let mut k = 0;
                    while k < text.len() {
                        let (n, ty) = match text.len() - k {
                            8.. => (8, LLONG),
                            4.. => (4, INT),
                            2.. => (2, SHORT),
                            _ => (1, CHAR),
                        };
                        let mut all = [0; 8];
                        all[..n].copy_from_slice(&text[k..k + n]);
                        let value = self.e(V::Int(self.types.wrap(i64::from_le_bytes(all), ty)), ty, at);
                        if !(cleared && matches!(value.v, V::Int(0))) {
                            let place = self.e(V::Mem(Addr { base: there.base.clone(), off: there.off + k as i64 }), ty, at);
                            self.write(&place, &value);
                        }
                        k += n;
                    }
                }
            }
        }
        Ok(())
    }

    /// The values for a `ty`, `off` bytes into what's being given them, from here; `pending`: a value read already.
    /// Returns how many an array's got.
    fn initial(&mut self, ty: Ty, off: i64, items: &mut Vec<Item>, pending: &mut Option<E>) -> R<i64> {
        let t = self.tok();
        let kind = self.types.kind(ty).clone();
        if pending.is_none() {
            // (`char s[] = "abc"`, in `{...}` too)
            if let Kind::Array(of, n) = kind
                && self.types.is_integer(of)
            {
                let braced = usize::from(t.is(P::LBrace));
                if self.toks[self.i + braced].k == K::Text {
                    let start = self.i;
                    self.i += braced;
                    let (mut text, its) = self.joined_text()?;
                    let width = self.types.size(of).unwrap_or(1);
                    if self.types.size(its) == Some(width) && !(braced == 0 && self.tok().is(P::LBracket)) {
                        if braced > 0 {
                            self.eat(P::Comma);
                            self.want(P::RBrace)?;
                        }
                        let count = text.len() as i64 / width;
                        if let Some(n) = n {
                            if count - 1 > n {
                                return Err(self.wrong(t.at, format!("this text has {} characters, and there's room for {n}", count - 1)));
                            }
                            text.truncate((n * width) as usize);
                        }
                        items.push(Item { off, ty: of, bits: None, what: Start::Text(text) });
                        return Ok(count);
                    }
                    self.i = start;
                }
            }
            if self.eat(P::LBrace) {
                if !self.types.in_memory(ty) {
                    self.initial(ty, off, items, pending)?;
                    self.eat(P::Comma);
                    self.want(P::RBrace)?;
                    return Ok(0);
                }
                let count = self.inside(ty, off, items, pending, true)?;
                self.want(P::RBrace)?;
                return Ok(count);
            }
        }
        if self.types.in_memory(ty) {
            if pending.is_none() {
                let e = self.assignment()?;
                *pending = Some(e);
            }
            if self.types.is_record(ty)
                && let Some(e) = pending
                && self.types.same(e.ty, ty)
            {
                let e = pending.take().expect("there's one");
                items.push(Item { off, ty, bits: None, what: Start::Value(e) });
                return Ok(0);
            }
            return self.inside(ty, off, items, pending, false);
        }
        self.one(ty, off, None, items, pending)?;
        Ok(0)
    }

    fn one(&mut self, ty: Ty, off: i64, bits: Option<(u8, u8)>, items: &mut Vec<Item>, pending: &mut Option<E>) -> R<()> {
        // (nobody else sees it yet)
        let ty = self.types.plain(ty);
        let braced = pending.is_none() && self.eat(P::LBrace);
        let e = match pending.take() {
            Some(e) => e,
            None => self.assignment()?,
        };
        if braced {
            self.eat(P::Comma);
            self.want(P::RBrace)?;
        }
        let e = self.given(e, ty, "given")?;
        // (`{ *p++, *p++ }`: each in its turn)
        let e = self.settled(e);
        items.push(Item { off, ty, bits, what: Start::Value(e) });
        Ok(())
    }

    /// The values for the parts of a `ty`: up to the `}` of its own `{`, or (`braced` not) as many as it has parts.
    fn inside(&mut self, ty: Ty, off: i64, items: &mut Vec<Item>, pending: &mut Option<E>, braced: bool) -> R<i64> {
        let fields: Vec<Field> = match self.types.kind(ty) {
            Kind::Record(r) => self.types.record(*r).fields.clone(),
            _ => Vec::new(),
        };
        let (of, count) = match *self.types.kind(ty) {
            Kind::Array(of, n) => (Some(of), n.unwrap_or(i64::MAX)),
            Kind::Record(r) => (None, if self.types.record(r).union { 1.min(fields.len() as i64) } else { fields.len() as i64 }),
            _ => (None, 1),
        };
        let size = of.and_then(|of| self.types.size(of)).unwrap_or(0);
        let (mut next, mut most) = (0, 0);
        loop {
            if braced && self.tok().is(P::RBrace) || !braced && next >= count {
                break;
            }
            let t = self.tok();
            if braced && pending.is_none() && (t.is(P::Dot) || t.is(P::LBracket)) {
                // (`.x = 1`, `[3] = 1`, `[1 ... 3] = 1`, `.a.b[2] = 1`)
                let (mut there, mut place, mut bits, mut first, mut again) = (ty, off, None, true, 0);
                loop {
                    let t = self.tok();
                    if self.eat(P::Dot) {
                        let name = self.name()?;
                        let Some(f) = self.types.field(there, name) else {
                            return Err(self.wrong(t.at, format!("`{}` has no field `{}`", self.type_name(there), self.words.text(name))));
                        };
                        if first {
                            next = fields.iter().position(|own| own.name == name || own.name == 0 && self.types.field(own.ty, name).is_some()).unwrap_or(0) as i64;
                        }
                        (there, place, bits) = (f.ty, place + f.at, f.bits);
                    } else if self.eat(P::LBracket) {
                        let Kind::Array(of, _) = *self.types.kind(there) else { return Err(self.wrong(t.at, format!("a `{}` has no places by number", self.type_name(there)))) };
                        let n = self.constant()?;
                        let last = if self.eat(P::Dots) { self.constant()? } else { n };
                        self.want(P::RBracket)?;
                        if first {
                            if n < 0 || last >= count {
                                return Err(self.wrong(t.at, "there's no such place in the array"));
                            }
                            next = last;
                            again = last - n;
                        }
                        (there, place, bits) = (of, place + n * self.types.size(of).unwrap_or(0), None);
                    } else {
                        break;
                    }
                    first = false;
                }
                self.want(P::Set)?;
                let from = items.len();
                if bits.is_some() { self.one(there, place, bits, items, pending)? } else { self.initial(there, place, items, pending).map(|_| ())? }
                let made = items.len();
                for more in 1..=again {
                    for k in from..made {
                        let i = &items[k];
                        let what = match &i.what {
                            Start::Value(e) => Start::Value(e.clone()),
                            Start::Text(t) => Start::Text(t.clone()),
                        };
                        items.push(Item { off: i.off + more * size, ty: i.ty, bits: i.bits, what });
                    }
                }
            } else if next >= count {
                return Err(self.wrong(t.at, format!("too many values for a `{}`", self.type_name(ty))));
            } else {
                match of {
                    Some(of) => {
                        self.initial(of, off + next * size, items, pending)?;
                    }
                    None => {
                        let f = fields[next as usize];
                        if f.bits.is_some() { self.one(f.ty, off + f.at, f.bits, items, pending)? } else { self.initial(f.ty, off + f.at, items, pending).map(|_| ())? }
                    }
                }
            }
            next += 1;
            most = most.max(next);
            let t = self.tok();
            if !t.is(P::Comma) {
                break;
            }
            if braced {
                self.i += 1;
            } else {
                // (the comma after its last part is what it's in's)
                let after = self.toks[self.i + 1];
                if next >= count || after.is(P::RBrace) || after.is(P::Dot) || after.is(P::LBracket) {
                    break;
                }
                self.i += 1;
            }
        }
        Ok(most)
    }

    /// What a global starts with, as its bytes and the addresses in it.
    fn data(&mut self, items: Vec<Item>, size: i64) -> R<(Vec<u8>, Vec<Place>)> {
        let mut bytes = vec![0u8; size as usize];
        let mut places: Vec<Place> = Vec::new();
        // (where the last of them ends: what comes after all of them is in place of none)
        let mut until = 0;
        for i in items {
            let at = i.off as usize;
            let e = match i.what {
                Start::Text(text) => {
                    let end = (at + text.len()).min(bytes.len());
                    bytes[at..end].copy_from_slice(&text[..end - at]);
                    continue;
                }
                Start::Value(e) => e,
            };
            let n = self.types.size(i.ty).unwrap_or(0) as usize;
            if at + n > bytes.len() {
                return Err(self.wrong(e.at, "there's no room for this value"));
            }
            if i.off < until {
                places.retain(|p| p.off + 8 <= i.off || p.off >= i.off + n as i64);
            }
            until = until.max(i.off + n as i64);
            match e.v {
                V::Int(x) => match i.bits {
                    Some((first, bits)) => {
                        let mut whole = [0; 8];
                        whole[..n].copy_from_slice(&bytes[at..at + n]);
                        let mask = if bits == 64 { u64::MAX } else { (1 << bits) - 1 };
                        let whole = u64::from_le_bytes(whole) & !(mask << first) | (x as u64 & mask) << first;
                        bytes[at..at + n].copy_from_slice(&whole.to_le_bytes()[..n]);
                    }
                    None => bytes[at..at + n].copy_from_slice(&x.to_le_bytes()[..n]),
                },
                V::Val(ref x) if n == 16 => match known_128(x) {
                    Some(x) => bytes[at..at + 16].copy_from_slice(&x.to_le_bytes()),
                    None => return Err(self.not_known(e.at)),
                },
                V::Float(x) if i.ty == FLOAT => bytes[at..at + 4].copy_from_slice(&(x as f32).to_le_bytes()),
                V::Float(x) => bytes[at..at + 8].copy_from_slice(&x.to_le_bytes()),
                V::Ptr(Addr { base: base @ (Base::Var(_, _, true) | Base::Function(_) | Base::Text(_)), off }) if n == 8 => places.push(Place { off: i.off, of: base, plus: off }),
                // (an address written as a number: `&((char *)0)[3]`)
                V::Ptr(Addr { base: Base::Zero, off }) if n == 8 => bytes[at..at + 8].copy_from_slice(&off.to_le_bytes()),
                // (another global's value, or a struct written out: what that starts with)
                V::Mem(Addr { base: Base::Var(name, _, true), off }) if self.types.in_memory(i.ty) => {
                    self.table_of(name)?;
                    let Some(global) = self.globals.iter().find(|g| g.name == name) else { return Err(self.not_known(e.at)) };
                    let from = off as usize;
                    match &global.bytes {
                        Some(its) if from + n <= its.len() => bytes[at..at + n].copy_from_slice(&its[from..from + n]),
                        _ => return Err(self.not_known(e.at)),
                    }
                    let inside: Vec<Place> = global.places.iter().filter(|p| p.off >= off && p.off < off + n as i64).map(|p| Place { off: p.off - off + i.off, ..p.clone() }).collect();
                    places.extend(inside);
                }
                _ => return Err(self.not_known(e.at)),
            }
        }
        Ok((bytes, places))
    }

    /// What global `name` starts with is read now, if it's left for later.
    pub fn table_of(&mut self, name: Name) -> R<()> {
        let Some(k) = self.tables.iter().position(|t| self.globals[t.global].name == name) else { return Ok(()) };
        let table = self.tables.swap_remove(k);
        let before = (self.i, self.pack);
        let (bytes, places) = self.table(&table)?;
        (self.i, self.pack) = before;
        let global = &mut self.globals[table.global];
        (global.bytes, global.places) = (Some(bytes), places);
        Ok(())
    }

    fn not_known(&self, at: u32) -> Box<Problem> {
        self.wrong(at, "what a variable of the file starts with has to be known when the program is built")
    }
}

/// The 128-bit number `x` is, if it's known now (its bits: with a sign or without).
fn known_128(x: &Expr) -> Option<i128> {
    Some(match x {
        Expr::Literal(Literal::Int(n)) => i128::from(*n),
        Expr::Cast { expr, ty } => {
            let n = known_128(expr)?;
            match ty {
                Type::I128 | Type::U128 => n,
                Type::I64 => i128::from(n as i64),
                Type::U64 => i128::from(n as u64),
                Type::Int => i128::from(n as i32),
                Type::U32 => i128::from(n as u32),
                _ => return None,
            }
        }
        // (of those all of whose bits are the same whatever the sign)
        Expr::Binary { left, op, right } => {
            let (a, b) = (known_128(left)?, known_128(right)?);
            match op {
                Token::Plus => a.wrapping_add(b),
                Token::Minus => a.wrapping_sub(b),
                Token::Star => a.wrapping_mul(b),
                Token::Ampersand => a & b,
                Token::Pipe => a | b,
                Token::Caret => a ^ b,
                Token::Shl => a.wrapping_shl(b as u32),
                _ => return None,
            }
        }
        _ => return None,
    })
}
