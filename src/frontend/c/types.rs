//! C's types: their sizes, their layouts, and which of the types of the rest of the compiler holds each.

use std::sync::Arc;

use super::lex::Words;
use crate::fast::HashMap;
use crate::frontend::Type;

/// So many bytes of a struct, a union or an array.
pub fn area(size: usize) -> Type {
    Type::Array(Box::new(Type::U8), size)
}

/// A type, by its number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Ty(pub u32);

pub const VOID: Ty = Ty(0);
pub const BOOL: Ty = Ty(1);
pub const CHAR: Ty = Ty(2);
pub const SCHAR: Ty = Ty(3);
pub const UCHAR: Ty = Ty(4);
pub const SHORT: Ty = Ty(5);
pub const USHORT: Ty = Ty(6);
pub const INT: Ty = Ty(7);
pub const UINT: Ty = Ty(8);
pub const LONG: Ty = Ty(9);
pub const ULONG: Ty = Ty(10);
pub const LLONG: Ty = Ty(11);
pub const ULLONG: Ty = Ty(12);
/// gcc's `__int128`. (A value of this type is never a `V::Int`, which has 64 bits.)
pub const INT128: Ty = Ty(13);
pub const UINT128: Ty = Ty(14);
pub const FLOAT: Ty = Ty(15);
pub const DOUBLE: Ty = Ty(16);
/// `long double`: 8 bytes, as MSVC has it
pub const LDOUBLE: Ty = Ty(17);
const BASIC: u32 = 18;

#[derive(Clone, Debug)]
pub enum Kind {
    Basic,
    Pointer(Ty),
    /// how many: None if that isn't known (yet)
    Array(Ty, Option<i64>),
    Function { returns: Ty, params: Arc<[Ty]>, variadic: bool, /** `f()`: what it takes isn't said */ open: bool },
    Record(u32),
    /// `volatile`, or (true) `_Atomic`: seen only by `Types::shares`, `kind` gives what it is besides
    Shared(Ty, bool),
}

/// A `struct` or a `union`.
#[derive(Clone, Debug)]
pub struct Record {
    pub tag: u32,
    pub union: bool,
    pub fields: Vec<Field>,
    pub size: i64,
    pub align: i64,
    /// its fields are known
    pub done: bool,
    /// it's a vector: of what, and how many (see `vectors.rs`)
    pub vector: Option<(Ty, i64)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    /// 0: a struct or union in it that has no name, whose fields are as its own
    pub name: u32,
    pub ty: Ty,
    pub at: i64,
    /// of a bit field: its first bit in the number of type `ty` at `at`, and how many it has
    pub bits: Option<(u8, u8)>,
}

pub struct Types<'a> {
    /// those of the file, for a function
    outer: Option<&'a Types<'a>>,
    kinds: Vec<Kind>,
    first: u32,
    records: Vec<Record>,
    first_record: u32,
    pointers: HashMap<Ty, Ty>,
    shared: HashMap<(Ty, bool), Ty>,
    vectors: HashMap<(Ty, i64), Ty>,
    /// `long` has 8 bytes (Linux, macOS)
    long8: bool,
}

impl<'a> Types<'a> {
    pub fn new(long8: bool) -> Self {
        Types { outer: None, kinds: vec![Kind::Basic; BASIC as usize], first: 0, records: Vec::new(), first_record: 0, pointers: HashMap::default(), shared: HashMap::default(), vectors: HashMap::default(), long8 }
    }

    /// Those of a function in a file that has `outer`.
    pub fn inside(outer: &'a Types<'a>) -> Self {
        let (first, first_record) = (outer.first + outer.kinds.len() as u32, outer.first_record + outer.records.len() as u32);
        Types { outer: Some(outer), kinds: Vec::new(), first, records: Vec::new(), first_record, pointers: HashMap::default(), shared: HashMap::default(), vectors: HashMap::default(), long8: outer.long8 }
    }

    pub fn kind(&self, ty: Ty) -> &Kind {
        match self.written(ty) {
            Kind::Shared(of, _) => self.written(*of),
            kind => kind,
        }
    }

    fn written(&self, ty: Ty) -> &Kind {
        match self.outer {
            Some(outer) if ty.0 < self.first => outer.written(ty),
            _ => &self.kinds[(ty.0 - self.first) as usize],
        }
    }

    /// Whether a `ty` is `volatile`, or (true) `_Atomic`.
    pub fn shares(&self, ty: Ty) -> Option<bool> {
        match self.written(ty) {
            Kind::Shared(_, atomic) if ty.0 >= BASIC => Some(*atomic),
            _ => None,
        }
    }

