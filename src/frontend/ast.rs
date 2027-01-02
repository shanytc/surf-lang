use super::names::Name;
use super::token::Token;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering, fence};

/// A part of an expression: a copy of it is the same one, counted, until either is changed (which then becomes
/// one of its own). What's checked of a program, and what's made of it, keeps many copies. (As `Arc`, but small, as a program
/// has hundreds of thousands of them; and one that has no copy, as most, is changed and let go of without a locked instruction.)
pub struct Part<T>(NonNull<Counted<T>>, std::marker::PhantomData<Counted<T>>);

/// What a part is, and how many copies of it there are.
struct Counted<T> {
    count: AtomicUsize,
    it: T,
}

// SAFETY: the copies on other threads see what it is and may be the last to let go of it, as with `Arc`.
unsafe impl<T: Send + Sync> Send for Part<T> {}
// SAFETY: see above.
unsafe impl<T: Send + Sync> Sync for Part<T> {}

impl<T> Part<T> {
    fn counted(&self) -> &Counted<T> {
        // SAFETY: it's there until the last copy is let go of, and this is one.
        unsafe { self.0.as_ref() }
    }

    /// Whether there's no other copy. (No one can make one then but who has this.)
    fn is_alone(&self) -> bool {
        self.counted().count.load(Ordering::Acquire) == 1
    }
}

// (shown as what it is: the code generators compare expressions by what they're shown as)
impl<T: std::fmt::Debug> std::fmt::Debug for Part<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.counted().it.fmt(f)
    }
}

impl<T: std::hash::Hash> std::hash::Hash for Part<T> {
    fn hash<H: std::hash::Hasher>(&self, hasher: &mut H) {
        self.counted().it.hash(hasher);
    }
}

impl<T: Clone> Part<T> {
    pub fn new(whole: T) -> Self {
        let counted = Box::new(Counted { count: AtomicUsize::new(1), it: whole });
        Part(NonNull::from(Box::leak(counted)), std::marker::PhantomData)
    }

    /// The part itself, taken out.
    pub fn take(self) -> T {
        if !self.is_alone() {
            return self.counted().it.clone();
        }
        let counted = self.0;
        std::mem::forget(self);
        // SAFETY: made by `new` from a box, and this was the only copy of it, which isn't let go of again.
        unsafe { Box::from_raw(counted.as_ptr()) }.it
    }
}

impl<T: Clone> From<T> for Part<T> {
    fn from(whole: T) -> Self {
        Part::new(whole)
    }
}

impl<T> Clone for Part<T> {
    fn clone(&self) -> Self {
        let copies = self.counted().count.fetch_add(1, Ordering::Relaxed);
        // (no program has as many, but one that came to would let go of it too early)
        assert!(copies < usize::MAX / 2, "too many copies of a part");
        Part(self.0, std::marker::PhantomData)
    }
}

impl<T> Drop for Part<T> {
    fn drop(&mut self) {
        if self.is_alone() || self.counted().count.fetch_sub(1, Ordering::Release) == 1 {
            fence(Ordering::Acquire);
            // SAFETY: made by `new` from a box, and the last copy of it is let go of here.
            drop(unsafe { Box::from_raw(self.0.as_ptr()) });
        }
    }
}

impl<T> std::ops::Deref for Part<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.counted().it
    }
}

impl<T: Clone> std::ops::DerefMut for Part<T> {
    fn deref_mut(&mut self) -> &mut T {
        if !self.is_alone() {
            *self = Part::new(self.counted().it.clone());
        }
        // SAFETY: there's no other copy, and none can be made while this one is lent out to be changed.
        unsafe { &mut self.0.as_mut().it }
    }
}

/// Values in a row, as in a `Vec`, which what has them only knows the place of: for what few have, in what there's a lot of.
#[derive(Clone, PartialEq, Hash)]
#[allow(clippy::box_collection)]
pub struct Row<T>(Box<Vec<T>>);

impl<T: std::fmt::Debug> std::fmt::Debug for Row<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl<T> From<Vec<T>> for Row<T> {
    fn from(all: Vec<T>) -> Self {
        Row(Box::new(all))
    }
}

