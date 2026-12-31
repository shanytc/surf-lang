//! numpy's brackets on matrices and vectors (see `matrix.sf`). `x[i]` is written `*(x + i)`, as
//! an array's value is, and so is a `for` loop's value of `x` (see `Parser::for_each`); numpy's
//! `m[i, j]`, `m[a:b, c]` and `v[::2]` are `x.#index(part, ...)` (see `INDEX`), each part an
//! index or a slice (`#slice(start, stop, step)`, see `SLICE`), and `x[a:b]` is `x.slice(a, b)`.
//! Before lowering, each is made a call of the matrix's or the vector's method: a vector's value
//! `v[i]` is `v.get(i)`, a matrix's row `m[i]` is `m.__row__(i)` (a vector), a part of either a
//! new matrix or vector of its values (`__block__`, `__part__`; numpy's would be a view: Surf's
//! is a copy), and `len(x)` is `x.__len__()`. A write to any of them changes the values there
//! (`m[i, j] = x` is `m.set(i, j, x)`, `m[:, 1] = v` is `m.__set_column__(1, v)`, `m[:2] = 0` is
//! `m.__fill_block__(...)`, a number or a row stretched to fit), and so does `m[i][j] = x`, as in
//! numpy. A whole row or column (`m[i]`, `m[i, :]`, `m[:, j]`) has methods of its own, as has a
//! number written in many places: shorter calls, and no matrix made of the number.

use crate::frontend::names::Name;
use std::cell::RefCell;
use crate::fast::{HashMap, HashSet};

use super::ast::{Expr, Literal, Part};
use super::ir::IRNode;
use super::optimize::children_mut;
use super::structs::Defs;
use super::token::Token;
use super::types::{Ty, Types};

/// numpy's brackets with a comma or a step: `m[i, j]` is `m.#index(i, j)` (see `Parser::index`).
pub const INDEX: &str = "#index";

/// A slice among `INDEX`'s parts, `a:b:c`: `#slice(a, b, c)`, a bound left out `MISSING`.
pub const SLICE: &str = "#slice";

/// A slice's bound left out (`v[:3]`), as `matrix.sf`'s `MATRIX_MISSING`.
pub const MISSING: i64 = -2_147_483_648;

/// The stop that makes a side's start an index instead (`m[1, :]`), as `MATRIX_INDEX`.
const AN_INDEX: i64 = -2_147_483_647;

/// A matrix or a vector.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Vector,
    Matrix,
}

/// Whether `ty` is a matrix or a vector, and the type of its values as written (`int`).
pub fn kind(ty: &Ty) -> Option<(Kind, &str)> {
    let Ty::Struct(s) = ty else { return None };
    if let Some(inner) = s.strip_prefix("Vector<").or_else(|| s.strip_prefix("MatrixVector<")).and_then(|rest| rest.strip_suffix('>')) {
        return Some((Kind::Vector, inner));
    }
    let inner = s.strip_prefix("Matrix<").and_then(|rest| rest.strip_suffix('>'))?;
    Some((Kind::Matrix, inner))
}

/// Whether part `e` of `INDEX`'s is a slice.
pub fn is_slice(e: &Expr) -> bool {
    matches!(e, Expr::Call { name, .. } if name == SLICE)
}

/// What brackets with `parts` (slices or not) give of a `kind` of `element`s: the struct's name,
/// or None for one value (`m[i, j]`, `v[i]`).
pub fn indexed(kind: Kind, element: &str, parts: &[bool]) -> Option<Name> {
    match (kind, parts) {
        (Kind::Vector, [true]) => Some(format!("Vector<{element}>").into()),
        (Kind::Vector, _) => None,
        (Kind::Matrix, [false]) => Some(format!("Vector<{element}>").into()),
        (Kind::Matrix, [true]) | (Kind::Matrix, [true, true]) => Some(format!("Matrix<{element}>").into()),
        (Kind::Matrix, [true, false] | [false, true]) => Some(format!("Vector<{element}>").into()),
        (Kind::Matrix, _) => None,
    }
}

struct Ctx<'a> {
    types: &'a Types,
    defs: &'a Defs,
    /// the variables given a matrix's row (see `Brackets::rows`)
    rows: RefCell<HashSet<Name>>,
}