    /// `ty` without `volatile` and `_Atomic`.
    pub fn plain(&self, ty: Ty) -> Ty {
        if ty.0 < BASIC {
            return ty;
        }
        match self.written(ty) {
            Kind::Shared(of, _) => *of,
            _ => ty,
        }
    }

    /// `ty` as a `volatile` or an `_Atomic` one: of an array, its values are.
    pub fn as_shared(&mut self, ty: Ty, atomic: bool) -> Ty {
        let atomic = atomic || self.shares(ty) == Some(true);
        let ty = self.plain(ty);
        match *self.kind(ty) {
            Kind::Array(of, n) => {
                let of = self.as_shared(of, atomic);
                return self.array(of, n);
            }
            Kind::Function { .. } => return ty,
            _ if ty == VOID => return ty,
            _ => {}
        }
        let mut there = Some(&*self);
        while let Some(types) = there {
            if let Some(found) = types.shared.get(&(ty, atomic)) {
                return *found;
            }
            there = types.outer;
        }
        let made = self.add(Kind::Shared(ty, atomic));
        self.shared.insert((ty, atomic), made);
        made
    }

    pub fn record(&self, r: u32) -> &Record {
        match self.outer {
            Some(outer) if r < self.first_record => outer.record(r),
            _ => &self.records[(r - self.first_record) as usize],
        }
    }

    fn add(&mut self, kind: Kind) -> Ty {
        self.kinds.push(kind);
        Ty(self.first + self.kinds.len() as u32 - 1)
    }

    pub fn pointer(&mut self, to: Ty) -> Ty {
        let mut there = Some(&*self);
        while let Some(types) = there {
            if let Some(found) = types.pointers.get(&to) {
                return *found;
            }
            there = types.outer;
        }
        let made = self.add(Kind::Pointer(to));
        self.pointers.insert(to, made);
        made
    }

    pub fn array(&mut self, of: Ty, n: Option<i64>) -> Ty {
        self.add(Kind::Array(of, n))
    }

    pub fn function(&mut self, returns: Ty, params: Vec<Ty>, variadic: bool, open: bool) -> Ty {
        let returns = self.plain(returns);
        let params = params.into_iter().map(|p| self.plain(p)).collect();
        self.add(Kind::Function { returns, params, variadic, open })
    }

    /// A new struct or union, its fields not known yet.
    pub fn new_record(&mut self, tag: u32, union: bool) -> Ty {
        self.records.push(Record { tag, union, fields: Vec::new(), size: 0, align: 1, done: false, vector: None });
        let r = self.first_record + self.records.len() as u32 - 1;
        self.add(Kind::Record(r))
    }

    /// A vector of `n` `of`s.
    pub fn vector(&mut self, of: Ty, n: i64, windows: bool) -> Ty {
        let mut there = Some(&*self);
        while let Some(types) = there {
            if let Some(found) = types.vectors.get(&(of, n)) {
                return *found;
            }
            there = types.outer;
        }
        let row = self.array(of, Some(n));
        let made = self.new_record(0, false);
        let size = self.size(row).unwrap_or(0);
        // (gcc for Windows has none aligned to more than 16 bytes)
        self.set_fields(made, &[(0, row, None, if windows { size.min(16) } else { size })], 0, windows);
        if let Kind::Record(r) = *self.kind(made) {
            let first = self.first_record;
            self.records[(r - first) as usize].vector = Some((of, n));
        }
        self.vectors.insert((of, n), made);
        made
    }

    /// What vector `ty` is of, and how many it has; None if it isn't one.
    pub fn lanes(&self, ty: Ty) -> Option<(Ty, i64)> {
        match self.kind(ty) {
            Kind::Record(r) => self.record(*r).vector,
            _ => None,
        }
    }