impl<T> From<Row<T>> for Vec<T> {
    fn from(row: Row<T>) -> Self {
        *row.0
    }
}

impl<T> std::ops::Deref for Row<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T> std::ops::DerefMut for Row<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.0
    }
}

impl<T> FromIterator<T> for Row<T> {
    fn from_iter<I: IntoIterator<Item = T>>(all: I) -> Self {
        Vec::from_iter(all).into()
    }
}

impl<T> IntoIterator for Row<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Row<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut Row<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

#[derive(Debug, Clone)]
pub enum Literal {
    Int(i64),
    Float(f64),
    String(Name),
    /// `'a'`: a Unicode character, as its number (code point)
    Char(u32),
}

// (a float by its bits)
impl std::hash::Hash for Literal {
    fn hash<H: std::hash::Hasher>(&self, hasher: &mut H) {
        std::mem::discriminant(self).hash(hasher);
        match self {
            Literal::Int(n) => n.hash(hasher),
            Literal::Float(x) => x.to_bits().hash(hasher),
            Literal::String(text) => text.hash(hasher),
            Literal::Char(c) => c.hash(hasher),
        }
    }
}

impl Expr {
    /// Whether `self` and `other` are written the same (as shown by `{:?}`, which takes many times as long).
    pub fn is_same(&self, other: &Expr) -> bool {
        same(self, other, true)
    }

    /// Whether they're written the same, wherever that is: where a division and an index are in the source aside.
    pub fn is_same_elsewhere(&self, other: &Expr) -> bool {
        same(self, other, false)
    }
}

/// See `Expr::is_same`; `places`: and where they're written.
fn same(a: &Expr, b: &Expr, places: bool) -> bool {
    let part = |a: &Part<Expr>, b: &Part<Expr>| a.0 == b.0 || same(a, b, places);
    match (a, b) {
        (Expr::Variable(a), Expr::Variable(b)) => a == b,
        (Expr::Literal(a), Expr::Literal(b)) => match (a, b) {
            (Literal::Int(a), Literal::Int(b)) => a == b,
            (Literal::Float(a), Literal::Float(b)) => a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()),
            (Literal::String(a), Literal::String(b)) => a == b,
            (Literal::Char(a), Literal::Char(b)) => a == b,
            _ => false,
        },
        (Expr::Binary { left: a, op: x, right: c }, Expr::Binary { left: b, op: y, right: d }) => x == y && part(a, b) && part(c, d),
        (Expr::Unary { op: x, expr: a }, Expr::Unary { op: y, expr: b }) => x == y && part(a, b),
        (Expr::Cast { expr: a, ty: x }, Expr::Cast { expr: b, ty: y }) => x == y && part(a, b),
        (Expr::Call { name: x, args: a }, Expr::Call { name: y, args: b }) => x == y && a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b, places)),
        (Expr::At { expr: a, at: x }, Expr::At { expr: b, at: y }) | (Expr::Bounds { index: a, at: x }, Expr::Bounds { index: b, at: y }) => (!places || x == y) && part(a, b),
        // (what's left is rare)
        _ if std::mem::discriminant(a) != std::mem::discriminant(b) => false,
        _ if places => format!("{a:?}") == format!("{b:?}"),
        _ => without_places(&format!("{a:?}")) == without_places(&format!("{b:?}")),
    }
}

/// An expression as shown by `{:?}`, but for where its divisions and indexes are written.
pub fn without_places(text: &str) -> String {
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

/// Whether a struct literal is made by `new`, and so maybe on the heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Heap {
    /// not by `new`: a value
    No,
    /// `new Point(...)`: on the heap (as a pointer to it) where a pointer is needed
    /// (`Point *p = new Point(1, 2)`, a `*Point` parameter), else a value (TypeScript, Java)
    IfPointer,
    /// C++'s `auto p = new Point(...)`: on the heap
    Yes,
}