/// What `brackets` finds out besides.
#[derive(Default)]
pub struct Brackets {
    /// the variables given a matrix's row, a new vector (`for row in m`): theirs, not a view of
    /// the matrix's (see `Defs::borrowed`)
    pub rows: HashSet<Name>,
    /// the variables that hold a matrix or a vector: one given another variable or a function is
    /// that same matrix (see `loop_views`)
    pub shared: HashSet<Name>,
}

/// Whether the program read has brackets with commas or a step (see `INDEX`): `text[::-1]` needs no matrix.
pub static SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Program `nodes` with the brackets of its matrices and vectors made calls of their methods, and those of a
/// string's or list's slice with a step.
pub fn brackets(nodes: Vec<IRNode>, defs: &Defs) -> (Vec<IRNode>, Brackets) {
    if !defs.structs.iter().any(|s| s.name.starts_with("Vector<") || s.name.starts_with("Matrix<")) && !SEEN.load(std::sync::atomic::Ordering::Relaxed) {
        return (nodes, Brackets::default());
    }
    let types = Types::infer_with(&nodes, HashMap::default(), defs);
    let ctx = Ctx { types: &types, defs, rows: RefCell::new(HashSet::default()) };
    let mut shared = HashSet::default();
    super::optimize::visit(&nodes, &mut |_| {}, &mut |e| {
        if let Expr::Variable(v) = e
            && kind(&types.of(e)).is_some()
        {
            shared.insert(v.clone());
        }
    });
    let nodes = nodes
        .into_iter()
        .map(|node| match node {
            IRNode::Function { name, params, return_type, body } => IRNode::Function { name, params, return_type, body: stmts(body, &ctx) },
            other => other,
        })
        .collect();
    (nodes, Brackets { rows: ctx.rows.into_inner(), shared })
}

fn stmts(nodes: Vec<IRNode>, ctx: &Ctx) -> Vec<IRNode> {
    nodes.into_iter().map(|node| stmt(node, ctx)).collect()
}

fn stmt(node: IRNode, ctx: &Ctx) -> IRNode {
    match node {
        IRNode::Store { dst, mut value } => {
            expr(&mut value, ctx);
            match setter(&dst, value, ctx) {
                Ok(set) => IRNode::Eval(set),
                Err(value) => {
                    let mut dst = dst;
                    expr(&mut dst, ctx);
                    IRNode::Store { dst, value }
                }
            }
        }
        IRNode::If { mut cond, then_branch, else_branch } => {
            expr(&mut cond, ctx);
            IRNode::If { cond, then_branch: stmts(then_branch, ctx), else_branch: else_branch.map(|b| stmts(b, ctx)) }
        }
        IRNode::Loop { mut cond, body, step } => {
            if let Some(cond) = &mut cond {
                expr(cond, ctx);
            }
            IRNode::Loop { cond, body: stmts(body, ctx), step: stmts(step, ctx) }
        }
        // (a matrix's row, `row = m[i]` and `for row in m`: a new vector, the variable's own)
        IRNode::Assign { name, mut value } => {
            if let Some((x, _)) = subscript(&value)
                && matches!(kind(&ctx.types.of(x)), Some((Kind::Matrix, _)))
            {
                ctx.rows.borrow_mut().insert(name.clone());
            }
            expr(&mut value, ctx);
            IRNode::Assign { name, value }
        }
        other => {
            let mut one = [other];
            super::cells::exprs_mut(&mut one, &mut |e| expr(e, ctx));
            let [other] = one;
            other
        }
    }
}

fn method(receiver: Expr, name: &str, args: Vec<Expr>) -> Expr {
    Expr::Method { receiver: Part::new(receiver), method: name.into(), args }
}

fn int(n: i64) -> Expr {
    Expr::Literal(Literal::Int(n))
}

/// An index `e` as it's written in brackets: without where it's written (see `Expr::Bounds`).
fn bare(e: &Expr) -> Expr {
    match e {
        Expr::Bounds { index, .. } => bare(index),
        Expr::At { expr, .. } => bare(expr),
        e => e.clone(),
    }
}

