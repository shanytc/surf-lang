//! Vectors: a few numbers of one type side by side, worked on lane by lane, as Rust's
//! `std::simd` and C's vector extension have them. Every way of writing them makes the same type:
//! `i32x4` (Rust's names), `Simd<i32, 4>` (Rust's generic one), and C's
//! `typedef int v4si __attribute__((vector_size(16)))`.
//!
//! A vector is made from its lanes (`i32x4(1, 2, 3, 4)`, or `[1, 2, 3, 4]` where one is wanted),
//! from one value in every lane (`i32x4(7)`, `i32x4::splat(7)`), or from an array or a pointer at
//! an index (`i32x8::load(a, i)`, `a.simd(i)`; `v.store(a, i)` writes one back). Arithmetic and the
//! operators on bits work lane by lane, as they do on each lane's type alone (an int's lanes wrap
//! around as ints do, a byte's as bytes do), with a number on either side standing for a vector of
//! it; comparisons give a mask: a vector of ints as wide as the lanes, -1 where the comparison
//! holds and 0 where it doesn't (`m.select(a, b)`, `m.any()`, `m.all()`). `v.sum()`, `v.min()` and
//! `v.max()` put the lanes together (a sum of floats adds them in order, from the first lane);
//! `v[i]` is a lane; `v.swizzle([3, 2, 1, 0])` picks lanes; `v.rotate_left(n)` moves them.
//!
//! What the program does with vectors is turned (`expand`, before `lower`) into what it does with
//! arrays: a vector is an array of its lanes, and each operation a call of a function made for
//! it, which works out each lane in turn as the same operation on that lane's type would. So
//! every target and level gives the same results, the same as one lane at a time does.

use crate::frontend::names::Name;
use std::borrow::Cow;

use super::structs::Defs;
use super::types::{Known, Ty, Types};
use super::PrintArg;
use crate::shared::VAR_NAME_EXTENSION;
use crate::fast::HashMap;
use super::{Expr, IRNode, Literal, Part, Token, Type};
use crate::diagnostics::{Diagnostic, Span};

/// The type of the lanes of a vector named `<lane>x<count>`, by the lane's name.
fn lane_named(name: &str) -> Option<Type> {
    Some(match name {
        "i8" => Type::I8,
        "u8" => Type::U8,
        "i16" => Type::I16,
        "u16" => Type::U16,
        "i32" => Type::Int,
        "u32" => Type::U32,
        "i64" => Type::I64,
        "u64" => Type::U64,
        "f32" => Type::F32,
        "f64" => Type::Float,
        _ => return None,
    })
}

/// A lane's type as a vector's name says it: `i32`, `f64`, ...
pub fn lane_name(lane: &Type) -> &'static str {
    match lane {
        Type::I8 => "i8",
        Type::U8 => "u8",
        Type::I16 => "i16",
        Type::U16 => "u16",
        Type::Int => "i32",
        Type::U32 => "u32",
        Type::I64 => "i64",
        Type::U64 => "u64",
        Type::F32 => "f32",
        Type::Float => "f64",
        _ => "?",
    }
}

/// The bytes of a lane of type `lane`, if vectors have lanes of that type.
pub fn lane_bytes(lane: &Type) -> Option<usize> {
    Some(match lane {
        Type::I8 | Type::U8 => 1,
        Type::I16 | Type::U16 => 2,
        Type::Int | Type::U32 | Type::F32 => 4,
        Type::I64 | Type::U64 | Type::Float => 8,
        _ => return None,
    })
}

/// Whether `lanes` lanes of type `lane` make a vector: 2 to 64 of them, a power of two, in at most
/// 512 bits (AVX-512's registers).
pub fn fits(lane: &Type, lanes: usize) -> bool {
    lane_bytes(lane).is_some_and(|bytes| lanes.is_power_of_two() && (2..=64).contains(&lanes) && bytes * lanes <= 64)
}

/// The vector type named `name` (`i32x4`, `f64x2`, `u8x16`), if it's one.
pub fn named(name: &str) -> Option<Type> {
    let (lane, count) = name.split_once('x')?;
    let lane = lane_named(lane)?;
    let lanes: usize = count.parse().ok()?;
    (lanes.to_string() == count && fits(&lane, lanes)).then(|| Type::Vector(Box::new(lane), lanes))
}

/// The name of the vector type of `lanes` lanes of type `lane`: `i32x4`.
pub fn type_name(lane: &Type, lanes: usize) -> String {
    format!("{}x{lanes}", lane_name(lane))
}

/// The type of a mask's lanes for a vector with lanes of type `lane`: a signed int as wide.
pub fn mask_lane(lane: &Type) -> Type {
    match lane_bytes(lane) {
        Some(1) => Type::I8,
        Some(2) => Type::I16,
        Some(8) => Type::I64,
        _ => Type::Int,
    }
}

/// The type of the lanes `v.to_bits()` gives for a vector with lanes of type `lane`: an unsigned
/// int as wide.
pub fn bits_lane(lane: &Type) -> Type {
    match lane_bytes(lane) {
        Some(1) => Type::U8,
        Some(2) => Type::U16,
        Some(8) => Type::U64,
        _ => Type::U32,
    }
}

/// Whether `op` compares.
pub fn comparison(op: &Token) -> bool {
    matches!(op, Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual)
}

/// The type of what a call named `name` makes, if it makes a vector: `i32x4(...)`,
/// `i32x4::splat(x)`, `i32x4::load(a, i)`, `u32x4::from_bits(v)`.
pub fn made(name: &str) -> Option<Type> {
    let ty = name.strip_suffix("::splat").or_else(|| name.strip_suffix("::load")).or_else(|| name.strip_suffix("::from_bits")).unwrap_or(name);
    named(ty)
}

/// The mask a comparison of vectors of type `v` gives (see `mask_lane`).
pub fn mask_of(v: &Ty) -> Ty {
    match v {
        Ty::Vector(lane, n) => Ty::Vector(super::names::kept(Ty::from_declared(&mask_lane(&lane.declared()))), *n),
        other => other.clone(),
    }
}