#[derive(Debug, Clone, Hash)]
pub enum Expr {
    Literal(Literal),           //  5 or 3.14 or "abc"
    Variable(Name),           //  x
    Binary {                    //  x + 4 or 7 + y or a + b
        left: Part<Expr>,
        op: Token,              // Token::Plus, Token::Minus, etc.
        right: Part<Expr>,
    },
    Unary {
        op: Token,              // Token::Star (pointers)
        expr: Part<Expr>,        // the expression to apply the unary operator to
    },
    Call {
        name: Name,             // function name
        args: Vec<Expr>,        // arguments to the function
    },
    Sizeof(Type),               // e.g. sizeof(int)
    /// A division (`/`, `div`, `~/`, `%`) and where it's written (`prog.sf:12:9`), for the error
    /// when it divides by zero while the program runs.
    At {
        expr: Part<Expr>,
        at: Name,
    },
    /// `x as u8` (Rust), `(char)x` (C), `char(x)` (Go, Python), `chr(x)`, `ord(c)` (Python):
    /// the value as type `ty`
    Cast {
        expr: Part<Expr>,
        ty: Type,
    },
    /// `p.x`, `p->x` (C), `pp.x` (through a pointer, as Rust and Go do)
    Field {
        base: Part<Expr>,
        field: Name,
    },
    /// `p.area(args)`: a struct's method, or a trait's (found while the program runs)
    Method {
        receiver: Part<Expr>,
        method: Name,
        args: Row<Expr>,
    },
    /// A struct made from its fields: `Point { x: 1 }` (Rust), `Point(1, 2)` or `Point(x=1)`
    /// (Python), `{1, 2}` or `{ .x = 1 }` (C), `{ x: 1 }` (TypeScript). `name` is `None` for the
    /// braces alone, whose struct comes from where the value goes; each field is named or by
    /// position. `call` is the `Point(...)` form, which runs the struct's constructor if it has one.
    /// `at` is where it starts in the source. `heap` says whether `new` made it.
    StructLit {
        name: Option<Name>,
        fields: Vec<(Option<Name>, Expr)>,
        call: bool,
        at: u32,
        heap: Heap,
    },
    /// An array of `len` values: `[1, 2, 3]` (Python, Rust, JS), `[0; 10]` (Rust: `repeat`s
    /// the one value), `[5]int{1, 2}` (Go: `elem` is written; the values left out are 0). `at`
    /// is where it starts.
    ArrayLit {
        elems: Row<Expr>,
        len: usize,
        repeat: bool,
        elem: Option<Box<Type>>,
        at: u32,
    },
    /// An index (`i` in `a[i]`) and where the `[` is (`prog.sf:5:7`): checked to be in range while
    /// the program runs when `a` is an array (see `lower`).
    Bounds {
        index: Part<Expr>,
        at: Name,
    },
    /// `cond ? then : otherwise` (C)
    Ternary {
        cond: Part<Expr>,
        then: Part<Expr>,
        otherwise: Part<Expr>,
    },
    /// `a < b <= c` (Python): true if every comparison holds. Each operand is evaluated once, left
    /// to right, stopping at the first comparison that fails.
    Chain {
        operands: Vec<Expr>,
        ops: Row<Token>,
    },
    /// `value |> body` where `body` uses the piped value (`_`) and working `value` out calls
    /// something: `value` is worked out once, kept as the hidden variable `name`, and `body`
    /// (which reads `name` where `_` was written) is the result. `lower` turns it into what the
    /// code generators know.
    Bind {
        name: Name,
        value: Part<Expr>,
        body: Part<Expr>,
    },
    /// a value of an enum: `Color::Red`, `Color.Red` or `Red`; with the data it carries, if its
    /// variant has any (`Shape::Circle(2.5)`, `Rect { w: 3, h: 4 }`: each with its field's name
    /// if written). The enum may be declared further down the file, so `lower` (which knows
    /// every enum) makes it a number, or a call of the function that makes the value.
    Variant {
        enum_name: Name,
        variant: Name,
        args: Row<(Option<Name>, Expr)>,
    },
}

// (a program has hundreds of thousands of them, and every step goes through them all: what's rare has its larger fields
// elsewhere)
#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Expr>() <= 40 && size_of::<Type>() <= 24);