/// `*(x + i)`: `x` and `i`.
fn subscript(e: &Expr) -> Option<(&Expr, &Expr)> {
    let Expr::Unary { op: Token::Star, expr } = super::maps::unmarked(e) else { return None };
    let Expr::Binary { left, op: Token::Plus, right } = &**expr else { return None };
    Some((left, right))
}

/// The three values of a side of `__block__` for part `p` (an index: it, `AN_INDEX`, 1; a slice:
/// its bounds and step).
fn side(p: &Expr) -> [Expr; 3] {
    match p {
        Expr::Call { name, args } if name == SLICE && args.len() == 3 => [args[0].clone(), args[1].clone(), args[2].clone()],
        index => [bare(index), int(AN_INDEX), int(1)],
    }
}

/// A whole side: `:`.
fn all() -> [Expr; 3] {
    [int(MISSING), int(MISSING), int(1)]
}

/// Whether part `p` is a whole side, `:`.
fn is_all(p: &Expr) -> bool {
    let missing = |e: &Expr| matches!(bare(e), Expr::Literal(Literal::Int(MISSING)));
    matches!(p, Expr::Call { name, args } if name == SLICE && args.len() == 3 && missing(&args[0]) && missing(&args[1]) && matches!(bare(&args[2]), Expr::Literal(Literal::Int(1))))
}

/// What parts `parts` of a matrix's brackets take: a whole row (`m[i]`, `m[i, :]`), a whole
/// column (`m[:, j]`), or something else.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    Row,
    Column,
    Other,
}

fn line(parts: &[Expr]) -> Line {
    match parts {
        [i] if !is_slice(i) => Line::Row,
        [i, j] if !is_slice(i) && is_all(j) => Line::Row,
        [i, j] if is_all(i) && !is_slice(j) => Line::Column,
        _ => Line::Other,
    }
}

/// `value`, written in a matrix's whole row or column (see `Line`): `__set_row__` and
/// `__set_column__` for values (a vector, an array, a list), `__fill_row__` and `__fill_column__`
/// for a number; None for a matrix (`__set_block__`, as numpy puts a matrix of one row there).
fn line_setter(x: Expr, line: Line, index: Expr, value: Expr, element: &str, ctx: &Ctx) -> Result<Expr, Expr> {
    let ty = ctx.types.of(&value);
    if matches!(kind(&ty), Some((Kind::Matrix, _))) || line == Line::Other {
        return Err(value);
    }
    let row = line == Line::Row;
    if is_number(&ty) {
        return Ok(method(x, if row { "__fill_row__" } else { "__fill_column__" }, vec![index, value]));
    }
    let value = made(value, Kind::Vector, element, ctx);
    Ok(method(x, if row { "__set_row__" } else { "__set_column__" }, vec![index, value]))
}

/// Whether `ty` is a number (or a bool): one value, stretched to fit where it goes.
fn is_number(ty: &Ty) -> bool {
    ty.is_number() || *ty == Ty::Bool || matches!(ty, Ty::Struct(s) if s == "complex")
}

/// `value`, going into a part of a `kind` of `element`s: made a vector (or a matrix) of them, a
/// number one stretched to fit.
fn made(value: Expr, kind: Kind, element: &str, ctx: &Ctx) -> Expr {
    let ty = ctx.types.of(&value);
    let name = match kind {
        Kind::Vector => format!("Vector<{element}>"),
        Kind::Matrix => format!("Matrix<{element}>"),
    };
    match (kind, self::kind(&ty)) {
        (_, Some((k, _))) if k == kind => value,
        (Kind::Matrix, Some((Kind::Vector, _))) => method(value, "__matrix__", Vec::new()),
        (_, Some(_)) => value,
        // (an array or a list of values: a vector of them)
        _ if ty.array().is_some() || ctx.types.list_element(&ty).is_some() => {
            let Some(of) = ctx.defs.method(&format!("Vector<{element}>"), "of").map(|m| m.function.clone()) else { return value };
            let vector = Expr::Call { name: of, args: vec![value] };
            if kind == Kind::Matrix { method(vector, "__matrix__", Vec::new()) } else { vector }
        }
        _ => match super::operators::coerce(ctx.defs, &name) {
            Some(f) => Expr::Call { name: f, args: vec![value] },
            None => value,
        },
    }
}