/// What method `method` of a vector of type `v` gives, with arguments `args` (`of` says what an
/// expression is), if it's one of a vector's.
pub fn method_type(v: &Ty, method: &str, args: &[Expr], of: &dyn Fn(&Expr) -> Ty) -> Option<Ty> {
    let Ty::Vector(lane, n) = v else { return None };
    Some(match (method, args.len()) {
        ("sum" | "min" | "max", 0) => (**lane).clone(),
        ("min" | "max", 1) | ("abs", 0) | ("rotate_left" | "rotate_right", 1) => v.clone(),
        ("select", 2) => of(&args[0]),
        ("any" | "all", 0) => Ty::Bool,
        ("to_bits", 0) => Ty::Vector(super::names::kept(Ty::from_declared(&bits_lane(&lane.declared()))), *n),
        ("swizzle", 1) => match &args[0] {
            Expr::ArrayLit { len, .. } => Ty::Vector(lane, *len),
            _ => return None,
        },
        ("store", 2) => Ty::Void,
        ("len", 0) => Ty::Int,
        _ => return None,
    })
}

/// Whether the program `nodes` (with structs `defs`) has vectors: one is declared, or made.
pub fn used(nodes: &[IRNode], defs: &Defs) -> bool {
    if let Some(known) = defs.vectors {
        return known;
    }
    fn typed(ty: &Type) -> bool {
        match ty {
            Type::Int | Type::Float | Type::F32 | Type::String | Type::Char | Type::I8 | Type::U8 | Type::Bool | Type::Void | Type::Infer => false,
            Type::Pointer(inner) | Type::Array(inner, _) => typed(inner),
            ty => format!("{ty:?}").contains("Vector("),
        }
    }
    let named = |name: &str| name == "simd" || name.contains("Vector(") || made(name).is_some();
    let found = crate::fast::any(nodes, |n| {
        let found = std::cell::Cell::new(false);
        let add = |it: bool| found.set(found.get() || it);
        super::optimize::visit(
            std::slice::from_ref(n),
            &mut |n| match n {
                IRNode::Function { params, return_type, .. } => add(typed(return_type) || params.iter().any(|(_, t)| typed(t))),
                IRNode::VarDecl(locals) => add(locals.iter().any(|l| typed(&l.ty))),
                IRNode::Call { name, .. } => add(named(name)),
                _ => {}
            },
            &mut |e| match e {
                Expr::Call { name, .. } | Expr::Method { method: name, .. } | Expr::Literal(Literal::String(name)) => add(named(name)),
                Expr::Cast { ty, .. } | Expr::Sizeof(ty) => add(typed(ty)),
                Expr::ArrayLit { elem: Some(ty), .. } => add(typed(ty)),
                _ => {}
            },
        );
        found.get()
    });
    found || defs.structs.iter().any(|s| s.fields.iter().any(|f| matches!(f.ty, Type::Vector(..))))
}

/// The vector `a.simd(i)` gives for an array or pointer `a` of type `t`: 16 bytes of its lanes.
pub fn simd_of(t: &Ty) -> Option<Ty> {
    let lane = match t {
        Ty::Array(lane, _) | Ty::Ptr(lane) => lane.declared(),
        _ => return None,
    };
    let bytes = lane_bytes(&lane)?;
    Some(Ty::Vector(super::names::kept(Ty::from_declared(&lane)), 16 / bytes))
}

/// Whether `t` is a mask (or any vector of signed ints, which a mask is).
fn is_mask(t: &Ty) -> bool {
    matches!(t, Ty::Vector(lane, _) if matches!(**lane, Ty::I8 | Ty::I16 | Ty::Int | Ty::I64))
}

/// The type checker's look at `receiver.method(args)` where the receiver is of type `t`: `None`
/// if it's not a vector's (nor `a.simd(i)`), else what's wrong with it, if anything (`span` is
/// where the method's name is, `call` the whole call).
pub fn check_method(t: &Ty, method: &str, args: &[(Expr, Span)], span: Span, call: Span, of: &dyn Fn(&Expr) -> Ty) -> Option<Result<(), Diagnostic>> {
    let takes = |n: usize, example: &str| -> Result<(), Diagnostic> {
        if args.len() == n {
            Ok(())
        } else {
            Err(Diagnostic::error(format!("`.{method}()` takes {n} value{} but {} given", if n == 1 { "" } else { "s" }, args.len()))
                .label(call, format!("{} given", args.len()))
                .help(format!("for example `{example}`")))
        }
    };
    let whole = |(e, at): &(Expr, Span), what: &str| -> Result<(), Diagnostic> {
        let found = of(e);
        if found.is_integer() || found == Ty::Unknown {
            Ok(())
        } else {
            Err(Diagnostic::error(format!("{what} must be a whole number")).label(*at, format!("a `{}`", found.name())))
        }
    };
    let place = |(e, at): &(Expr, Span), lane: &Ty| -> Result<(), Diagnostic> {
        match of(e) {
            Ty::Array(l, _) | Ty::Ptr(l) if *l == *lane || *l == Ty::Unknown => Ok(()),
            Ty::Unknown => Ok(()),
            other => Err(Diagnostic::error(format!("this vector's lanes go to an array (or a pointer) of `{}`", lane.name()))
                .label(*at, format!("a `{}`", other.name()))),
        }
    };
    if method == "simd" && !matches!(t, Ty::Vector(..)) {
        simd_of(t)?;
        return Some(takes(1, "a.simd(i)").and_then(|_| whole(&args[0], "where the lanes start")));
    }
    let Ty::Vector(lane, n) = t else { return None };
    let name = t.name();
    let same = |(e, at): &(Expr, Span)| -> Result<(), Diagnostic> {
        let found = of(e);
        if found == *t || found == Ty::Unknown {
            Ok(())
        } else {
            Err(Diagnostic::error(format!("expected `{name}`, found `{}`", found.name())).label(*at, "not the same vector type"))
        }
    };
    Some(match method {
        "any" | "all" if !is_mask(t) => Err(Diagnostic::error(format!("`.{method}()` is a mask's")).label(span, "not a mask").help("a comparison of vectors gives a mask: `(a > b).any()`")),
        "sum" | "any" | "all" | "abs" | "to_bits" | "len" => takes(0, &format!("v.{method}()")),
        "min" | "max" if args.is_empty() => Ok(()),
        "min" | "max" => takes(1, &format!("v.{method}(w)")).and_then(|_| same(&args[0])),
        "rotate_left" | "rotate_right" => takes(1, &format!("v.{method}(1)")).and_then(|_| whole(&args[0], "how far the lanes move")),
        "store" => takes(2, "v.store(a, i)").and_then(|_| place(&args[0], lane)).and_then(|_| whole(&args[1], "where the lanes go")),
        "select" => takes(2, "mask.select(a, b)").and_then(|_| {
            if !is_mask(t) {
                return Err(Diagnostic::error(format!("`.select()` is a mask's, and `{name}` isn't one")).label(span, "not a mask").help("a comparison of vectors gives a mask: `(a > b).select(a, b)`"));
            }
            for (e, at) in args {
                match of(e) {
                    Ty::Vector(_, m) if m == *n => {}
                    Ty::Unknown => {}
                    other => return Err(Diagnostic::error(format!("the mask has {n} lanes, and this isn't a vector of {n}")).label(*at, format!("a `{}`", other.name()))),
                }
            }
            let (first, second) = (of(&args[0].0), of(&args[1].0));
            if first != second && first != Ty::Unknown && second != Ty::Unknown {
                return Err(Diagnostic::error("`.select()` picks from two vectors of the same type").label(args[1].1, format!("a `{}`, the first is a `{}`", second.name(), first.name())));
            }
            Ok(())
        }),
        "swizzle" => takes(1, "v.swizzle([3, 2, 1, 0])").and_then(|_| match &args[0].0 {
            Expr::ArrayLit { elems, repeat: false, .. } if elems.iter().all(|e| matches!(e, Expr::Literal(Literal::Int(k)) if (0..*n as i64).contains(k))) => Ok(()),
            _ => Err(Diagnostic::error("`.swizzle()` takes the lanes it picks, written as numbers").label(args[0].1, format!("not an array of numbers from 0 to {}", n - 1)).help("for example `v.swizzle([3, 2, 1, 0])`")),
        }),
        _ => Err(Diagnostic::error(format!("no function `{method}` to call on `{name}`"))
            .label(span, "not a vector's")
            .help("a vector's functions are `sum`, `min`, `max`, `abs`, `rotate_left`, `rotate_right`, `swizzle`, `to_bits`, `store` and `len`; a mask's also `select`, `any` and `all`")),
    })
}

