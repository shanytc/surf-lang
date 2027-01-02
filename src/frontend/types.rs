//! Types of values: written in the source (`let x: int`, `int* p`) or inferred.
//!
//! A variable without a written type (`let x`, a parameter without one) gets one from how values
//! are made and used, repeated until nothing changes: `&x`, `malloc(...)`, dereferences, stores
//! through pointers, arguments passed to functions and values returned from them. Anything never
//! seen as a pointer is an int. A written type is never changed by this; the `_` parts of one
//! (`*_`) are filled in the same way.
//!
//! The code generators need to know which values are pointers, and what they point to: pointer
//! arithmetic steps over whole elements (`p + 1`), and on 64-bit targets pointers take 8 bytes
//! while ints stay 4 (`*pp` loads 8 bytes when `pp` points to a pointer). The type checker
//! compares values with the types written for them.

use super::structs::{self, Defs, Method, MethodSig, TraitDef};
use super::{Expr, Heap, IRNode, Literal, Local, Part, PrintArg, Token, Type};
use super::names::{Name, Named, kept, kept_list};
use crate::shared::VAR_NAME_EXTENSION;
use crate::fast::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// C library functions that give a double, and what they take: `d` a double (an int passed to
/// one becomes a double, as C's prototypes make it), `p` a pointer. `sqrt` takes `"d"`, `pow`
/// `"dd"`, `strtod` (a string and a pointer) `"pp"`.
pub fn c_double_function(name: &str) -> Option<&'static str> {
    // (the shared runtime's take what C's do)
    let name = super::runtime::shared_function(name).map_or(name, |(c, _)| c);
    Some(match name {
        "sqrt" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" | "exp"
        | "exp2" | "expm1" | "log" | "log2" | "log10" | "log1p" | "cbrt" | "rint" | "floor" | "ceil" | "fabs" | "trunc" => "d",
        "pow" | "atan2" | "fmod" | "hypot" => "dd",
        "modf" => "dp",
        "strtod" => "pp",
        _ => return None,
    })
}

/// The parameters of C (and Windows) functions that take 32-bit ints, one letter each: `i` for
/// such an int (the function reads its 32 bits, so an int is passed as it is, not widened), `w`
/// for anything else (passed whole).
pub fn c_int_params(name: &str) -> Option<&'static str> {
    Some(match name {
        "Sleep" | "usleep" | "exit" | "putchar" | "abs" | "srand" | "toupper" | "tolower" | "isalpha" | "isdigit" | "isspace" | "isalnum"
        | "isupper" | "islower" | "ispunct" | "isprint" | "isxdigit" | "GetStdHandle" | "SetConsoleOutputCP" | "SetConsoleCP" => "i",
        "SetConsoleMode" => "wi",
        "memset" => "wiw",
        "madvise" => "wwi",
        "fputc" | "putc" => "iw",
        _ => return None,
    })
}