/// `dst = value` as a call of a matrix's or a vector's method, if `dst` is in one; else `value`
/// back.
fn setter(dst: &Expr, value: Expr, ctx: &Ctx) -> Result<Expr, Expr> {
    let dst = super::maps::unmarked(dst);
    // `m[i][j] = x`
    if let Some((row, j)) = subscript(dst)
        && let Some((m, i)) = subscript(row)
        && let Some((Kind::Matrix, _)) = kind(&ctx.types.of(m))
    {
        let (mut m, mut i, mut j) = (m.clone(), bare(i), bare(j));
        for e in [&mut m, &mut i, &mut j] {
            expr(e, ctx);
        }
        return Ok(method(m, "set", vec![i, j, value]));
    }
    // `x[i] = v`
    if let Some((x, i)) = subscript(dst)
        && let Some((k, element)) = kind(&ctx.types.of(x))
    {
        let element = element.to_string();
        let (mut x, mut i) = (x.clone(), bare(i));
        expr(&mut x, ctx);
        expr(&mut i, ctx);
        return Ok(match k {
            Kind::Vector => method(x, "set", vec![i, value]),
            Kind::Matrix => match line_setter(x.clone(), Line::Row, i.clone(), value, &element, ctx) {
                Ok(set) => set,
                Err(value) => {
                    let value = made(value, Kind::Matrix, &element, ctx);
                    let mut args: Vec<Expr> = [i, int(AN_INDEX), int(1)].into_iter().chain(all()).collect();
                    args.push(value);
                    method(x, "__set_block__", args)
                }
            },
        });
    }
    // `x[a:b] = v`
    if let Expr::Method { receiver, method: name, args } = dst
        && name == "slice"
        && args.len() == 2
        && let Some((k, element)) = kind(&ctx.types.of(receiver))
    {
        let element = element.to_string();
        let mut x = (**receiver).clone();
        expr(&mut x, ctx);
        let mut bounds: Vec<Expr> = args.iter().map(bare).collect();
        bounds.iter_mut().for_each(|b| expr(b, ctx));
        bounds.push(int(1));
        let number = is_number(&ctx.types.of(&value));
        return Ok(match k {
            Kind::Vector if number => {
                bounds.push(value);
                method(x, "__fill_part__", bounds)
            }
            Kind::Vector => {
                bounds.push(made(value, Kind::Vector, &element, ctx));
                method(x, "__set_part__", bounds)
            }
            Kind::Matrix if number => {
                bounds.extend(all());
                bounds.push(value);
                method(x, "__fill_block__", bounds)
            }
            Kind::Matrix => {
                bounds.extend(all());
                bounds.push(made(value, Kind::Matrix, &element, ctx));
                method(x, "__set_block__", bounds)
            }
        });
    }
    // `m[i, j] = x`, `m[:, 1] = x`, `v[::2] = x`
    if let Expr::Method { receiver, method: name, args } = dst
        && name == INDEX
        && let Some((k, element)) = kind(&ctx.types.of(receiver))
    {
        let element = element.to_string();
        let mut x = (**receiver).clone();
        expr(&mut x, ctx);
        let mut parts = args.clone();
        parts.iter_mut().for_each(|p| expr(p, ctx));
        let slices: Vec<bool> = parts.iter().map(is_slice).collect();
        let number = is_number(&ctx.types.of(&value));
        return Ok(match (k, &slices[..]) {
            (Kind::Vector, [false]) | (Kind::Matrix, [false, false]) => {
                let mut indexes: Vec<Expr> = parts.iter().map(bare).collect();
                indexes.push(value);
                method(x, "set", indexes)
            }
            (Kind::Vector, _) => {
                let mut args: Vec<Expr> = side(&parts[0]).into_iter().collect();
                if number {
                    args.push(value);
                    return Ok(method(x, "__fill_part__", args));
                }
                args.push(made(value, Kind::Vector, &element, ctx));
                method(x, "__set_part__", args)
            }
            (Kind::Matrix, _) => {
                // (a whole row or column)
                let index = match line(&parts) {
                    Line::Row => bare(&parts[0]),
                    Line::Column => bare(&parts[1]),
                    Line::Other => int(0),
                };
                let value = match line_setter(x.clone(), line(&parts), index, value, &element, ctx) {
                    Ok(set) => return Ok(set),
                    Err(value) => value,
                };
                let rows = side(&parts[0]);
                let cols = parts.get(1).map_or_else(all, side);
                let mut args: Vec<Expr> = rows.into_iter().chain(cols).collect();
                if number {
                    args.push(value);
                    return Ok(method(x, "__fill_block__", args));
                }
                // (a vector into a column, `m[:, j] = v`: down it)
                let column = slices == [true, false] && !matches!(kind(&ctx.types.of(&value)), Some((Kind::Matrix, _))) && !is_number(&ctx.types.of(&value));
                let value = made(value, Kind::Matrix, &element, ctx);
                args.push(if column { method(value, "transpose", Vec::new()) } else { value });
                method(x, "__set_block__", args)
            }
        });
    }
    Err(value)
}