// ---------------------------------------------------------------------------------------------
// what the program does with vectors, as what it does with arrays

/// The functions of the program by name: what each takes and gives (see `lower::Functions`).
type Functions = HashMap<Name, (Vec<(Name, Type)>, Type)>;

/// `ty` with every vector in it an array of its lanes.
fn arrays(ty: &Type) -> Type {
    match ty {
        Type::Vector(lane, n) => Type::Array(lane.clone(), *n),
        Type::Array(inner, n) => Type::Array(Box::new(arrays(inner)), *n),
        Type::Pointer(inner) => Type::Pointer(Box::new(arrays(inner))),
        Type::Cell(inner) => Type::Cell(Box::new(arrays(inner))),
        Type::Function(params, result) => Type::Function(params.iter().map(arrays).collect(), Box::new(arrays(result))),
        other => other.clone(),
    }
}

fn int(n: i64) -> Expr {
    Expr::Literal(Literal::Int(n))
}

fn var(name: &str) -> Expr {
    Expr::Variable(name.into())
}

fn bin(left: Expr, op: Token, right: Expr) -> Expr {
    Expr::Binary { left: Part::new(left), op, right: Part::new(right) }
}

fn cast(e: Expr, ty: &Type) -> Expr {
    Expr::Cast { expr: Part::new(e), ty: ty.clone() }
}

fn call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call { name: name.into(), args }
}

/// Element `k` of array (or pointer) `a`, unchecked: `*(a + k)`.
fn element(a: Expr, k: Expr) -> Expr {
    Expr::Unary { op: Token::Star, expr: Part::new(bin(a, Token::Plus, k)) }
}

/// The lanes of a vector type (`Ty` or `Type`) as a `Type`, and how many.
fn parts(t: &Ty) -> (Type, usize) {
    match t {
        Ty::Vector(lane, n) => (lane.declared(), *n),
        _ => unreachable!("only vectors have lanes"),
    }
}

/// Turns vectors into arrays (see the module's documentation).
struct Expand<'t> {
    types: &'t Types,
    functions: Functions,
    /// the functions made, in order
    made: Vec<IRNode>,
    /// the functions made for a place in the program (a division, a load, a store), counted
    sites: usize,
}

/// The program `nodes` (with functions `functions` and structs `defs`) with its vectors turned into
/// arrays, and what's done with them into calls of functions made for it.
pub fn expand<'a>(nodes: Vec<IRNode>, functions: &'a Functions, defs: &'a Defs, known: &mut Known) -> (Vec<IRNode>, Cow<'a, Functions>, Cow<'a, Defs>) {
    if !used(&nodes, defs) {
        return (nodes, Cow::Borrowed(functions), Cow::Borrowed(defs));
    }
    known.forget();
    let types = Types::infer_with(&nodes, HashMap::default(), defs);
    let mut x = Expand { types: &types, functions: functions.clone(), made: Vec::new(), sites: 0 };
    for (_, (params, result)) in x.functions.iter_mut() {
        for (_, ty) in params.iter_mut() {
            *ty = arrays(ty);
        }
        *result = arrays(result);
    }
    let mut out: Vec<IRNode> = nodes.iter().map(|n| x.node(n)).collect();
    out.append(&mut x.made);
    let mut defs = Defs { vectors: None, ..defs.clone() };
    for s in &mut defs.structs {
        for f in &mut s.fields {
            f.ty = arrays(&f.ty);
        }
    }
    for e in &mut defs.enums {
        for v in &mut e.variants {
            for f in &mut v.fields {
                f.ty = arrays(&f.ty);
            }
        }
    }
    (out, Cow::Owned(x.functions), Cow::Owned(defs))
}