/// Nested pointers deeper than this are treated as pointers to ints (keeps inference finite).
const MAX_DEPTH: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ty {
    /// nothing known: an int, as far as code generation is concerned
    Unknown,
    Int,
    /// an 8-byte float (`float`, `f64`)
    Float,
    /// a 4-byte float (`f32`)
    F32,
    /// a Unicode character (4 bytes)
    Char,
    /// a signed byte
    I8,
    /// an unsigned byte
    U8,
    /// `true` or `false`: what comparisons, `&&`, `||` and `!` give. A byte holding 1 or 0, which
    /// takes part in arithmetic as an int.
    Bool,
    /// 16-bit ints, signed and not: ints in arithmetic, as bytes are
    I16,
    U16,
    /// an unsigned 32-bit int
    U32,
    /// 64-bit ints, signed and not
    I64,
    U64,
    /// 128-bit ints, signed and not
    I128,
    U128,
    /// a string: text that's counted, never changes and is indexed by character (see
    /// `strings.rs`). Only in the program as written: lowered, it's the address of its bytes, a
    /// `*u8` (as C's text always was).
    Str,
    /// what a function without a return type gives, or what a `*void` points to
    Void,
    Ptr(&'static Ty),
    /// a struct, by name
    Struct(Name),
    /// an enum without data, by name (see `Type::Enum`): a number once lowered
    Enum(Name),
    /// a function as a value (see `Type::Function`): what it takes, and what it gives. Only in
    /// the program as written: lowered, it's the address of a counted object (see `lower`).
    Fn(&'static [Ty], &'static Ty),
    /// a shared variable's place (see `Type::Cell`): counted, as a string is
    Cell(&'static Ty),
    /// a view of a struct that fits this trait (see `Type::Trait`)
    View(Name),
    /// `n` values of a type, one after another (see `Type::Array`)
    Array(&'static Ty, usize),
    /// a vector of `n` numbers (see `Type::Vector`)
    Vector(&'static Ty, usize),
}

/// What `x.method(...)` calls, depending on `x`'s type.
#[derive(Debug, Clone)]
pub enum MethodTarget<'a> {
    /// a method written for struct `strukt` (or the default one it gets from `interface`)
    Struct { strukt: String, method: &'a Method },
    /// a default method struct `strukt` gets from trait `interface`, which it says it implements
    Inherited { strukt: String, interface: &'a TraitDef, sig: &'a MethodSig },
    /// a trait's method, for whichever struct a view of it sees
    Dynamic { interface: &'a TraitDef, sig: &'a MethodSig },
    /// one of Rust's float methods on a number (`x.sqrt()`)
    Float,
    /// an array's `.len()`
    Len,
    /// a method of strings or of characters (`s.upper()`, `c.isdigit()`): see `strings.rs`
    Text(super::strings::TextMethod),
    /// what an enum's value knows of itself, as a method: `c.name()`, `c.value()`, `c.ordinal()`
    /// (the same as the fields `c.name`, `c.value`)
    Enum(String),
    /// a function of the program by that name, called as a method of its first argument:
    /// `x.double()` is `double(x)` (as in D and Nim)
    Function(String),
    /// an array's function, the copy of `arrays.sf`'s for the array's values, called with the
    /// array and how many values it has: `a.reverse()` is `array_reverse<int>(a, 5)`
    Array(String),
    /// a field by that name that holds a function, called: `op.run(1, 2)`. What the function
    /// takes, and what it gives.
    Field(Vec<Ty>, Ty),
    /// nothing by that name
    Missing,
}

/// The names `Types::map_property` knows.
const PROPERTIES: &[&str] = &["shape", "ndim", "size", "dtype", "Count", "Keys", "Values", "length", "Length", "Key", "Value"];

impl Ty {
    /// Pointers: addresses.
    pub fn is_ptr(&self) -> bool {
        matches!(self, Ty::Ptr(_))
    }

    /// Structs, trait views and arrays: values kept in memory, copied whole.
    pub fn is_record(&self) -> bool {
        matches!(self, Ty::Struct(_) | Ty::View(_) | Ty::Array(..))
    }

    /// The struct or view that `.field` and `.method()` reach: the value's own, or the one it
    /// points to (`pp.x`, as in Rust and Go).
    pub fn record(&self) -> Option<Ty> {
        match self {
            t if t.is_record() => Some(t.clone()),
            // (a list is reached as a pointer to its struct is: see `lists.sf`)
            Ty::Ptr(t) | Ty::Cell(t) if t.is_record() => Some(**t),
            _ => None,
        }
    }

    /// The elements' type and how many there are, for an array (or a pointer to one).
    pub fn array(&self) -> Option<(Ty, usize)> {
        match self.record()? {
            Ty::Array(e, n) => Some((*e, n)),
            _ => None,
        }
    }

    /// What a value of this type points to (an int if unknown or not a pointer); for a string,
    /// what `s[i]` is: a character.
    pub fn pointee(&self) -> Ty {
        match self {
            Ty::Ptr(t) => **t,
            Ty::Str => Ty::Char,
            // an array's first element (C's `*a`)
            Ty::Array(e, _) => **e,
            _ => Ty::Int,
        }
    }

    /// Floats (`float`, `f32`).
    pub fn is_float(&self) -> bool {
        matches!(self, Ty::Float | Ty::F32)
    }

    /// Numbers that arithmetic works on: ints, bytes and floats.
    pub fn is_number(&self) -> bool {
        self.is_integer() || self.is_float()
    }

    /// Bytes (`i8`, `u8`).
    pub fn is_byte(&self) -> bool {
        matches!(self, Ty::I8 | Ty::U8)
    }

    /// 16-bit ints (`i16`, `u16`).
    pub fn is_word(&self) -> bool {
        matches!(self, Ty::I16 | Ty::U16)
    }

    /// 64- and 128-bit ints: 8 or 16 bytes in memory, worked on by the runtime's functions.
    pub fn is_wide(&self) -> bool {
        matches!(self, Ty::I64 | Ty::U64 | Ty::I128 | Ty::U128)
    }

    /// How many ints a 64- or 128-bit number is in memory.
    pub fn parts(&self) -> i64 {
        if matches!(self, Ty::I128 | Ty::U128) { 4 } else { 2 }
    }

    /// Whole numbers that aren't ints to the code generators' arithmetic: `u32` and the 64- and
    /// 128-bit ones.
    pub fn beyond_int(&self) -> bool {
        *self == Ty::U32 || self.is_wide()
    }

    /// How many bits a whole number of this type has in arithmetic, and whether it has a sign.
    fn size(&self) -> (u32, bool) {
        match self {
            Ty::U32 => (32, false),
            Ty::I64 => (64, true),
            Ty::U64 => (64, false),
            Ty::I128 => (128, true),
            Ty::U128 => (128, false),
            _ => (32, true),
        }
    }

    fn sized(bits: u32, signed: bool) -> Ty {
        match (bits, signed) {
            (32, true) => Ty::Int,
            (32, false) => Ty::U32,
            (64, true) => Ty::I64,
            (64, false) => Ty::U64,
            (_, true) => Ty::I128,
            _ => Ty::U128,
        }
    }

    /// Values kept in memory and handled by their address: structs, views, arrays and 64-bit ints.
    pub fn in_memory(&self) -> bool {
        self.is_record() || self.is_wide()
    }

    /// Unsigned ints of 32 bits or more, whose comparisons, divisions and shifts aren't an int's.
    pub fn is_unsigned(&self) -> bool {
        matches!(self, Ty::U32 | Ty::U64 | Ty::U128)
    }

    /// A whole number as arithmetic sees it: bools, bytes, 16-bit ints and characters are ints
    /// there (as in C); `u32`, `i64` and `u64` stay what they are.
    pub fn promoted(&self) -> Ty {
        match self {
            Ty::U32 | Ty::I64 | Ty::U64 | Ty::I128 | Ty::U128 | Ty::Unknown => self.clone(),
            _ => Ty::Int,
        }
    }

    /// Whether this type of whole number holds `n`.
    pub fn holds(&self, n: i64) -> bool {
        match self {
            Ty::Bool => (0..=1).contains(&n),
            Ty::U8 => (0..=255).contains(&n),
            Ty::I8 => (-128..=127).contains(&n),
            Ty::U16 => (0..=65535).contains(&n),
            Ty::I16 => (-32768..=32767).contains(&n),
            Ty::U32 => (0..=i64::from(u32::MAX)).contains(&n),
            Ty::U64 | Ty::U128 => n >= 0,
            Ty::I64 | Ty::I128 => true,
            _ => (i64::from(i32::MIN)..=i64::from(i32::MAX)).contains(&n),
        }
    }

    /// Whole numbers: ints of every size, bytes and bools (and what isn't known, which is an int).
    pub fn is_integer(&self) -> bool {
        matches!(self, Ty::Int | Ty::I8 | Ty::U8 | Ty::Bool | Ty::I16 | Ty::U16 | Ty::U32 | Ty::I64 | Ty::U64 | Ty::I128 | Ty::U128 | Ty::Unknown)
    }

    /// Pointers that `print` shows as text: strings and pointers to bytes (C's `char*`).
    pub fn is_text(&self) -> bool {
        match self {
            Ty::Str => true,
            Ty::Ptr(t) => t.is_byte(),
            _ => false,
        }
    }

    /// The type the code generator uses: anything still unknown is an int.
    pub fn resolved(&self) -> Ty {
        match self {
            Ty::Unknown => Ty::Int,
            Ty::Ptr(t) => match t.resolved() {
                same if same == **t => *self,
                other => Ty::Ptr(kept(other)),
            },
            t => t.clone(),
        }
    }

    /// Whether a value of this type is counted: held by each place that has it, and freed when
    /// none does. A string, and a function as a value.
    pub fn counted(&self) -> bool {
        matches!(self, Ty::Str | Ty::Fn(..) | Ty::Cell(_))
    }

    /// The type as Surf writes it, `_` for what isn't known: `int`, `*int`, `*_`.
    pub fn name(&self) -> String {
        match self {
            Ty::Unknown => "_".to_string(),
            Ty::Int => "int".to_string(),
            Ty::Float => "float".to_string(),
            Ty::F32 => "f32".to_string(),
            Ty::Char => "char".to_string(),
            Ty::I8 => "i8".to_string(),
            Ty::U8 => "u8".to_string(),
            Ty::Bool => "bool".to_string(),
            Ty::I16 => "i16".to_string(),
            Ty::U16 => "u16".to_string(),
            Ty::U32 => "u32".to_string(),
            Ty::I64 => "i64".to_string(),
            Ty::U64 => "u64".to_string(),
            Ty::I128 => "i128".to_string(),
            Ty::U128 => "u128".to_string(),
            Ty::Str => "string".to_string(),
            Ty::Void => "void".to_string(),
            Ty::Ptr(t) => format!("*{}", t.name()),
            Ty::Struct(name) | Ty::View(name) | Ty::Enum(name) => name.to_string(),
            Ty::Array(t, n) => format!("[{}; {n}]", t.name()),
            Ty::Vector(..) | Ty::Fn(..) | Ty::Cell(_) => self.declared().name(),
        }
    }

    pub fn from_declared(t: &Type) -> Ty {
        match t {
            Type::Int => Ty::Int,
            Type::Float => Ty::Float,
            Type::F32 => Ty::F32,
            Type::String => Ty::Str,
            Type::Char => Ty::Char,
            Type::I8 => Ty::I8,
            Type::U8 => Ty::U8,
            Type::Bool => Ty::Bool,
            Type::I16 => Ty::I16,
            Type::U16 => Ty::U16,
            Type::U32 => Ty::U32,
            Type::I64 => Ty::I64,
            Type::U64 => Ty::U64,
            Type::I128 => Ty::I128,
            Type::U128 => Ty::U128,
            Type::Void => Ty::Void,
            Type::Pointer(inner) => Ty::ptr_to(Ty::from_declared(inner)),
            Type::Infer | Type::Auto => Ty::Unknown,
            Type::Struct(name) => Ty::Struct(name.into()),
            Type::Enum(name) => Ty::Enum(name.into()),
            Type::Trait(name) => Ty::View(name.into()),
            Type::Array(inner, n) => Ty::Array(kept(Ty::from_declared(inner)), *n),
            Type::Vector(inner, n) => Ty::Vector(kept(Ty::from_declared(inner)), *n),
            Type::Function(params, result) => Ty::Fn(kept_list(params.iter().map(Ty::from_declared).collect()), kept(Ty::from_declared(result))),
            Type::Cell(inner) => Ty::Cell(kept(Ty::from_declared(inner))),
        }
    }

    /// The type as written in IR: a value of this type declared with it keeps it.
    pub fn declared(&self) -> Type {
        match self {
            Ty::Unknown => Type::Infer,
            Ty::Int => Type::Int,
            Ty::Float => Type::Float,
            Ty::F32 => Type::F32,
            Ty::Char => Type::Char,
            Ty::I8 => Type::I8,
            Ty::U8 => Type::U8,
            Ty::Bool => Type::Bool,
            Ty::I16 => Type::I16,
            Ty::U16 => Type::U16,
            Ty::U32 => Type::U32,
            Ty::I64 => Type::I64,
            Ty::U64 => Type::U64,
            Ty::I128 => Type::I128,
            Ty::U128 => Type::U128,
            Ty::Str => Type::String,
            Ty::Void => Type::Void,
            Ty::Ptr(t) => Type::Pointer(Box::new(t.declared())),
            Ty::Struct(name) => Type::Struct(name.as_str().into()),
            Ty::Enum(name) => Type::Enum(name.as_str().into()),
            Ty::View(name) => Type::Trait(name.as_str().into()),
            Ty::Array(t, n) => Type::Array(Box::new(t.declared()), *n),
            Ty::Vector(t, n) => Type::Vector(Box::new(t.declared()), *n),
            Ty::Fn(params, result) => Type::Function(params.iter().map(Ty::declared).collect(), Box::new(result.declared())),
            Ty::Cell(inner) => Type::Cell(Box::new(inner.declared())),
        }
    }

    /// The type of arithmetic on two numbers: a `float` if either is one, else an `f32` if either
    /// is one, else a whole number: an int for anything smaller (bytes and characters count as
    /// ints, as in C), and for a signed and an unsigned number the signed type that holds both
    /// (an `int` and a `u32` make an `i64`, an `i64` and a `u64` an `i128`; a `u8`, a `u16` or a
    /// `bool` fits in any unsigned one). A signed number and
    /// a `u128` have no such type: the type checker asks for a conversion (here, a `u128`).
    pub fn arith(a: &Ty, b: &Ty) -> Ty {
        if *a == Ty::Float || *b == Ty::Float {
            return Ty::Float;
        }
        if *a == Ty::F32 || *b == Ty::F32 {
            return Ty::F32;
        }
        // (a byte, never below 0, next to an unsigned number: `hash ^ byte` is a `u64`, as in C)
        let small = |t: &Ty| matches!(t, Ty::Bool | Ty::U8 | Ty::U16);
        match (a, b) {
            (a, b) if a.is_unsigned() && small(b) => return a.clone(),
            (a, b) if b.is_unsigned() && small(a) => return b.clone(),
            _ => {}
        }
        match (a.promoted(), b.promoted()) {
            (Ty::Unknown, Ty::Unknown) => Ty::Int,
            // what isn't known yet goes along with the other side
            (Ty::Unknown, t) | (t, Ty::Unknown) => t,
            (a, b) if a == b => a,
            (a, b) => {
                let ((a_bits, a_signed), (b_bits, b_signed)) = (a.size(), b.size());
                if a_signed == b_signed {
                    return Ty::sized(a_bits.max(b_bits), a_signed);
                }
                let (signed, unsigned) = if a_signed { (a_bits, b_bits) } else { (b_bits, a_bits) };
                if signed > unsigned {
                    Ty::sized(signed, true)
                } else if unsigned < 128 {
                    Ty::sized(unsigned * 2, true)
                } else {
                    Ty::U128
                }
            }
        }
    }

    pub(crate) fn ptr_to(t: Ty) -> Ty {
        if t.depth() >= MAX_DEPTH { Ty::Ptr(kept(Ty::Unknown)) } else { Ty::Ptr(kept(t)) }
    }

    fn depth(&self) -> usize {
        match self {
            Ty::Ptr(t) => 1 + t.depth(),
            _ => 0,
        }
    }

    /// The least type that is both: pointers win over numbers, and nested pointers merge. Two
    /// different kinds of number make an int (a float wins).
    pub(crate) fn join(&self, other: &Ty) -> Ty {
        match (self, other) {
            (Ty::Unknown, t) | (t, Ty::Unknown) => t.clone(),
            (a, b) if a == b => a.clone(),
            // a vector stays one (`v[i]` uses it as a pointer to its lanes)
            (v @ Ty::Vector(..), _) | (_, v @ Ty::Vector(..)) => v.clone(),
            // (an array that grows is a list: see `grows`)
            (c @ Ty::Cell(_), Ty::Array(..)) | (Ty::Array(..), c @ Ty::Cell(_)) => c.clone(),
            // (an array whose values' type wasn't known yet, `[a, b]` worked out before `a` and
            // `b` were: of the type they turn out to have)
            (Ty::Array(a, n), Ty::Array(b, m)) if n == m && (**a == Ty::Unknown || **b == Ty::Unknown) => Ty::Array(kept(a.join(b)), *n),
            // a struct (or view) stays one: anything else assigned with it is reported (typecheck)
            (a, _) if a.is_record() => a.clone(),
            (_, b) if b.is_record() => b.clone(),
            (Ty::Ptr(a), Ty::Ptr(b)) => Ty::ptr_to(a.join(b)),
            // two functions: what each takes and gives, joined; a function stays one
            (Ty::Fn(a, x), Ty::Fn(b, y)) if a.len() == b.len() => Ty::Fn(kept_list(a.iter().zip(*b).map(|(a, b)| a.join(b)).collect()), kept(x.join(y))),
            (f @ Ty::Fn(..), _) | (_, f @ Ty::Fn(..)) => f.clone(),
            // (a list stays one: `xs[i] = 5` says nothing new of `xs`)
            (c @ Ty::Cell(_), _) | (_, c @ Ty::Cell(_)) => c.clone(),
            (Ty::Str, _) | (_, Ty::Str) => Ty::Str,
            (Ty::Ptr(p), _) | (_, Ty::Ptr(p)) => Ty::Ptr(p),
            (Ty::Void, t) | (t, Ty::Void) => t.clone(),
            (a, b) if a.is_float() || b.is_float() => Ty::arith(a, b),
            // two kinds of whole number: the one arithmetic on both gives
            _ => Ty::arith(self, other),
        }
    }
}

/// Whether `e` can only be text written in the code: that, or one of several.
pub(crate) fn all_written(e: &Expr) -> bool {
    match e {
        Expr::Literal(Literal::String(_)) => true,
        Expr::At { expr, .. } => all_written(expr),
        Expr::Ternary { then, otherwise, .. } => all_written(then) && all_written(otherwise),
        _ => false,
    }
}

/// Whether `e` is nothing written in the code: `null`, `None`, `nullptr`, `nil`.
pub fn is_nothing(e: &Expr) -> bool {
    match e {
        Expr::Variant { enum_name, variant, .. } => enum_name == structs::OPTION && variant == structs::NONE,
        Expr::At { expr, .. } => is_nothing(expr),
        _ => false,
    }
}

/// The 128 bits of a whole number too big for 64 bits written in the code, or written with the
/// type (`5u128`): the parser writes it as its text turned into that type.
pub fn big_literal(e: &Expr) -> Option<u128> {
    match e {
        Expr::Cast { expr, ty: Type::I128 | Type::U128 } => match &**expr {
            Expr::Literal(Literal::String(digits)) => digits.parse().ok(),
            _ => None,
        },
        _ => None,
    }
}

/// The value of a whole number written in the code: `5`, `-5`, `0xFFFFFFFF` (32 bits in another
/// base, whose type is worked out: see `bits_literal`).
pub fn int_literal(e: &Expr) -> Option<i64> {
    match e {
        Expr::Literal(Literal::Int(n)) => Some(*n),
        _ if bits_literal(e).is_some() => bits_literal(e),
        Expr::Unary { op: Token::Minus, expr } => match &**expr {
            Expr::Literal(Literal::Int(n)) => n.checked_neg(),
            _ => None,
        },
        _ => None,
    }
}

/// The number spelled by 32 bits written in another base with the top one set (`0xFFFFFFFF`):
/// the int those bits make by themselves and with ints (-1), and this number next to a `u32` or a
/// 64-bit number. The parser writes it as a number whose type is to be worked out.
pub fn bits_literal(e: &Expr) -> Option<i64> {
    match e {
        Expr::Cast { expr, ty: Type::Infer } => match &**expr {
            Expr::Literal(Literal::Int(n)) => Some(*n),
            _ => None,
        },
        _ => None,
    }
}

/// The int `e` works out to if it's made of whole numbers written in the code alone (`2 * 1024`,
/// a constant's too), each step within an int's range: no other type would give anything else.
fn int_constant(e: &Expr, numbers: &HashMap<Name, i64>) -> Option<i64> {
    let n = match e {
        Expr::At { expr, .. } => int_constant(expr, numbers),
        Expr::Unary { op: Token::Minus, expr } => int_constant(expr, numbers)?.checked_neg(),
        Expr::Variable(v) => numbers.get(v).copied(),
        Expr::Binary { left, op, right } => {
            // (the right one first: it's the short one in `a + b + c + ...`, and mostly no number)
            let b = int_constant(right, numbers)?;
            let a = int_constant(left, numbers)?;
            match op {
                Token::Plus => a.checked_add(b),
                Token::Minus => a.checked_sub(b),
                Token::Star => a.checked_mul(b),
                Token::Shl if (0..32).contains(&b) => a.checked_mul(1 << b),
                _ => None,
            }
        }
        Expr::Literal(Literal::Int(n)) => Some(*n),
        _ => None,
    }?;
    Ty::Int.holds(n).then_some(n)
}

/// The type of one side of an operation (`own`, written as `e`) next to a side of type `other`:
/// a whole number written in the code is of the other side's type if that's a `u32`, an `i64` or
/// a `u64` that holds it (`u + 1` is a `u32`; `u > -1` compares an int with a `u32`), and so is
/// one worked out from such numbers alone (`u % (2 * 1024)`).
fn beside(e: &Expr, own: &Ty, other: &Ty, numbers: &HashMap<Name, i64>) -> Ty {
    match (int_literal(e).or_else(|| int_constant(e, numbers)), other.promoted()) {
        (Some(n), t) if t.beyond_int() && t.holds(n) => t,
        // (a number of 128 bits: a `u128` next to one, as a smaller one is)
        _ => match (big_literal(e), other) {
            (Some(_), Ty::U128) => Ty::U128,
            // (`x * 0x9E3779B97F4A7C15`: a `u64`'s, as in C and Rust)
            (Some(n), Ty::U64) if n <= u128::from(u64::MAX) => Ty::U64,
            (Some(n), Ty::I128) if n < 1 << 127 => Ty::I128,
            _ => own.clone(),
        },
    }
}

fn hash(name: &str) -> u64 {
    use std::hash::Hasher;
    let mut hasher = crate::fast::Fast::default();
    hasher.write(name.as_bytes());
    hasher.finish()
}

/// Inferred types of every variable (by IR name) and every function's result.
#[derive(Debug, Default)]
pub struct Types {
    vars: HashMap<Name, Ty>,
    /// variables a code generator makes for code it writes itself, and their types (see
    /// `made_var`)
    made: std::cell::RefCell<HashMap<Name, Ty>>,
    /// variables whose whole type is written: inference leaves them alone
    fixed: HashSet<Name>,
    returns: Arc<HashMap<Name, Ty>>,
    /// functions whose whole return type is written
    fixed_returns: Arc<HashSet<Name>>,
    /// IR names of each function's parameters, in order
    params: Arc<HashMap<Name, Vec<Name>>>,
    /// where functions are looked at on several threads (see `apart`): what `vars` and `fixed` say of the
    /// parameters and globals, which each thread sees and none changes
    outer: Option<Arc<Outer>>,
    /// whether the variables are looked up there as another thread's, or what's known already (see `found`)
    apart: bool,
    /// `auto` variables and their initial values
    autos: HashMap<Name, Expr>,
    changed: bool,
    /// the function being looked at, set where only it can see its variables (see `Visits`)
    current: Option<Name>,
    /// something only `current` can see was found out, and something others may see
    found_here: bool,
    found_shared: u32,
    /// the look at `current` found out something that what it saw before may depend on: another look
    /// may find more. Without that a look at it, nothing others can see found, is the last (see `apart`)
    unsure: bool,
    /// the variables it asked the type of before they had one, by their names' hashes
    asked: std::cell::RefCell<HashSet<u64>>,
    /// `current` has something for which `hints` makes a difference
    hintable: std::cell::Cell<bool>,
    /// the program's structs and traits
    defs: Arc<Defs>,
    /// the types of fields made by assigning to them (Python's `self.x = x`, see `Field`), as
    /// worked out so far: (struct, field) -> type
    fields: HashMap<(Name, Name), Ty>,
    /// set for the program as it's written (for the type checker and `lower`): comparisons,
    /// `&&`, `||` and `!` give a `bool` there. In the program `lower` hands to the code
    /// generators nothing is a `bool` any more: those give an int, 1 or 0.
    written: bool,
    /// set once everything else is worked out: what's stored through a pointer then says what
    /// it points to, for pointers nothing else says it of (see `hint`)
    hints: bool,
    /// the variables and functions whose pointers' types come from such hints
    hinted: HashSet<Name>,
    /// whether the program has vectors (see `vectors`) or structs with operators (see
    /// `operators`): only then is each expression looked at as one might be
    vectors: bool,
    /// the types of the parts of the expression being worked out, known already from looking at
    /// it as a vector (by where each part is: it's there for as long as they're kept)
    known: std::cell::RefCell<Vec<(usize, Ty)>>,
    /// the same of each part of a long row of operators being lowered (see `keep_row`), and whether there is one
    row: std::cell::RefCell<HashMap<usize, Ty>>,
    in_row: std::cell::Cell<bool>,
    /// variables given a map written out (`HashMap::default()`, see `maps::LITERAL`) of no type
    /// written: of the type of what's put in them first (see `new_map`)
    new_maps: HashSet<Name>,
    /// variables given an empty set (`set()`, see `maps::SET_LITERAL`) of no type written: of
    /// the type of what's added to them first (see `new_set`)
    new_sets: HashSet<Name>,
    /// variables given a generic struct's value made without its types (`BinaryHeap::new()`, see `structs::NEW`),
    /// and which struct's: of the type of what's first put in it (see `new_generic`)
    new_generics: HashMap<Name, Name>,
    /// the maps' structs (`Map<string,int>`) such variables turn out to be, made or not yet
    wanted_maps: std::cell::RefCell<Vec<Name>>,
}

/// An operator that calls a free function (see `Types::free_operator`): the function, the types
/// it takes, and what makes a number on either side its struct.
#[derive(Debug, Clone)]
pub struct FreeOperator {
    pub function: Name,
    pub left: Ty,
    pub right: Ty,
    pub coerce_left: Option<Name>,
    pub coerce_right: Option<Name>,
}

/// What the last look at a function found. Looking again finds nothing new if that look found nothing (`done`)
/// and nothing other functions can see (`shared`, `Types::found_shared` as it began) was found since; and
/// `hints` add nothing if nothing in it is `hintable`.
#[derive(Clone, Copy, Default)]
struct Visits {
    done: bool,
    shared: u32,
    hintable: bool,
}

/// How many functions are worth a thread of their own (see `fast::threads`).
const LEAST: usize = 200;
/// How many changed functions are looked at again one after the other, where all of the program's can be on several threads.
const AGAIN: usize = 12;

/// The variables declared in `body`, added to `all`: whether each has all of its type written.
fn all_declared(body: &[IRNode], all: &mut Vec<Entry>) -> bool {
    body.iter().all(|n| match n {
        IRNode::VarDecl(locals) => locals.iter().all(|local| {
            let entry = Entry::declared(local.name, &local.ty);
            all.push(entry);
            entry.whole
        }),
        IRNode::If { then_branch, else_branch, .. } => all_declared(then_branch, all) && all_declared(else_branch.as_deref().unwrap_or(&[]), all),
        IRNode::Loop { body, step, .. } => all_declared(body, all) && all_declared(step, all),
        _ => true,
    })
}

/// Whether `node` is a lambda's function.
fn is_lambda(node: &IRNode) -> bool {
    matches!(node, IRNode::Function { name, .. } if name.starts_with("__sf_lambda"))
}

/// The types of a program that's changed step by step, kept from one step to the next: only what a step changed is looked at
/// again.
#[derive(Default)]
pub struct Known {
    found: Option<(Types, Marks)>,
}

/// What a program was as its types were worked out: a number for each function, and one for its globals, that's another if
/// anything in it is.
#[derive(PartialEq)]
struct Marks(Vec<(Option<Name>, u64)>);

impl Marks {
    fn of(nodes: &[IRNode]) -> Marks {
        use std::hash::{Hash, Hasher};
        let found = crate::fast::parts(nodes, |part| {
            let mark = |n: &IRNode| {
                let mut hasher = crate::fast::Fast::default();
                n.hash(&mut hasher);
                (if let IRNode::Function { name, .. } = n { Some(*name) } else { None }, hasher.finish())
            };
            part.iter().map(mark).collect::<Vec<_>>()
        });
        let mut all = Vec::with_capacity(nodes.len());
        found.into_iter().for_each(|part| all.extend(part));
        Marks(all)
    }

    /// Each function's, and the globals'.
    fn each(&self) -> (HashMap<Name, u64>, u64) {
        let (mut functions, mut globals) = (HashMap::default(), 0u64);
        functions.reserve(self.0.len());
        for (name, mark) in &self.0 {
            match name {
                Some(name) => _ = functions.insert(*name, *mark),
                None => globals = globals.rotate_left(5) ^ mark,
            }
        }
        (functions, globals)
    }
}

impl Known {
    /// The types of the program, `nodes` as it is now, for several threads to have.
    pub fn types(&mut self, nodes: &[IRNode], defs: &Defs) -> &Types {
        let marks = Marks::of(nodes);
        let after = self.found.take().and_then(|(types, before)| if before == marks { Some(types.still(defs)) } else { types.after(nodes, defs, &before, &marks) });
        #[cfg(debug_assertions)]
        if let Some(after) = &after {
            after.is_as(&Types::infer_with(nodes, HashMap::default(), defs));
        }
        let types = after.unwrap_or_else(|| {
            let mut types = Types::infer_with(nodes, HashMap::default(), defs);
            types.share();
            types
        });
        &self.found.insert((types, marks)).0
    }

    /// The program is another from here on, with other types.
    pub fn forget(&mut self) {
        self.found = None;
    }

    /// `types`, the last time they're asked for.
    pub fn last(mut self, nodes: &[IRNode], defs: &Defs) -> Types {
        // (never asked for before: there's nothing to compare the program with)
        if self.found.is_none() {
            let mut types = Types::infer_with(nodes, HashMap::default(), defs);
            types.share();
            return types;
        }
        self.types(nodes, defs);
        self.found.expect("just worked out").0
    }
}

/// See `Types::outer`: the type of each variable, and whether all of it is written. They're spread over some tables by their
/// names, so that as many threads can put them there.
#[derive(Debug, Default, Clone)]
struct Outer {
    parts: [HashMap<Name, (Ty, bool)>; PARTS],
}

/// How many tables a program's variables are spread over.
const PARTS: usize = 16;

/// A variable for `Outer`: its type (`Unknown`: nothing said of it), whether all of that is written, and the table it's in.
#[derive(Clone, Copy)]
struct Entry {
    name: Name,
    ty: Ty,
    whole: bool,
    part: u8,
}

impl Entry {
    fn new(name: Name, ty: Ty, whole: bool) -> Entry {
        Entry { name, ty, whole, part: name.part(PARTS) as u8 }
    }

    /// Variable `name`, declared as a `declared`.
    fn declared(name: Name, declared: &Type) -> Entry {
        Entry::new(name, Ty::from_declared(declared), !declared.has_holes())
    }

    /// What `vars` and `fixed` have (see `Types`), which is taken out of them.
    fn taken(vars: &mut HashMap<Name, Ty>, fixed: &mut HashSet<Name>) -> Vec<Entry> {
        let mut all: Vec<Entry> = Vec::with_capacity(vars.len());
        all.extend(vars.drain().map(|(name, ty)| Entry::new(name, ty, fixed.remove(&name))));
        all.extend(fixed.drain().map(|name| Entry::new(name, Ty::Unknown, true)));
        all
    }
}

impl Outer {
    /// The type of `name`, if it's known.
    #[inline]
    fn ty<N: Named + ?Sized>(&self, name: &N) -> Option<Ty> {
        name.found_in_part(&self.parts).map(|(ty, _)| *ty).filter(|ty| *ty != Ty::Unknown)
    }

    /// Whether all of the type of `name` is written.
    fn is_fixed(&self, name: &str) -> bool {
        name.found_in_part(&self.parts).is_some_and(|(_, whole)| *whole)
    }

    fn remove(&mut self, name: &Name) -> Option<Ty> {
        self.parts[name.part(PARTS)].remove(name).map(|(ty, _)| ty).filter(|ty| *ty != Ty::Unknown)
    }

    /// `found` put there too, each list in its order. Whether none of it was of another type before.
    fn add(&mut self, found: &[Vec<Entry>]) -> bool {
        /// (how many are worth a thread)
        const WORTH: usize = 1500;
        let count: usize = found.iter().map(Vec::len).sum();
        let fill = |part: usize, all: &mut HashMap<Name, (Ty, bool)>| {
            let mut same = true;
            // (a sixteenth of them and some more: they aren't spread out just as evenly)
            all.reserve(count / PARTS + count / (8 * PARTS));
            for entry in found.iter().flatten().filter(|entry| usize::from(entry.part) == part) {
                match all.entry(entry.name) {
                    std::collections::hash_map::Entry::Vacant(place) => _ = place.insert((entry.ty, entry.whole)),
                    std::collections::hash_map::Entry::Occupied(mut before) => {
                        let (ty, whole) = before.get_mut();
                        if entry.ty != Ty::Unknown {
                            same &= *ty == entry.ty || *ty == Ty::Unknown;
                            *ty = entry.ty;
                        }
                        *whole |= entry.whole;
                    }
                }
            }
            same
        };
        let threads = crate::fast::threads(count, WORTH).min(PARTS);
        if threads < 2 {
            return (0..PARTS).fold(true, |same, part| fill(part, &mut self.parts[part]) && same);
        }
        let mut parts: Vec<(usize, &mut HashMap<Name, (Ty, bool)>)> = self.parts.iter_mut().enumerate().collect();
        let same = crate::fast::parts_mut_with(&mut parts, threads, |_| (), |(), parts| parts.iter_mut().fold(true, |same, (part, all)| fill(*part, all) && same));
        !same.contains(&false)
    }
}

/// What a function of the runtime's takes and gives (see `Types::head`).
#[derive(Clone, Copy)]
struct Head {
    params: &'static [Name],
    returns: Ty,
}

/// Those asked for so far, each worked out once, and what their parameters are.
#[derive(Default)]
struct Heads {
    functions: HashMap<Name, Option<Head>>,
    vars: HashMap<Name, Ty>,
}

thread_local! {
    static HEADS: std::cell::RefCell<Heads> = std::cell::RefCell::default();
}

impl Types {
    pub fn infer(nodes: &[IRNode]) -> Types {
        Types::build(nodes, HashMap::default(), &Defs::default(), false)
    }

    /// Like `infer`, but each `auto` variable (in `autos`, with its initial value) gets the type
    /// of its initial value, whatever is assigned to it later; the type checker sees them this
    /// way. (Code generation can use `infer`: in a program that passes the checker, everything
    /// assigned to an `auto` variable has its type anyway.)
    pub fn infer_with_autos(nodes: &[IRNode], autos: HashMap<Name, Expr>) -> Types {
        Types::build(nodes, autos, &Defs::default(), false)
    }

    /// Like `infer_with_autos`, for a program as it's written, with structs and traits `defs`.
    pub fn infer_with(nodes: &[IRNode], autos: HashMap<Name, Expr>, defs: &Defs) -> Types {
        Types::build(nodes, autos, defs, true)
    }

    fn build(nodes: &[IRNode], autos: HashMap<Name, Expr>, defs: &Defs, written: bool) -> Types {
        let optionals = defs.optionals.read().unwrap().len();
        if let Some(t) = Types::build_at(nodes, &autos, defs, written, true) {
            return t;
        }
        defs.optionals.write().unwrap().truncate(optionals);
        Types::build_at(nodes, &autos, defs, written, false).expect("types worked out in order")
    }

    /// `build`; if `apart`, most functions on several threads, where that's worth it (`None` if one of them turns out to
    /// say something of what others see: it's all to be done in order then).
    fn build_at(nodes: &[IRNode], autos: &HashMap<Name, Expr>, defs: &Defs, written: bool, apart: bool) -> Option<Types> {
        let autos = autos.clone();
        // (what's been lowered has no vectors, nor operators of structs: they're calls by then)
        let vectors = written && super::vectors::used(nodes, defs);
        let mut t = Types { autos, defs: Arc::new(defs.clone()), written, vectors: written && (vectors || super::operators::used(defs)), ..Types::default() };
        if written {
            Arc::make_mut(&mut t.defs).vectors = Some(vectors);
        }
        // (a field is the class's that declares it: one made from it has the same)
        for s in &defs.structs {
            for f in s.fields.iter().filter(|f| f.ty.has_holes()) {
                let owner = defs.field_owner(&s.name, &f.name).unwrap_or_else(|| s.name.clone());
                t.fields.insert((owner, f.name.clone()), Ty::Unknown);
            }
        }
        let (mut params_of, mut returns, mut fixed_returns) = (HashMap::default(), HashMap::default(), HashSet::default());
        // (a big program's names put together on several threads)
        let signatures = crate::fast::parts(nodes, |part| {
            let (mut vars, mut functions, mut takes) = (Vec::new(), Vec::with_capacity(part.len()), Vec::with_capacity(part.len()));
            for n in part {
                match n {
                    IRNode::Function { name, params, return_type, .. } => {
                        let from = vars.len();
                        vars.extend(params.iter().map(|(p, ty)| Entry::declared([name, "_", p, VAR_NAME_EXTENSION].concat().into(), ty)));
                        takes.push((*name, vars[from..].iter().map(|entry| entry.name).collect::<Vec<Name>>()));
                        functions.push((*name, Ty::from_declared(return_type), !return_type.has_holes()));
                    }
                    // global variables
                    IRNode::VarDecl(locals) => vars.extend(locals.iter().map(|local| Entry::declared(local.name, &local.ty))),
                    _ => {}
                }
            }
            (vars, functions, takes)
        });
        let count: usize = signatures.iter().map(|(_, functions, _)| functions.len()).sum();
        let (mut vars, mut functions, mut takes) = (Vec::with_capacity(signatures.len()), Vec::with_capacity(signatures.len()), Vec::with_capacity(signatures.len()));
        for (v, f, p) in signatures {
            vars.push(v);
            functions.push(f);
            takes.push(p);
        }
        // (a program whose functions are looked at on several threads has them where each of those sees them)
        let apart = apart && t.autos.is_empty() && crate::fast::threads(count, LEAST) > 1;
        // (where all types are written nothing in the functions says more of them: in C's programs, and in many that are lowered)
        let settled = apart && t.fields.is_empty() && (defs.c || !written) && vars.iter().flatten().all(|entry| entry.whole) && functions.iter().flatten().all(|(name, _, whole)| *whole && !name.starts_with("__sf_lambda"));
        // (each a table of its own)
        let mut outer = Outer::default();
        crate::fast::together(count, 3, |at_once| {
            let params_of = &mut params_of;
            at_once.start(move || {
                params_of.reserve(count);
                params_of.extend(takes.into_iter().flatten());
            });
            let (returns, fixed_returns, functions) = (&mut returns, &mut fixed_returns, &functions);
            at_once.start(move || {
                returns.reserve(count);
                returns.extend(functions.iter().flatten().map(|(name, gives, _)| (*name, *gives)));
            });
            at_once.start(move || {
                fixed_returns.reserve(count);
                fixed_returns.extend(functions.iter().flatten().filter(|(.., whole)| *whole).map(|(name, ..)| *name));
            });
            if apart {
                outer.add(&vars);
            } else {
                for entry in vars.iter().flatten() {
                    if entry.ty != Ty::Unknown {
                        t.vars.insert(entry.name, entry.ty);
                    }
                    if entry.whole {
                        t.fixed.insert(entry.name);
                    }
                }
            }
        });
        if apart {
            t.outer = Some(Arc::new(outer));
        }

        (t.params, t.returns, t.fixed_returns) = (Arc::new(params_of), Arc::new(returns), Arc::new(fixed_returns));
        // (those that others may learn from, or learn from others, first: see `tied`)
        let all = nodes;
        let tied = if apart { t.tied(nodes) } else { None };
        let first: Vec<&IRNode> = match &tied {
            Some(tied) => nodes.iter().zip(tied).filter(|(n, tied)| **tied || matches!(n, IRNode::VarDecl(_))).map(|(n, _)| n).collect(),
            None => nodes.iter().collect(),
        };
        let nodes = &first[..];
        for n in nodes {
            if let IRNode::Function { body, .. } = n {
                t.declare_locals(body);
            }
        }

        let alone = !nodes.iter().any(|n| is_lambda(n));
        t.look(nodes, alone);
        if let Some(tied) = &tied
            && !t.apart(all, tied, settled)
        {
            return None;
        }
        t.finish_fields();
        Some(t)
    }

    /// Whether these are what `anew` are, worked out from nothing.
    #[cfg(debug_assertions)]
    fn is_as(&self, anew: &Types) {
        for (var, ty) in anew.vars.iter().chain(anew.outer.iter().flat_map(|o| o.parts.iter().flatten().map(|(var, (ty, _))| (var, ty)))) {
            assert!(self.var_now(var) == *ty, "internal error: `{var}` is a {:?}, not a {ty:?}", self.var_now(var));
            assert!(self.is_fixed(var) == anew.is_fixed(var), "internal error: whether the type of `{var}` is written");
        }
        for (name, ty) in &*anew.returns {
            assert!(self.returns.get(name) == Some(ty), "internal error: `{name}` gives a {ty:?}");
        }
        assert!(self.returns.len() == anew.returns.len() && self.params == anew.params && self.fixed_returns == anew.fixed_returns && self.fields == anew.fields, "internal error: other functions or fields");
        assert!(self.vectors == anew.vectors && self.defs.vectors == anew.defs.vectors, "internal error: vectors");
        let sorted = |t: &Types| {
            let mut all: Vec<Name> = t.hinted.iter().chain(&t.new_maps).chain(&t.new_sets).chain(t.new_generics.keys()).copied().collect();
            all.sort();
            all
        };
        let (own, others) = (sorted(self), sorted(anew));
        assert!(others.iter().all(|name| own.contains(name)), "internal error: {own:?}, not {others:?}");
    }

    /// Look at `nodes` until no look finds more. `alone`: the program has no lambdas, whose variables others see.
    fn look(&mut self, nodes: &[&IRNode], alone: bool) {
        let autos: Vec<(Name, Expr)> = self.autos.iter().map(|(v, e)| (v.clone(), e.clone())).collect();
        // first what addresses, declarations, calls and assignments say; then, for the pointers
        // still to anything, what's stored through them
        // (a function is looked at again only if that may find something: see `Visits`)
        // (the runtime's own functions, whose types are all written, have nothing to learn from others, nor of the
        // program's lambdas: each is looked at on its own whatever else is found)
        let own: Vec<bool> = nodes.iter().map(|n| matches!(n, IRNode::Function { name, .. } if super::runtime::is_runtime(name) && super::runtime::written(name))).collect();
        let mut visits = vec![Visits::default(); nodes.len()];
        for hints in [false, true] {
            self.hints = hints;
            for _ in 0..64 {
                self.changed = false;
                for (var, init) in &autos {
                    let ty = self.of(init);
                    self.set(var, ty);
                }
                for ((n, visit), own) in nodes.iter().zip(&mut visits).zip(&own) {
                    match n {
                        IRNode::Function { name, body, .. } => {
                            if visit.done && (*own || visit.shared == self.found_shared) && !(hints && visit.hintable) {
                                continue;
                            }
                            self.current = (alone || *own).then(|| name.clone());
                            self.found_here = false;
                            self.unsure = false;
                            self.asked.borrow_mut().clear();
                            self.hintable.set(false);
                            visit.shared = self.found_shared;
                            for stmt in body {
                                self.stmt(name, stmt);
                            }
                            // (once is enough if what it says of each variable was found before any other asked)
                            let done = !self.found_here || self.current.is_some() && !self.unsure;
                            *visit = Visits { done, hintable: !hints && self.hintable.get(), ..*visit };
                            self.current = None;
                        }
                        IRNode::VarDecl(_) => self.stmt("", n),
                        _ => {}
                    }
                }
                if !self.changed {
                    break;
                }
            }
        }
    }

    /// These types for the same program, whose structs and the like are `defs` now.
    fn still(mut self, defs: &Defs) -> Types {
        self.made.borrow_mut().clear();
        self.known.borrow_mut().clear();
        let vectors = self.defs.vectors;
        self.defs = Arc::new(Defs { vectors, ..defs.clone() });
        self.hints = true;
        self.finish_fields();
        self
    }

    /// These types for the program `nodes`, some of whose functions are other than they were when these were worked out: those
    /// are looked at again, and no others. `None` if that isn't all there is to do: if one says another thing than before of
    /// what others see, or so many are that it's done sooner on several threads.
    fn after(mut self, nodes: &[IRNode], defs: &Defs, before: &Marks, now: &Marks) -> Option<Types> {
        let ((before, before_globals), (now, now_globals)) = (before.each(), now.each());
        if before_globals != now_globals {
            return None;
        }
        let changed: Vec<&IRNode> = nodes.iter().filter(|n| matches!(n, IRNode::Function { name, .. } if before.get(name) != now.get(name))).collect();
        if changed.len() > if crate::fast::threads(nodes.len(), LEAST) > 1 { AGAIN } else { LEAST } {
            return None;
        }
        // (what's known, all in one place, which nothing found from here on changes)
        let mut outer = self.outer.take().map_or_else(Outer::default, |all| Arc::try_unwrap(all).unwrap_or_else(|all| Outer::clone(&all)));
        outer.add(&[Entry::taken(&mut self.vars, &mut self.fixed)]);
        self.made.borrow_mut().clear();
        self.known.borrow_mut().clear();
        let vectors = self.defs.vectors;
        self.defs = Arc::new(Defs { vectors, ..defs.clone() });
        for gone in before.keys().filter(|name| !now.contains_key(*name)) {
            Arc::make_mut(&mut self.params).remove(gone);
            Arc::make_mut(&mut self.returns).remove(gone);
            Arc::make_mut(&mut self.fixed_returns).remove(gone);
        }
        for node in &changed {
            let IRNode::Function { name, params, return_type, .. } = node else { continue };
            let mut scoped = Vec::with_capacity(params.len());
            for (param, declared) in params {
                let (var, ty) = (Name::from([name, "_", param, VAR_NAME_EXTENSION].concat()), Ty::from_declared(declared));
                let whole = !declared.has_holes();
                let known = outer.ty(&var);
                if known.is_some_and(|known| whole && known != ty) {
                    return None;
                }
                outer.add(&[vec![Entry::new(var, known.unwrap_or(ty), whole)]]);
                scoped.push(var);
            }
            let (gives, whole) = (Ty::from_declared(return_type), !return_type.has_holes());
            match self.returns.get(name) {
                Some(known) if whole && *known != gives => return None,
                Some(_) => {}
                None => _ = Arc::make_mut(&mut self.returns).insert(*name, gives),
            }
            if whole && !self.fixed_returns.contains(name) {
                Arc::make_mut(&mut self.fixed_returns).insert(*name);
            }
            if self.params.get(name) != Some(&scoped) {
                Arc::make_mut(&mut self.params).insert(*name, scoped);
            }
        }
        // (their own variables may be of other types now: a list of a text's words that's the text itself, as a loop makes each
        // when it comes to it. But one that others see too, a lambda or a copy with the names of what it's a copy of, isn't)
        let alone = !nodes.iter().any(is_lambda);
        let mut seen: Vec<(Name, Ty)> = Vec::new();
        for node in &changed {
            let IRNode::Function { name, body, .. } = node else { continue };
            let own = alone && super::known::copied(name).is_none();
            super::optimize::visit(
                body,
                &mut |n| {
                    let IRNode::VarDecl(locals) = n else { return };
                    for Local { name: var, .. } in locals {
                        if let Some(ty) = outer.remove(var).filter(|_| !own) {
                            seen.push((*var, ty));
                        }
                        self.hinted.remove(var);
                        self.new_maps.remove(var);
                        self.new_sets.remove(var);
                        self.new_generics.remove(var);
                    }
                },
                &mut |_| {},
            );
        }
        (self.outer, self.apart) = (Some(Arc::new(outer)), true);
        for node in &changed {
            if let IRNode::Function { body, .. } = node {
                self.declare_locals(body);
            }
        }
        let (returns, fields) = (self.returns.clone(), self.fields.clone());
        self.look(&changed, alone);
        let mut outer = Arc::try_unwrap(self.outer.take()?).ok()?;
        if seen.iter().any(|(var, ty)| self.vars.get(var) != Some(ty)) {
            return None;
        }
        let same = |(var, ty): (&Name, &Ty)| outer.ty(var).is_none_or(|known| known == *ty);
        if !self.vars.iter().all(same) || !Arc::ptr_eq(&returns, &self.returns) && returns != self.returns || fields != self.fields {
            return None;
        }
        outer.add(&[Entry::taken(&mut self.vars, &mut self.fixed)]);
        self.outer = Some(Arc::new(outer));
        self.finish_fields();
        Some(self)
    }

    /// Which of the program's functions may say something of what others see, or learn it from them: lambdas and those they're
    /// written in, which have variables in common, what the globals start with, and those with a parameter or a result whose type isn't written. The
    /// others can be looked at each on their own, once these are done: see `apart`. `None` if that isn't worth it.
    fn tied(&self, nodes: &[IRNode]) -> Option<Vec<bool>> {
        let functions = nodes.iter().filter(|n| matches!(n, IRNode::Function { .. })).count();
        if crate::fast::threads(functions, LEAST) < 2 || !self.autos.is_empty() {
            return None;
        }
        let lambdas = nodes.iter().any(|n| matches!(n, IRNode::Function { name, .. } if name.starts_with("__sf_lambda")));
        let tied = crate::fast::parts(nodes, |part| {
            let tied = part.iter().map(|n| {
                let IRNode::Function { name, params, return_type, body } = n else { return false };
                if name.starts_with("__sf_lambda") || name == super::parser::GLOBALS_FUNCTION || return_type.has_holes() || params.iter().any(|(_, ty)| ty.has_holes()) {
                    return true;
                }
                // (the runtime's own have none)
                if !lambdas || super::runtime::written(name) {
                    return false;
                }
                let found = std::cell::Cell::new(false);
                super::optimize::visit(body, &mut |_| {}, &mut |e| {
                    found.set(found.get() || matches!(e, Expr::Call { name, .. } if name == structs::CLOSURE || name == structs::FUNCTION) || matches!(e, Expr::Variable(v) if v.starts_with("__sf_lambda")));
                });
                found.get()
            });
            tied.collect::<Vec<bool>>()
        });
        Some(tied.into_iter().flatten().collect())
    }

    /// The program's functions but those `tied`, which are done, each looked at on its own, on several threads: right if none
    /// finds out anything others can see, which is so where parameters, results and globals have their types written. If one
    /// does, nothing is kept, and it's all to be done in order. Whether it was done. (If all is `settled`, one whose own variables have
    /// their types written has nothing to say.)
    fn apart(&mut self, nodes: &[IRNode], tied: &[bool], settled: bool) -> bool {
        let functions: Vec<(&Name, &Vec<IRNode>)> =
            nodes.iter().zip(tied).filter_map(|(n, tied)| match n { IRNode::Function { name, body, .. } if !tied => Some((name, body)), _ => None }).collect();
        let threads = crate::fast::threads(functions.len(), LEAST);
        let optionals = self.defs.optionals.read().unwrap().len();
        let mut outer = self.outer.take().map_or_else(Outer::default, |all| Arc::try_unwrap(all).expect("no thread yet"));
        outer.add(&[Entry::taken(&mut self.vars, &mut self.fixed)]);
        let outer = Arc::new(outer);
        let start = |t: &Types| Types {
            outer: Some(outer.clone()),
            apart: true,
            defs: t.defs.clone(),
            returns: t.returns.clone(),
            fixed_returns: t.fixed_returns.clone(),
            params: t.params.clone(),
            fields: t.fields.clone(),
            written: t.written,
            vectors: t.vectors,
            new_maps: t.new_maps.clone(),
            new_sets: t.new_sets.clone(),
            new_generics: t.new_generics.clone(),
            ..Types::default()
        };
        // (each thread takes the next few functions as it's done with some: some are a hundred times as long as others)
        let few = (functions.len() / (threads * 32)).clamp(1, 16);
        let next = crate::fast::next();
        let shared = std::sync::atomic::AtomicBool::new(false);
        let starts: Vec<Mutex<Option<Types>>> = (0..threads).map(|_| Mutex::new(Some(start(self)))).collect();
        let found = crate::fast::abreast(threads, |i| {
            let mut t = starts[i].lock().unwrap().take().expect("one each");
            let mut declared: Vec<Entry> = Vec::new();
            loop {
                let from = next.fetch_add(few, Ordering::Relaxed);
                if from >= functions.len() || shared.load(Ordering::Relaxed) {
                    t.outer = None;
                    return (Entry::taken(&mut t.vars, &mut t.fixed), declared, t);
                }
                for (name, body) in &functions[from..functions.len().min(from + few)] {
                    if settled {
                        let before = declared.len();
                        if all_declared(body, &mut declared) {
                            #[cfg(debug_assertions)]
                            t.says_nothing(name, body);
                            continue;
                        }
                        declared.truncate(before);
                    }
                    t.declare_locals(body);
                    t.current = Some((*name).clone());
                    for hints in [false, true] {
                        t.hints = hints;
                        if hints && !t.hintable.get() {
                            break;
                        }
                        for _ in 0..64 {
                            t.changed = false;
                            t.unsure = false;
                            t.asked.borrow_mut().clear();
                            t.hintable.set(false);
                            body.iter().for_each(|stmt| t.stmt(name, stmt));
                            if !t.changed {
                                break;
                            }
                            // (what it says of each variable was found before any other asked)
                            if !t.unsure {
                                #[cfg(debug_assertions)]
                                if t.found_shared == 0 {
                                    t.changed = false;
                                    let hintable = t.hintable.get();
                                    body.iter().for_each(|stmt| t.stmt(name, stmt));
                                    assert!(!t.changed, "internal error: another look at `{name}` finds more");
                                    t.hintable.set(hintable);
                                }
                                break;
                            }
                        }
                    }
                    t.hintable.set(false);
                }
                if t.found_shared > 0 || !t.wanted_maps.borrow().is_empty() {
                    shared.store(true, Ordering::Relaxed);
                }
            }
        });
        let mut kept = !shared.into_inner();
        let mut made = self.defs.optionals.write().unwrap();
        if made.len() > optionals {
            made.truncate(optionals);
            kept = false;
        }
        drop(made);
        drop(starts);
        let mut outer = Arc::try_unwrap(outer).expect("no thread left");
        if kept {
            let mut vars = Vec::with_capacity(2 * found.len());
            for (own, declared, t) in found {
                vars.extend([own, declared]);
                self.hinted.extend(t.hinted);
                self.new_maps.extend(t.new_maps);
                self.new_sets.extend(t.new_sets);
                self.new_generics.extend(t.new_generics);
            }
            // (copies of a function have its variables' names, and find them the same: see `known::copied`)
            kept = outer.add(&vars);
            self.hints = true;
        }
        self.outer = Some(Arc::new(outer));
        kept
    }

    /// Nothing in function `name`, whose variables have their types written as all of the program's have, says more of any: looked at
    /// only where the compiler checks itself.
    #[cfg(debug_assertions)]
    fn says_nothing(&mut self, name: &Name, body: &[IRNode]) {
        self.declare_locals(body);
        self.current = Some(*name);
        for hints in [false, true] {
            (self.hints, self.changed) = (hints, false);
            body.iter().for_each(|stmt| self.stmt(name, stmt));
            assert!(!self.changed, "internal error: a look at `{name}` finds more than is written");
        }
    }

    /// The fields' types, as worked out.
    fn finish_fields(&mut self) {
        let t = self;
        let owners: Vec<(usize, usize, Name)> = t
            .defs
            .structs
            .iter()
            .enumerate()
            .flat_map(|(i, s)| s.fields.iter().enumerate().filter(|(_, f)| f.ty.has_holes()).map(move |(j, f)| (i, j, Name::from(format!("{}.{}", s.name, f.name)))))
            .collect();
        for (i, j, _) in owners {
            let (strukt, field) = (t.defs.structs[i].name.clone(), t.defs.structs[i].fields[j].name.clone());
            let owner = t.defs.field_owner(&strukt, &field).unwrap_or_else(|| strukt.clone());
            if let Some(ty) = t.fields.get(&(owner, field)) {
                let ty = ty.resolved().declared();
                Arc::make_mut(&mut t.defs).structs[i].fields[j].ty = ty;
            }
        }
    }

    /// Field `field` of struct `strukt` (whose type is worked out) can hold a `t`.
    fn set_field(&mut self, strukt: &str, field: &str, t: Ty) {
        let owner = self.defs.field_owner(strukt, field).unwrap_or_else(|| strukt.into());
        let key = (Name::from(owner), Name::from(field));
        let Some(old) = self.fields.get(&key).cloned() else { return };
        let new = old.join(&t);
        if new != old {
            self.fields.insert(key, new);
            self.found(None);
        }
    }

    /// Variable `var` is of type `declared`.
    pub(super) fn declare(&mut self, var: &str, declared: &Type) {
        let ty = Ty::from_declared(declared);
        if ty != Ty::Unknown {
            self.vars.insert(var.into(), ty);
        }
        if !declared.has_holes() {
            self.fixed.insert(var.into());
        }
    }

    /// Whether variable `var` of `current`'s is one of its parameters, which others see too.
    fn is_seen(&self, current: &str, var: &str) -> bool {
        self.apart && self.params.get(current).is_some_and(|p| p.iter().any(|p| p == var))
    }

    fn declare_locals(&mut self, body: &[IRNode]) {
        for stmt in body {
            match stmt {
                IRNode::VarDecl(locals) => {
                    for local in locals {
                        self.declare(&local.name, &local.ty);
                    }
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    self.declare_locals(then_branch);
                    self.declare_locals(else_branch.as_deref().unwrap_or(&[]));
                }
                IRNode::Loop { body, step, .. } => {
                    self.declare_locals(body);
                    self.declare_locals(step);
                }
                _ => {}
            }
        }
    }

    /// The program's structs and traits.
    pub fn defs(&self) -> &Defs {
        &self.defs
    }

    /// The type new type `t` (Go's `type Meters float`) is made from, if it's one.
    pub fn newtype_base(&self, t: &Ty) -> Option<Ty> {
        match t {
            Ty::Struct(name) => self.defs.newtype(name).map(Ty::from_declared),
            _ => None,
        }
    }

    /// The new type arithmetic on `l` and `r` gives, if a side is one (`m + 2.5` is `Meters`).
    fn newtype_side(&self, l: &Ty, r: &Ty) -> Option<Ty> {
        if self.newtype_base(l).is_some() {
            Some(l.clone())
        } else if self.newtype_base(r).is_some() {
            Some(r.clone())
        } else {
            None
        }
    }

    /// Whether a value of type `t` is cleaned up when it goes away: a struct whose class (or one
    /// it's made from) has a destructor, or with such a field; an array of those.
    pub fn needs_drop(&self, t: &Ty) -> bool {
        self.drops(t, &mut Vec::new(), true)
    }

    /// Whether a value of type `t` has a destructor to run (its class's, a field's, a value's of
    /// an array): such a value is moved, not copied, where it goes. (A struct that only holds
    /// strings is cleaned up too, but copied freely: each copy holds the strings once more.)
    pub fn has_destructor(&self, t: &Ty) -> bool {
        self.drops(t, &mut Vec::new(), false)
    }

    fn drops(&self, t: &Ty, seen: &mut Vec<Name>, strings: bool) -> bool {
        match t {
            Ty::Str | Ty::Fn(..) | Ty::Cell(_) => strings,
            Ty::Struct(s) => {
                if seen.contains(s) {
                    return false;
                }
                seen.push(*s);
                // (an enum with data: what any of its values carries)
                if let Some(e) = self.defs.enum_def(s) {
                    return e.variants.iter().any(|v| v.fields.iter().any(|f| self.drops(&Ty::from_declared(&f.ty), seen, strings)));
                }
                self.defs.lineage(s).iter().any(|c| self.defs.methods.has(c, structs::DESTRUCTOR))
                    || self.defs.strukt(s).is_some_and(|d| d.fields.iter().any(|f| self.drops(&Ty::from_declared(&f.ty), seen, strings)))
            }
            Ty::Array(elem, n) => *n > 0 && self.drops(elem, seen, strings),
            _ => false,
        }
    }

    /// The type values of types `a` and `b` both are: for two classes, the nearest one both are
    /// made from (a `Dog` and a `Bird` are both `Animal`s).
    pub fn common(&self, a: &Ty, b: &Ty) -> Ty {
        if let (Ty::Struct(x), Ty::Struct(y)) = (a, b)
            && x != y
            && let Some(shared) = self.defs.lineage(x).into_iter().find(|c| self.defs.lineage(y).contains(c))
        {
            return Ty::Struct(shared.into());
        }
        a.join(b)
    }

    /// What `x.method(...)` calls when `x` has type `receiver`.
    /// The method `x.method(...)` with `args` arguments calls, by its name among `receiver`'s
    /// methods: a map's `get` with one argument (Rust's `m.get(&k)`, Java's and JavaScript's
    /// `m.get(k)`: an optional; Python's `m.get(k, d)` has two) is `get_some` (see `maps.sf`).
    /// The type of the values of map `m` where `receiver.method(...)` is Rust's
    /// `m.entry(k).or_insert(v)` (or `.or_default()`, `.or_insert_with(f)`), which is where
    /// `k`'s value is (see `maps::rust_ways`).
    pub fn entry_value(&self, receiver: &Expr, method: &str) -> Option<Ty> {
        if !matches!(method, "or_insert" | "or_default" | "or_insert_with" | "and_modify") {
            return None;
        }
        // (`m.entry(k).and_modify(f).or_insert(v)`: the entry's)
        let receiver = match super::maps::unmarked(receiver) {
            Expr::Method { receiver: entry, method: modify, args } if modify == "and_modify" && args.len() == 1 => entry,
            _ => receiver,
        };
        let Expr::Method { receiver: map, method: entry, args } = super::maps::unmarked(receiver) else { return None };
        if entry != "entry" || args.len() != 1 {
            return None;
        }
        self.map_types(&self.of(map)).map(|(_, value)| value)
    }

    pub fn method_named(&self, receiver: &Ty, method: &str, args: usize, first: Option<&Expr>) -> String {
        // (a set's: Rust's `.count()` is how many values it has, C++'s `s.count(x)` whether `x` is one)
        if self.set_element(receiver).is_some() && method == "count" && args == 0 {
            return "len".to_string();
        }
        // (and a list's: Rust's `.count()` is how many values it has, Python's `xs.count(x)` how
        // many equal `x`)
        if self.list_element(receiver).is_some() && method == "count" {
            return if args == 0 { "len" } else { "count_of" }.to_string();
        }
        if self.map_types(receiver).is_some() {
            // (Python's `m.get(k, d)` and C++'s `m.erase(k)` keep their names)
            let entry = |e: &Expr| matches!(self.of(e), Ty::Ptr(inner) if matches!(&*inner, Ty::Struct(s) if s.starts_with("MapEntry<")));
            match (method, args) {
                ("get", 1) => return "get_some".to_string(),
                ("find", 1) => return "find_entry".to_string(),
                ("GetValueOrDefault", 1) => return "get_or_zeros".to_string(),
                // (C#'s `d.Remove(k, out var v)`)
                ("Remove", 2) => return "remove_out".to_string(),
                ("erase", 1) if first.is_some_and(entry) => return "erase_at".to_string(),
                _ => {}
            }
        }
        method.to_string()
    }

    pub fn method_target(&self, receiver: &Ty, method: &str) -> MethodTarget<'_> {
        // (a struct with a `deref` method and none of this name: the method of what it gives,
        // as Rust's `Deref` does, `guard.push(x)`; see `operators`)
        if let Some(inner) = self.auto_deref(receiver, method) {
            return self.method_target(&inner, method);
        }
        match self.own_method(receiver, method) {
            // no method of its own: a function that takes it first
            MethodTarget::Missing if self.takes(method).is_some_and(|params| !params.is_empty()) => MethodTarget::Function(method.to_string()),
            target => target,
        }
    }

    /// What `x.method(...)` calls among the methods of `receiver`, the type of `x`.
    fn own_method(&self, receiver: &Ty, method: &str) -> MethodTarget<'_> {
        // an enum's methods (`impl Color { ... }`)
        if let Ty::Enum(name) = receiver
            && let Some(m) = self.defs.method(name, method)
        {
            return MethodTarget::Struct { strukt: name.to_string(), method: m };
        }
        match receiver.record() {
            Some(Ty::Struct(s)) => match self.defs.method(&s, method) {
                Some(m) => MethodTarget::Struct { strukt: s.to_string(), method: m },
                None => match self.defs.inherited(&s, method) {
                    Some((interface, sig)) => MethodTarget::Inherited { strukt: s.to_string(), interface, sig },
                    None => match self.defs.field(&s, method).map(|f| Ty::from_declared(&f.ty)) {
                        Some(Ty::Fn(params, result)) => MethodTarget::Field(params.to_vec(), *result),
                        _ => MethodTarget::Missing,
                    },
                },
            },
            // a view of a class: its methods (run for the class the value really is, see `lower`)
            Some(Ty::View(t)) if self.defs.strukt(&t).is_some() => match self.defs.method(&t, method) {
                Some(m) => MethodTarget::Struct { strukt: t.to_string(), method: m },
                None => MethodTarget::Missing,
            },
            Some(Ty::View(t)) => match self.defs.trait_def(&t).and_then(|i| Some((i, i.methods.iter().find(|m| m.name == method)?))) {
                Some((interface, sig)) => MethodTarget::Dynamic { interface, sig },
                None => MethodTarget::Missing,
            },
            Some(Ty::Array(..)) if method == "len" => MethodTarget::Len,
            // (an array's function: the copy for its values, named where it's called or not)
            Some(Ty::Array(..)) if method.starts_with("array_") && self.params.contains_key(method) => MethodTarget::Array(method.to_string()),
            // (unless the program has a function by that name, which `a.first()` calls then)
            Some(Ty::Array(element, _)) if self.params.contains_key(array_function(&element, method).as_str()) && !self.params.contains_key(method) => {
                MethodTarget::Array(array_function(&element, method))
            }
            _ if super::strings::text_method(receiver, method).is_some() => MethodTarget::Text(super::strings::text_method(receiver, method).unwrap()),
            _ if self.enum_field(receiver, method).is_some() => MethodTarget::Enum(method.to_string()),
            _ if receiver.is_number() && super::runtime::rust_method(method).is_some() => MethodTarget::Float,
            _ => MethodTarget::Missing,
        }
    }

    /// The type of field `field` of what `base` is (or points to), if it has one.
    /// The variable and map struct (`Map<string,int>`) a map written out without a type
    /// (`let mut m = HashMap::default();`, see `new_maps`) turns out to be when method `method` is
    /// called on it with `args`: Rust's `m.insert(k, v)` and `m.entry(k).or_insert(v)` say the
    /// types of its keys and values.
    pub fn new_map(&self, receiver: &Expr, method: &str, args: &[Expr]) -> Option<(Name, Name)> {
        let (v, key, value) = match (super::maps::unmarked(receiver), method, args) {
            // (Rust's `m.insert(k, v)`, Java's `m.put(k, v)`, JavaScript's `m.set(k, v)`)
            (Expr::Variable(v), "insert" | "put" | "set", [key, value]) => (v, self.of(key), self.of(value)),
            // (Python's `d[k].append(x)` of a `defaultdict(list)`, `d[k].add(x)` of one of sets: a
            // list's or a set's values of `x`'s type)
            (Expr::Unary { op: Token::Star, expr: place }, "append" | "push" | "push_back" | "add", [value])
                if matches!(&**place, Expr::Binary { left, op: Token::Plus, right } if matches!(&**left, Expr::Variable(_)) && matches!(&**right, Expr::Bounds { .. })) =>
            {
                let Expr::Binary { left, right, .. } = &**place else { unreachable!() };
                let (Expr::Variable(v), Expr::Bounds { index, .. }) = (&**left, &**right) else { unreachable!() };
                let element = self.of(value);
                let holder = if method == "add" { "Set" } else { "List" };
                let named = format!("{holder}<{}>", generic_arg(&element));
                (v, self.of(index), if element == Ty::Unknown { Ty::Unknown } else { Ty::Cell(kept(Ty::Struct(named.into()))) })
            }
            (Expr::Method { receiver: map, method: entry, args: key }, "or_insert" | "or_insert_with", [value]) if entry == "entry" && key.len() == 1 => {
                let Expr::Variable(v) = super::maps::unmarked(map) else { return None };
                let value = match self.of(value) {
                    // (`or_insert_with(Vec::new)`: what the function gives)
                    Ty::Fn(_, gives) if method == "or_insert_with" => *gives,
                    other => other,
                };
                (v, self.of(&key[0]), value)
            }
            _ => return None,
        };
        // (types not known yet are, the next time round)
        (self.new_maps.contains(v) && self.var(v) == Ty::Unknown && key != Ty::Unknown && value != Ty::Unknown).then(|| (*v, self.map_named(&key, &value).into()))
    }

    /// The struct of a map with keys of type `key` and values of type `value`.
    fn map_named(&self, key: &Ty, value: &Ty) -> String {
        format!("Map<{},{}>", generic_arg(key), generic_arg(value))
    }

    /// Variable `v` made a map of struct `map`, if the program has that struct (the parser's
    /// first reading finds which it needs: see `wanted_maps`).
    fn become_map(&mut self, v: &str, map: String) {
        if self.defs.strukt(&map).is_some() {
            self.set(v, Ty::Cell(kept(Ty::Struct(map.as_str().into()))));
        }
        let mut wanted = self.wanted_maps.borrow_mut();
        if !wanted.contains(&Name::from(&map)) {
            wanted.push(map.into());
        }
    }

    /// What value `k` (0 or 1) of a loop's pair of values is, going through a value of type
    /// `ty`: a map's key or value, or a tuple's (see `tuples::EACH_PART`).
    pub fn each_part(&self, ty: &Ty, k: usize) -> Option<Ty> {
        if let Some((key, value)) = self.map_types(ty) {
            return Some(if k == 0 { key } else { value });
        }
        let element = self.list_element(ty).or_else(|| self.set_element(ty)).or_else(|| ty.array().map(|(e, _)| e))?;
        let Ty::Struct(tuple) = &element else { return None };
        super::tuples::size(tuple)?;
        self.defs.field_type(tuple, &format!("_{k}")).map(|t| Ty::from_declared(&t))
    }

    /// The type of a tuple written out of `values` (see `tuples`): its copy of `TupleN`, if the
    /// program has it (else it's asked for, as a map's copy is: see `wanted_maps`).
    pub fn tuple_of(&self, values: &[Expr]) -> Ty {
        let types: Vec<Ty> = values.iter().map(|v| self.by_value(v)).collect();
        if types.iter().any(|t| matches!(t, Ty::Unknown | Ty::Void)) {
            return Ty::Unknown;
        }
        let name = super::tuples::of(&types);
        if self.defs.strukt(&name).is_some() {
            return Ty::Struct(name.into());
        }
        let mut wanted = self.wanted_maps.borrow_mut();
        if !wanted.contains(&Name::from(&name)) {
            wanted.push(name.into());
        }
        Ty::Unknown
    }

    /// The maps' structs variables given a map written out without a type turned out to be.
    pub fn wanted_maps(&self) -> Vec<Name> {
        self.wanted_maps.borrow().clone()
    }

    /// The list a value of type `receiver` becomes when method `method` is called on it with
    /// `args`: an array (`let xs = [1, 2, 3];`) that something is added to or taken from is a
    /// list of its values' type, as in Python and JavaScript (see `lists.sf`). The name of the
    /// list's struct (`List<int>`), which the program may not have a copy of yet.
    pub fn grows(&self, receiver: &Ty, method: &str, args: &[Expr]) -> Option<Name> {
        // (and what goes through one in parallel, rayon's: a `vec![...]` is a list there)
        const GROWING: [&str; 33] = ["sort_less", "sort_down", "sort_range", "sort_by_key_desc", "dedup", "dedup_by_key", "retain", "truncate", "drain", "drain_range", "drain_from", "heapify", "heappush", "heappop", "heapreplace", "heappushpop", "insort", "insort_left", "push", "append", "add", "push_back", "insert", "pop", "pop_at", "remove", "clear", "extend", "reserve", "sort", "par_iter", "par_iter_mut", "into_par_iter"];
        let Ty::Array(element, n) = receiver else { return None };
        // (a list's function standing for the method: `v.list_par_iter<int>()`)
        let method = method.split('<').next().unwrap_or(method);
        let method = method.strip_prefix("list_").unwrap_or(method);
        if !GROWING.contains(&method) {
            return None;
        }
        // (`[]` says nothing of its values: what's added does)
        let element = match (&**element, n, args.last()) {
            (Ty::Unknown, 0, Some(value)) => self.of(value),
            (element, _, _) => element.clone(),
        };
        ((element != Ty::Unknown).then(|| format!("List<{}>", generic_arg(&element)))).map(Name::from)
    }

    /// The type of the values of a list of type `ty` (see `lists.sf`), if it's one.
    /// The types of a map's keys and of its values (`Map<K, V>`, see `maps.sf`).
    /// The type of map type `ty`'s entries (`MapEntry<str, int>`: its pairs), if it's a map's.
    pub fn map_entry(&self, ty: &Ty) -> Option<Ty> {
        let Ty::Cell(inner) = ty else { return None };
        let Ty::Struct(name) = &**inner else { return None };
        if !name.starts_with("Map<") {
            return None;
        }
        Some(Ty::from_declared(&self.defs.field_type(name, "entries")?).pointee())
    }

    pub fn map_types(&self, ty: &Ty) -> Option<(Ty, Ty)> {
        match ty {
            Ty::Cell(inner) => match &**inner {
                Ty::Struct(name) if name.starts_with("Map<") => {
                    // (its entries' keys and values: see `maps.sf`)
                    let Ty::Struct(entry) = Ty::from_declared(&self.defs.field_type(name, "entries")?).pointee() else { return None };
                    let field = |f: &str| self.defs.field_type(&entry, f).map(|t| Ty::from_declared(&t));
                    Some((field("first")?, field("second")?))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The type of the values of a set of type `ty` (`Set<T>`, see `sets.sf`), if it's one.
    pub fn set_element(&self, ty: &Ty) -> Option<Ty> {
        match ty {
            Ty::Cell(inner) => match &**inner {
                Ty::Struct(name) if name.starts_with("Set<") => Some(Ty::from_declared(&self.defs.field_type(name, "items")?).pointee()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a value of type `ty` is a list, a map, a set or a queue, held by its address: Rust's `&mut Vec<int>` is the
    /// list itself.
    pub fn holds_values(&self, ty: &Ty) -> bool {
        matches!(ty, Ty::Cell(_)) && (self.list_element(ty).is_some() || self.map_types(ty).is_some() || self.set_element(ty).is_some() || self.queue_element(ty).is_some())
    }

    /// The type of the values of a queue or a stack that's gone through and indexed as a list is: a struct of `deque.sf`
    /// (Python's `deque`, Rust's `VecDeque`, ...). Its loops, brackets and conditions are calls of its methods (see `maps`).
    pub fn queue_element(&self, ty: &Ty) -> Option<Ty> {
        let name = match ty {
            Ty::Cell(inner) => match &**inner {
                Ty::Struct(name) => name,
                _ => return None,
            },
            Ty::Struct(name) => name,
            _ => return None,
        };
        let of = name.split_once('<')?.0;
        if !super::algorithms::QUEUES.contains(&of) || self.defs.method(name, "value_at").is_none() {
            return None;
        }
        // (kept in a ring, or in a list)
        if let Some(Type::Struct(ring)) = self.defs.field_type(name, "ring") {
            return Some(Ty::from_declared(&self.defs.field_type(&ring, "items")?).pointee());
        }
        self.list_element(&Ty::from_declared(&self.defs.field_type(name, "xs")?))
    }

    /// The type of a set of values of type `element`, if the program has a copy of `Set` for
    /// them (the parser's first reading finds which it needs: see `wanted_maps`).
    pub fn set_of(&self, element: &Ty) -> Option<Ty> {
        if *element == Ty::Unknown {
            return None;
        }
        let name = format!("Set<{}>", generic_arg(&element));
        if self.defs.strukt(&name).is_some() {
            return Some(Ty::Cell(kept(Ty::Struct(name.into()))));
        }
        let mut wanted = self.wanted_maps.borrow_mut();
        if !wanted.contains(&Name::from(&name)) {
            wanted.push(name.into());
        }
        None
    }

    /// The type of the values `set(xs)` takes from `xs`: a list's, an array's, a set's, a map's
    /// keys, a text's characters.
    pub fn values_of(&self, xs: &Ty) -> Option<Ty> {
        if let Some(e) = self.list_element(xs).or_else(|| self.set_element(xs)) {
            return Some(e);
        }
        if let Some((key, _)) = self.map_types(xs) {
            return Some(key);
        }
        match xs {
            Ty::Array(element, _) => Some((**element).clone()),
            // (`set("hello")`: its characters, a text each, as Python's)
            Ty::Str => Some(Ty::Str),
            _ => None,
        }
    }

    /// The variable and set struct (`Set<int>`) an empty set without a type (`s = set()`, see
    /// `new_sets`) turns out to be when method `method` is called on it with `args`: `s.add(x)`
    /// says the type of its values.
    pub fn new_set(&self, receiver: &Expr, method: &str, args: &[Expr]) -> Option<(Name, Ty)> {
        let Expr::Variable(v) = super::maps::unmarked(receiver) else { return None };
        if !matches!(method, "add" | "insert" | "Add") || args.len() != 1 || !self.new_sets.contains(v) || self.var(v) != Ty::Unknown {
            return None;
        }
        Some((v.clone(), self.set_of(&self.of(&args[0]))?))
    }

    /// The variable that a generic struct's value made without its types was given to (see `new_generics`), and the
    /// struct it turns out to be (`BinaryHeap<int>`) when method `method` is called on it with `args`: `h.push(x)` says
    /// the type of what it holds, as `push`'s parameters do.
    fn new_generic(&self, receiver: &Expr, method: &str, args: &[Expr]) -> Option<(Name, Name)> {
        let Expr::Variable(v) = super::maps::unmarked(receiver) else { return None };
        let template = self.new_generics.get(v).filter(|_| self.var(v) == Ty::Unknown)?;
        Some((v.clone(), self.generic_of(template, method, args)?))
    }

    /// Java's `queue.poll()` and `queue.peek()` (see `heap.sf`) where a value of type `wanted` goes, not one that may be
    /// nothing: the method that gives it, and stops the program if there's none (Java's throws).
    pub fn unboxed(&self, value: &Expr, wanted: &Ty) -> Option<&'static str> {
        let Expr::Method { receiver, method, args } = super::maps::unmarked(value) else { return None };
        let sure = match method.as_str() {
            "poll" | "pollFirst" => "remove",
            "pollLast" => "removeLast",
            "peek" | "peekFirst" => "element",
            "peekLast" => "getLast",
            _ => return None,
        };
        let Some(Ty::Struct(queue)) = self.of(receiver).record() else { return None };
        (args.is_empty()
            && (queue.starts_with("PriorityQueue<") || queue.starts_with("ArrayDeque<"))
            && self.defs.method(&queue, sure).is_some()
            && self.optional_inner(&self.of(value)).is_some_and(|holds| holds == *wanted))
        .then_some(sure)
    }

    /// The copy of generic struct `template` whose `method` takes `args`, if they say each of its types.
    fn generic_of(&self, template: &str, method: &str, args: &[Expr]) -> Option<Name> {
        let (n, says) = self.defs.says.get(template)?;
        let (_, parts) = says.iter().find(|(name, parts)| name == method && parts.len() == args.len())?;
        let mut types = vec![Ty::Unknown; *n];
        for (part, arg) in parts.iter().zip(args) {
            let Some((which, list)) = part else { continue };
            let ty = self.by_value(arg);
            types[*which] = if *list { self.list_element(&ty).or_else(|| ty.array().map(|(e, _)| e)).unwrap_or(Ty::Unknown) } else { ty };
        }
        if types.iter().any(|t| matches!(t, Ty::Unknown | Ty::Void)) {
            return None;
        }
        Some(format!("{template}<{}>", types.iter().map(generic_arg).collect::<Vec<_>>().join(",")).into())
    }

    /// The type of `struct_name`, if the program has it (else it's asked for: see `wanted_maps`).
    fn generic_made(&self, struct_name: String) -> Ty {
        if self.defs.strukt(&struct_name).is_some() {
            return if super::algorithms::counted_queue(&struct_name) { Ty::Cell(kept(Ty::Struct(struct_name.into()))) } else { Ty::Struct(struct_name.into()) };
        }
        let mut wanted = self.wanted_maps.borrow_mut();
        if !wanted.contains(&Name::from(&struct_name)) {
            wanted.push(struct_name.into());
        }
        Ty::Unknown
    }

    /// Whether brackets with `parts` (see `matrices::INDEX`) of a value of type `ty` are a slice of a string's
    /// or a list's: another of the same type.
    pub fn sliced(&self, ty: &Ty, parts: &[Expr]) -> bool {
        matches!(parts, [part] if super::matrices::is_slice(part)) && (*ty == Ty::Str || self.list_element(ty).is_some())
    }

    pub fn list_element(&self, ty: &Ty) -> Option<Ty> {
        match ty {
            Ty::Cell(inner) => match &**inner {
                Ty::Struct(name) if name.starts_with("List<") => Some(Ty::from_declared(&self.defs.field_type(name, "items")?).pointee()),
                _ => None,
            },
            _ => None,
        }
    }

    /// What the functions of `threads.sf` that stand for the methods of a value of type `ty` start
/// with (`it.map(f)` is `par_map(it, f)` for a parallel iterator), if it's one of those.
pub fn library_prefix(ty: &Ty) -> Option<&'static str> {
    match ty {
        Ty::Struct(name) if name.starts_with("ParIter<") => Some("par_"),
        Ty::Struct(name) if name.starts_with("ParIterMut<") => Some("par_mut_"),
        Ty::Struct(name) if name == "ParRange" => Some("par_range_"),
        Ty::Struct(name) if name == "Pool" => Some("pool_"),
        // (a vector's functions: `v.sum()` is `vector_sum(v)`, see `matrix.sf`)
        Ty::Struct(name) if name.starts_with("Vector<") || name.starts_with("MatrixVector<") => Some("vector_"),
        _ => None,
    }
}

/// The type of the values channel type `ty` carries (see `threads.sf`), if it's one (or a
    /// pointer to one).
    pub fn channel_element(&self, ty: &Ty) -> Option<Ty> {
        match ty {
            Ty::Cell(inner) => match &**inner {
                Ty::Struct(name) if name.starts_with("Channel<") => Some(Ty::from_declared(&self.defs.field_type(name, "items")?).pointee()),
                _ => None,
            },
            Ty::Ptr(inner) => self.channel_element(inner),
            _ => None,
        }
    }

    /// A method's name without `()`, where a field would be (`counter.add`): the method as a
    /// value that keeps the struct it was taken from: a function of what the method takes after
    /// `self`.
    pub fn bound_method(&self, strukt: &str, method: &str) -> Option<Ty> {
        let m = self.defs.method(strukt, method).filter(|m| m.receiver)?;
        let params = self.param_types(&m.function).unwrap_or_default();
        Some(Ty::Fn(kept_list(params.get(1..).unwrap_or_default().to_vec()), kept(self.returns(&m.function))))
    }

    /// What a map's or its entry's `field` is, where it's a property: a map's `m.size`
    /// (JavaScript), `d.Count`, `d.Keys` and `d.Values` (C#), its method's (true) of that name; an
    /// entry's `kv.Key` and `kv.Value` (C#), its field's (see `maps.sf`).
    pub fn map_property(&self, ty: &Ty, field: &str) -> Option<(&'static str, bool)> {
        if !PROPERTIES.contains(&field) {
            return None;
        }
        // (and a matrix's and a vector's: numpy's `m.shape`, `m.ndim`, `m.size`, `m.dtype`, see
        // `matrices`)
        if super::matrices::kind(ty).is_some() {
            return match field {
                "shape" => Some(("shape", true)),
                "ndim" => Some(("ndim", true)),
                "size" => Some(("size", true)),
                "dtype" => Some(("dtype", true)),
                _ => None,
            };
        }
        if self.map_types(ty).is_some() {
            return match field {
                "size" | "Count" => Some(("size", true)),
                "Keys" => Some(("keys", true)),
                "Values" => Some(("values", true)),
                _ => None,
            };
        }
        // a set's (JavaScript's `s.size`, C#'s `s.Count`: see `sets.sf`)
        if self.set_element(ty).is_some() {
            return matches!(field, "size" | "Count").then_some(("len", true));
        }
        // (C#'s `queue.Count`)
        if self.queue_element(ty).is_some() {
            return (field == "Count").then_some(("len", true));
        }
        if matches!(ty.record(), Some(Ty::Struct(s)) if s.starts_with("PriorityQueue2<")) {
            return (field == "Count").then_some(("Count", true));
        }
        // a list's (JavaScript's and Java's `xs.length`, C#'s `xs.Count` and `args.Length`)
        if self.list_element(ty).is_some() {
            return matches!(field, "length" | "Length" | "Count").then_some(("len", true));
        }
        if matches!(ty.record(), Some(Ty::Struct(s)) if s.starts_with("MapEntry<")) {
            return match field {
                "Key" => Some(("first", false)),
                "Value" => Some(("second", false)),
                _ => None,
            };
        }
        None
    }

    pub fn field_type(&self, base: &Expr, field: &str) -> Option<Ty> {
        let of = self.of(base);
        // (a struct's own field, as nearly all are: none of what's looked for below)
        if let Some(Ty::Struct(name)) = of.record()
            && self.fields.is_empty()
            && !PROPERTIES.contains(&field)
            && let Some(ty) = self.defs.field_type(&name, field)
        {
            return Some(Ty::from_declared(&ty));
        }
        if let Some(ty) = self.enum_field(&of, field) {
            return Some(ty);
        }
        // a tuple's value, by any language's name for it (`t.0`, `t.Item1`, `p.first`)
        if let Some(Ty::Struct(tuple)) = of.record()
            && let Some(n) = super::tuples::numbered(&tuple)
            && let Some(canonical) = super::tuples::field(field, n)
        {
            return self.defs.field_type(&tuple, &canonical).map(|t| Ty::from_declared(&t));
        }
        if let Some((name, call)) = self.map_property(&of, field) {
            return Some(if call {
                self.of(&Expr::Method { receiver: Part::new(base.clone()), method: name.into(), args: Vec::new().into() })
            } else {
                self.of(&Expr::Field { base: Part::new(base.clone()), field: name.into() })
            });
        }
        // what an optional holds, and whether it holds something: of any value (one that isn't
        // an optional, or is a pointer, holds itself)
        if field == structs::VALUE {
            return Some(self.optional_inner(&of).unwrap_or(of));
        }
        if structs::variant_tested(field).is_some() {
            return Some(Ty::Bool);
        }
        // what a pattern reads of an enum's value: whether it's a variant, and a variant's data
        if let Some(Ty::Struct(name)) = of.record()
            && self.defs.enum_def(&name).is_some()
        {
            if structs::variant_tested(field).is_some() {
                return Some(Ty::Bool);
            }
            let (variant, part) = structs::variant_field_parts(field)?;
            return self.defs.variant_field_type(&name, variant, part).map(|t| Ty::from_declared(&t));
        }
        // a string's `s.length` (JavaScript), and `s.bytes`: its bytes, for C
        if of == Ty::Str {
            return match field {
                "length" => Some(Ty::Int),
                "bytes" => Some(Ty::ptr_to(Ty::U8)),
                _ => None,
            };
        }
        match of.record()? {
            // JavaScript's `a.length`
            Ty::Array(..) if field == "length" => Some(Ty::Int),
            Ty::Struct(name) => match self.fields.get(&(self.defs.field_owner(&name, field).unwrap_or(name.as_str().into()), field.into())) {
                Some(ty) => Some(ty.clone()),
                None => self.defs.field_type(&name, field).map(|t| Ty::from_declared(&t)).or_else(|| self.bound_method(&name, field)),
            },
            Ty::View(name) => self.defs.field_type(&name, field).map(|t| Ty::from_declared(&t)),
            _ => None,
        }
    }

    /// What an enum's value (of type `ty`) knows of itself by name `field`: its `name` (a string),
    /// its `value` (its number, or its text in an enum of strings), its `ordinal` (where it is
    /// among the enum's values, from 0). Also as methods (`c.name()`), and as `to_string()`.
    pub fn enum_field(&self, ty: &Ty, field: &str) -> Option<Ty> {
        let Ty::Enum(name) = ty else { return None };
        let strings = self.defs.enum_def(name).is_some_and(|e| e.of_strings());
        match field {
            "name" | "to_string" | "toString" => Some(Ty::Str),
            "value" if strings => Some(Ty::Str),
            "value" | "ordinal" => Some(Ty::Int),
            _ => None,
        }
    }

    /// The optional type of `inner`: the pointer itself for a pointer (null is its nothing), else
    /// the enum of `None` and `Some(inner)`.
    pub fn optional_of(&self, inner: &Ty) -> Ty {
        match inner {
            Ty::Ptr(_) => inner.clone(),
            other => Ty::Struct(self.defs.optional(&other.resolved().declared()).into()),
        }
    }

    /// A value of type `ty`, or nothing: `ty` itself if it's an optional already, else the
    /// optional of it.
    fn maybe(&self, ty: &Ty) -> Ty {
        if self.optional_inner(ty).is_some() { ty.clone() } else { self.optional_of(ty) }
    }

    /// What optional type `ty` holds, if it's one (see `Defs::optional`).
    pub fn optional_inner(&self, ty: &Ty) -> Option<Ty> {
        match ty {
            Ty::Struct(name) => self.defs.optional_inner(name).map(|t| Ty::from_declared(&t)),
            _ => None,
        }
    }

    /// The type of a value of enum `name`: a struct if its values carry data.
    pub fn enum_type(&self, name: &str) -> Ty {
        match self.defs.enum_def(name) {
            Some(e) if e.has_data() => Ty::Struct(name.into()),
            _ => Ty::Enum(name.into()),
        }
    }

    /// The type of text written in the code: a string in the program as written, C's text (the
    /// address of its bytes) once it's lowered.
    fn text(&self) -> Ty {
        if self.written { Ty::Str } else { Ty::ptr_to(Ty::U8) }
    }

    /// The IR names of a Surf function's parameters, in order.
    /// The fields made by assigning to them, by struct, with their types.
    pub fn made_fields(&self) -> impl Iterator<Item = (&(Name, Name), &Ty)> {
        self.fields.iter()
    }

    pub fn params_of(&self, func: &str) -> &[Name] {
        self.takes(func).unwrap_or_default()
    }

    /// The same (`None` for a C function).
    fn takes(&self, func: &str) -> Option<&[Name]> {
        self.params.get(func).map(Vec::as_slice).or_else(|| self.head(func).map(|head| head.params))
    }

    /// What function `func` takes and gives, if it's one of the runtime's that aren't among the program's yet.
    fn head(&self, func: &str) -> Option<Head> {
        let math = self.defs.runtime?;
        if !super::runtime::is_runtime(func) {
            return None;
        }
        HEADS.with_borrow_mut(|heads| {
            if let Some(head) = heads.functions.get(func) {
                return *head;
            }
            let head = super::runtime::fact(func).map(|fact| fact.head(func));
            let head = head.and_then(|head| if let IRNode::Function { params, return_type, .. } = head { Some((params, return_type)) } else { None });
            let head = head.map(|(params, returns)| {
                let names: Vec<Name> = params.iter().map(|(p, ty)| {
                    let name: Name = [func, "_", p, VAR_NAME_EXTENSION].concat().into();
                    heads.vars.insert(name, Ty::from_declared(ty));
                    name
                }).collect();
                Head { params: names.leak(), returns: Ty::from_declared(&returns) }
            });
            heads.functions.insert(func.into(), head);
            head
        }).filter(|_| math || !super::runtime::math(func))
    }

    /// The type of `var`, if it's a parameter of such a function: one `takes` gave.
    fn head_var(&self, var: &str) -> Option<Ty> {
        self.defs.runtime?;
        if super::runtime::is_runtime(var) { HEADS.with_borrow(|heads| heads.vars.get(var).copied()) } else { None }
    }

    /// The types of a Surf function's parameters, in order (`None` for a C function).
    pub fn param_types(&self, func: &str) -> Option<Vec<Ty>> {
        self.takes(func).map(|params| params.iter().map(|p| self.var(p).resolved()).collect())
    }

    /// Type of a variable (IR name).
    pub fn var<N: Named + ?Sized>(&self, name: &N) -> Ty {
        let ty = self.var_now(name);
        if ty == Ty::Unknown && self.current.is_some() {
            self.asked.borrow_mut().insert(hash(name.text()));
        }
        ty
    }

    /// `var`, for what gives `name` its type.
    fn var_now<N: Named + ?Sized>(&self, name: &N) -> Ty {
        let found = name.found_in(&self.vars).copied().or_else(|| self.outer.as_ref()?.ty(name));
        found.or_else(|| name.found_in(&self.made.borrow()).cloned()).or_else(|| self.head_var(name.text())).unwrap_or(Ty::Unknown)
    }

    /// A variable of type `ty` that a code generator makes for code it writes itself (the sums of
    /// rounds done at once, say): its name is one the program can't have.
    pub fn made_var(&self, name: &str, ty: Ty) {
        self.made.borrow_mut().insert(name.into(), ty);
    }

    /// What `x.method(...)` is called on, for an `x` of type `ty`, if not `x` itself: what a
    /// struct's `deref` method gives the address of, when the struct has no `method` of its own.
    pub fn auto_deref(&self, ty: &Ty, method: &str) -> Option<Ty> {
        let Ty::Struct(s) = ty else { return None };
        if method == "deref" || self.defs.method(s, "deref").is_none() || self.defs.method(s, method).is_some() || self.defs.field(s, method).is_some() {
            return None;
        }
        Some(self.deref_of(ty))
    }

    /// What `*x` is for an `x` of type `ty`: what a pointer points to, or what a struct's
    /// `deref` method gives the address of (Rust's `Deref`: a `MutexGuard`).
    /// Whether `e`, which a `*` is put before, is a lambda's own value that isn't a pointer:
    /// Rust's closures are lent each value (`|x| *x > 1`, `|(k, v)| **v > 1`), which here is the
    /// value itself.
    pub fn lent_value(&self, e: &Expr) -> bool {
        match e {
            Expr::Variable(v) => {
                // (not a struct whose `deref` gives what it holds: a lock's guard, `*num += 1`)
                let ty = self.var(v);
                // (Rust's `*xs` of an `xs: &mut Vec<int>`, which is the list)
                if self.holds_values(&ty) && !super::runtime::is_runtime(v) {
                    return true;
                }
                (v.starts_with("__sf_lambda") || self.defs.lent.contains(v)) && !matches!(ty, Ty::Ptr(_) | Ty::Unknown) && !matches!(&ty, Ty::Struct(s) if self.defs.method(s, "deref").is_some())
            }
            Expr::Unary { op: Token::Star, expr } => self.lent_value(expr),
            _ => false,
        }
    }

    /// The type of a matrix's or a vector's values.
    pub fn matrix_element(&self, ty: &Ty) -> Ty {
        let Ty::Struct(name) = ty else { return Ty::Unknown };
        self.defs.field_type(name, "data").and_then(|data| self.list_element(&Ty::from_declared(&data))).unwrap_or(Ty::Unknown)
    }

    /// What `*(x + i)` is, `x` a matrix (its row `i`, a vector) or a vector (its value `i`).
    fn matrix_subscript(&self, e: &Expr) -> Option<Ty> {
        let Expr::Binary { left, op: Token::Plus, .. } = e else { return None };
        let ty = self.of(left);
        match super::matrices::kind(&ty)? {
            (super::matrices::Kind::Matrix, element) => Some(Ty::Struct(format!("Vector<{element}>").into())),
            (super::matrices::Kind::Vector, _) => Some(self.matrix_element(&ty)),
        }
    }

    pub fn deref_of(&self, ty: &Ty) -> Ty {
        if let Ty::Struct(s) = ty
            && let Some(m) = self.defs.method(s, "deref")
        {
            return self.returns(&m.function).pointee();
        }
        ty.pointee()
    }

    /// Type of a function's result (`Ty::Int` for C functions other than `malloc` and those
    /// that give a double, see [`c_double_function`]).
    pub fn returns(&self, func: &str) -> Ty {
        if let Some(head) = self.head(func) {
            return head.returns;
        }
        if let Some(t) = self.returns.get(func) {
            return t.clone();
        }
        if let Some(said) = super::clib::declared(func, Ty::from_declared) {
            return said;
        }
        match func {
            _ if matches!(func, "__sf_block" | "__sf_str_new") || super::clib::gives_pointer(func) => Ty::ptr_to(Ty::Unknown),
            _ if super::clib::gives_text(func) => Ty::ptr_to(Ty::U8),
            // (a thread's handle, and which thread this is: as big as an address, see `threads.sf`)
            _ if matches!(func, "GetCommandLineW" | "CreateThread" | "pthread_self" | "__sf_atomic_load_ptr" | "__sf_atomic_cas_ptr") => Ty::ptr_to(Ty::U8),
            // a string made of pieces (`f"..."`, `format!`), and a line the user types
            // (and a value of any type shown, in the library's messages: see `Lowering::call`)
            _ if func == super::strings::FORMAT || func == "__sf_shown" || super::strings::reads_a_line(func) => Ty::Str,
            _ if func == "parseFloat" => Ty::Float,
            // Python's round() gives an int
            _ if func == "round" => Ty::Int,
            _ if c_double_function(func).is_some() => Ty::Float,
            _ => Ty::Int,
        }
    }

    /// Type of an expression.
    pub fn of(&self, e: &Expr) -> Ty {
        if self.in_row.get()
            && let Some(t) = self.row.borrow().get(&(e as *const Expr as usize))
        {
            return *t;
        }
        if !self.vectors {
            return self.of_value(e);
        }
        // (few at a time: those of what this is in)
        if let Some((_, t)) = self.known.borrow().iter().rev().find(|(at, _)| *at == e as *const Expr as usize) {
            return *t;
        }
        self.vector_type(e)
    }

    /// If `e` is a long row of operators (`a + b + c + ...`, each with all those before it on its left), what each of them gives is
    /// worked out once, the first one first, and kept until `forget_row`: asked for anew at each of them, a sum of two thousand
    /// numbers would be gone through two thousand times. Whether it's for the caller to forget it. (Nothing of `e` may change while
    /// it's kept, nor what its variables are: what's known goes by where each part is.)
    pub fn keep_row(&self, e: &Expr) -> bool {
        const LONG: usize = 24;
        let place = |e: &Expr| e as *const Expr as usize;
        let inside = self.in_row.get();
        if inside && self.row.borrow().contains_key(&place(e)) {
            return false;
        }
        let mut row = Vec::new();
        let mut at = e;
        loop {
            at = match at {
                Expr::At { expr, .. } => expr,
                Expr::Binary { left, .. } => {
                    row.push(at);
                    left
                }
                _ => break,
            };
        }
        if row.len() < LONG {
            return false;
        }
        self.in_row.set(true);
        for part in row.into_iter().rev() {
            let t = self.of(part);
            self.row.borrow_mut().insert(place(part), t);
        }
        !inside
    }

    /// See `keep_row`.
    pub fn forget_row(&self) {
        self.in_row.set(false);
        self.row.borrow_mut().clear();
    }

    /// What `e` is, looked at as a vector first (see `vectors`): an operator with a vector on
    /// either side gives one (a comparison a mask), and so do a vector's methods and what makes
    /// one. Each part is worked out once: what's known of them is kept while the rest is.
    fn vector_type(&self, e: &Expr) -> Ty {
        let vector = |t: &Ty| matches!(t, Ty::Vector(..));
        let with = |parts: &[(&Expr, Ty)]| {
            let before = self.known.borrow().len();
            self.known.borrow_mut().extend(parts.iter().map(|(part, t)| (*part as *const Expr as usize, *t)));
            let t = self.of_value(e);
            self.known.borrow_mut().truncate(before);
            t
        };
        match e {
            Expr::Binary { left, op, right } if !matches!(op, Token::AndAnd | Token::OrOr) => {
                let (l, r) = (self.by_value(left), self.by_value(right));
                if l.is_number() && r.is_number() {
                    return with(&[(&**left, l), (&**right, r)]);
                }
                match (&l, &**right) {
                    // a lane: `v[i]` is written `*(v + i)`
                    (Ty::Vector(lane, _), Expr::Bounds { .. }) if *op == Token::Plus => Ty::ptr_to((**lane).clone()),
                    // a map's value, `m[k]`, written `*(m + k)` (or its key number `i`), whatever
                    // its keys are: a struct key's operators have nothing to do with it (and a
                    // queue's value number `i`)
                    _ if *op == Token::Plus && (self.map_types(&l).is_some() || self.queue_element(&l).is_some()) => with(&[(&**left, l.clone()), (&**right, r.clone())]),
                    // (and a tuple's value, `t[k]`)
                    (_, Expr::Bounds { .. }) if *op == Token::Plus && super::tuples::size_of(&l).is_some() => with(&[(&**left, l.clone()), (&**right, r.clone())]),
                    _ if vector(&l) || vector(&r) => {
                        let v = if vector(&l) { l } else { r };
                        if super::vectors::comparison(op) { super::vectors::mask_of(&v) } else { v }
                    }
                    // a struct's operator: what its method gives (`!=` without one is `!(==)`)
                    _ if self.operator_method(&l, &r, op).is_some() => {
                        let (_, function) = self.operator_method(&l, &r, op).unwrap();
                        self.returns(&function)
                    }
                    // a free function of the operator (`__add__<int,float>`): what it gives
                    _ if self.free_operator(&l, &r, op).is_some() => {
                        let free = self.free_operator(&l, &r, op).unwrap();
                        self.returns(&free.function)
                    }
                    // a struct's operator it has no method for (an error): taken as giving that
                    // struct, so what follows is checked without more errors
                    _ if (matches!(l, Ty::Struct(_)) || matches!(r, Ty::Struct(_)))
                        && !matches!(op, Token::EqualEqual | Token::BangEqual | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual) =>
                    {
                        let s = if matches!(l, Ty::Struct(_)) { l } else { r };
                        // (not a generic struct's copy: its operators may be functions whose copies
                        // aren't written yet, see `free_operator`)
                        if matches!(&s, Ty::Struct(n) if n.contains('<')) { Ty::Unknown } else { s }
                    }
                    _ => with(&[(&**left, l), (&**right, r)]),
                }
            }
            Expr::Unary { op: Token::Minus | Token::Tilde, expr } => {
                let t = self.of(expr);
                if let Ty::Struct(s) = &t
                    && let Some(m) = super::operators::method(&self.defs, s, &Token::Minus, true)
                    && let Some(method) = self.defs.methods.get(s, &m)
                {
                    return self.returns(&method.function);
                }
                if let Some(f) = self.free_negation(&t) {
                    return self.returns(&f);
                }
                if matches!(&t, Ty::Struct(n) if n.contains('<')) {
                    return Ty::Unknown; // (see the binary operators above)
                }
                if matches!(t, Ty::Struct(_)) {
                    return t; // (an error, as for a binary operator above)
                }
                if vector(&t) { t } else { with(&[(&**expr, t)]) }
            }
            Expr::Call { name, .. } if super::vectors::made(name).is_some() => Ty::from_declared(&super::vectors::made(name).unwrap()),
            // `abs(z)`: what the struct's method for it gives (see `operators::function_method`)
            Expr::Call { name, args }
                if args.len() == 1 && matches!(self.of(&args[0]), Ty::Struct(s) if super::operators::function_method(&self.defs, &s, name).is_some()) =>
            {
                let Ty::Struct(s) = self.of(&args[0]) else { unreachable!() };
                let m = super::operators::function_method(&self.defs, &s, name).unwrap_or_default();
                match self.defs.methods.get(&s, &m) {
                    Some(method) => self.returns(&method.function.clone()),
                    None => Ty::Unknown,
                }
            }
            // a number's function (`abs`, `max`, `sqrt`, ...) of a vector: lane by lane
            Expr::Call { name, args } if super::vectors::lanewise_function(name) && args.first().is_some_and(|a| vector(&self.of(a))) => self.of(&args[0]),
            Expr::Method { receiver, method, args } => {
                let t = self.of(receiver);
                if vector(&t) {
                    return super::vectors::method_type(&t, method, args, &|e| self.of(e)).unwrap_or(Ty::Unknown);
                }
                // `a.simd(i)`: 16 bytes of an array's lanes from `a[i]` on
                if method == "simd"
                    && args.len() == 1
                    && let Some(v) = super::vectors::simd_of(&t)
                {
                    return v;
                }
                with(&[(&**receiver, t)])
            }
            _ => self.of_value(e),
        }
    }

    /// The function of the method that operator `op` calls with sides of types `l` and `r`
    /// (see `operators`), and its name: the left side's, or the right side's reflected one
    /// (`__radd__`), or `==`'s for a `!=`.
    /// The type of `e` as a value: a reference to a struct that makes numbers its own written
    /// `&x` (Rust's `&a + &b`, `a.modpow(&e, &m)`) is the number itself (see `operators::coerce`).
    pub fn by_value(&self, e: &Expr) -> Ty {
        let t = self.of(e);
        // (and a set's: Rust's `&a | &b` is of the sets, see `maps`; a list's, a map's or a queue's, `f(&mut xs)`)
        if let (Expr::Unary { op: Token::Ampersand, .. }, Ty::Ptr(inner)) = (e, &t)
            && self.holds_values(inner)
        {
            return (**inner).clone();
        }
        if let (Expr::Unary { op: Token::Ampersand, .. }, Ty::Ptr(inner)) = (e, &t)
            && let Ty::Struct(s) = &**inner
            && super::operators::coerce(&self.defs, s).is_some()
        {
            return (**inner).clone();
        }
        t
    }

    /// Whether `e` lends a text where one is wanted: Rust's `f(&name)`, the text itself.
    pub fn text_lent(&self, e: &Expr, expected: &Ty) -> bool {
        *expected == Ty::Str && matches!(super::maps::unmarked(e), Expr::Unary { op: Token::Ampersand, expr } if self.of(expr) == Ty::Str)
    }

    pub fn operator_method(&self, l: &Ty, r: &Ty, op: &Token) -> Option<(Name, Name)> {
        let found = |s: &str, m: Name| self.defs.methods.get(s, &m).map(|method| (m, method.function));
        // a narrower struct on the left of a wider one: the wider one's (`n + d`, a big integer
        // and a decimal: see `operators::widen`)
        if let (Ty::Struct(a), Ty::Struct(b)) = (l, r)
            && super::operators::widen(&self.defs, a, b).is_some()
        {
            let m = super::operators::method(&self.defs, b, op, false).or_else(|| {
                (*op == Token::BangEqual).then(|| super::operators::method(&self.defs, b, &Token::EqualEqual, false)).flatten()
            })?;
            return found(b, m.into());
        }
        if let Ty::Struct(s) = l {
            if let Some(m) = super::operators::method(&self.defs, s, op, false) {
                return found(s, m.into());
            }
            if *op == Token::BangEqual
                && let Some(m) = super::operators::method(&self.defs, s, &Token::EqualEqual, false)
            {
                return found(s, m.into());
            }
        }
        if let Ty::Struct(s) = r
            && !matches!(l, Ty::Struct(x) if x == s)
            && let Some(m) = super::operators::reflected(&self.defs, s, op)
        {
            return found(s, m.into());
        }
        // a number on the left of a struct that makes numbers its own (`2 * z`: see `coerce`)
        if let Ty::Struct(s) = r
            && l.is_number()
            && super::operators::coerce(&self.defs, s).is_some()
        {
            let m = super::operators::method(&self.defs, s, op, false).or_else(|| {
                (*op == Token::BangEqual).then(|| super::operators::method(&self.defs, s, &Token::EqualEqual, false)).flatten()
            })?;
            return found(s, m.into());
        }
        None
    }

    /// The free function operator `op` calls with sides of types `l` and `r`, when neither side's
    /// struct has a method for it: one named for the operator's Python method, written outside
    /// any struct (C++'s `operator+(a, b)`; a generic one's copy, `__add__<int,float>`), that
    /// takes the two. A number on one side is first made the struct of the other made for that
    /// number's type (`m * 2.5`, `m` a `Matrix<int>`: `Matrix<float>::__coerce__(2.5)`): then
    /// that struct is its type here, and the function that makes it is given.
    pub fn free_operator(&self, l: &Ty, r: &Ty, op: &Token) -> Option<FreeOperator> {
        let python = super::operators::python_name(op)?;
        // (or one of its alternates' copies, `__add___vector<int,int>`: see `Generics::alternates`)
        let named = |f: &str| f == python || f.strip_prefix(python).is_some_and(|rest| rest.starts_with('<') || (rest.starts_with('_') && rest.contains('<')));
        // a number, made the struct made like `other` for its type (`Matrix<int>` -> `Matrix<float>`)
        let coerced = |number: &Ty, other: &Ty| -> Option<(Ty, Name)> {
            let Ty::Struct(s) = other else { return None };
            let base = &s[..s.find('<')?];
            let number_name = match number {
                Ty::Struct(n) if n == "complex" => n.to_string(),
                t if t.is_number() || *t == Ty::Bool => t.name(),
                _ => return None,
            };
            let made = format!("{base}<{number_name}>");
            let function = super::operators::coerce(&self.defs, &made)?;
            Some((Ty::Struct(made.into()), function))
        };
        let scalar = |t: &Ty| t.is_number() || *t == Ty::Bool || matches!(t, Ty::Struct(n) if n == "complex");
        let generic = |t: &Ty| matches!(t, Ty::Struct(s) if s.contains('<'));
        // a number on one side, with an alternate for it (`__mul___matrix_scalar`): that, the number
        // as it is, not made a struct
        let for_numbers = |f: &str| f.contains("_scalar");
        if scalar(l) != scalar(r) && (generic(l) || generic(r)) {
            let mut names: Vec<&Name> = self.params.keys().filter(|f| named(f) && for_numbers(f)).collect();
            names.sort();
            if let Some(function) = names.into_iter().find(|f| self.param_types(f).is_some_and(|p| p.len() == 2 && p[0] == *l && p[1] == *r)) {
                return Some(FreeOperator { function: function.clone(), left: l.clone(), right: r.clone(), coerce_left: None, coerce_right: None });
            }
        }
        let (mut l2, mut r2, mut coerce_left, mut coerce_right) = (l.clone(), r.clone(), None, None);
        if scalar(l) && generic(r) {
            let (t, f) = coerced(l, r)?;
            (l2, coerce_left) = (t, Some(f));
        } else if scalar(r) && generic(l) {
            let (t, f) = coerced(r, l)?;
            (r2, coerce_right) = (t, Some(f));
        }
        if !matches!(l2, Ty::Struct(_)) && !matches!(r2, Ty::Struct(_)) {
            return None;
        }
        let mut names: Vec<&Name> = self.params.keys().filter(|f| named(f) && !for_numbers(f)).collect();
        names.sort();
        let function = names.into_iter().find(|f| self.param_types(f).is_some_and(|p| p.len() == 2 && p[0] == l2 && p[1] == r2))?.clone();
        Some(FreeOperator { function, left: l2, right: r2, coerce_left, coerce_right })
    }

    /// The free function `-` alone calls on a struct of type `t` without a method for it: one
    /// named `__neg__` (or a generic one's copy, `__neg__<int>`) that takes it.
    pub fn free_negation(&self, t: &Ty) -> Option<Name> {
        if !matches!(t, Ty::Struct(_)) {
            return None;
        }
        let mut names: Vec<&Name> = self.params.keys().filter(|f| *f == "__neg__" || f.starts_with("__neg__<") || (f.starts_with("__neg___") && f.contains('<'))).collect();
        names.sort();
        names.into_iter().find(|f| self.param_types(f).is_some_and(|p| p.len() == 1 && p[0] == *t)).cloned()
    }

    /// What `e` is (see `of`), vectors aside.
    fn of_value(&self, e: &Expr) -> Ty {
        match e {
            // (lowered, text written in the code is C's: the address of its bytes)
            Expr::Literal(Literal::String(_)) => self.text(),
            Expr::Literal(Literal::Float(_)) => Ty::Float,
            // (a whole number too big for an int is an `i64`)
            Expr::Literal(Literal::Int(n)) if !Ty::Int.holds(*n) => Ty::I64,
            Expr::Literal(Literal::Int(_)) | Expr::Sizeof(_) => Ty::Int,
            Expr::Literal(Literal::Char(_)) => Ty::Char,
            Expr::Cast { ty, .. } => Ty::from_declared(ty),
            Expr::At { expr, .. } => self.of(expr),
            Expr::Variable(v) => self.var(v),
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                Expr::Variable(v) => Ty::ptr_to(self.var(v)),
                Expr::Field { .. } => Ty::ptr_to(self.of(expr)),
                // &*x is x itself
                Expr::Unary { op: Token::Star, expr: inner } => self.of(inner),
                _ => Ty::ptr_to(Ty::Unknown),
            },
            // (Rust's `|x| *x > 1`: a lambda's value that isn't a pointer, the value itself)
            Expr::Unary { op: Token::Star, expr } if self.lent_value(expr) => self.of(expr),
            // (each part's type is asked for once: what's in it is worked out anew each time, and so
            // on inwards)
            Expr::Unary { op: Token::Star, expr } => match self.of(expr) {
                Ty::Ptr(inner) => *inner,
                // (a matrix's row `m[i]`, a vector's value `v[i]`, and a loop's: see `matrices`)
                whole => self.matrix_subscript(expr).unwrap_or_else(|| self.deref_of(&whole)),
            },
            Expr::Unary { op: Token::Bang, .. } if self.written => Ty::Bool,
            // `-2147483648` is an int, though 2147483648 isn't
            Expr::Unary { op: Token::Minus, .. } if int_literal(e).is_some_and(|n| Ty::Int.holds(n)) => Ty::Int,
            // a `u32` negated is an `i64` and a `u64` an `i128`: every such value fits there
            // (a new type stays that; any other struct is an error: taken as giving the struct, so
            // what follows has no more errors)
            Expr::Unary { op: Token::Minus, expr } => match self.of(expr) {
                t if t.is_float() || matches!(t, Ty::Struct(_)) => t,
                t => match t.promoted() {
                    Ty::U32 | Ty::I64 => Ty::I64,
                    Ty::U64 | Ty::I128 => Ty::I128,
                    Ty::U128 => Ty::U128,
                    _ => Ty::Int,
                },
            },
            Expr::Unary { op: Token::Tilde, expr } => match self.of(expr) {
                t if self.newtype_base(&t).is_some() => t,
                t => match t.promoted() {
                    Ty::Unknown => Ty::Int,
                    t => t,
                },
            },
            Expr::Unary { .. } => Ty::Int,
            // `base ** power`: a float if either is one, and for a whole number to a negative power
            // written in the code (`2 ** -1` is 0.5, as in Python); else as `*` of the two
            Expr::Binary { left, op: Token::Power, right } => {
                let (l, r) = self.sides(left, right);
                match Ty::arith(&l, &r) {
                    Ty::F32 => Ty::F32,
                    t if t.is_float() => Ty::Float,
                    _ if int_literal(right).is_some_and(|n| n < 0) => Ty::Float,
                    t => t,
                }
            }
            Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus | Token::Star | Token::Slash | Token::Percent | Token::IntDiv) => {
                let (l, r) = self.sides(left, right);
                if let Some(newtype) = self.newtype_side(&l, &r) {
                    return newtype; // `m * 2` is still `Meters`
                }
                // a tuple's value `t[k]` (`*(t + k)`), `k` a number written in the code
                if *op == Token::Plus
                    && let Some(n) = super::tuples::size_of(&l)
                    && let Expr::Bounds { index, .. } = &**right
                    && let Some(k) = super::maps::tuple_index(index, n)
                    && let Ty::Struct(tuple) = &l
                {
                    return Ty::ptr_to(self.defs.field_type(tuple, &format!("_{k}")).map_or(Ty::Unknown, |t| Ty::from_declared(&t)));
                }
                // a map's value of key `k` (`m[k]` is written `*(m + k)`, the key marked as an
                // index), or its key number `i` (in a loop through it: see `Parser::for_each`),
                // whatever its keys are (a struct's operators have nothing to do with it)
                if *op == Token::Plus
                    && let Some((key, value)) = self.map_types(&l)
                {
                    return Ty::ptr_to(if matches!(**right, Expr::Bounds { .. }) { value } else { key });
                }
                // (a queue's value number `i`, in a loop through it or by its index)
                if *op == Token::Plus
                    && let Some(element) = self.queue_element(&l)
                {
                    return Ty::ptr_to(element);
                }
                // a struct's operator without a method (an error): taken as giving the struct
                if let Some(s) = [&l, &r].into_iter().find(|t| matches!(t, Ty::Struct(_))) {
                    return if matches!(s, Ty::Struct(n) if n.contains('<')) { Ty::Unknown } else { s.clone() };
                }
                match op {
                    // strings joined (with each other, or a character), `s * 3`, and what `s[i]`
                    // is written as (`*(s + i)`)
                    Token::Plus if l == Ty::Str || r == Ty::Str => Ty::Str,
                    Token::Star if (l == Ty::Str && r.is_integer()) || (r == Ty::Str && l.is_integer()) => Ty::Str,
                    // two arrays of one type of value put together (Python's `a + b`): a list
                    Token::Plus if matches!((&l, &r), (Ty::Array(a, _), Ty::Array(b, _)) if a == b) => Ty::Cell(kept(Ty::Struct(format!("List<{}>", generic_arg(&l.pointee())).into()))),
                    // an array is a pointer to its first element here (C): `p - a`, `a + 1`, `a[i]`
                    Token::Minus if matches!((&l, &r), (Ty::Array(..), other) | (other, Ty::Array(..)) if other.is_ptr()) => Ty::Int,
                    Token::Plus | Token::Minus if matches!(l, Ty::Array(..)) => Ty::ptr_to(l.pointee()),
                    // two lists put together, Python's `a + b`: a list (see `lists.sf`)
                    Token::Plus if self.list_element(&l).is_some() && l == r => l,
                    // (`Counter`s added and taken from each other, Python's `a + b`, `a - b`: see `maps.sf`)
                    Token::Plus | Token::Minus if self.map_types(&l).is_some() && l == r => l,
                    // a list's value number `i` (`xs[i]` is written `*(xs + i)`)
                    Token::Plus if self.list_element(&l).is_some() => Ty::ptr_to(self.list_element(&l).unwrap_or(Ty::Unknown)),
                    // a set's value at place `i`, in a loop through it (see `Parser::for_each`), and
                    // what's left of a set after another's values are taken out (`a - b`)
                    Token::Plus if self.set_element(&l).is_some() => Ty::ptr_to(self.set_element(&l).unwrap_or(Ty::Unknown)),
                    Token::Minus if self.set_element(&l).is_some() => l,
                    // (and a channel's next value, in a loop through it: see `threads::channel_loops`)
                    Token::Plus if self.channel_element(&l).is_some() => Ty::ptr_to(self.channel_element(&l).unwrap_or(Ty::Unknown)),
                    // the distance between two pointers, in elements
                    Token::Minus if l.is_ptr() && r.is_ptr() => Ty::Int,
                    Token::Plus | Token::Minus if l.is_ptr() => l,
                    Token::Plus if r.is_ptr() => r,
                    // `/` divides exactly, as in Python 3: `7 / 2` is 3.5; `div` gives an int
                    Token::Slash => match Ty::arith(&l, &r) {
                        Ty::F32 => Ty::F32,
                        _ => Ty::Float,
                    },
                    Token::IntDiv => match Ty::arith(&l, &r) {
                        t if t.is_float() => Ty::Int,
                        t => t,
                    },
                    _ if l.is_float() || r.is_float() => Ty::arith(&l, &r),
                    // the distance between two characters
                    Token::Minus if l == Ty::Char && r == Ty::Char => Ty::Int,
                    // a character moved by a number: 'a' + 2 is 'c'
                    Token::Plus | Token::Minus if l == Ty::Char && r.is_integer() => Ty::Char,
                    Token::Plus if r == Ty::Char && l.is_integer() => Ty::Char,
                    // bytes take part in arithmetic as ints (as in C)
                    _ => Ty::arith(&l, &r),
                }
            }
            // comparisons and logic give a bool; so do `&`, `|` and `^` of two bools
            Expr::Binary { op, .. }
                if self.written
                    && matches!(
                        op,
                        Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual | Token::AndAnd | Token::OrOr
                    ) =>
            {
                Ty::Bool
            }
            Expr::Chain { .. } if self.written => Ty::Bool,
            Expr::Binary { left, op: op @ (Token::Shl | Token::Shr | Token::Ampersand | Token::Pipe | Token::Caret), right } => {
                let (l, r) = (self.of(left), self.of(right));
                // bits of a new type made from an int stay that type
                if let Some(newtype) = self.newtype_side(&l, &r) {
                    return newtype;
                }
                // a shift's type is that of what's shifted; `&`, `|` and `^` are as arithmetic
                if matches!(op, Token::Shl | Token::Shr) {
                    return match l.promoted() {
                        Ty::Unknown => Ty::Int,
                        t => t,
                    };
                }
                if l == Ty::Bool && r == Ty::Bool {
                    return Ty::Bool;
                }
                // sets' union, intersection and symmetric difference: sets (see `sets.sf`); maps' merge
                // (Python's `a | b`): a map (see `maps.sf`)
                if matches!(l, Ty::Cell(_) | Ty::Ptr(_)) {
                    let value = self.by_value(left);
                    if self.set_element(&value).is_some() || (*op == Token::Pipe && self.map_types(&value).is_some()) {
                        return value;
                    }
                }
                match Ty::arith(&beside(left, &l, &r, &self.defs.numbers), &beside(right, &r, &l, &self.defs.numbers)) {
                    t if t.is_float() => Ty::Int,
                    t => t,
                }
            }
            Expr::Binary { .. } | Expr::Chain { .. } => Ty::Int,
            // (one side nothing: the optional of the other)
            Expr::Ternary { then, otherwise, .. } => match (is_nothing(then), is_nothing(otherwise)) {
                (false, true) => self.maybe(&self.of(then)),
                (true, false) => self.maybe(&self.of(otherwise)),
                _ => match (self.of(then), self.of(otherwise)) {
                    // (`p ? p : "none"`, of a `*u8` and text written in the code: C's, the address of one of them)
                    (Ty::Str, p @ Ty::Ptr(_)) if p.is_text() && all_written(then) => p,
                    (p @ Ty::Ptr(_), Ty::Str) if p.is_text() && all_written(otherwise) => p,
                    (a, b) => a.join(&b),
                },
            },
            // a map written out: of the type of the variable it's given to (see `maps`)
            Expr::Call { name, .. } if name == super::maps::LITERAL => Ty::Unknown,
            // a tuple written out: its copy of `TupleN` for its values' types (asked for, if the
            // program has none yet: see `wanted_maps`)
            Expr::Call { name, args } if name == super::tuples::LITERAL => self.tuple_of(args),
            // a loop's pair of values: a map's key or value, or a tuple's (see `tuples::EACH_PART`)
            Expr::Call { name, args } if name == super::tuples::EACH_PART => match &args[..] {
                [all, _, Expr::Literal(Literal::Int(k))] => self.each_part(&self.of(all), *k as usize).unwrap_or(Ty::Unknown),
                _ => Ty::Unknown,
            },
            // a set written out: of its first value's type (or that of where it goes, see `maps`)
            Expr::Call { name, args } if super::maps::set_literal(name).is_some() => match args.first() {
                Some(first) => self.set_of(&self.of(first)).unwrap_or(Ty::Unknown),
                None => Ty::Unknown,
            },
            // a generic struct's value made without its types: of what it's made of, if that says (`BinaryHeap::from(xs)`)
            Expr::Call { name, args } if structs::new_generic(name).is_some() => {
                let (template, function) = structs::new_generic(name).expect("checked");
                self.generic_of(template, function, args).map_or(Ty::Unknown, |made| self.generic_made(made.to_string()))
            }
            // `set(xs)`: a set of the values of `xs`
            Expr::Call { name, args } if super::maps::set_from(name).is_some() => match args.first().and_then(|xs| self.values_of(&self.of(xs))) {
                Some(element) => self.set_of(&element).unwrap_or(Ty::Unknown),
                None => Ty::Unknown,
            },
            // a new place for a shared variable (see `cells`)
            Expr::Call { name, args } if name == structs::CELL => match args.first() {
                Some(Expr::Sizeof(held)) => Ty::Cell(kept(Ty::from_declared(held))),
                _ => Ty::Unknown,
            },
            // Go's `for v := range x`: a channel's value, a map's key, or an index
            Expr::Call { name, args } if name == super::parser::GO_RANGE => {
                let all = args.first().map(|a| self.of(a)).unwrap_or(Ty::Unknown);
                match (self.channel_element(&all), self.map_types(&all)) {
                    (Some(element), _) => element,
                    (_, Some((key, _))) => key,
                    _ => Ty::Int,
                }
            }
            // Go's `for k, v := range x`: a map's value, or an array's
            Expr::Call { name, args } if name == super::parser::GO_VALUE && args.len() == 2 => {
                let all = self.of(&args[0]);
                match self.map_types(&all) {
                    Some((_, value)) => value,
                    None => self.of(&Expr::Unary { op: Token::Star, expr: Part::new(Expr::Binary { left: Part::new(args[0].clone()), op: Token::Plus, right: Part::new(args[1].clone()) }) }),
                }
            }
            // C++'s `for (auto x : xs)`: a map's pair (`x.first`, `x.second`), or an array's value
            Expr::Call { name, args } if name == super::parser::CPP_EACH && args.len() == 2 => match self.map_entry(&self.of(&args[0])) {
                Some(entry) => entry,
                None => self.of(&Expr::Unary { op: Token::Star, expr: Part::new(Expr::Binary { left: Part::new(args[0].clone()), op: Token::Plus, right: Part::new(args[1].clone()) }) }),
            },
            // a lambda: what the function made of it takes (after the lambda's own value) and gives
            Expr::Call { name, args } if name == structs::CLOSURE => match args.first() {
                Some(Expr::Literal(Literal::String(function))) => {
                    let params = self.param_types(function).unwrap_or_default();
                    Ty::Fn(kept_list(params.get(1..).unwrap_or_default().to_vec()), kept(self.returns(function)))
                }
                _ => Ty::Unknown,
            },
            // a function's name as a value: what the function takes and gives
            Expr::Call { name, args } if name == structs::FUNCTION => match args.first() {
                Some(Expr::Literal(Literal::String(function))) => Ty::Fn(kept_list(self.param_types(function).unwrap_or_default()), kept(self.returns(function))),
                _ => Ty::Unknown,
            },
            // a pointer checked not to be null (see `lower`): the pointer
            Expr::Call { name, args } if name == super::lower::NONNULL && args.len() == 2 => self.of(&args[0]),
            // (what a map keeps of a key: the key's type, see `maps::KEPT`)
            Expr::Call { name, args } if name == super::maps::KEPT && args.len() == 1 => self.of(&args[0]),
            // a call through a function value (see `lower`): what its first argument says it gives
            Expr::Call { name, args } if name == super::lower::CALL || name == super::lower::CALL_CODE => match args.first() {
                Some(Expr::Sizeof(result)) => Ty::from_declared(result),
                _ => Ty::Unknown,
            },
            Expr::Call { name, .. } if name == super::lower::FN_ADDRESS => Ty::ptr_to(Ty::U8),
            // abs(), min() and max() give their arguments' type
            Expr::Call { name, args } if super::runtime::typed_builtin(name) && !self.returns.contains_key(name) => {
                args.iter().map(|a| self.of(a)).fold(Ty::Unknown, |all, t| if all == Ty::Unknown { t } else { Ty::arith(&all, &t) }).resolved()
            }
            Expr::Call { name, .. } => self.returns(name),
            Expr::Field { base, field } => self.field_type(base, field).unwrap_or(Ty::Unknown),
            // a value that's a function, called: what it gives
            Expr::Method { receiver, method, .. } if method == structs::CALL_VALUE => match self.of(receiver) {
                Ty::Fn(_, result) => *result,
                _ => Ty::Unknown,
            },
            // numpy's brackets, `m[i, j]`, `m[:, 1]`, `v[::2]` (see `matrices`)
            Expr::Method { receiver, method, args } if method == super::matrices::INDEX => {
                let ty = self.of(receiver);
                // (Python's `text[::-1]`, `xs[1::2]`)
                if self.sliced(&ty, args) {
                    return ty;
                }
                let Some((kind, element)) = super::matrices::kind(&ty) else { return Ty::Unknown };
                let parts: Vec<bool> = args.iter().map(super::matrices::is_slice).collect();
                match super::matrices::indexed(kind, element, &parts) {
                    Some(name) => Ty::Struct(name.into()),
                    None => self.matrix_element(&ty),
                }
            }
            Expr::Method { receiver, method, args } => {
                // (Rust's `m.entry(k).or_insert(v)`: where `k`'s value is)
                if let Some(value) = self.entry_value(receiver, method) {
                    return Ty::ptr_to(value);
                }
                let receiver_ty = self.of(receiver);
                let method = &self.method_named(&receiver_ty, method, args.len(), args.first());
                match self.method_target(&receiver_ty, method) {
                    MethodTarget::Struct { method, .. } => self.returns(&method.function),
                    MethodTarget::Inherited { sig, .. } | MethodTarget::Dynamic { sig, .. } => Ty::from_declared(&sig.returns),
                    MethodTarget::Float => self.of(&super::runtime::float_method((**receiver).clone(), method, args.clone().into())),
                    MethodTarget::Len => Ty::Int,
                    MethodTarget::Text(m) => m.gives.ty(),
                    MethodTarget::Enum(field) => self.enum_field(&receiver_ty, &field).unwrap_or(Ty::Unknown),
                    MethodTarget::Function(function) | MethodTarget::Array(function) => self.returns(&function),
                    MethodTarget::Field(_, result) => result,
                    MethodTarget::Missing => Ty::Unknown,
                }
            }
            Expr::Bind { body, .. } => self.of(body),
            // nothing (`null`, `None`): a pointer to nothing, until where it goes says more
            Expr::Variant { enum_name, variant, .. } if enum_name == structs::OPTION && variant == structs::NONE => Ty::ptr_to(Ty::Unknown),
            // `Some(x)`: the optional of what `x` is
            Expr::Variant { enum_name, variant, args } if enum_name == structs::OPTION && variant == structs::SOME && self.defs.enum_def(enum_name).is_none() => {
                match args.first() {
                    Some((_, value)) => self.optional_of(&self.of(value)),
                    None => Ty::Unknown,
                }
            }
            // an enum's value: the enum (a struct, if its values carry data)
            Expr::Variant { enum_name, .. } => self.enum_type(enum_name),
            // C++'s `auto p = new Point(...)`: a pointer to it
            Expr::StructLit { name: Some(name), heap: Heap::Yes, .. } => Ty::ptr_to(Ty::Struct(name.into())),
            Expr::StructLit { name: Some(name), .. } => Ty::Struct(name.into()),
            Expr::StructLit { name: None, .. } => Ty::Unknown,
            Expr::Bounds { index, .. } => self.of(index),
            Expr::ArrayLit { elems, len, elem, .. } => {
                let ty = match elem {
                    Some(t) => Ty::from_declared(t),
                    None => elems.iter().map(|e| self.of(e)).fold(Ty::Unknown, |all, t| self.common(&all, &t)),
                };
                Ty::Array(kept(ty), *len)
            }
        }
    }

    /// Something new is known: of variable `var`, or of what every function can see.
    fn found(&mut self, var: Option<&str>) {
        self.changed = true;
        // (a variable is named after its function: not of another whose name starts as this one's does,
        // which `f_kept` isn't for the variable `kept` of `f`)
        let own = |current: &str, var: &str| {
            var.strip_prefix(current).is_some_and(|rest| rest.starts_with('_')) && !var.match_indices('_').any(|(i, _)| i > current.len() && var[i..] != *VAR_NAME_EXTENSION && self.params.contains_key(&var[..i]))
        };
        match (&self.current, var) {
            (Some(current), Some(var)) if (own(current, var) || super::known::copied(current).is_some_and(|of| own(of, var))) && !self.is_seen(current, var) => self.found_here = true,
            _ => {
                self.found_here = true;
                self.found_shared += 1;
            }
        }
    }

    /// Whether variable `var`'s whole type is written.
    fn is_fixed(&self, var: &str) -> bool {
        self.fixed.contains(var) || self.outer.as_ref().is_some_and(|o| o.is_fixed(var)) || self.head_var(var).is_some()
    }

    /// The types, once they're worked out, for several threads to have at little cost (see `another`).
    pub fn share(&mut self) {
        if self.outer.is_none() {
            let mut outer = Outer::default();
            outer.add(&[Entry::taken(&mut self.vars, &mut self.fixed)]);
            self.outer = Some(Arc::new(outer));
        }
        self.apart = true;
    }

    /// These types for another thread.
    pub fn another(&self) -> Types {
        Types {
            vars: self.vars.clone(),
            fixed: self.fixed.clone(),
            made: self.made.clone(),
            returns: self.returns.clone(),
            fixed_returns: self.fixed_returns.clone(),
            params: self.params.clone(),
            outer: self.outer.clone(),
            apart: self.apart,
            autos: self.autos.clone(),
            defs: self.defs.clone(),
            fields: self.fields.clone(),
            written: self.written,
            hints: self.hints,
            hinted: self.hinted.clone(),
            vectors: self.vectors,
            new_maps: self.new_maps.clone(),
            new_sets: self.new_sets.clone(),
            new_generics: self.new_generics.clone(),
            ..Types::default()
        }
    }

    fn set(&mut self, var: &str, t: Ty) {
        if self.is_fixed(var) {
            // a variable or parameter declared as a class, given a value of a class made from it,
            // is a view of the values it's given (`let b: Base = cpu;`)
            if let (Ty::Struct(base), Ty::Struct(class) | Ty::View(class)) = (self.var(var), &t)
                && base != *class
                && self.defs.is_made_from(class, &base)
            {
                self.unsure = true;
                self.vars.insert(var.into(), Ty::View(base));
                self.found(Some(var));
            }
            return;
        }
        let old = self.var_now(var);
        let new = old.join(&t);
        if new != old {
            self.unsure |= old != Ty::Unknown || self.asked.borrow().contains(&hash(var));
            self.vars.insert(var.into(), new);
            self.found(Some(var));
        }
    }

    fn set_return(&mut self, func: &str, t: Ty) {
        if self.fixed_returns.contains(func) {
            return;
        }
        let old = self.returns.get(func).cloned().unwrap_or(Ty::Unknown);
        let new = old.join(&t);
        if new != old {
            Arc::make_mut(&mut self.returns).insert(func.into(), new);
            self.found(None);
        }
    }

    /// `expr` is used as a pointer to `pointee`.
    fn points_to(&mut self, expr: &Expr, pointee: Ty) {
        match expr {
            Expr::Variable(v) => self.set(v, Ty::ptr_to(pointee)),
            // *x is a pointer to `pointee`, so x points to such a pointer
            Expr::Unary { op: Token::Star, expr: inner } => self.points_to(inner, Ty::ptr_to(pointee)),
            // pointer arithmetic keeps the pointer's type
            Expr::Binary { left, op, .. } if matches!(op, Token::Plus | Token::Minus) => self.points_to(left, pointee),
            // one of two pointers (a pointer checked not to be null, see `lower`): each
            Expr::Ternary { then, otherwise, .. } => {
                self.points_to(then, pointee.clone());
                self.points_to(otherwise, pointee);
            }
            Expr::Call { name, args } if name == super::lower::NONNULL && args.len() == 2 => self.points_to(&args[0], pointee),
            Expr::Call { name, .. } if self.returns.contains_key(name) => self.set_return(name, Ty::ptr_to(pointee)),
            _ => {}
        }
    }

    /// The types of the two sides of an operation, each seen beside the other (see `beside`).
    pub fn sides(&self, left: &Expr, right: &Expr) -> (Ty, Ty) {
        let (l, r) = (self.of(left), self.of(right));
        (beside(left, &l, &r, &self.defs.numbers), beside(right, &r, &l, &self.defs.numbers))
    }

    /// The type `value` gives the variable (or parameter, field or result) it goes to, which is
    /// of type `held` so far: its own. But a whole number written in the code says nothing until
    /// everything else has (`let total = 0;` followed by `total += big` makes `total` what `big`
    /// is), and then nothing if `held` is a `u32`, an `i64` or a `u64` that holds it.
    fn given(&self, held: &Ty, value: &Expr) -> Option<Ty> {
        match int_literal(value) {
            Some(_) if !self.hints => {
                self.hintable.set(self.hintable.get() || held.join(&self.of(value)) != *held);
                None
            }
            Some(n) if held.beyond_int() && held.holds(n) => None,
            _ => Some(self.of(value)),
        }
    }

    /// `value` goes where an `expected` is wanted. A lambda written there, whose parameters'
    /// types aren't written, takes them from what's wanted (`apply(|x| x + 1, 5)`), and what it
    /// gives too, if nothing in it says.
    fn expect(&mut self, value: &Expr, expected: &Ty) {
        // (the values of an array that's wanted as a list: each as the list's values are)
        if let Expr::ArrayLit { elems, .. } = value
            && let Some(element) = self.list_element(expected)
        {
            for e in elems {
                self.expect(e, &element);
            }
            return;
        }
        let Ty::Fn(wanted, result) = expected else { return };
        match value {
            Expr::At { expr, .. } => self.expect(expr, expected),
            Expr::Ternary { then, otherwise, .. } => {
                self.expect(then, expected);
                self.expect(otherwise, expected);
            }
            Expr::Call { name, args } if name == structs::CLOSURE => {
                let Some(Expr::Literal(Literal::String(function))) = args.first() else { return };
                let Some(params) = self.takes(function).map(<[Name]>::to_vec) else { return };
                // (the first is the lambda's own value)
                for (p, t) in params.iter().skip(1).zip(*wanted) {
                    if self.var(p) == Ty::Unknown && *t != Ty::Unknown {
                        self.set(p, t.clone());
                    }
                }
                if self.returns(function) == Ty::Unknown && !matches!(**result, Ty::Unknown | Ty::Void) {
                    self.set_return(function, (**result).clone());
                }
            }
            _ => {}
        }
    }

    /// A `pointee` is stored through the pointer `expr`: that's what it points to, if nothing
    /// else says what (`let p = malloc(8); *p = 2.5;`). A pointer known to point to something
    /// (`let p = &bytes[1];`, a parameter given a `*u8`) keeps its type: a value stored through
    /// it becomes that type, as one assigned to a variable does (`*p = 300` writes one byte).
    fn hint(&mut self, expr: &Expr, pointee: Ty) {
        if !self.hints && self.hintable.get() {
            return;
        }
        // the variable (or function) whose type this would change
        let mut root = expr;
        let name = loop {
            match root {
                Expr::Variable(v) => break v.clone(),
                Expr::Unary { op: Token::Star, expr: inner } => root = inner,
                Expr::Binary { left, op, .. } if matches!(op, Token::Plus | Token::Minus) => root = left,
                Expr::Ternary { then, .. } => root = then,
                Expr::Call { name, args } if name == super::lower::NONNULL && args.len() == 2 => root = &args[0],
                Expr::Call { name, .. } => break name.clone(),
                _ => return,
            }
        };
        let known = match self.of(expr) {
            Ty::Ptr(inner) => *inner != Ty::Unknown,
            Ty::Str | Ty::Array(..) => true,
            _ => false,
        };
        if known && !self.hinted.contains(&name) {
            return;
        }
        if !self.hints {
            self.hintable.set(true);
            return;
        }
        let first = self.hinted.insert(name);
        self.found_here |= first;
        self.unsure |= first;
        self.points_to(expr, pointee);
    }

    fn call(&mut self, name: &str, args: &[Expr]) {
        for a in args {
            self.expr(a);
        }
        if let Some(params) = self.takes(name).map(<[Name]>::to_vec) {
            for (p, a) in params.iter().zip(args) {
                let wanted = self.var(p);
                self.expect(a, &wanted);
                // (an array lent where a list goes, Rust's `let mut v = vec![1, 2]; fill(&mut v);`: a list)
                if let Expr::Unary { op: Token::Ampersand, expr } = super::maps::unmarked(a)
                    && let Expr::Variable(v) = &**expr
                    && let Some(element) = self.list_element(&wanted)
                    && matches!(self.var(v), Ty::Array(held, _) if *held == element || *held == Ty::Unknown)
                {
                    self.set(v, wanted.clone());
                }
                // (an argument left out of a call, `add(5, _)`: what the lambda made of the call
                // takes for it is what the function does)
                if let Expr::Variable(v) = a
                    && v.starts_with("__sf_lambda")
                    && v.contains("_hole")
                    && self.var(v) == Ty::Unknown
                    && wanted != Ty::Unknown
                {
                    self.set(v, wanted.clone());
                }
                if let Some(t) = self.given(&self.var(p), a) {
                    self.set(p, t);
                }
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Unary { op: Token::Star, expr } => {
                // (not a lambda's own variable: its type is what the function it's given to says,
                // and Rust's `|x| *x > 1` puts `*` before a value, see `lent_value`)
                // (nor a map written out without a type, `d[k]`, or a queue: see `new_map`, `new_generic`)
                let map_place = matches!(&**expr, Expr::Binary { left, op: Token::Plus, right } if matches!((&**left, &**right), (Expr::Variable(v), Expr::Bounds { .. }) if self.new_maps.contains(v) || self.new_generics.contains_key(v)));
                // (nor a loop's or a pattern's variable: see `Defs::lent`)
                let mut root = &**expr;
                while let Expr::Unary { op: Token::Star, expr } = root {
                    root = expr;
                }
                let lent = matches!(root, Expr::Variable(v) if self.defs.lent.contains(v));
                if !lambda_own(expr) && !map_place && !lent {
                    self.points_to(expr, Ty::Unknown);
                }
                self.expr(expr);
            }
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } | Expr::At { expr, .. } => self.expr(expr),
            Expr::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            Expr::Ternary { cond, then, otherwise } => {
                self.expr(cond);
                self.expr(then);
                self.expr(otherwise);
            }
            Expr::Chain { operands, .. } => {
                for e in operands {
                    self.expr(e);
                }
            }
            Expr::Call { name, args } if name == super::lower::NONNULL && args.len() == 2 => self.expr(&args[0]),
            Expr::Call { name, .. } if name == structs::FUNCTION || name == structs::CLOSURE || name == structs::CELL => {}
            Expr::Call { name, args } if name == super::tuples::EACH_PART => {
                for a in args {
                    self.expr(a);
                }
            }
            // (a tuple written out: its copy asked for, see `tuple_of`)
            Expr::Call { name, args } if name == super::tuples::LITERAL => {
                for a in args {
                    self.expr(a);
                }
                let _ = self.tuple_of(args);
            }
            Expr::Call { name, args } if name == super::maps::LITERAL || super::maps::set_literal(name).is_some() || super::maps::set_from(name).is_some() || structs::new_generic(name).is_some() => {
                for a in args {
                    self.expr(a);
                }
                // (a set in the middle of something, `len(set(xs))`: its copy of `Set` asked for, see `set_of`)
                if name != super::maps::LITERAL && structs::new_generic(name).is_none() {
                    let _ = self.of(e);
                }
            }
            Expr::Call { name, args } => self.call(name, args),
            Expr::Field { base, .. } => self.expr(base),
            Expr::Method { receiver, method, args } if method == structs::CALL_VALUE => {
                self.expr(receiver);
                for a in args {
                    self.expr(a);
                }
                if let Ty::Fn(params, _) = self.of(receiver) {
                    for (wanted, a) in params.iter().zip(args) {
                        self.expect(a, wanted);
                    }
                }
                // a lambda called where it's written (`x |> |v| v * 2`): its parameters get the
                // arguments' types
                let mut callee = &**receiver;
                while let Expr::At { expr, .. } = callee {
                    callee = expr;
                }
                if let Expr::Call { name, args: made } = callee
                    && name == structs::CLOSURE
                    && let Some(Expr::Literal(Literal::String(function))) = made.first()
                    && let Some(params) = self.takes(function).map(<[Name]>::to_vec)
                {
                    for (p, a) in params.iter().skip(1).zip(args) {
                        if let Some(t) = self.given(&self.var(p), a) {
                            self.set(p, t);
                        }
                    }
                }
            }
            Expr::Method { receiver, method, args } => {
                self.expr(receiver);
                for a in args {
                    self.expr(a);
                }
                // an array variable that grows is a list
                if let Expr::Variable(v) = &**receiver
                    && let Some(list) = self.grows(&self.var(v), method, args)
                    && self.defs.strukt(&list).is_some()
                {
                    self.set(v, Ty::Cell(kept(Ty::Struct(list.into()))));
                }
                // and a map written out without a type is of what's put in it first
                if let Some((v, map)) = self.new_map(receiver, method, args) {
                    self.become_map(&v, map.to_string());
                }
                // and an empty set without one of what's added to it first
                if let Some((v, set)) = self.new_set(receiver, method, args) {
                    self.set(&v, set);
                }
                // and a generic struct's value made without its types (see `new_generic`)
                if let Some((v, made)) = self.new_generic(receiver, method, args) {
                    match self.generic_made(made.to_string()) {
                        Ty::Unknown => {}
                        ty => self.set(&v, ty),
                    }
                }
                // the method's parameters after `self` get the arguments' types
                let receiver_ty = self.of(receiver);
                let method = &self.method_named(&receiver_ty, method, args.len(), args.first());
                let (function, before) = match self.method_target(&receiver_ty, method) {
                    MethodTarget::Struct { method, .. } => (Some(method.function.clone()), 1),
                    // a function called as a method: its first parameter gets the value's type
                    MethodTarget::Function(function) => {
                        if let Some(first) = self.takes(&function).and_then(|params| params.first().copied()) {
                            self.set(&first, receiver_ty.clone());
                        }
                        (Some(function.into()), 1)
                    }
                    // (an array's: the array and its length first)
                    MethodTarget::Array(function) => (Some(function.into()), 2),
                    _ => (None, 1),
                };
                if let Some(params) = function.and_then(|f| self.takes(&f).map(<[Name]>::to_vec)) {
                    for (p, a) in params.iter().skip(before).zip(args) {
                        // (a lambda given to a method takes its parameters' types from it)
                        let wanted = self.var(p);
                        self.expect(a, &wanted);
                        if let Some(t) = self.given(&self.var(p), a) {
                            self.set(p, t);
                        }
                    }
                }
            }
            // the hidden variable is of the piped value's type
            Expr::Bind { name, value, body } => {
                self.expr(value);
                let t = self.of(value);
                self.set(name, t);
                self.expr(body);
            }
            Expr::StructLit { name, fields, call, .. } => {
                for (_, value) in fields {
                    self.expr(value);
                }
                let Some(name) = name else { return };
                let constructor = structs::method_function(name, structs::CONSTRUCTOR);
                if *call && let Some(params) = self.params.get(constructor.as_str()).cloned() {
                    // `Point(1, 2)` calls the constructor: its parameters after `self` get the values' types
                    for (p, (_, a)) in params.iter().skip(1).zip(fields) {
                        if let Some(t) = self.given(&self.var(p), a) {
                            self.set(p, t);
                        }
                    }
                    return;
                }
                // the values go into the fields (by name, or in order)
                let names: Vec<Name> = self.defs.strukt(name).map(|s| s.fields.iter().map(|f| f.name.clone()).collect()).unwrap_or_default();
                for (i, (field, value)) in fields.iter().enumerate() {
                    let Some(field) = field.clone().or_else(|| names.get(i).cloned()) else { continue };
                    if let Some(t) = self.given(&Ty::Unknown, value) {
                        self.set_field(name, &field, t);
                    }
                }
            }
            Expr::ArrayLit { elems, .. } => {
                for e in elems {
                    self.expr(e);
                }
            }
            Expr::Bounds { index, .. } => self.expr(index),
            _ => {}
        }
    }

    fn stmt(&mut self, func: &str, stmt: &IRNode) {
        match stmt {
            IRNode::VarDecl(locals) => {
                for local in locals {
                    if self.autos.contains_key(&local.name) {
                        continue; // typed by its initial value
                    }
                    let t = match &local.init {
                        Some(Literal::String(_)) => self.text(),
                        Some(Literal::Float(_)) => Ty::Float,
                        Some(Literal::Char(_)) => Ty::Char,
                        // (a whole number: see `given`)
                        Some(literal @ Literal::Int(_)) => match self.given(&self.var_now(&local.name), &Expr::Literal(literal.clone())) {
                            Some(t) => t,
                            None => continue,
                        },
                        // no initial value: whatever is assigned later (0 is just a start)
                        None => continue,
                    };
                    self.set(&local.name, t);
                }
            }
            IRNode::Assign { name, value } => {
                self.expr(value);
                // a map written out, its type not written: of its first key's and value's types,
                // or of what's put in it first (see `new_map`)
                if let Expr::Call { name: literal, args } = super::maps::unmarked(value)
                    && literal == super::maps::LITERAL
                    && !self.is_fixed(name)
                    && self.var(name) == Ty::Unknown
                {
                    self.found_here |= self.new_maps.insert(name.clone());
                    self.unsure = true;
                    if let [key, value, ..] = &args[..]
                        && let (key, value) = (self.of(key), self.of(value))
                        && key != Ty::Unknown
                        && value != Ty::Unknown
                    {
                        let map = self.map_named(&key, &value);
                        self.become_map(name, map);
                    }
                }
                // a generic struct's value, its types not written: of what's put in it first (see `new_generic`)
                if let Expr::Call { name: made, .. } = super::maps::unmarked(value)
                    && let Some((template, _)) = structs::new_generic(made)
                    && !self.is_fixed(name)
                    && self.var(name) == Ty::Unknown
                {
                    self.found_here |= self.new_generics.insert(name.clone(), template.into()).is_none();
                    self.unsure = true;
                }
                // an empty set, its type not written: of what's added to it first (see `new_set`)
                if let Expr::Call { name: literal, args } = super::maps::unmarked(value)
                    && super::maps::set_literal(literal).is_some()
                    && args.is_empty()
                    && !self.is_fixed(name)
                    && self.var(name) == Ty::Unknown
                {
                    self.found_here |= self.new_sets.insert(name.clone());
                    self.unsure = true;
                }
                // (a lambda's types, which `expect` finds, are others' to see too)
                let held = self.var_now(name);
                self.expect(value, &held);
                if !self.autos.contains_key(name)
                    && let Some(t) = self.given(&self.var_now(name), value)
                {
                    self.set(name, t);
                }
            }
            IRNode::Store { dst, value } => {
                self.expr(value);
                self.expr(dst);
                let t = self.of(value);
                // a map written out without a type (`d = {}`, `defaultdict(int)`, see `new_map`):
                // of the key and the value put in it first (`d[k] = v`, and `d[k] += 1`, what's added)
                if let Expr::Unary { op: Token::Star, expr: place } = dst
                    && let Expr::Binary { left, op: Token::Plus, right } = &**place
                    && let Expr::Variable(v) = &**left
                    && self.new_maps.contains(v)
                    && let Expr::Bounds { index, .. } = &**right
                {
                    if self.var(v) == Ty::Unknown {
                        let added = match value {
                            Expr::Binary { left: read, right: added, .. } if read.is_same(dst) => self.of(added),
                            _ => t.clone(),
                        };
                        let key = self.of(index);
                        if key != Ty::Unknown && added != Ty::Unknown {
                            let map = self.map_named(&key, &added);
                            self.become_map(v, map);
                        }
                    }
                    return;
                }
                if let Expr::Field { base, field } = dst
                    && let Some(Ty::Struct(strukt)) = self.of(base).record()
                {
                    self.set_field(&strukt, field, t.clone());
                }
                match dst {
                    // *a = v: a points to v's type
                    Expr::Unary { op: Token::Star, expr: address } => self.hint(address, t),
                    // base[i] = v (or base + i): base points to v's type
                    Expr::Binary { left, op, .. } if matches!(op, Token::Plus | Token::Minus) => self.hint(left, t),
                    other => self.hint(other, t),
                }
            }
            IRNode::Print { args, .. } => {
                for a in args {
                    if let PrintArg::Expr(e) = a {
                        self.expr(e);
                    }
                }
            }
            IRNode::If { cond, then_branch, else_branch } => {
                self.expr(cond);
                for s in then_branch.iter().chain(else_branch.iter().flatten()) {
                    self.stmt(func, s);
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    self.expr(cond);
                }
                for s in body.iter().chain(step) {
                    self.stmt(func, s);
                }
            }
            IRNode::Call { name, args } => self.call(name, args),
            IRNode::Eval(e) => self.expr(e),
            IRNode::Return(Some(e)) => {
                self.expr(e);
                let returns = self.returns(func);
                self.expect(e, &returns);
                if let Some(t) = self.given(&self.returns(func), e) {
                    self.set_return(func, t);
                }
            }
            IRNode::Return(None) | IRNode::Function { .. } | IRNode::Break(_) | IRNode::Continue(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{Lexer, Parser};

    fn infer(src: &str) -> Types {
        let mut p = Parser::new(Lexer::new(src));
        let ir = p.parse_program().unwrap_or_else(|e| panic!("test program doesn't parse: {e:?}"));
        Types::infer(&ir)
    }

    impl Types {
        fn resolved_var(&self, name: &str) -> Ty {
            self.var(name).resolved()
        }
    }

    fn ptr(t: Ty) -> Ty {
        Ty::Ptr(kept(t))
    }

    #[test]
    fn pointers_and_what_they_point_to() {
        let t = infer(
            "fn flip(**pp) { (*pp)[0] = -(*pp)[0]; }
             fn make(n) -> *int { let p; p = malloc(n * 4); return p; }
             fn main() {
                 let x = 1, px, a, pa, q, n, s = \"hi\";
                 px = &x;
                 a = make(3);
                 a[0] = 5;
                 pa = &a;
                 flip(pa);
                 q = &(*pa)[1];
                 n = *q + 1;
             }",
        );
        assert_eq!(t.resolved_var("main_x_var"), Ty::Int);
        assert_eq!(t.resolved_var("main_px_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("main_a_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("main_pa_var"), ptr(ptr(Ty::Int)));
        assert_eq!(t.resolved_var("flip_pp_var"), ptr(ptr(Ty::Int)));
        assert_eq!(t.resolved_var("main_q_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("main_n_var"), Ty::Int);
        // (text written in the code is C's here: `infer` is how the code generators see a program)
        assert_eq!(t.resolved_var("main_s_var"), ptr(Ty::U8));
        assert!(t.of(&Expr::Call { name: "make".into(), args: vec![] }).is_ptr());
    }

    #[test]
    fn pointer_types_flow_through_calls_and_copies() {
        let t = infer(
            "fn inc_all(arr, count) { let i = 0, p = arr; while (i < count) { *p = *p + 1; p = p + 1; i = i + 1; } }
             fn main() { let a = malloc(40); inc_all(a, 10); }",
        );
        assert_eq!(t.resolved_var("inc_all_arr_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("inc_all_p_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("inc_all_count_var"), Ty::Int);
    }

    #[test]
    fn arrays_of_pointers() {
        let t = infer("fn main() { let rows = malloc(16), r; rows[0] = malloc(8); r = rows[0]; r[1] = 7; }");
        assert_eq!(t.resolved_var("main_rows_var"), ptr(ptr(Ty::Int)));
        assert_eq!(t.resolved_var("main_r_var"), ptr(Ty::Int));
    }

    #[test]
    fn written_types_stay_as_written() {
        let t = infer(
            "fn get(pp: **int) -> *int { return *pp; }
             fn main() {
                 let a: *int = malloc(8), n: int = 0, any: *_ = malloc(8), s: string = \"x\";
                 int* p = a;
                 any[0] = &n;
                 n = 5;
             }",
        );
        assert_eq!(t.resolved_var("main_a_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("main_n_var"), Ty::Int);
        assert_eq!(t.resolved_var("main_p_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("main_s_var"), Ty::Str);
        assert_eq!(t.resolved_var("get_pp_var"), ptr(ptr(Ty::Int)));
        // `*_`: a pointer, to what is worked out
        assert_eq!(t.resolved_var("main_any_var"), ptr(ptr(Ty::Int)));
        assert_eq!(t.returns("get"), ptr(Ty::Int));
    }

    #[test]
    fn pointer_difference_is_an_int() {
        let t = infer("fn main() { let a = malloc(8), b = a + 1, d = b - a; }");
        assert_eq!(t.resolved_var("main_b_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("main_d_var"), Ty::Int);
    }
}

/// Type `t` as a generic's copy is named with it (`Map<[int;2],string>`: written out of its
/// tokens, see `generics::written`, so with no space in an array's type).
pub fn generic_arg(t: &Ty) -> String {
    t.name().replace("; ", ";")
}

/// Whether `e` is a lambda's own variable, or `*` before one (see `Types::lent_value`).
fn lambda_own(e: &Expr) -> bool {
    match e {
        Expr::Variable(v) => v.starts_with("__sf_lambda"),
        Expr::Unary { op: Token::Star, expr } => lambda_own(expr),
        _ => false,
    }
}

/// The copy of `arrays.sf`'s function for method `method` of an array of `element`s
/// (`array_reverse<int>`).
pub fn array_function(element: &Ty, method: &str) -> String {
    format!("array_{method}<{}>", generic_arg(element))
}
