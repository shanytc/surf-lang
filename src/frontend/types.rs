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
use super::{Expr, Heap, IRNode, Literal, PrintArg, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;
use std::collections::{HashMap, HashSet};

/// C library functions that give a double, and what they take: `d` a double (an int passed to
/// one becomes a double, as C's prototypes make it), `p` a pointer. `sqrt` takes `"d"`, `pow`
/// `"dd"`, `strtod` (a string and a pointer) `"pp"`.
pub fn c_double_function(name: &str) -> Option<&'static str> {
    Some(match name {
        "sqrt" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "exp" | "log" | "log10" | "floor"
        | "ceil" | "fabs" | "trunc" => "d",
        "pow" | "atan2" | "fmod" | "hypot" => "dd",
        "modf" => "dp",
        "strtod" => "pp",
        _ => return None,
    })
}

/// Nested pointers deeper than this are treated as pointers to ints (keeps inference finite).
const MAX_DEPTH: usize = 6;

#[derive(Debug, Clone, PartialEq)]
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
    /// a string: the address of its first byte (a `*u8` that `print` shows as text)
    Str,
    /// what a function without a return type gives, or what a `*void` points to
    Void,
    Ptr(Box<Ty>),
    /// a struct, by name
    Struct(String),
    /// a view of a struct that fits this trait (see `Type::Trait`)
    View(String),
    /// `n` values of a type, one after another (see `Type::Array`)
    Array(Box<Ty>, usize),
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
    /// a function of the program by that name, called as a method of its first argument:
    /// `x.double()` is `double(x)` (as in D and Nim)
    Function(String),
    /// nothing by that name
    Missing,
}

impl Ty {
    /// Pointers and strings: addresses.
    pub fn is_ptr(&self) -> bool {
        matches!(self, Ty::Ptr(_) | Ty::Str)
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
            Ty::Ptr(t) if t.is_record() => Some((**t).clone()),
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

    /// What a value of this type points to: a string's bytes, or an int if unknown or not a
    /// pointer.
    pub fn pointee(&self) -> Ty {
        match self {
            Ty::Ptr(t) => (**t).clone(),
            Ty::Str => Ty::U8,
            // an array's first element (C's `*a`)
            Ty::Array(e, _) => (**e).clone(),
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

    /// Whole numbers: ints and bytes (and what isn't known, which is an int).
    pub fn is_integer(&self) -> bool {
        matches!(self, Ty::Int | Ty::I8 | Ty::U8 | Ty::Unknown)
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
            Ty::Ptr(t) => Ty::Ptr(Box::new(t.resolved())),
            t => t.clone(),
        }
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
            Ty::Str => "string".to_string(),
            Ty::Void => "void".to_string(),
            Ty::Ptr(t) => format!("*{}", t.name()),
            Ty::Struct(name) | Ty::View(name) => name.clone(),
            Ty::Array(t, n) => format!("[{}; {n}]", t.name()),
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
            Type::Void => Ty::Void,
            Type::Pointer(inner) => Ty::ptr_to(Ty::from_declared(inner)),
            Type::Infer | Type::Auto => Ty::Unknown,
            Type::Struct(name) => Ty::Struct(name.clone()),
            Type::Trait(name) => Ty::View(name.clone()),
            Type::Array(inner, n) => Ty::Array(Box::new(Ty::from_declared(inner)), *n),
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
            Ty::Str => Type::String,
            Ty::Void => Type::Void,
            Ty::Ptr(t) => Type::Pointer(Box::new(t.declared())),
            Ty::Struct(name) => Type::Struct(name.clone()),
            Ty::View(name) => Type::Trait(name.clone()),
            Ty::Array(t, n) => Type::Array(Box::new(t.declared()), *n),
        }
    }

    /// The type of arithmetic on two numbers, as in C: a `float` if either is one, else an `f32`
    /// if either is one, else an int (bytes and characters count as ints).
    pub fn arith(a: &Ty, b: &Ty) -> Ty {
        if *a == Ty::Float || *b == Ty::Float {
            Ty::Float
        } else if *a == Ty::F32 || *b == Ty::F32 {
            Ty::F32
        } else {
            Ty::Int
        }
    }

    fn ptr_to(t: Ty) -> Ty {
        if t.depth() >= MAX_DEPTH { Ty::Ptr(Box::new(Ty::Unknown)) } else { Ty::Ptr(Box::new(t)) }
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
            // a struct (or view) stays one: anything else assigned with it is reported (typecheck)
            (a, _) if a.is_record() => a.clone(),
            (_, b) if b.is_record() => b.clone(),
            (Ty::Ptr(a), Ty::Ptr(b)) => Ty::ptr_to(a.join(b)),
            (Ty::Str, _) | (_, Ty::Str) => Ty::Str,
            (Ty::Ptr(p), _) | (_, Ty::Ptr(p)) => Ty::Ptr(p.clone()),
            (Ty::Void, t) | (t, Ty::Void) => t.clone(),
            (a, b) if a.is_float() || b.is_float() => Ty::arith(a, b),
            _ => Ty::Int,
        }
    }
}