#[derive(Debug, Clone, Hash)]
pub enum PrintArg {
    Literal(Literal),
    Variable(Name),
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq, Hash)]
pub enum Type {
    Int,
    Float,
    /// a 4-byte float (`f32`, `Single`); `float` is 8 bytes
    F32,
    String,
    /// a Unicode character (Rust's `char`, Go's `rune`): 4 bytes
    Char,
    /// a signed byte, -128 to 127 (`i8`)
    I8,
    /// an unsigned byte, 0 to 255 (`u8`, `byte`)
    U8,
    /// `true` or `false` (`bool`): a byte holding 1 or 0
    Bool,
    /// a 16-bit int (`i16`, `short`)
    I16,
    /// an unsigned 16-bit int (`u16`)
    U16,
    /// an unsigned 32-bit int (`u32`, `unsigned`)
    U32,
    /// a 64-bit int (`i64`, `long`)
    I64,
    /// an unsigned 64-bit int (`u64`, `usize`, `size_t`)
    U64,
    /// 128-bit ints, signed and not
    I128,
    U128,
    /// a function that returns nothing; `*void` is a pointer to anything (C's `void*`)
    Void,
    /// `*int` (Rust, Go) or `int*` (C)
    Pointer(Box<Type>),
    /// not written (`let x`, a parameter without a type) or `_` (Rust): worked out from how the
    /// value is used
    Infer,
    /// `auto x = ...` (C++): the type of the initial value, fixed from then on
    Auto,
    /// a struct, by name
    Struct(Name),
    /// an enum whose values carry no data, by name: one of a few named numbers (an enum with data
    /// is a `Struct`, see `structs::EnumDef`)
    Enum(Name),
    /// a function as a value (`fn(int, int) -> int`): what it takes, and what it gives
    Function(Row<Type>, Box<Type>),
    /// a variable shared by a function and the lambdas in it: the address of a counted place
    /// that holds a value of this type (made by `cells`, never written in a program)
    Cell(Box<Type>),
    /// a view of any struct that fits this trait (as Rust's `&dyn Shape`): where the struct is,
    /// and which struct it is
    Trait(Name),
    /// `n` values of a type, one after another (made by `lower`: a struct's bytes on the stack)
    Array(Box<Type>, usize),
    /// a vector of `n` numbers of a type, worked on lane by lane (`i32x4`, `Simd<f32, 8>`): an
    /// array of them once `vectors` has turned what's done with it into what's done with arrays
    Vector(Box<Type>, usize),
}

impl Type {
    /// The type as Surf writes it: `int`, `*int`, `_`.
    pub fn name(&self) -> String {
        match self {
            Type::Int => "int".to_string(),
            Type::Float => "float".to_string(),
            Type::F32 => "f32".to_string(),
            Type::String => "string".to_string(),
            Type::Char => "char".to_string(),
            Type::I8 => "i8".to_string(),
            Type::U8 => "u8".to_string(),
            Type::Bool => "bool".to_string(),
            Type::I16 => "i16".to_string(),
            Type::U16 => "u16".to_string(),
            Type::U32 => "u32".to_string(),
            Type::I64 => "i64".to_string(),
            Type::U64 => "u64".to_string(),
            Type::I128 => "i128".to_string(),
            Type::U128 => "u128".to_string(),
            Type::Void => "void".to_string(),
            Type::Pointer(inner) => format!("*{}", inner.name()),
            Type::Infer => "_".to_string(),
            Type::Auto => "auto".to_string(),
            Type::Struct(name) | Type::Trait(name) | Type::Enum(name) => name.to_string(),
            Type::Array(inner, n) => format!("[{}; {n}]", inner.name()),
            Type::Vector(inner, n) => super::vectors::type_name(inner, *n),
            Type::Cell(inner) => inner.name(),
            Type::Function(params, result) => {
                let params: Vec<Name> = params.iter().map(Type::name).map(Name::from).collect();
                match **result {
                    Type::Void => format!("fn({})", params.join(", ")),
                    _ => format!("fn({}) -> {}", params.join(", "), result.name()),
                }
            }
        }
    }

    /// Whether some part of it is left to inference (`_`, `*_`, `auto`).
    pub fn has_holes(&self) -> bool {
        match self {
            Type::Infer | Type::Auto => true,
            Type::Pointer(inner) => inner.has_holes(),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_shown_as_what_it_is() {
        let x = || Expr::Variable("x".into());
        assert_eq!(format!("{:?}", Part::new(x())), format!("{:?}", x()));
    }
}