impl Expand<'_> {
    fn nodes(&mut self, nodes: &[IRNode]) -> Vec<IRNode> {
        nodes.iter().map(|n| self.node(n)).collect()
    }

    fn node(&mut self, node: &IRNode) -> IRNode {
        match node {
            IRNode::Function { name, params, return_type, body } => IRNode::Function {
                name: name.clone(),
                params: params.iter().map(|(p, t)| (p.clone(), arrays(t))).collect(),
                return_type: arrays(return_type),
                body: self.nodes(body),
            },
            IRNode::VarDecl(locals) => IRNode::VarDecl(locals.iter().map(|l| crate::frontend::ir::Local { ty: arrays(&l.ty), ..l.clone() }).collect()),
            IRNode::Assign { name, value } => IRNode::Assign { name: name.clone(), value: self.expr(value) },
            IRNode::Print { args, newline } => IRNode::Print {
                args: args
                    .iter()
                    .map(|a| match a {
                        PrintArg::Expr(e) => PrintArg::Expr(self.expr(e)),
                        other => other.clone(),
                    })
                    .collect(),
                newline: *newline,
            },
            IRNode::Loop { cond, body, step } => IRNode::Loop { cond: cond.as_ref().map(|c| self.expr(c)), body: self.nodes(body), step: self.nodes(step) },
            IRNode::If { cond, then_branch, else_branch } => IRNode::If {
                cond: self.expr(cond),
                then_branch: self.nodes(then_branch),
                else_branch: else_branch.as_ref().map(|b| self.nodes(b)),
            },
            IRNode::Call { name, args } => IRNode::Call { name: name.clone(), args: args.iter().map(|a| self.expr(a)).collect() },
            IRNode::Return(value) => IRNode::Return(value.as_ref().map(|v| self.expr(v))),
            IRNode::Eval(e) => IRNode::Eval(self.expr(e)),
            IRNode::Store { dst, value } => IRNode::Store { dst: self.expr(dst), value: self.expr(value) },
            IRNode::Break(_) | IRNode::Continue(_) => node.clone(),
        }
    }

    /// `e`, with its vectors arrays.
    fn expr(&mut self, e: &Expr) -> Expr {
        if let Some(done) = self.vector(e) {
            return done;
        }
        let mut out = e.clone();
        match &mut out {
            Expr::Cast { ty, .. } | Expr::Sizeof(ty) => *ty = arrays(ty),
            Expr::ArrayLit { elem: Some(ty), .. } => *ty = Box::new(arrays(ty)),
            _ => {}
        }
        let originals = super::optimize::children(e);
        for (slot, original) in super::optimize::children_mut(&mut out).zip(originals) {
            *slot = self.expr(original);
        }
        out
    }

    fn is_vector(&self, e: &Expr) -> bool {
        matches!(self.types.of(e), Ty::Vector(..))
    }

    /// `e` as what's done with arrays, if it's something done with vectors.
    fn vector(&mut self, e: &Expr) -> Option<Expr> {
        match e {
            // a lane, `v[i]`: an array's element as it is
            Expr::Binary { right, .. } if matches!(**right, Expr::Bounds { .. }) => None,
            Expr::Binary { left, op, right } if !matches!(op, Token::AndAnd | Token::OrOr) && (self.is_vector(left) || self.is_vector(right)) => {
                Some(self.operator(left, op, right, None))
            }
            // a division (where it's written, for the error when a lane divides by zero)
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } if self.is_vector(left) || self.is_vector(right) => Some(self.operator(left, op, right, Some(at))),
                Expr::Call { name, args } if name.ends_with("::load") => {
                    let v = Ty::from_declared(&made(name)?);
                    Some(self.load(&v, &args[0], &args[1], at))
                }
                Expr::Method { receiver, method, args } if method == "simd" && !self.is_vector(receiver) => {
                    let v = simd_of(&self.types.of(receiver))?;
                    Some(self.load(&v, receiver, &args[0], at))
                }
                Expr::Method { receiver, method, args } if method == "store" && self.is_vector(receiver) => Some(self.store(receiver, &args[0], &args[1], at)),
                // (a method of something else by that name: as it is, without the place)
                Expr::Method { method, .. } if matches!(method.as_str(), "simd" | "store") => Some(self.expr(expr)),
                _ => None,
            },
            Expr::Unary { op: op @ (Token::Minus | Token::Tilde), expr } if self.is_vector(expr) => {
                let v = self.types.of(expr);
                let (lane, n) = parts(&v);
                let name = format!("__sf_v{}_{}", if *op == Token::Minus { "neg" } else { "not" }, v.name());
                let op = op.clone();
                self.lanewise(&name, &[("a", &v)], &lane, n, &|k| Expr::Unary { op: op.clone(), expr: Part::new(element(var("a"), k)) });
                let value = self.expr(expr);
                Some(call(&name, vec![value]))
            }
            Expr::Cast { expr, ty: Type::Vector(to, n) } if self.is_vector(expr) => {
                let from = self.types.of(expr);
                let target = Ty::Vector(super::names::kept(Ty::from_declared(to)), *n);
                let name = format!("__sf_vas_{}_{}", from.name(), target.name());
                let to = (**to).clone();
                self.lanewise(&name, &[("a", &from)], &to, *n, &|k| cast(element(var("a"), k), &to));
                let value = self.expr(expr);
                Some(call(&name, vec![value]))
            }
            Expr::Call { name, args } if made(name).is_some() => {
                let v = Ty::from_declared(&made(name)?);
                let (lane, n) = parts(&v);
                if let Some(ty) = name.strip_suffix("::from_bits") {
                    let from = self.types.of(&args[0]);
                    let value = self.expr(&args[0]);
                    return Some(self.bits(&from, &Ty::from_declared(&named(ty)?), value));
                }
                if args.len() == n && !name.ends_with("::splat") {
                    let elems = args.iter().map(|a| cast(self.expr(a), &lane)).collect();
                    return Some(Expr::ArrayLit { elems, len: n, repeat: false, elem: Some(Box::new(lane)), at: 0 });
                }
                let value = self.expr(&args[0]);
                Some(self.splat(&v, value))
            }
            Expr::Method { receiver, method, args } if self.is_vector(receiver) => Some(self.method(receiver, method, args)),
            // `abs(v)`, `max(v, w)` (also `v.abs()`, `v.max(w)`): a vector's own; other
            // functions of numbers lane by lane
            Expr::Call { name, args } if lanewise_function(name) && args.first().is_some_and(|a| self.is_vector(a)) => match (name.as_str(), args.len()) {
                ("abs", 1) | ("min" | "max", 2) => Some(self.method(&args[0], name, &args[1..])),
                _ => Some(self.function_of_lanes(name, args)),
            },
            _ => None,
        }
    }

    /// A function named `name` (made once) that takes `params` and gives `result`, its body made
    /// by `body` (which names each parameter as the function does).
    fn function(&mut self, name: &str, params: &[(&str, Type)], result: Type, body: &dyn Fn(&dyn Fn(&str) -> String) -> Vec<IRNode>) {
        if self.functions.contains_key(name) {
            return;
        }
        let params: Vec<(Name, Type)> = params.iter().map(|(p, t)| ((*p).into(), arrays(t))).collect();
        self.functions.insert(name.into(), (params.clone(), arrays(&result)));
        let scoped = |v: &str| format!("{name}_{v}{VAR_NAME_EXTENSION}");
        let body = body(&scoped);
        self.made.push(IRNode::Function { name: name.into(), params, return_type: arrays(&result), body });
    }

    /// A function `name` taking vectors (`params`, each with its type) that gives a vector of `n`
    /// lanes of type `lane`: each lane `k` what `lane_of` makes of it, from the parameters' lanes
    /// (named as written: `a`, `b`, ...).
    fn lanewise(&mut self, name: &str, params: &[(&str, &Ty)], lane: &Type, n: usize, lane_of: &dyn Fn(Expr) -> Expr) {
        let declared: Vec<(&str, Type)> = params.iter().map(|(p, t)| (*p, t.declared())).collect();
        let names: Vec<&str> = params.iter().map(|(p, _)| *p).collect();
        let result = Type::Vector(Box::new(lane.clone()), n);
        self.function(name, &declared, result.clone(), &|scoped| {
            let (r, k) = (scoped("r"), scoped("k"));
            // (the parameters as the function names them)
            let rename = |e: Expr| rename_vars(e, &names, scoped);
            let value = rename(lane_of(var(&k)));
            let mut body = vec![
                IRNode::VarDecl(vec![local(&r, arrays(&result)), local_int(&k)]),
            ];
            body.push(counting(&k, n, vec![IRNode::Store { dst: element(var(&r), var(&k)), value: cast(value, lane) }]));
            body.push(IRNode::Return(Some(var(&r))));
            body
        });
    }

    /// A vector of type `v` with `value` (lowered) in every lane.
    fn splat(&mut self, v: &Ty, value: Expr) -> Expr {
        let (lane, n) = parts(v);
        let name = format!("__sf_vsplat_{}", v.name());
        let declared = lane.clone();
        self.function(&name, &[("x", declared)], arrays(&Type::Vector(Box::new(lane.clone()), n)), &|scoped| {
            let (r, k, x) = (scoped("r"), scoped("k"), scoped("x"));
            vec![
                IRNode::VarDecl(vec![local(&r, Type::Array(Box::new(lane.clone()), n)), local_int(&k)]),
                counting(&k, n, vec![IRNode::Store { dst: element(var(&r), var(&k)), value: var(&x) }]),
                IRNode::Return(Some(var(&r))),
            ]
        });
        call(&name, vec![value])
    }

    /// `left op right`, at least one a vector (a number on the other side stands for a vector
    /// of it); `at` is where a division is written.
    fn operator(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&Name>) -> Expr {
        let (lt, rt) = (self.types.of(left), self.types.of(right));
        let v = if matches!(lt, Ty::Vector(..)) { lt.clone() } else { rt.clone() };
        let (lane, n) = parts(&v);
        let mut l = self.expr(left);
        let mut r = self.expr(right);
        if !matches!(lt, Ty::Vector(..)) {
            l = self.splat(&v, l);
        }
        if !matches!(rt, Ty::Vector(..)) {
            r = self.splat(&v, r);
        }
        // (an int vector divides as ints do: toward zero)
        let float = matches!(lane, Type::Float | Type::F32);
        let op = match op {
            Token::Slash if !float => Token::IntDiv,
            other => other.clone(),
        };
        let word = match op {
            Token::Plus => "add",
            Token::Minus => "sub",
            Token::Star => "mul",
            Token::Slash | Token::IntDiv => "div",
            Token::Percent => "rem",
            Token::Ampersand => "and",
            Token::Pipe => "or",
            Token::Caret => "xor",
            Token::Shl => "shl",
            Token::Shr => "shr",
            Token::Less => "lt",
            Token::LessEqual => "le",
            Token::Greater => "gt",
            Token::GreaterEqual => "ge",
            Token::EqualEqual => "eq",
            _ => "ne",
        };
        let mut name = format!("__sf_v{word}_{}", v.name());
        if at.is_some() {
            self.sites += 1;
            name = format!("{name}_{}", self.sites);
        }
        let at = at.cloned();
        if comparison(&op) {
            let mask = mask_lane(&lane);
            self.lanewise(&name, &[("a", &v), ("b", &v)], &mask, n, &|k| Expr::Ternary {
                cond: Part::new(bin(element(var("a"), k.clone()), op.clone(), element(var("b"), k))),
                then: Part::new(int(-1)),
                otherwise: Part::new(int(0)),
            });
        } else {
            self.lanewise(&name, &[("a", &v), ("b", &v)], &lane, n, &|k| {
                let value = bin(element(var("a"), k.clone()), op.clone(), element(var("b"), k));
                match &at {
                    Some(at) => Expr::At { expr: Part::new(value), at: at.clone() },
                    None => value,
                }
            });
        }
        call(&name, vec![l, r])
    }

    /// The bits of vector `value` (of type `from`, lowered) as a vector of type `to`, as big.
    fn bits(&mut self, from: &Ty, to: &Ty, value: Expr) -> Expr {
        let name = format!("__sf_vbits_{}_{}", from.name(), to.name());
        let (to_lane, n) = parts(to);
        let bytes = lane_bytes(&to_lane).unwrap_or(1) * n;
        let to_type = Type::Vector(Box::new(to_lane), n);
        self.function(&name, &[("a", from.declared())], to_type.clone(), &|scoped| {
            let (r, a) = (scoped("r"), scoped("a"));
            let address = |v: &str| cast(Expr::Unary { op: Token::Ampersand, expr: Part::new(var(v)) }, &Type::Pointer(Box::new(Type::U8)));
            vec![
                IRNode::VarDecl(vec![local(&r, arrays(&to_type))]),
                IRNode::Eval(call(super::lower::COPY, vec![address(&r), address(&a), int(bytes as i64)])),
                IRNode::Return(Some(var(&r))),
            ]
        });
        call(&name, vec![value])
    }

    /// A vector of type `v` read from array (or pointer) `from`, from index `index` on (`at`: where
    /// it's written, for the error when a lane is past the array's end).
    fn load(&mut self, v: &Ty, from: &Expr, index: &Expr, at: &str) -> Expr {
        let (lane, n) = parts(v);
        let source = self.types.of(from);
        let len = match &source {
            Ty::Array(_, len) => Some(*len),
            _ => None,
        };
        self.sites += 1;
        let name = format!("__sf_vload_{}_{}", v.name(), self.sites);
        let pointer = Type::Pointer(Box::new(lane.clone()));
        let at = at.to_string();
        self.function(&name, &[("p", pointer), ("i", Type::Int)], Type::Vector(Box::new(lane.clone()), n), &|scoped| {
            let (r, k, p, i) = (scoped("r"), scoped("k"), scoped("p"), scoped("i"));
            let index = bin(var(&i), Token::Plus, var(&k));
            let place = match len {
                Some(len) => element(var(&p), call(super::lower::INDEX, vec![index, int(len as i64), Expr::Literal(Literal::String(at.as_str().into()))])),
                None => Expr::Unary { op: Token::Star, expr: Part::new(bin(var(&p), Token::Plus, Expr::Bounds { index: Part::new(index), at: at.as_str().into() })) },
            };
            let mut body = vec![IRNode::VarDecl(vec![local(&r, Type::Array(Box::new(lane.clone()), n)), local_int(&k)])];
            // (a pointer: checked not to be null, as `p[i]` is)
            if len.is_none() {
                body.push(IRNode::Eval(call(super::lower::NONNULL, vec![var(&p), Expr::Literal(Literal::String(at.as_str().into()))])));
            }
            body.push(counting(&k, n, vec![IRNode::Store { dst: element(var(&r), var(&k)), value: place }]));
            body.push(IRNode::Return(Some(var(&r))));
            body
        });
        let (from, index) = (self.expr(from), self.expr(index));
        call(&name, vec![from, index])
    }

    /// `v.store(to, index)`: vector `v`'s lanes written into array (or pointer) `to` from index
    /// `index` on (`at`: where it's written).
    fn store(&mut self, v: &Expr, to: &Expr, index: &Expr, at: &str) -> Expr {
        let vt = self.types.of(v);
        let (lane, n) = parts(&vt);
        let len = match self.types.of(to) {
            Ty::Array(_, len) => Some(len),
            _ => None,
        };
        self.sites += 1;
        let name = format!("__sf_vstore_{}_{}", vt.name(), self.sites);
        let pointer = Type::Pointer(Box::new(lane.clone()));
        let at = at.to_string();
        self.function(&name, &[("v", vt.declared()), ("p", pointer), ("i", Type::Int)], Type::Void, &|scoped| {
            let (k, v, p, i) = (scoped("k"), scoped("v"), scoped("p"), scoped("i"));
            let index = bin(var(&i), Token::Plus, var(&k));
            let place = match len {
                Some(len) => element(var(&p), call(super::lower::INDEX, vec![index, int(len as i64), Expr::Literal(Literal::String(at.as_str().into()))])),
                None => Expr::Unary { op: Token::Star, expr: Part::new(bin(var(&p), Token::Plus, Expr::Bounds { index: Part::new(index), at: at.as_str().into() })) },
            };
            let mut body = vec![IRNode::VarDecl(vec![local_int(&k)])];
            if len.is_none() {
                body.push(IRNode::Eval(call(super::lower::NONNULL, vec![var(&p), Expr::Literal(Literal::String(at.as_str().into()))])));
            }
            body.push(counting(&k, n, vec![IRNode::Store { dst: place, value: element(var(&v), var(&k)) }]));
            body
        });
        let (value, to, index) = (self.expr(v), self.expr(to), self.expr(index));
        call(&name, vec![value, to, index])
    }

    /// Function `name` of numbers called with `args`, the first a vector (and any other a vector
    /// of its type, or a number): lane by lane.
    fn function_of_lanes(&mut self, name: &str, args: &[Expr]) -> Expr {
        let v = self.types.of(&args[0]);
        let (lane, n) = parts(&v);
        let fname = format!("__sf_vf_{name}_{}", v.name());
        let params: Vec<(Name, Ty)> = (0..args.len()).map(|i| (format!("x{i}").into(), v.clone())).collect();
        let borrowed: Vec<(&str, &Ty)> = params.iter().map(|(p, t)| (p.as_str(), t)).collect();
        let function = name.to_string();
        let count = args.len();
        self.lanewise(&fname, &borrowed, &lane, n, &|k| call(&function, (0..count).map(|i| element(var(&format!("x{i}")), k.clone())).collect()));
        let mut values = Vec::new();
        for a in args {
            let value = self.expr(a);
            values.push(if self.is_vector(a) { value } else { self.splat(&v, value) });
        }
        call(&fname, values)
    }

    /// `receiver.method(args)`, the receiver a vector.
    fn method(&mut self, receiver: &Expr, method: &str, args: &[Expr]) -> Expr {
        let v = self.types.of(receiver);
        let (lane, n) = parts(&v);
        let name = |what: &str| format!("__sf_v{what}_{}", v.name());
        let value = self.expr(receiver);
        let float = matches!(lane, Type::Float | Type::F32);
        match (method, args.len()) {
            ("len", 0) => int(n as i64),
            // the lanes put together, from the first: their sum, the greatest, the least
            ("sum" | "min" | "max", 0) => {
                let fname = name(&format!("{method}_all"));
                let how = method.to_string();
                let l = lane.clone();
                self.function(&fname, &[("a", v.declared())], lane.clone(), &|scoped| {
                    let (s, k, a) = (scoped("s"), scoped("k"), scoped("a"));
                    let next = element(var(&a), var(&k));
                    let step = match how.as_str() {
                        "sum" => IRNode::Assign { name: s.as_str().into(), value: cast(bin(var(&s), Token::Plus, next), &l) },
                        _ => {
                            let op = if how == "max" { Token::Greater } else { Token::Less };
                            IRNode::If { cond: bin(next.clone(), op, var(&s)), then_branch: vec![IRNode::Assign { name: s.as_str().into(), value: next }], else_branch: None }
                        }
                    };
                    vec![
                        IRNode::VarDecl(vec![local(&s, l.clone()), local_int(&k)]),
                        IRNode::Assign { name: s.as_str().into(), value: element(var(&a), int(0)) },
                        IRNode::Assign { name: k.as_str().into(), value: int(1) },
                        IRNode::Loop {
                            cond: Some(bin(var(&k), Token::Less, int(n as i64))),
                            body: vec![step],
                            step: vec![IRNode::Assign { name: k.as_str().into(), value: bin(var(&k), Token::Plus, int(1)) }],
                        },
                        IRNode::Return(Some(var(&s))),
                    ]
                });
                call(&fname, vec![value])
            }
            // lane by lane: the greater, the lesser
            ("min" | "max", 1) => {
                let fname = name(method);
                let op = if method == "max" { Token::Greater } else { Token::Less };
                self.lanewise(&fname, &[("a", &v), ("b", &v)], &lane, n, &|k| {
                    let (a, b) = (element(var("a"), k.clone()), element(var("b"), k));
                    Expr::Ternary { cond: Part::new(bin(b.clone(), op.clone(), a.clone())), then: Part::new(b), otherwise: Part::new(a) }
                });
                let other = self.expr(&args[0]);
                call(&fname, vec![value, other])
            }
            ("abs", 0) => {
                let fname = name("abs");
                let unsigned = matches!(lane, Type::U8 | Type::U16 | Type::U32 | Type::U64);
                self.lanewise(&fname, &[("a", &v)], &lane, n, &|k| {
                    let a = element(var("a"), k);
                    if float {
                        call("abs", vec![a])
                    } else if unsigned {
                        a
                    } else {
                        Expr::Ternary {
                            cond: Part::new(bin(a.clone(), Token::Less, int(0))),
                            then: Part::new(Expr::Unary { op: Token::Minus, expr: Part::new(a.clone()) }),
                            otherwise: Part::new(a),
                        }
                    }
                });
                call(&fname, vec![value])
            }
            // the lanes moved by `by` (either way, any number of lanes)
            ("rotate_left" | "rotate_right", 1) => {
                let fname = name(method);
                let left = method == "rotate_left";
                let by_type = Type::Int;
                self.function(&fname, &[("a", v.declared()), ("by", by_type)], v.declared(), &|scoped| {
                    let (r, k, a, by) = (scoped("r"), scoped("k"), scoped("a"), scoped("by"));
                    let moved = bin(var(&k), if left { Token::Plus } else { Token::Minus }, bin(var(&by), Token::Percent, int(n as i64)));
                    let from = bin(bin(moved, Token::Plus, int(n as i64)), Token::Percent, int(n as i64));
                    vec![
                        IRNode::VarDecl(vec![local(&r, Type::Array(Box::new(lane.clone()), n)), local_int(&k)]),
                        counting(&k, n, vec![IRNode::Store { dst: element(var(&r), var(&k)), value: element(var(&a), from) }]),
                        IRNode::Return(Some(var(&r))),
                    ]
                });
                let by = self.expr(&args[0]);
                call(&fname, vec![value, by])
            }
            ("swizzle", 1) => {
                let picked: Vec<i64> = match &args[0] {
                    Expr::ArrayLit { elems, .. } => elems.iter().map(|e| if let Expr::Literal(Literal::Int(k)) = e { *k } else { 0 }).collect(),
                    _ => Vec::new(),
                };
                let to = Ty::Vector(super::names::kept(Ty::from_declared(&lane)), picked.len());
                let fname = format!("{}_{}", name("swizzle"), picked.iter().map(|k| k.to_string()).collect::<Vec<_>>().join("_"));
                self.lanewise(&fname, &[("a", &v)], &lane, picked.len(), &|k| {
                    // (lane `k` of the result is lane `picked[k]` of `a`)
                    let table: Vec<Expr> = picked.iter().map(|p| int(*p)).collect();
                    let which = element(Expr::ArrayLit { elems: table.into(), len: picked.len(), repeat: false, elem: Some(Box::new(Type::Int)), at: 0 }, k);
                    element(var("a"), which)
                });
                let _ = to;
                call(&fname, vec![value])
            }
            ("to_bits", 0) => {
                let to = Ty::Vector(super::names::kept(Ty::from_declared(&bits_lane(&lane))), n);
                self.bits(&v, &to, value)
            }
            // a mask's: each lane of `a` where it's set, of `b` where it isn't
            ("select", 2) => {
                let from = self.types.of(&args[0]);
                let (from_lane, _) = parts(&from);
                let fname = format!("__sf_vselect_{}_{}", v.name(), from.name());
                self.lanewise(&fname, &[("m", &v), ("a", &from), ("b", &from)], &from_lane, n, &|k| Expr::Ternary {
                    cond: Part::new(bin(element(var("m"), k.clone()), Token::BangEqual, int(0))),
                    then: Part::new(element(var("a"), k.clone())),
                    otherwise: Part::new(element(var("b"), k)),
                });
                let (a, b) = (self.expr(&args[0]), self.expr(&args[1]));
                call(&fname, vec![value, a, b])
            }
            // whether any lane of a mask is set, or all are
            ("any" | "all", 0) => {
                let fname = name(method);
                let any = method == "any";
                self.function(&fname, &[("m", v.declared())], Type::Bool, &|scoped| {
                    let (k, m) = (scoped("k"), scoped("m"));
                    let set = bin(element(var(&m), var(&k)), if any { Token::BangEqual } else { Token::EqualEqual }, int(0));
                    let found = cast(int(i64::from(any)), &Type::Bool);
                    vec![
                        IRNode::VarDecl(vec![local_int(&k)]),
                        counting(&k, n, vec![IRNode::If { cond: set, then_branch: vec![IRNode::Return(Some(found))], else_branch: None }]),
                        IRNode::Return(Some(cast(int(i64::from(!any)), &Type::Bool))),
                    ]
                });
                call(&fname, vec![value])
            }
            _ => unreachable!("the type checker lets only a vector's methods through: `{method}`"),
        }
    }
}