/// Inferred types of every variable (by IR name) and every function's result.
#[derive(Debug, Default)]
pub struct Types {
    vars: HashMap<String, Ty>,
    /// variables whose whole type is written: inference leaves them alone
    fixed: HashSet<String>,
    returns: HashMap<String, Ty>,
    /// functions whose whole return type is written
    fixed_returns: HashSet<String>,
    /// IR names of each function's parameters, in order
    params: HashMap<String, Vec<String>>,
    /// `auto` variables and their initial values
    autos: HashMap<String, Expr>,
    changed: bool,
    /// the program's structs and traits
    defs: Defs,
    /// the types of fields made by assigning to them (Python's `self.x = x`, see `Field`), as
    /// worked out so far: (struct, field) -> type
    fields: HashMap<(String, String), Ty>,
}

impl Types {
    pub fn infer(nodes: &[IRNode]) -> Types {
        Types::infer_with_autos(nodes, HashMap::new())
    }

    /// Like `infer`, but each `auto` variable (in `autos`, with its initial value) gets the type
    /// of its initial value, whatever is assigned to it later; the type checker sees them this
    /// way. (Code generation can use `infer`: in a program that passes the checker, everything
    /// assigned to an `auto` variable has its type anyway.)
    pub fn infer_with_autos(nodes: &[IRNode], autos: HashMap<String, Expr>) -> Types {
        Types::infer_with(nodes, autos, &Defs::default())
    }

    /// Like `infer_with_autos`, for a program with structs and traits `defs`.
    pub fn infer_with(nodes: &[IRNode], autos: HashMap<String, Expr>, defs: &Defs) -> Types {
        let mut t = Types { autos, defs: defs.clone(), ..Types::default() };
        // (a field is the class's that declares it: one made from it has the same)
        for s in &defs.structs {
            for f in s.fields.iter().filter(|f| f.ty.has_holes()) {
                let owner = defs.field_owner(&s.name, &f.name).unwrap_or_else(|| s.name.clone());
                t.fields.insert((owner, f.name.clone()), Ty::Unknown);
            }
        }
        for n in nodes {
            if let IRNode::Function { name, params, return_type, body } = n {
                let scoped: Vec<String> = params.iter().map(|(p, _)| format!("{name}_{p}{VAR_NAME_EXTENSION}")).collect();
                for ((_, declared), var) in params.iter().zip(&scoped) {
                    t.declare(var, declared);
                }
                t.params.insert(name.clone(), scoped);
                t.returns.insert(name.clone(), Ty::from_declared(return_type));
                if !return_type.has_holes() {
                    t.fixed_returns.insert(name.clone());
                }
                t.declare_locals(body);
            }
            // global variables
            if let IRNode::VarDecl(locals) = n {
                for local in locals {
                    t.declare(&local.name, &local.ty);
                }
            }
        }

        let autos: Vec<(String, Expr)> = t.autos.iter().map(|(v, e)| (v.clone(), e.clone())).collect();
        for _ in 0..64 {
            t.changed = false;
            for (var, init) in &autos {
                let ty = t.of(init);
                t.set(var, ty);
            }
            for n in nodes {
                match n {
                    IRNode::Function { name, body, .. } => {
                        for stmt in body {
                            t.stmt(name, stmt);
                        }
                    }
                    IRNode::VarDecl(_) => t.stmt("", n),
                    _ => {}
                }
            }
            if !t.changed {
                break;
            }
        }
        // the fields' types, as worked out
        let owners: Vec<(usize, usize, String)> = t
            .defs
            .structs
            .iter()
            .enumerate()
            .flat_map(|(i, s)| s.fields.iter().enumerate().filter(|(_, f)| f.ty.has_holes()).map(move |(j, f)| (i, j, s.name.clone() + "." + &f.name)))
            .collect();
        for (i, j, _) in owners {
            let (strukt, field) = (t.defs.structs[i].name.clone(), t.defs.structs[i].fields[j].name.clone());
            let owner = t.defs.field_owner(&strukt, &field).unwrap_or_else(|| strukt.clone());
            if let Some(ty) = t.fields.get(&(owner, field)) {
                t.defs.structs[i].fields[j].ty = ty.resolved().declared();
            }
        }
        t
    }