    /// The fields of record `ty`, each with its number of bits if it's a bit field, laid out: C's layout, and that of
    /// Windows' or Linux' compilers for bit fields. `pack`: the most a field is aligned to (0: as it is).
    pub fn set_fields(&mut self, ty: Ty, fields: &[(u32, Ty, Option<i64>, i64)], pack: i64, windows: bool) {
        let Kind::Record(r) = *self.kind(ty) else { return };
        let union = self.record(r).union;
        let mut out = Vec::with_capacity(fields.len());
        let (mut size, mut align) = (0i64, 1i64);
        // (the number the last bit fields are in: where it starts, its size, and its next free bit)
        let mut unit: Option<(i64, i64, i64)> = None;
        for (name, field, bits, aligned) in fields {
            let bytes = self.size(*field).unwrap_or(0);
            let mut own = self.align(*field).max(*aligned);
            if pack > 0 {
                own = own.min(pack);
            }
            let up = |at: i64, to: i64| (at + to - 1) / to * to;
            match *bits {
                Some(n) => {
                    if n == 0 {
                        // (`int : 0;` ends the number the bit fields are in)
                        if !windows {
                            size = up(size, own);
                        }
                        unit = None;
                        continue;
                    }
                    let (start, first) = if union {
                        (0, 0)
                    } else if windows {
                        match unit {
                            Some((start, of, next)) if of == bytes && next + n <= bytes * 8 => (start, next),
                            _ => (up(size, own), 0),
                        }
                    } else {
                        // (Linux: in the number of its type that the next free bit is in, if it fits there)
                        let next = match unit {
                            Some((start, _, next)) => start * 8 + next,
                            None => size * 8,
                        };
                        let start = next / (bytes * 8) * bytes;
                        if next + n <= (start + bytes) * 8 { (start, next - start * 8) } else { (up((next + 7) / 8, own), 0) }
                    };
                    unit = Some((start, bytes, first + n));
                    size = if windows || union { size.max(start + bytes) } else { size.max(start + (first + n + 7) / 8) };
                    align = align.max(own);
                    if *name != 0 {
                        out.push(Field { name: *name, ty: *field, at: start, bits: Some((first as u8, n as u8)) });
                    }
                }
                None => {
                    unit = None;
                    let at = if union { 0 } else { up(size, own) };
                    size = size.max(at + bytes);
                    align = align.max(own);
                    out.push(Field { name: *name, ty: *field, at, bits: None });
                }
            }
        }
        let size = (size + align - 1) / align * align;
        let first = self.first_record;
        let record = &mut self.records[(r - first) as usize];
        (record.fields, record.size, record.align, record.done) = (out, size, align, true);
    }

    pub fn set_align(&mut self, ty: Ty, align: i64) {
        if let Kind::Record(r) = *self.kind(ty)
            && r >= self.first_record
        {
            let record = &mut self.records[(r - self.first_record) as usize];
            record.align = record.align.max(align);
            record.size = (record.size + record.align - 1) / record.align * record.align;
        }
    }

    /// Whether record `ty`'s fields can be given here, and aren't yet.
    pub fn is_open(&self, ty: Ty) -> bool {
        matches!(*self.kind(ty), Kind::Record(r) if r >= self.first_record && !self.record(r).done)
    }

    /// Field `name` of record `ty`, those of what has no name in it too: its type, where it is, and its bits.
    pub fn field(&self, ty: Ty, name: u32) -> Option<Field> {
        let Kind::Record(r) = *self.kind(ty) else { return None };
        for f in &self.record(r).fields {
            if f.name == name {
                return Some(*f);
            }
            if f.name == 0
                && let Some(inner) = self.field(f.ty, name)
            {
                return Some(Field { at: f.at + inner.at, ..inner });
            }
        }
        None
    }

    /// How many bytes a value has; None if that isn't known.
    pub fn size(&self, ty: Ty) -> Option<i64> {
        let ty = self.plain(ty);
        Some(match self.kind(ty) {
            Kind::Basic => match ty {
                VOID => return None,
                BOOL | CHAR | SCHAR | UCHAR => 1,
                SHORT | USHORT => 2,
                INT | UINT | FLOAT => 4,
                LONG | ULONG if !self.long8 => 4,
                INT128 | UINT128 => 16,
                _ => 8,
            },
            Kind::Pointer(_) => 8,
            Kind::Array(of, n) => self.size(*of)? * (*n)?,
            Kind::Function { .. } | Kind::Shared(..) => return None,
            Kind::Record(r) => {
                let record = self.record(*r);
                if !record.done {
                    return None;
                }
                record.size
            }
        })
    }

    pub fn align(&self, ty: Ty) -> i64 {
        match self.kind(ty) {
            Kind::Array(of, _) => self.align(*of),
            Kind::Record(r) => self.record(*r).align,
            _ => self.size(ty).unwrap_or(1),
        }
    }

    pub fn is_pointer(&self, ty: Ty) -> bool {
        matches!(self.kind(ty), Kind::Pointer(_))
    }