/// A local variable of type `ty`, nothing in it.
fn local(name: &str, ty: Type) -> crate::frontend::ir::Local {
    crate::frontend::ir::Local { name: name.into(), ty, init: None, data: None }
}

/// An int local variable that starts at 0.
fn local_int(name: &str) -> crate::frontend::ir::Local {
    crate::frontend::ir::Local { name: name.into(), ty: Type::Int, init: Some(Literal::Int(0)), data: None }
}

/// `for (k = 0; k < n; k++) body`.
fn counting(k: &str, n: usize, body: Vec<IRNode>) -> IRNode {
    IRNode::Loop {
        cond: Some(bin(var(k), Token::Less, int(n as i64))),
        body: {
            let mut b = vec![IRNode::Assign { name: k.into(), value: var(k) }];
            b.clear();
            b.extend(body);
            b
        },
        step: vec![IRNode::Assign { name: k.into(), value: bin(var(k), Token::Plus, int(1)) }],
    }
}

/// `e` with each variable named in `names` as `scoped` names it.
fn rename_vars(e: Expr, names: &[&str], scoped: &dyn Fn(&str) -> String) -> Expr {
    let mut e = e;
    if let Expr::Variable(v) = &e
        && names.contains(&v.as_str())
    {
        return Expr::Variable(scoped(v).into());
    }
    for child in super::optimize::children_mut(&mut e) {
        let taken = std::mem::replace(child, int(0));
        *child = rename_vars(taken, names, scoped);
    }
    e
}