    /// Field `field` of struct `strukt` (whose type is worked out) can hold a `t`.
    fn set_field(&mut self, strukt: &str, field: &str, t: Ty) {
        let owner = self.defs.field_owner(strukt, field).unwrap_or_else(|| strukt.to_string());
        let key = (owner, field.to_string());
        let Some(old) = self.fields.get(&key).cloned() else { return };
        let new = old.join(&t);
        if new != old {
            self.fields.insert(key, new);
            self.changed = true;
        }
    }

    fn declare(&mut self, var: &str, declared: &Type) {
        let ty = Ty::from_declared(declared);
        if ty != Ty::Unknown {
            self.vars.insert(var.to_string(), ty);
        }
        if !declared.has_holes() {
            self.fixed.insert(var.to_string());
        }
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
        self.drops(t, &mut Vec::new())
    }

    fn drops(&self, t: &Ty, seen: &mut Vec<String>) -> bool {
        match t {
            Ty::Struct(s) => {
                if seen.contains(s) {
                    return false;
                }
                seen.push(s.clone());
                self.defs.lineage(s).iter().any(|c| self.defs.methods.contains_key(&(c.to_string(), structs::DESTRUCTOR.to_string())))
                    || self.defs.strukt(s).is_some_and(|d| d.fields.iter().any(|f| self.drops(&Ty::from_declared(&f.ty), seen)))
            }
            Ty::Array(elem, n) => *n > 0 && self.drops(elem, seen),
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
            return Ty::Struct(shared.to_string());
        }
        a.join(b)
    }