    /// What a pointer points to, or an array is of.
    pub fn target(&self, ty: Ty) -> Option<Ty> {
        match self.kind(ty) {
            Kind::Pointer(to) | Kind::Array(to, _) => Some(*to),
            _ => None,
        }
    }

    pub fn is_record(&self, ty: Ty) -> bool {
        matches!(self.kind(ty), Kind::Record(_))
    }

    pub fn is_array(&self, ty: Ty) -> bool {
        matches!(self.kind(ty), Kind::Array(..))
    }

    pub fn is_function(&self, ty: Ty) -> bool {
        matches!(self.kind(ty), Kind::Function { .. })
    }

    /// Kept in memory whole, not in a variable: a struct, a union, an array.
    pub fn in_memory(&self, ty: Ty) -> bool {
        matches!(self.kind(ty), Kind::Array(..) | Kind::Record(_))
    }

    /// The whole number a struct of 1, 2, 4 or 8 bytes is handed over as, by Windows' rules; None for a bigger one, which
    /// is handed over by its address, and for what's no struct.
    pub fn as_number(&self, ty: Ty) -> Option<Ty> {
        if !self.in_memory(ty) {
            return None;
        }
        match self.size(ty)? {
            1 => Some(UCHAR),
            2 => Some(USHORT),
            4 => Some(UINT),
            8 => Some(ULLONG),
            _ => None,
        }
    }

    pub fn is_integer(&self, ty: Ty) -> bool {
        let ty = self.plain(ty);
        (BOOL.0..=UINT128.0).contains(&ty.0)
    }

    pub fn is_float(&self, ty: Ty) -> bool {
        let ty = self.plain(ty);
        (FLOAT.0..=LDOUBLE.0).contains(&ty.0)
    }

    pub fn is_number(&self, ty: Ty) -> bool {
        let ty = self.plain(ty);
        (BOOL.0..=LDOUBLE.0).contains(&ty.0)
    }

    /// A number or an address: what a condition can be.
    pub fn is_scalar(&self, ty: Ty) -> bool {
        self.is_number(ty) || self.is_pointer(ty)
    }

    pub fn is_unsigned(&self, ty: Ty) -> bool {
        matches!(self.plain(ty), BOOL | UCHAR | USHORT | UINT | ULONG | ULLONG | UINT128)
    }

    /// Whole number `n` as one of type `ty`: its low bits, with the type's sign.
    pub fn wrap(&self, n: i64, ty: Ty) -> i64 {
        let ty = self.plain(ty);
        if ty == BOOL {
            return i64::from(n != 0);
        }
        match (self.size(ty).unwrap_or(8), self.is_unsigned(ty)) {
            (1, false) => n as i8 as i64,
            (1, true) => n as u8 as i64,
            (2, false) => n as i16 as i64,
            (2, true) => n as u16 as i64,
            (4, false) => n as i32 as i64,
            (4, true) => n as u32 as i64,
            _ => n,
        }
    }

    /// The type of a whole number in arithmetic: an int for a smaller one.
    pub fn promoted(&self, ty: Ty) -> Ty {
        match ty {
            BOOL | CHAR | SCHAR | UCHAR | SHORT | USHORT => INT,
            _ => ty,
        }
    }

    /// The type of `a + b` for numbers of these types.
    pub fn common(&self, a: Ty, b: Ty) -> Ty {
        for float in [LDOUBLE, DOUBLE, FLOAT] {
            if a == float || b == float {
                return float;
            }
        }
        let (a, b) = (self.promoted(a), self.promoted(b));
        if a == b {
            return a;
        }
        // (they go by their place in the list, and a wider one that holds the other's every value keeps its sign)
        let rank = |t: Ty| (t.0 - INT.0) / 2;
        let (high, low) = if rank(a) >= rank(b) { (a, b) } else { (b, a) };
        if self.is_unsigned(high) == self.is_unsigned(low) {
            return high;
        }
        let (unsigned, signed) = if self.is_unsigned(high) { (high, low) } else { (low, high) };
        if rank(unsigned) >= rank(signed) {
            unsigned
        } else if self.size(signed) > self.size(unsigned) {
            signed
        } else {
            Ty(signed.0 + 1)
        }
    }