/// The type checker's look at `left op right` where either side is a vector: both the same
/// vector type, or one a number (which stands for a vector of it); the operators on bits only on
/// whole numbers, `&&` and `||` not at all (a mask's `.any()` or `.all()` says whether to go on).
pub fn check_operator(op: &Token, (lt, left_span): (&Ty, Span), (rt, right_span): (&Ty, Span)) -> Option<Diagnostic> {
    let symbol = op.symbol();
    if matches!(op, Token::AndAnd | Token::OrOr | Token::Power) {
        let span = if matches!(lt, Ty::Vector(..)) { left_span } else { right_span };
        return Some(Diagnostic::error(format!("`{symbol}` doesn't work on vectors")).label(span, "a vector").help("a comparison of vectors gives a mask: `(a > b).any()` says whether any lane holds, `.all()` whether every one does"));
    }
    let (vector, vector_span, other, other_span) = if matches!(lt, Ty::Vector(..)) { (lt, left_span, rt, right_span) } else { (rt, right_span, lt, left_span) };
    let Ty::Vector(lane, n) = vector else { return None };
    match other {
        Ty::Vector(other_lane, m) if m != n => {
            return Some(Diagnostic::error(format!("`{symbol}` works on vectors with as many lanes, and these have {n} and {m}"))
                .label(vector_span, format!("{n} lanes"))
                .label(other_span, format!("{m} lanes")));
        }
        Ty::Vector(other_lane, _) if other_lane != lane => {
            return Some(Diagnostic::error(format!("`{symbol}` works on two vectors of one type, and these are `{}` and `{}`", vector.name(), other.name()))
                .label(other_span, format!("a `{}`", other.name()))
                .help(format!("turn one into the other's type: `b as {}`", vector.name())));
        }
        Ty::Vector(..) | Ty::Unknown => {}
        t if t.is_number() => {}
        t => {
            return Some(Diagnostic::error(format!("`{symbol}` works on a vector and a number, and this is `{}`", t.name()))
                .label(other_span, "not a number")
                .label(vector_span, format!("a `{}`", vector.name())));
        }
    }
    if matches!(op, Token::Ampersand | Token::Pipe | Token::Caret | Token::Shl | Token::Shr | Token::IntDiv) && lane.is_float() {
        return Some(Diagnostic::error(format!("`{symbol}` works on whole numbers, and `{}` has floats", vector.name()))
            .label(vector_span, format!("a `{}`", vector.name())));
    }
    None
}