    /// What `x.method(...)` calls when `x` has type `receiver`.
    pub fn method_target(&self, receiver: &Ty, method: &str) -> MethodTarget<'_> {
        match self.own_method(receiver, method) {
            // no method of its own: a function that takes it first
            MethodTarget::Missing if self.params.get(method).is_some_and(|params| !params.is_empty()) => MethodTarget::Function(method.to_string()),
            target => target,
        }
    }

    /// What `x.method(...)` calls among the methods of `receiver`, the type of `x`.
    fn own_method(&self, receiver: &Ty, method: &str) -> MethodTarget<'_> {
        match receiver.record() {
            Some(Ty::Struct(s)) => match self.defs.method(&s, method) {
                Some(m) => MethodTarget::Struct { strukt: s, method: m },
                None => match self.defs.inherited(&s, method) {
                    Some((interface, sig)) => MethodTarget::Inherited { strukt: s, interface, sig },
                    None => MethodTarget::Missing,
                },
            },
            // a view of a class: its methods (run for the class the value really is, see `lower`)
            Some(Ty::View(t)) if self.defs.strukt(&t).is_some() => match self.defs.method(&t, method) {
                Some(m) => MethodTarget::Struct { strukt: t, method: m },
                None => MethodTarget::Missing,
            },
            Some(Ty::View(t)) => match self.defs.trait_def(&t).and_then(|i| Some((i, i.methods.iter().find(|m| m.name == method)?))) {
                Some((interface, sig)) => MethodTarget::Dynamic { interface, sig },
                None => MethodTarget::Missing,
            },
            Some(Ty::Array(..)) if method == "len" => MethodTarget::Len,
            _ if receiver.is_number() && super::runtime::rust_method(method).is_some() => MethodTarget::Float,
            _ => MethodTarget::Missing,
        }
    }

    /// The type of field `field` of what `base` is (or points to), if it has one.
    pub fn field_type(&self, base: &Expr, field: &str) -> Option<Ty> {
        match self.of(base).record()? {
            // JavaScript's `a.length`
            Ty::Array(..) if field == "length" => Some(Ty::Int),
            Ty::Struct(name) => match self.fields.get(&(self.defs.field_owner(&name, field).unwrap_or(name.clone()), field.to_string())) {
                Some(ty) => Some(ty.clone()),
                None => self.defs.field_type(&name, field).map(|t| Ty::from_declared(&t)),
            },
            Ty::View(name) => self.defs.field_type(&name, field).map(|t| Ty::from_declared(&t)),
            _ => None,
        }
    }

    /// The IR names of a Surf function's parameters, in order.
    pub fn params_of(&self, func: &str) -> &[String] {
        self.params.get(func).map_or(&[], Vec::as_slice)
    }

    /// The types of a Surf function's parameters, in order (`None` for a C function).
    pub fn param_types(&self, func: &str) -> Option<Vec<Ty>> {
        self.params.get(func).map(|params| params.iter().map(|p| self.var(p).resolved()).collect())
    }

    /// Type of a variable (IR name).
    pub fn var(&self, name: &str) -> Ty {
        self.vars.get(name).cloned().unwrap_or(Ty::Unknown)
    }

    /// Type of a function's result (`Ty::Int` for C functions other than `malloc` and those
    /// that give a double, see [`c_double_function`]).
    pub fn returns(&self, func: &str) -> Ty {
        match self.returns.get(func) {
            Some(t) => t.clone(),
            None if func == "malloc" => Ty::ptr_to(Ty::Unknown),
            // Python's round() gives an int
            None if func == "round" => Ty::Int,
            None if c_double_function(func).is_some() => Ty::Float,
            None => Ty::Int,
        }
    }

    /// Type of an expression.
    pub fn of(&self, e: &Expr) -> Ty {
        match e {
            Expr::Literal(Literal::String(_)) => Ty::Str,
            Expr::Literal(Literal::Float(_)) => Ty::Float,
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
            Expr::Unary { op: Token::Star, expr } => self.of(expr).pointee(),
            Expr::Unary { op: Token::Minus | Token::Tilde, expr } if self.newtype_base(&self.of(expr)).is_some() => self.of(expr),
            Expr::Unary { op: Token::Minus, expr } if self.of(expr).is_float() => self.of(expr),
            Expr::Unary { .. } => Ty::Int,
            Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus | Token::Star | Token::Slash | Token::Percent | Token::IntDiv) => {
                let (l, r) = (self.of(left), self.of(right));
                if let Some(newtype) = self.newtype_side(&l, &r) {
                    return newtype; // `m * 2` is still `Meters`
                }
                match op {
                    // an array is a pointer to its first element here (C): `a + 1`, `a[i]`
                    Token::Plus | Token::Minus if matches!(l, Ty::Array(..)) => Ty::ptr_to(l.pointee()),
                    // the distance between two pointers, in elements
                    Token::Minus if l.is_ptr() && r.is_ptr() => Ty::Int,
                    Token::Plus | Token::Minus if l.is_ptr() => l,
                    Token::Plus if r.is_ptr() => r,
                    // `/` divides exactly, as in Python 3: `7 / 2` is 3.5; `div` gives an int
                    Token::Slash => match Ty::arith(&l, &r) {
                        Ty::F32 => Ty::F32,
                        _ => Ty::Float,
                    },
                    Token::IntDiv => Ty::Int,
                    _ if l.is_float() || r.is_float() => Ty::arith(&l, &r),
                    // the distance between two characters
                    Token::Minus if l == Ty::Char && r == Ty::Char => Ty::Int,
                    // a character moved by a number: 'a' + 2 is 'c'
                    Token::Plus | Token::Minus if l == Ty::Char && r.is_integer() => Ty::Char,
                    Token::Plus if r == Ty::Char && l.is_integer() => Ty::Char,
                    // bytes take part in arithmetic as ints (as in C)
                    _ => Ty::Int,
                }
            }
            // bits of a new type made from an int stay that type
            Expr::Binary { left, op: Token::Shl | Token::Shr | Token::Ampersand | Token::Pipe | Token::Caret, right }
                if self.newtype_side(&self.of(left), &self.of(right)).is_some() =>
            {
                self.newtype_side(&self.of(left), &self.of(right)).unwrap()
            }
            Expr::Binary { .. } | Expr::Chain { .. } => Ty::Int,
            Expr::Ternary { then, otherwise, .. } => self.of(then).join(&self.of(otherwise)),
            // abs(), min() and max() give their arguments' type
            Expr::Call { name, args } if super::runtime::typed_builtin(name) && !self.returns.contains_key(name) => {
                args.iter().map(|a| self.of(a)).fold(Ty::Unknown, |all, t| if all == Ty::Unknown { t } else { Ty::arith(&all, &t) }).resolved()
            }
            Expr::Call { name, .. } => self.returns(name),
            Expr::Field { base, field } => self.field_type(base, field).unwrap_or(Ty::Unknown),
            Expr::Method { receiver, method, args } => {
                let receiver_ty = self.of(receiver);
                match self.method_target(&receiver_ty, method) {
                    MethodTarget::Struct { method, .. } => self.returns(&method.function),
                    MethodTarget::Inherited { sig, .. } | MethodTarget::Dynamic { sig, .. } => Ty::from_declared(&sig.returns),
                    MethodTarget::Float => self.of(&super::runtime::float_method((**receiver).clone(), method, args.clone())),
                    MethodTarget::Len => Ty::Int,
                    MethodTarget::Function(function) => self.returns(&function),
                    MethodTarget::Missing => Ty::Unknown,
                }
            }
            Expr::Bind { body, .. } => self.of(body),
            // C++'s `auto p = new Point(...)`: a pointer to it
            Expr::StructLit { name: Some(name), heap: Heap::Yes, .. } => Ty::ptr_to(Ty::Struct(name.clone())),
            Expr::StructLit { name: Some(name), .. } => Ty::Struct(name.clone()),
            Expr::StructLit { name: None, .. } => Ty::Unknown,
            Expr::Bounds { index, .. } => self.of(index),
            Expr::ArrayLit { elems, len, elem, .. } => {
                let ty = match elem {
                    Some(t) => Ty::from_declared(t),
                    None => elems.iter().map(|e| self.of(e)).fold(Ty::Unknown, |all, t| self.common(&all, &t)),
                };
                Ty::Array(Box::new(ty), *len)
            }
        }
    }

    fn set(&mut self, var: &str, t: Ty) {
        if self.fixed.contains(var) {
            // a variable or parameter declared as a class, given a value of a class made from it,
            // is a view of the values it's given (`let b: Base = cpu;`)
            if let (Ty::Struct(base), Ty::Struct(class) | Ty::View(class)) = (self.var(var), &t)
                && base != *class
                && self.defs.is_made_from(class, &base)
            {
                self.vars.insert(var.to_string(), Ty::View(base));
                self.changed = true;
            }
            return;
        }
        let old = self.var(var);
        let new = old.join(&t);
        if new != old {
            self.vars.insert(var.to_string(), new);
            self.changed = true;
        }
    }

    fn set_return(&mut self, func: &str, t: Ty) {
        if self.fixed_returns.contains(func) {
            return;
        }
        let old = self.returns.get(func).cloned().unwrap_or(Ty::Unknown);
        let new = old.join(&t);
        if new != old {
            self.returns.insert(func.to_string(), new);
            self.changed = true;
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
            Expr::Call { name, .. } if self.returns.contains_key(name) => self.set_return(name, Ty::ptr_to(pointee)),
            _ => {}
        }
    }

    fn call(&mut self, name: &str, args: &[Expr]) {
        for a in args {
            self.expr(a);
        }
        if let Some(params) = self.params.get(name).cloned() {
            for (p, a) in params.iter().zip(args) {
                let t = self.of(a);
                self.set(p, t);
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Unary { op: Token::Star, expr } => {
                self.points_to(expr, Ty::Unknown);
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
            Expr::Call { name, args } => self.call(name, args),
            Expr::Field { base, .. } => self.expr(base),
            Expr::Method { receiver, method, args } => {
                self.expr(receiver);
                for a in args {
                    self.expr(a);
                }
                // the method's parameters after `self` get the arguments' types
                let receiver_ty = self.of(receiver);
                let function = match self.method_target(&receiver_ty, method) {
                    MethodTarget::Struct { method, .. } => Some(method.function.clone()),
                    // a function called as a method: its first parameter gets the value's type
                    MethodTarget::Function(function) => {
                        if let Some(first) = self.params.get(&function).and_then(|params| params.first().cloned()) {
                            self.set(&first, receiver_ty.clone());
                        }
                        Some(function)
                    }
                    _ => None,
                };
                if let Some(params) = function.and_then(|f| self.params.get(&f).cloned()) {
                    for (p, a) in params.iter().skip(1).zip(args) {
                        let t = self.of(a);
                        self.set(p, t);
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
                if *call && let Some(params) = self.params.get(&constructor).cloned() {
                    // `Point(1, 2)` calls the constructor: its parameters after `self` get the values' types
                    for (p, (_, a)) in params.iter().skip(1).zip(fields) {
                        let t = self.of(a);
                        self.set(p, t);
                    }
                    return;
                }
                // the values go into the fields (by name, or in order)
                let names: Vec<String> = self.defs.strukt(name).map(|s| s.fields.iter().map(|f| f.name.clone()).collect()).unwrap_or_default();
                for (i, (field, value)) in fields.iter().enumerate() {
                    let Some(field) = field.clone().or_else(|| names.get(i).cloned()) else { continue };
                    let t = self.of(value);
                    self.set_field(name, &field, t);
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
                    let t = match local.init {
                        Some(Literal::String(_)) => Ty::Str,
                        Some(Literal::Float(_)) => Ty::Float,
                        Some(Literal::Char(_)) => Ty::Char,
                        Some(Literal::Int(_)) => Ty::Int,
                        // no initial value: whatever is assigned later (0 is just a start)
                        None => continue,
                    };
                    self.set(&local.name, t);
                }
            }
            IRNode::Assign { name, value } => {
                self.expr(value);
                if !self.autos.contains_key(name) {
                    let t = self.of(value);
                    self.set(name, t);
                }
            }
            IRNode::Store { dst, value } => {
                self.expr(value);
                self.expr(dst);
                let t = self.of(value);
                if let Expr::Field { base, field } = dst
                    && let Some(Ty::Struct(strukt)) = self.of(base).record()
                {
                    self.set_field(&strukt, field, t.clone());
                }
                match dst {
                    // *a = v: a points to v's type
                    Expr::Unary { op: Token::Star, expr: address } => self.points_to(address, t),
                    // base[i] = v (or base + i): base points to v's type
                    Expr::Binary { left, op, .. } if matches!(op, Token::Plus | Token::Minus) => self.points_to(left, t),
                    other => self.points_to(other, t),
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
                let t = self.of(e);
                self.set_return(func, t);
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
        Ty::Ptr(Box::new(t))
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
        assert_eq!(t.resolved_var("main_s_var"), Ty::Str);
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