/// `e` with each of the brackets of matrices and vectors in it a call of a method.
fn expr(e: &mut Expr, ctx: &Ctx) {
    for child in children_mut(e) {
        expr(child, ctx);
    }
    // `x[i]`, and a loop's value of `x`
    if let Some((x, i)) = subscript(e)
        && let Some((k, _)) = kind(&ctx.types.of(x))
    {
        let (x, i) = (x.clone(), bare(i));
        *e = match k {
            Kind::Vector => method(x, "get", vec![i]),
            Kind::Matrix => method(x, "__row__", vec![i]),
        };
        return;
    }
    // numpy's `m.shape`, `m.ndim`, `m.size`, `m.dtype`: calls of the methods
    if let Expr::Field { base, field } = e
        && kind(&ctx.types.of(base)).is_some()
        && let Some((name, true)) = ctx.types.map_property(&ctx.types.of(base), field)
    {
        *e = method((**base).clone(), name, Vec::new());
        return;
    }
    // `len(x)`
    if let Expr::Call { name, args } = e
        && name == "len"
        && let [x] = &args[..]
        && kind(&ctx.types.of(x)).is_some()
    {
        *e = method(x.clone(), "__len__", Vec::new());
        return;
    }
    // (Python's `text[::-1]`, `xs[1::2]`)
    if let Expr::Method { receiver, method: name, args } = e
        && name == INDEX
        && ctx.types.sliced(&ctx.types.of(receiver), args)
    {
        *e = method((**receiver).clone(), "__sliced__", side(&args[0]).into_iter().collect());
        return;
    }
    // `m[i, j]`, `m[:, 1]`, `v[::2]`
    if let Expr::Method { receiver, method: name, args } = e
        && name == INDEX
        && let Some((k, _)) = kind(&ctx.types.of(receiver))
    {
        let x = (**receiver).clone();
        let parts = args.clone();
        let slices: Vec<bool> = parts.iter().map(is_slice).collect();
        *e = match (k, &slices[..]) {
            (Kind::Vector, [false]) | (Kind::Matrix, [false, false]) => method(x, "get", parts.iter().map(bare).collect()),
            (Kind::Vector, _) => method(x, "__part__", side(&parts[0]).into_iter().collect()),
            (Kind::Matrix, _) if line(&parts) == Line::Row => method(x, "__row__", vec![bare(&parts[0])]),
            (Kind::Matrix, _) if line(&parts) == Line::Column => method(x, "__column__", vec![bare(&parts[1])]),
            // (rows: `m[a:b:c]`, `m[a:b:c, :]`)
            (Kind::Matrix, [true]) => method(x, "__rows__", side(&parts[0]).into_iter().collect()),
            (Kind::Matrix, [true, true]) if is_all(&parts[1]) => method(x, "__rows__", side(&parts[0]).into_iter().collect()),
            (Kind::Matrix, _) => {
                let rows = side(&parts[0]);
                let cols = parts.get(1).map_or_else(all, side);
                let block = method(x, "__block__", rows.into_iter().chain(cols).collect());
                // (an index on one side and a slice on the other: a vector)
                if slices.len() == 2 && slices[0] != slices[1] { method(block, "__vector__", Vec::new()) } else { block }
            }
        };
    }
}