    /// Whether two types are the same, or can stand for one another.
    pub fn same(&self, a: Ty, b: Ty) -> bool {
        let (a, b) = (self.plain(a), self.plain(b));
        if a == b {
            return true;
        }
        match (self.kind(a), self.kind(b)) {
            (Kind::Pointer(a), Kind::Pointer(b)) => self.same(*a, *b),
            (Kind::Array(a, n), Kind::Array(b, m)) => (n == m || n.is_none() || m.is_none()) && self.same(*a, *b),
            (Kind::Function { returns: a, params: p, variadic: v, open: o }, Kind::Function { returns: b, params: q, variadic: w, open: r }) => {
                self.same(*a, *b) && (*o || *r || v == w && p.len() == q.len() && p.iter().zip(q.iter()).all(|(p, q)| self.same(*p, *q)))
            }
            _ => false,
        }
    }

    /// The type of the rest of the compiler that holds a value of this one.
    pub fn ir(&self, ty: Ty) -> Type {
        let ty = self.plain(ty);
        match self.kind(ty) {
            Kind::Basic => match ty {
                VOID => Type::Void,
                BOOL | UCHAR => Type::U8,
                CHAR | SCHAR => Type::I8,
                SHORT => Type::I16,
                USHORT => Type::U16,
                INT => Type::Int,
                UINT => Type::U32,
                LONG if !self.long8 => Type::Int,
                ULONG if !self.long8 => Type::U32,
                LONG | LLONG => Type::I64,
                ULONG | ULLONG => Type::U64,
                INT128 => Type::I128,
                UINT128 => Type::U128,
                FLOAT => Type::F32,
                _ => Type::Float,
            },
            Kind::Pointer(to) => Type::Pointer(Box::new(self.pointee(*to))),
            Kind::Array(..) | Kind::Record(_) => area(self.size(ty).unwrap_or(0) as usize),
            Kind::Function { .. } | Kind::Shared(..) => Type::U8,
        }
    }

    /// What an address of a `to` points to, for the rest of the compiler: a number's or an address' own type; as many bytes
    /// as it has for a struct or an array.
    pub fn pointee(&self, to: Ty) -> Type {
        let to = self.plain(to);
        match self.kind(to) {
            Kind::Basic if to != VOID => self.ir(to),
            // (no deeper: an address is an address)
            Kind::Pointer(_) => Type::Pointer(Box::new(Type::U8)),
            // (so many bytes: the next one is that much further)
            Kind::Record(_) | Kind::Array(..) => match self.size(to) {
                Some(size) if size > 0 => area(size as usize),
                _ => Type::U8,
            },
            _ => Type::U8,
        }
    }

    /// The type as C writes it.
    pub fn name(&self, ty: Ty, words: &Words) -> String {
        const NAMES: [&str; BASIC as usize] = [
            "void", "_Bool", "char", "signed char", "unsigned char", "short", "unsigned short", "int", "unsigned int", "long", "unsigned long", "long long",
            "unsigned long long", "__int128", "unsigned __int128", "float", "double", "long double",
        ];
        if let Some(atomic) = self.shares(ty) {
            return format!("{} {}", if atomic { "_Atomic" } else { "volatile" }, self.name(self.plain(ty), words));
        }
        match self.kind(ty) {
            Kind::Shared(..) => String::new(),
            Kind::Basic => NAMES[ty.0 as usize].to_string(),
            Kind::Pointer(to) => match self.kind(*to) {
                Kind::Function { returns, .. } => format!("{} (*)({})", self.name(*returns, words), self.params(*to, words)),
                _ => {
                    let to = self.name(*to, words);
                    if to.ends_with('*') { format!("{to}*") } else { format!("{to} *") }
                }
            },
            Kind::Array(of, n) => format!("{}[{}]", self.name(*of, words), n.map(|n| n.to_string()).unwrap_or_default()),
            Kind::Function { returns, .. } => format!("{} ({})", self.name(*returns, words), self.params(ty, words)),
            Kind::Record(r) => {
                let record = self.record(*r);
                if let Some((of, n)) = record.vector {
                    return format!("vector of {n} {}s", self.name(of, words));
                }
                let what = if record.union { "union" } else { "struct" };
                if record.tag == 0 { format!("{what} {{...}}") } else { format!("{what} {}", words.text(record.tag)) }
            }
        }
    }

    fn params(&self, ty: Ty, words: &Words) -> String {
        let Kind::Function { params, variadic, open, .. } = self.kind(ty) else { return String::new() };
        let mut names: Vec<String> = params.iter().map(|p| self.name(*p, words)).collect();
        if *variadic {
            names.push("...".into());
        }
        if names.is_empty() && !open { "void".into() } else { names.join(", ") }
    }
}