/// Whether a number's function by this name works on a vector lane by lane (`abs(v)`,
/// `max(v, w)`, `v.sqrt()`): one that gives a number of the type it's given.
pub fn lanewise_function(name: &str) -> bool {
    matches!(
        name,
        "abs" | "min" | "max" | "sqrt" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "exp" | "log" | "log10" | "floor" | "ceil" | "trunc" | "pow" | "atan2" | "hypot"
    )
}

/// The type checker's look at number function `func` called with `args` (see `Check::Lanes`):
/// with a vector first, every other one is a vector of its type, or a number.
pub fn check_lanes(func: &str, args: &[(Expr, Span)], of: &dyn Fn(&Expr) -> Ty) -> Option<Diagnostic> {
    let first = of(&args.first()?.0);
    if !matches!(first, Ty::Vector(..)) {
        return None;
    }
    for (e, at) in &args[1..] {
        let t = of(e);
        if t != first && t != Ty::Unknown && !(t.is_number() && !matches!(t, Ty::Vector(..))) {
            return Some(Diagnostic::error(format!("`{func}` of a `{}` takes another `{0}` or a number", first.name()))
                .label(*at, format!("a `{}`", t.name()))
                .help(format!("turn it into the first one's type: `x as {}`", first.name())));
        }
    }
    None
}
