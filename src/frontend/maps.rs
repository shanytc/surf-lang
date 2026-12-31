//! Maps' brackets and literals (see `maps.sf`). `m[k]` is written `*(m + k)`, the key marked as
//! an index (`Expr::Bounds`), as an array's value is, and a `for` loop through a map takes its key
//! number `i` as `*(m + i)` (see `Parser::for_each`). Before lowering, each is made a call of the
//! map's method: `m[k] = v` gives the key a value (`__setitem__`, adding it if it isn't there), a
//! place in `m[k]` written to or a method's receiver is where the value is (`__at__`), `m[k]`
//! read is its value (`__getitem__`), and the loop's is the key (`key_at`; the loop passes over
//! the holes keys taken out leave, see `maps.sf`). The program stops
//! where a key read isn't there (Python's `KeyError`), and `m[k] += 1` reads it first, so it
//! must be there too. A map written out (`{k: v}`, see `LITERAL`) is a new map given each key
//! and value, of the type where it goes.
//!
//! Sets (see `sets.sf`) the same way: a set written out (`{1, 2}`, `set()`, see `SET_LITERAL`;
//! `set(xs)`, see `SET_FROM`) is a new set given each value, of the type where it goes; a loop
//! through a set takes its value number `i` (`value_at`); `a | b`, `a & b`, `a - b` and `a ^ b`
//! are its methods, and so are the comparisons (`a <= b` is `a.issubset(b)`); `a |= b` (written
//! `a = a | b`) changes `a` itself, as Python's does (`a.update(b)`).

use crate::frontend::names::Name;
use crate::fast::HashMap;

use super::ast::{Expr, Literal, Part, Type};
use super::ir::IRNode;
use super::optimize::children_mut;
use super::structs::Defs;
use super::token::Token;
use super::types::{MethodTarget, Ty, Types};
use super::Local;

/// A map written out, `{k1: v1, k2: v2}`: `#map(k1, v1, k2, v2)` (see `Parser::map_literal`).
pub const LITERAL: &str = "#map";

/// The first "key" of a map written out whose `made` its "value" says (Python's `defaultdict`
/// and `OrderedDict`, see `Parser::python_dict`).
pub const MADE: &str = "#made";

/// A set written out, `{1, 2}` (and Python's `set()`): `#set(1, 2)` (see `Parser::braces`).
pub const SET_LITERAL: &str = "#set";

/// Python's `set(xs)`, a set of the values of `xs`: `#set_from(xs)` (see `Parser::python_set`).
pub const SET_FROM: &str = "#set_from";

/// `__sf_kept(x)`: what a map keeps of key `x`, and a set of value `x` (see `expr`).
pub const KEPT: &str = "__sf_kept";

/// Whether `name` is a set written out (see `SET_LITERAL`), and how it was made (see `made` in
/// `sets.sf`: Rust's `#set1(...)`, Java's `#set2(...)`, JavaScript's `#set3(...)`).
pub fn set_literal(name: &str) -> Option<i64> {
    let how = name.strip_prefix(SET_LITERAL)?;
    if how.is_empty() {
        return Some(0);
    }
    how.parse().ok()
}

/// Whether `name` is `set(xs)` (see `SET_FROM`), and how it was made (as `set_literal`).
pub fn set_from(name: &str) -> Option<i64> {
    let how = name.strip_prefix(SET_FROM)?;
    if how.is_empty() {
        return Some(0);
    }
    how.parse().ok()
}

/// The name of a set written out made the way `how` says (see `set_literal`), or of `set(xs)`.
pub fn set_name(from: bool, how: i64) -> String {
    let base = if from { SET_FROM } else { SET_LITERAL };
    if how == 0 { base.to_string() } else { format!("{base}{how}") }
}

/// What a function's statements are rewritten with: the program's types, what the function
/// returns, and the statements to put before the one being rewritten (the maps written out in
/// it, made).
struct Ctx<'a> {
    types: &'a Types,
    returns: Ty,
    before: Vec<IRNode>,
    /// the function, and how many hidden variables it has so far
    function: Name,
    made: usize,
}

impl Ctx<'_> {
    /// A name for a hidden variable no other has: the function's, as its other variables' are (one that isn't
    /// is taken for a global, which every function may change: see `Types::apart`).
    fn unique(&mut self) -> String {
        self.made += 1;
        format!("{}_.map{}{}", self.function, self.made, crate::shared::VAR_NAME_EXTENSION)
    }
}

/// Program `nodes` with the brackets of its maps made calls of their methods.
pub fn brackets(mut nodes: Vec<IRNode>, defs: &Defs) -> Vec<IRNode> {
    // (lists too, for their `==`)
    if !defs.structs.iter().any(|s| s.name.starts_with("Map<") || s.name.starts_with("Set<") || s.name.starts_with("List<") || super::tuples::size(&s.name).is_some()) && defs.says.is_empty() {
        return nodes;
    }
    let mut types = Types::infer_with(&nodes, HashMap::default(), defs);
    types.share();
    super::optimize::on_threads(&mut nodes, &types, |types, part| {
        for node in part {
            if let IRNode::Function { name, return_type, body, .. } = node {
                let mut ctx = Ctx { types, returns: Ty::from_declared(return_type), before: Vec::new(), function: name.clone(), made: 0 };
                *body = stmts(std::mem::take(body), &mut ctx);
            }
        }
        true
    });
    nodes
}

fn stmts(nodes: Vec<IRNode>, ctx: &mut Ctx) -> Vec<IRNode> {
    let mut out = Vec::with_capacity(nodes.len());
    let mut nodes = nodes.into_iter().peekable();
    while let Some(node) = nodes.next() {
        // `for (x, y) in xs` of a set's or a list's tuples (see `tuples::EACH_PART`): the tuple
        // read once, then each of its values, not the tuple read for each
        if let IRNode::Assign { name: first, value: Expr::Call { name: part, args } } = &node
            && part == super::tuples::EACH_PART
            && let [all, at, Expr::Literal(Literal::Int(0))] = &args[..]
            && let Some(element) = ctx.types.set_element(&ctx.types.of(all)).or_else(|| ctx.types.list_element(&ctx.types.of(all)))
            && let Some(IRNode::Assign { name: second, value: Expr::Call { name: part, args: next } }) = nodes.peek()
            && part == super::tuples::EACH_PART
            && let [other, also, Expr::Literal(Literal::Int(1))] = &next[..]
            && same(other, all)
            && same(also, at)
        {
            let (first, second) = (first.clone(), second.clone());
            let tuple = ctx.unique();
            ctx.types.made_var(&tuple, element);
            let mut value = Expr::Unary { op: Token::Star, expr: Part::new(Expr::Binary { left: Part::new(all.clone()), op: Token::Plus, right: Part::new(at.clone()) }) };
            expr(&mut value, ctx);
            out.append(&mut ctx.before);
            out.push(IRNode::VarDecl(vec![Local { name: tuple.as_str().into(), ty: Type::Infer, init: None, data: None }]));
            out.push(IRNode::Assign { name: tuple.as_str().into(), value });
            for (k, name) in [first, second].into_iter().enumerate() {
                let field = Expr::Field { base: Part::new(Expr::Variable(tuple.as_str().into())), field: format!("_{k}").into() };
                out.push(IRNode::Assign { name, value: field });
            }
            nodes.next();
            continue;
        }
        // `m[k] += x` and `m[k] = m.get(k, d) + x`: the key looked for once, its value changed
        // where it is (the rest of the value can't change the map: it calls nothing)
        if let IRNode::Store { dst, value } = &node
            && let Some((map, key)) = lookup(dst, ctx.types)
            && let Expr::Binary { left, op, right } = unmarked(value)
            && harmless(right)
            && harmless(&key)
            && harmless(map)
        {
            let slot = match unmarked(left) {
                read if lookup(read, ctx.types).is_some_and(|(m, k)| same(m, map) && same(&k, &key)) => Some(method(map.clone(), "__at__", vec![key.clone()])),
                Expr::Method { receiver, method: get, args } if get == "get" && args.len() == 2 && same(receiver, map) && same(&args[0], &key) && harmless(&args[1]) => {
                    // (a key added has a value of zeros: a number 0 needn't be given it)
                    let zero = matches!(unmarked(&args[1]), Expr::Literal(Literal::Int(0))) || matches!(unmarked(&args[1]), Expr::Literal(Literal::Float(f)) if f.to_bits() == 0);
                    Some(if zero && ctx.types.map_types(&ctx.types.of(map)).is_some_and(|(_, v)| v.is_number()) {
                        method(map.clone(), "__added_at__", vec![key.clone()])
                    } else {
                        method(map.clone(), "__slot__", vec![key.clone(), args[1].clone()])
                    })
                }
                _ => None,
            };
            if let Some(mut slot) = slot {
                expr(&mut slot, ctx);
                let mut right = (**right).clone();
                expr(&mut right, ctx);
                let place = ctx.unique();
                let at = Expr::Unary { op: Token::Star, expr: Part::new(Expr::Variable(place.as_str().into())) };
                out.append(&mut ctx.before);
                out.push(IRNode::VarDecl(vec![Local { name: place.as_str().into(), ty: Type::Infer, init: None, data: None }]));
                out.push(IRNode::Assign { name: place.into(), value: slot });
                out.push(IRNode::Store { dst: at.clone(), value: Expr::Binary { left: Part::new(at), op: op.clone(), right: Part::new(right) } });
                continue;
            }
        }
        // `if k in m { return ...m[k]...; }`: the key looked for once, where its entry is kept,
        // and the value read from there (nothing else in the value can change the map)
        if let IRNode::If { cond, then_branch, else_branch } = &node
            && let Expr::Method { receiver: map, method: test, args } = unmarked(cond)
            && test == "contains"
            && let [key] = &args[..]
            && ctx.types.map_types(&ctx.types.of(map)).is_some()
            && harmless(map)
            && harmless(key)
            && let [marks @ .., IRNode::Return(Some(value))] = &then_branch[..]
            && marks.iter().all(|m| matches!(m, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_))))
        {
            let (entry, read) = (ctx.unique(), ctx.unique());
            let mut value = value.clone();
            let mut found = false;
            replace_reads(&mut value, map, key, &read, &mut found, ctx.types);
            if found && harmless(&value) {
                out.push(IRNode::VarDecl(vec![Local { name: entry.as_str().into(), ty: Type::Infer, init: None, data: None }]));
                out.push(IRNode::Assign { name: entry.as_str().into(), value: method((**map).clone(), "__entry__", vec![key.clone()]) });
                let mut then_branch = marks.to_vec();
                then_branch.extend([
                    IRNode::VarDecl(vec![Local { name: read.as_str().into(), ty: Type::Infer, init: None, data: None }]),
                    IRNode::Assign { name: read.into(), value: method((**map).clone(), "value_at", vec![Expr::Variable(entry.as_str().into())]) },
                    IRNode::Return(Some(value)),
                ]);
                let cond = Expr::Binary { left: Part::new(Expr::Variable(entry.into())), op: Token::GreaterEqual, right: Part::new(Expr::Literal(Literal::Int(0))) };
                let else_branch = else_branch.clone().map(|b| stmts(b, ctx));
                out.push(IRNode::If { cond, then_branch, else_branch });
                continue;
            }
        }
        // `a |= b`, `a &= b`, `a -= b`, `a ^= b` of sets (written `a = a | b`): `a` itself changed
        if let IRNode::Assign { name, value } = &node
            && let Expr::Binary { left, op, right } = unmarked(value)
            && matches!(unmarked(left), Expr::Variable(v) if v == name)
            && let Some(changing) = match op {
                Token::Pipe => Some("update"),
                Token::Ampersand => Some("intersection_update"),
                Token::Minus => Some("difference_update"),
                Token::Caret => Some("symmetric_difference_update"),
                _ => None,
            }
            && is_set(&Expr::Variable(name.clone()), ctx.types)
        {
            let wanted = ctx.types.var(name);
            let mut right = (**right).clone();
            given(&mut right, &wanted, ctx);
            out.append(&mut ctx.before);
            out.push(IRNode::Eval(method(Expr::Variable(name.clone()), changing, vec![right])));
            continue;
        }
        // Go's `clear(m);`: `m.clear()`
        if let IRNode::Call { name, args } = &node
            && name == "clear"
            && let [map] = &args[..]
            && is_map(map, ctx.types)
        {
            let mut map = map.clone();
            expr(&mut map, ctx);
            out.append(&mut ctx.before);
            out.push(IRNode::Eval(method(map, "clear", Vec::new())));
            continue;
        }
        // `a |= b` of maps (Python's): `a.update(b)`; and `xs += ys` of lists, `xs.extend(ys)`
        if let IRNode::Assign { name, value } = &node
            && let Expr::Binary { left, op: op @ (Token::Pipe | Token::Plus), right } = unmarked(value)
            && matches!(unmarked(left), Expr::Variable(v) if v == name)
            && let shared = super::lower::shared_name(&ctx.types.var(name)).unwrap_or_default()
            && (*op == Token::Pipe && shared.starts_with("Map<") || *op == Token::Plus && shared.starts_with("List<") && super::lower::shared_name(&ctx.types.of(right)).as_deref() == Some(shared.as_str()))
        {
            let wanted = ctx.types.var(name);
            let mut right = (**right).clone();
            given(&mut right, &wanted, ctx);
            out.append(&mut ctx.before);
            let changing = if *op == Token::Pipe { "update" } else { "extend" };
            out.push(IRNode::Eval(method(Expr::Variable(name.clone()), changing, vec![right])));
            continue;
        }
        // `m = {k: v, ...}` (`let m: dict[K, V] = {}`): the map made in `m` itself, then given
        // each key and value (none of which reads `m`)
        if let IRNode::Assign { name, value } = &node
            && (is_literal(value) || is_empty_braces(value))
            && !format!("{value:?}").contains(&format!("Variable({name:?})"))
            && let wanted = ctx.types.var(name)
            && let Some(owner) = map_type(&wanted)
        {
            out.push(IRNode::Assign { name: name.clone(), value: Expr::Call { name: super::structs::method_function(owner, "new").into(), args: Vec::new() } });
            let (key_type, value_type) = ctx.types.map_types(&wanted).unwrap_or((Ty::Unknown, Ty::Unknown));
            for pair in pairs(value).chunks(2) {
                // (how it was made: Python's `defaultdict`, `OrderedDict`)
                if matches!(&pair[0], Expr::Variable(v) if v == MADE) {
                    out.push(IRNode::Eval(method(Expr::Variable(name.clone()), "__made__", vec![pair[1].clone()])));
                    continue;
                }
                let (mut key, mut value) = (pair[0].clone(), pair[1].clone());
                given(&mut key, &key_type, ctx);
                given(&mut value, &value_type, ctx);
                out.append(&mut ctx.before);
                out.push(IRNode::Eval(method(Expr::Variable(name.clone()), "__setitem__", vec![key, value])));
            }
            continue;
        }
        // `s = {a, b}` (`let s: set[T] = {(0, 0)}`): the set made in `s` itself, then given each
        // value (none of which reads `s`), as a map is above
        if let IRNode::Assign { name, value } = &node
            && let Expr::Call { name: literal, args } = unmarked(value)
            && let Some(how) = set_literal(literal)
            && !format!("{value:?}").contains(&format!("Variable({name:?})"))
            && let wanted = ctx.types.var(name)
            && let Some(owner) = set_type(&wanted)
        {
            let element = ctx.types.set_element(&wanted).unwrap_or(Ty::Unknown);
            out.push(IRNode::Assign { name: name.clone(), value: Expr::Call { name: super::structs::method_function(owner, "new").into(), args: Vec::new() } });
            for value in args {
                let mut value = value.clone();
                given(&mut value, &element, ctx);
                out.append(&mut ctx.before);
                out.push(IRNode::Eval(method(Expr::Variable(name.clone()), "add", vec![value])));
            }
            if how != 0 {
                out.push(IRNode::Eval(method(Expr::Variable(name.clone()), "__made__", vec![Expr::Literal(Literal::Int(how))])));
            }
            continue;
        }
        let node = stmt(node, ctx);
        out.append(&mut ctx.before);
        out.push(node);
    }
    out
}

/// `e` with each `map[key]` read in it made variable `read`, and `found` set if there's one.
fn replace_reads(e: &mut Expr, map: &Expr, key: &Expr, read: &str, found: &mut bool, types: &Types) {
    if lookup(e, types).is_some_and(|(m, k)| same(m, map) && same(&k, key)) {
        *e = Expr::Variable(read.into());
        *found = true;
        return;
    }
    for child in children_mut(e) {
        replace_reads(child, map, key, read, found, types);
    }
}

/// The struct of map type `ty` (`Map<str, int>`), if it's one.
fn map_type(ty: &Ty) -> Option<&str> {
    let Ty::Cell(inner) = ty else { return None };
    let Ty::Struct(owner) = &**inner else { return None };
    owner.starts_with("Map<").then_some(owner.as_str())
}

/// The keys and values of map `literal`, one after the other.
fn pairs(literal: &Expr) -> Vec<Expr> {
    match unmarked(literal) {
        Expr::Call { args, .. } => args.clone(),
        _ => Vec::new(),
    }
}

fn stmt(node: IRNode, ctx: &mut Ctx) -> IRNode {
    match node {
        IRNode::Store { dst, mut value } => {
            let wanted = ctx.types.of(&dst);
            // Rust's `*xs = vec![];` of an `xs: &mut Vec<int>`, which is the list: its values another's from here
            if let Expr::Unary { op: Token::Star, expr: list } = unmarked(&dst)
                && matches!(unmarked(list), Expr::Variable(_))
                && ctx.types.holds_values(&ctx.types.of(list))
            {
                given(&mut value, &wanted, ctx);
                return IRNode::Eval(method((**list).clone(), "__become__", vec![value]));
            }
            given(&mut value, &wanted, ctx);
            // `m[k] = v`
            if let Some((map, mut key)) = lookup(&dst, ctx.types) {
                let mut map = map.clone();
                expr(&mut map, ctx);
                expr(&mut key, ctx);
                return IRNode::Eval(method(map, "__setitem__", vec![key, value]));
            }
            let mut dst = dst;
            place(&mut dst, ctx);
            IRNode::Store { dst, value }
        }
        IRNode::Assign { name, mut value } => {
            let wanted = ctx.types.var(&name);
            given(&mut value, &wanted, ctx);
            IRNode::Assign { name, value }
        }
        IRNode::Return(Some(mut value)) => {
            let wanted = ctx.returns.clone();
            given(&mut value, &wanted, ctx);
            IRNode::Return(Some(value))
        }
        IRNode::If { mut cond, mut then_branch, else_branch } => {
            // `if x not in s { s.add(x); ... }` and `if k not in m { m[k] = v; ... }`: the adding
            // is the test, one look for it (`s.add(x)` says whether `x` was new, see `sets.sf`,
            // and so does `m.__add_new__(k, v)`, see `maps.sf`)
            // (past the markers of where each statement is written)
            let marker = |n: &IRNode| matches!(n, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_)));
            if let Some(at) = then_branch.iter().position(|n| !marker(n))
                && let Some(folded) = added_test(&cond, &then_branch[at], ctx.types)
            {
                cond = folded;
                then_branch.remove(at);
            }
            expr(&mut cond, ctx);
            // (what the test needs made first goes before the `if`, not into it)
            let before = std::mem::take(&mut ctx.before);
            let then_branch = stmts(then_branch, ctx);
            let else_branch = else_branch.map(|b| stmts(b, ctx));
            ctx.before = before;
            IRNode::If { cond, then_branch, else_branch }
        }
        IRNode::Loop { mut cond, mut body, step } => {
            // a `for` loop through a map's keys or a set's values (see `Parser::for_each`): through
            // each place, the holes passed over (see `maps.sf`)
            if let Some(Expr::Binary { left, op: Token::Less, right }) = &mut cond
                && let Expr::Variable(at) = &**left
                && at.contains("_.at")
                && let Expr::Call { name, args } = &**right
                && name == "len"
                && let [all @ Expr::Variable(_)] = &args[..]
                && (is_map(all, ctx.types) || is_set(all, ctx.types))
            {
                let all = all.clone();
                // (`hole != null && hole[at] != 0`, see `__sf_gone`)
                let hole = method(all.clone(), "__hole__", Vec::new());
                let zero = || Part::new(Expr::Literal(Literal::Int(0)));
                let at_hole = Expr::Unary { op: Token::Star, expr: Part::new(Expr::Binary { left: Part::new(hole.clone()), op: Token::Plus, right: Part::new(Expr::Variable(at.clone())) }) };
                let gone = Expr::Binary {
                    left: Part::new(Expr::Binary { left: Part::new(hole), op: Token::BangEqual, right: zero() }),
                    op: Token::AndAnd,
                    right: Part::new(Expr::Binary { left: Part::new(at_hole), op: Token::BangEqual, right: zero() }),
                };
                body.insert(0, IRNode::If { cond: gone, then_branch: vec![IRNode::Continue(0)], else_branch: None });
                **right = method(all, "__ends__", Vec::new());
            }
            if let Some(cond) = &mut cond {
                expr(cond, ctx);
            }
            // (what the test needs made first is made anew for each round's: `loop { ...; if !test { break } ... }`)
            let mut before = std::mem::take(&mut ctx.before);
            let mut body = stmts(body, ctx);
            if !before.is_empty()
                && let Some(test) = cond.take()
            {
                before.push(IRNode::If { cond: Expr::Unary { op: Token::Bang, expr: Part::new(test) }, then_branch: vec![IRNode::Break(0)], else_branch: None });
                before.append(&mut body);
                body = before;
            }
            IRNode::Loop { cond, body, step: stmts(step, ctx) }
        }
        other => {
            let mut one = [other];
            super::cells::exprs_mut(&mut one, &mut |e| expr(e, ctx));
            let [other] = one;
            other
        }
    }
}

/// `value`, going where a value of type `wanted` goes, rewritten: a map written out as it, a map
/// of that type.
fn given(value: &mut Expr, wanted: &Ty, ctx: &mut Ctx) {
    // a generic struct's value made without its types (`BinaryHeap::new()`, see `structs::NEW`): the function of the
    // copy that's wanted
    if made_generic(value, wanted, ctx) {
        return;
    }
    // Java's `int x = queue.poll()`, where there must be one
    if let Some(sure) = ctx.types.unboxed(value, wanted)
        && let Expr::Method { method, .. } = unmarked_mut(value)
    {
        *method = sure.into();
    }
    if let Expr::ArrayLit { elems, .. } = value
        && let Some(element) = ctx.types.list_element(wanted).or_else(|| wanted.array().map(|(element, _)| element))
    {
        for one in elems {
            made_generic(one, &element, ctx);
        }
    }
    // a tuple written out where one of as many values is wanted: of that type (`(1, 2)` where a
    // `(float, int)` goes), each value given its own
    if let Expr::Call { name, args } = unmarked(value)
        && name == super::tuples::LITERAL
        && let Ty::Struct(tuple) = wanted
        && super::tuples::size(tuple) == Some(args.len())
        && let Some(def) = ctx.types.defs().strukt(tuple)
    {
        let field_types: Vec<Ty> = def.fields.iter().map(|f| Ty::from_declared(&f.ty)).collect();
        let mut fields = Vec::new();
        for (i, (mut value, ty)) in args.clone().into_iter().zip(field_types).enumerate() {
            given(&mut value, &ty, ctx);
            fields.push((Some(format!("_{i}").into()), value));
        }
        *value = Expr::StructLit { name: Some(tuple.as_str().into()), fields, call: false, at: 0, heap: super::ast::Heap::No };
        return;
    }
    if (is_literal(value) || is_empty_braces(value))
        && let Some(made) = made(value, wanted, ctx)
    {
        *value = made;
        return;
    }
    if set_written(value)
        && let Some(made) = made_set(value, wanted, ctx)
    {
        *value = made;
        return;
    }
    expr(value, ctx);
}

/// `value`, if it's a generic struct's made without its types (see `structs::NEW`), made a call of the copy `wanted` is (or, where
/// that's no copy of it, of the one its own arguments say).
fn made_generic(value: &mut Expr, wanted: &Ty, ctx: &mut Ctx) -> bool {
    let Expr::Call { name, args } = unmarked(value) else { return false };
    let Some((template, function)) = super::structs::new_generic(name) else { return false };
    let copy = |ty: &Ty| match ty.record() {
        Some(Ty::Struct(s)) if s.strip_prefix(template).is_some_and(|rest| rest.starts_with('<')) => Some(s),
        _ => None,
    };
    let Some(owner) = copy(wanted).or_else(|| copy(&ctx.types.of(value))) else { return false };
    let (name, mut args) = (super::structs::method_function(&owner, function), args.clone());
    for arg in &mut args {
        expr(arg, ctx);
    }
    *value = Expr::Call { name: name.into(), args };
    true
}

/// The values given to call `e` (or a struct's fields written out) that are generic structs' made without their types
/// (`f(BinaryHeap::new())`): of the types its parameters are.
fn generics_in(e: &mut Expr, ctx: &mut Ctx) {
    let is_new = |e: &Expr| matches!(unmarked(e), Expr::Call { name, .. } if super::structs::new_generic(name).is_some());
    let own = |ty: &super::Type| Ty::from_declared(ty);
    match e {
        Expr::Call { name, args } if args.iter().any(is_new) => {
            let wanted = ctx.types.param_types(name).unwrap_or_default();
            for (arg, wanted) in args.iter_mut().zip(wanted) {
                made_generic(arg, &wanted, ctx);
            }
        }
        Expr::Method { receiver, method, args } if args.iter().any(is_new) => {
            let receiver = ctx.types.of(receiver);
            let named = ctx.types.method_named(&receiver, method, args.len(), args.first());
            let (function, before) = match ctx.types.method_target(&receiver, &named) {
                MethodTarget::Struct { method, .. } => (method.function.clone(), 1),
                MethodTarget::Function(function) => (function.into(), 1),
                MethodTarget::Array(function) => (function.into(), 2),
                _ => return,
            };
            let wanted = ctx.types.param_types(&function).unwrap_or_default();
            for (arg, wanted) in args.iter_mut().zip(wanted.into_iter().skip(before)) {
                made_generic(arg, &wanted, ctx);
            }
        }
        Expr::StructLit { name: Some(name), fields, .. } if fields.iter().any(|(_, value)| is_new(value)) => {
            let types: Vec<(Name, Ty)> = ctx.types.defs().strukt(name).map(|s| s.fields.iter().map(|f| (f.name.clone(), own(&f.ty))).collect()).unwrap_or_default();
            for (i, (field, value)) in fields.iter_mut().enumerate() {
                let wanted = match field {
                    Some(field) => types.iter().find(|(name, _)| name == field),
                    None => types.get(i),
                };
                if let Some((_, wanted)) = wanted {
                    made_generic(value, wanted, ctx);
                }
            }
        }
        _ => {}
    }
}

/// Whether `e` is a set written out (`#set(...)`, `#set_from(xs)`, or values in braces that
/// aren't a struct's: `{1, 2}` where a set is wanted).
fn set_written(e: &Expr) -> bool {
    match unmarked(e) {
        Expr::Call { name, .. } => set_literal(name).is_some() || set_from(name).is_some(),
        Expr::StructLit { name: None, fields, .. } => fields.iter().all(|(name, _)| name.is_none()),
        _ => false,
    }
}

/// The struct of set type `ty` (`Set<int>`), if it's one.
fn set_type(ty: &Ty) -> Option<&str> {
    let Ty::Cell(inner) = ty else { return None };
    let Ty::Struct(owner) = &**inner else { return None };
    owner.starts_with("Set<").then_some(owner.as_str())
}

/// Whether `e` is a set.
fn is_set(e: &Expr, types: &Types) -> bool {
    types.set_element(&types.of(e)).is_some()
}

/// Set `written` (see `set_written`) made, of type `wanted` (or, where that isn't a set's,
/// of its own type), in a hidden variable before the statement: that variable.
fn made_set(written: &Expr, wanted: &Ty, ctx: &mut Ctx) -> Option<Expr> {
    let ty = if set_type(wanted).is_some() { wanted.clone() } else { ctx.types.of(written) };
    let owner = set_type(&ty)?.to_string();
    let element = ctx.types.set_element(&ty).unwrap_or(Ty::Unknown);
    let name = ctx.unique();
    ctx.types.made_var(&name, ty.clone());
    let new = |function: &str, args: Vec<Expr>| Expr::Call { name: super::structs::method_function(&owner, function).into(), args };
    let mut made = vec![IRNode::VarDecl(vec![Local { name: name.as_str().into(), ty: ty.declared(), init: None, data: None }])];
    match unmarked(written) {
        // `set(xs)`: of a list's or an array's values, a set's, a map's keys
        Expr::Call { name: from, args } if set_from(from).is_some() => {
            let mut xs = args.first()?.clone();
            expr(&mut xs, ctx);
            let of = ctx.types.of(&xs);
            let value = if ctx.types.set_element(&of).is_some() {
                method(xs, "copy", Vec::new())
            } else if ctx.types.map_types(&of).is_some() {
                new("from_list", vec![method(xs, "keys", Vec::new())])
            } else if of == Ty::Str {
                new("from_list", vec![Expr::Call { name: ("list_chars").into(), args: vec![xs] }])
            } else if let Ty::Array(_, n) = of {
                new("from", vec![xs, Expr::Literal(Literal::Int(n as i64))])
            } else {
                new("from_list", vec![xs])
            };
            // (a value like a call's, made when it's come to: `ok && len(set(xs)) > 2`)
            if set_from(from) == Some(0) {
                return Some(value);
            }
            made.push(IRNode::Assign { name: name.as_str().into(), value });
        }
        other => {
            let values: Vec<Expr> = match other {
                Expr::Call { args, .. } => args.clone(),
                Expr::StructLit { fields, .. } => fields.iter().map(|(_, value)| value.clone()).collect(),
                _ => Vec::new(),
            };
            made.push(IRNode::Assign { name: name.as_str().into(), value: new("new", Vec::new()) });
            for mut value in values {
                given(&mut value, &element, ctx);
                made.extend(std::mem::take(&mut ctx.before));
                made.push(IRNode::Eval(method(Expr::Variable(name.as_str().into()), "add", vec![value])));
            }
        }
    }
    // (how it was made, for `print`: Rust's, Java's, JavaScript's)
    let how = match unmarked(written) {
        Expr::Call { name, .. } => set_literal(name).or_else(|| set_from(name)).unwrap_or(0),
        _ => 0,
    };
    if how != 0 {
        made.push(IRNode::Eval(method(Expr::Variable(name.as_str().into()), "__made__", vec![Expr::Literal(Literal::Int(how))])));
    }
    ctx.before.extend(made);
    Some(Expr::Variable(name.into()))
}

/// The method of a set that operator `op` is (`a | b` is `a.union(b)`), and whether what it
/// gives is the opposite (`!=`).
fn set_method(op: &Token) -> Option<(&'static str, bool)> {
    Some(match op {
        Token::Pipe => ("union", false),
        Token::Ampersand => ("intersection", false),
        Token::Minus => ("difference", false),
        Token::Caret => ("symmetric_difference", false),
        Token::LessEqual => ("issubset", false),
        Token::GreaterEqual => ("issuperset", false),
        Token::Less => ("__lt__", false),
        Token::Greater => ("__gt__", false),
        Token::EqualEqual => ("__eq__", false),
        Token::BangEqual => ("__eq__", true),
        _ => return None,
    })
}

fn is_literal(e: &Expr) -> bool {
    matches!(unmarked(e), Expr::Call { name, .. } if name == LITERAL)
}

fn is_empty_braces(e: &Expr) -> bool {
    matches!(unmarked(e), Expr::StructLit { name: None, fields, .. } if fields.is_empty())
}

/// Map `literal` (`#map(...)` or `{}`) made, of type `wanted`, in a hidden variable before the
/// statement: that variable. None if `wanted` isn't a map's type.
fn made(literal: &Expr, wanted: &Ty, ctx: &mut Ctx) -> Option<Expr> {
    let owner = map_type(wanted)?;
    let pairs = pairs(literal);
    let name = ctx.unique();
    ctx.types.made_var(&name, wanted.clone());
    let mut made = vec![
        IRNode::VarDecl(vec![Local { name: name.as_str().into(), ty: wanted.declared(), init: None, data: None }]),
        IRNode::Assign { name: name.as_str().into(), value: Expr::Call { name: super::structs::method_function(owner, "new").into(), args: Vec::new() } },
    ];
    let (key_type, value_type) = ctx.types.map_types(wanted).unwrap_or((Ty::Unknown, Ty::Unknown));
    for pair in pairs.chunks(2) {
        if matches!(&pair[0], Expr::Variable(v) if v == MADE) {
            made.push(IRNode::Eval(method(Expr::Variable(name.as_str().into()), "__made__", vec![pair[1].clone()])));
            continue;
        }
        let (mut key, mut value) = (pair[0].clone(), pair[1].clone());
        given(&mut key, &key_type, ctx);
        given(&mut value, &value_type, ctx);
        made.push(IRNode::Eval(method(Expr::Variable(name.as_str().into()), "__setitem__", vec![key, value])));
    }
    ctx.before.extend(made);
    Some(Expr::Variable(name.into()))
}

/// Whether working `e` out can't change anything: variables, numbers, strings, arithmetic.
fn harmless(e: &Expr) -> bool {
    match e {
        Expr::Literal(_) | Expr::Variable(_) => true,
        Expr::At { expr, .. } | Expr::Cast { expr, .. } | Expr::Unary { op: Token::Minus | Token::Bang | Token::Tilde, expr } => harmless(expr),
        Expr::Binary { left, right, .. } => harmless(left) && harmless(right),
        _ => false,
    }
}

/// Whether `a` and `b` are written alike (where each is written aside).
fn same(a: &Expr, b: &Expr) -> bool {
    fn written(e: &Expr) -> String {
        let text = format!("{e:?}");
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(at) = rest.find("at: \"") {
            out.push_str(&rest[..at]);
            let after = &rest[at + 5..];
            rest = after.find('"').map_or("", |end| &after[end + 1..]);
        }
        out.push_str(rest);
        out
    }
    written(a) == written(b)
}

/// The map and the key of `e`, if it's `m[k]` of a map `m`.
fn lookup<'a>(e: &'a Expr, types: &Types) -> Option<(&'a Expr, Expr)> {
    let e = unmarked(e);
    let Expr::Unary { op: Token::Star, expr } = e else { return None };
    let Expr::Binary { left, op: Token::Plus, right } = unmarked(expr) else { return None };
    let Expr::Bounds { index, .. } = &**right else { return None };
    types.map_types(&types.of(left)).is_some().then(|| (&**left, (**index).clone()))
}

/// The map and the number of `e`, if it's a loop's `*(m + i)` (key number `i`) of a map `m`.
fn numbered<'a>(e: &'a Expr, types: &Types) -> Option<(&'a Expr, &'a Expr)> {
    let Expr::Unary { op: Token::Star, expr } = unmarked(e) else { return None };
    let Expr::Binary { left, op: Token::Plus, right } = unmarked(expr) else { return None };
    (!matches!(**right, Expr::Bounds { .. }) && types.map_types(&types.of(left)).is_some()).then_some((&**left, &**right))
}

pub(crate) fn unmarked(e: &Expr) -> &Expr {
    match e {
        Expr::At { expr, .. } => unmarked(expr),
        e => e,
    }
}

fn unmarked_mut(e: &mut Expr) -> &mut Expr {
    match e {
        Expr::At { expr, .. } => unmarked_mut(expr),
        e => e,
    }
}

/// Condition `cond` (an `if`'s) with its last part, `x not in s` (or `k not in m`), the adding
/// itself, if the `if`'s first statement `first` adds `x` to set `s` (`s.add(x)`) or gives `k` a
/// value in map `m` that calls nothing (`m[k] = v`): `s.add(x)`, `m.__add_new__(k, v)`, true if
/// `x` (`k`) wasn't there. The parts before it are worked out first as they were.
fn added_test(cond: &Expr, first: &IRNode, types: &Types) -> Option<Expr> {
    match unmarked(cond) {
        Expr::Binary { left, op: Token::AndAnd, right } => {
            let right = added_test(right, first, types)?;
            Some(Expr::Binary { left: left.clone(), op: Token::AndAnd, right: Part::new(right) })
        }
        Expr::Unary { op: Token::Bang, expr } => {
            let Expr::Method { receiver, method: tested, args } = unmarked(expr) else { return None };
            let [x] = &args[..] else { return None };
            let all = &**receiver;
            if !matches!(tested.as_str(), "contains" | "__contains__") || !harmless(all) || !harmless(x) {
                return None;
            }
            match first {
                IRNode::Eval(Expr::Method { receiver, method: added, args }) if is_set(all, types) && matches!(added.as_str(), "add" | "insert") && args.len() == 1 && same(receiver, all) && same(&args[0], x) => {
                    Some(method(all.clone(), "add", vec![x.clone()]))
                }
                IRNode::Store { dst, value } if is_map(all, types) && harmless(value) && lookup(dst, types).is_some_and(|(m, k)| same(m, all) && same(&k, x)) => {
                    Some(method(all.clone(), "__add_new__", vec![x.clone(), value.clone()]))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Which of a tuple's `n` values index `e` is, if it's a number written in the code (`t[1]`,
/// `t[-1]`, as Python's).
pub fn tuple_index(e: &Expr, n: usize) -> Option<usize> {
    let k = match unmarked(e) {
        Expr::Literal(Literal::Int(k)) => *k,
        Expr::Unary { op: Token::Minus, expr } => match unmarked(expr) {
            Expr::Literal(Literal::Int(k)) => -*k,
            _ => return None,
        },
        _ => return None,
    };
    let k = if k < 0 { k + n as i64 } else { k };
    (0..n as i64).contains(&k).then_some(k as usize)
}

fn method(receiver: Expr, name: &str, args: Vec<Expr>) -> Expr {
    Expr::Method { receiver: Part::new(receiver), method: name.into(), args }
}

/// `*(m.__at__(k))`: where `m[k]`'s value is, to be changed there.
fn at(map: &Expr, mut key: Expr, ctx: &mut Ctx) -> Expr {
    let mut map = map.clone();
    expr(&mut map, ctx);
    expr(&mut key, ctx);
    Expr::Unary { op: Token::Star, expr: Part::new(method(map, "__at__", vec![key])) }
}

/// Place `e` written to (a field of `m[k]`, say): a map's value in it is where the value is.
fn place(e: &mut Expr, ctx: &mut Ctx) {
    if let Some((map, key)) = lookup(e, ctx.types) {
        *e = at(map, key, ctx);
        return;
    }
    match e {
        Expr::At { expr, .. } => place(expr, ctx),
        Expr::Field { base, .. } => place(base, ctx),
        other => expr(other, ctx),
    }
}

/// The types of the parameters a call's arguments go to (`args` of method `method` of
/// `receiver`'s type, or of function `name`).
fn wanted_args(e: &Expr, types: &Types) -> Vec<Ty> {
    match e {
        Expr::Method { receiver, method, .. } => match types.method_target(&types.of(receiver), method) {
            MethodTarget::Struct { method: m, .. } => types.param_types(&m.function).map(|p| p.into_iter().skip(1).collect()).unwrap_or_default(),
            MethodTarget::Function(f) => types.param_types(&f).map(|p| p.into_iter().skip(1).collect()).unwrap_or_default(),
            MethodTarget::Array(f) => types.param_types(&f).map(|p| p.into_iter().skip(2).collect()).unwrap_or_default(),
            _ => Vec::new(),
        },
        Expr::Call { name, .. } => types.param_types(name).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Whether `e` is a map.
fn is_map(e: &Expr, types: &Types) -> bool {
    types.map_types(&types.of(e)).is_some()
}

/// `key` without the `&` Rust writes before a key it lends (`m.get(&k)`, `m[&k]`), where the map's
/// keys aren't pointers.
fn lent_key(key: &mut Expr, map: &Expr, types: &Types) {
    let keys_are_pointers = types.map_types(&types.of(map)).is_some_and(|(k, _)| matches!(k, Ty::Ptr(_)));
    if !keys_are_pointers
        && let Expr::Unary { op: Token::Ampersand, expr: lent } = unmarked(key)
    {
        *key = (**lent).clone();
    }
}

/// Rust's ways with a map, made Surf's (see `maps.sf`): `m.get(&k)` (one argument: Python's
/// `m.get(k, d)` has two) is `get_some`, which gives an optional; `m.entry(k).or_insert(v)` is
/// where `k`'s value is, given `v` first if it isn't there (`__slot__`), and `.or_default()` the
/// same with a value of zeros (`__added_at__`); the `&` before a key goes.
fn rust_ways(e: &mut Expr, types: &Types) {
    let Expr::Method { receiver, method, args } = e else { return };
    // `m.entry(k).or_insert(v)`
    if let Expr::Method { receiver: map, method: entry, args: key } = unmarked(receiver)
        && entry == "entry"
        && key.len() == 1
        && is_map(map, types)
    {
        let (map, mut key) = ((**map).clone(), key[0].clone());
        lent_key(&mut key, &map, types);
        match (method.as_str(), &args[..]) {
            ("or_insert", [value]) => *e = self::method(map, "__slot__", vec![key, value.clone()]),
            ("or_default", []) => *e = self::method(map, "__added_at__", vec![key]),
            _ => {}
        }
        return;
    }
    // `m.entry(k).and_modify(f).or_insert(v)`: `f` given where `k`'s value is, or `k` given `v`
    if let Expr::Method { receiver: modified, method: modify, args: change } = unmarked(receiver)
        && modify == "and_modify"
        && change.len() == 1
        && let Expr::Method { receiver: map, method: entry, args: key } = unmarked(modified)
        && entry == "entry"
        && key.len() == 1
        && is_map(map, types)
        && method == "or_insert"
        && args.len() == 1
    {
        let (map, mut key) = ((**map).clone(), key[0].clone());
        lent_key(&mut key, &map, types);
        *e = self::method(map, "__modify_or_insert__", vec![key, change[0].clone(), args[0].clone()]);
        return;
    }
    // (a set's: Rust's `s.contains(&x)`, `a.union(&b)`: the `&` goes, where its values aren't pointers)
    if let Some(element) = types.set_element(&types.of(receiver)) {
        if !matches!(element, Ty::Ptr(_))
            && let Some(Expr::Unary { op: Token::Ampersand, expr: lent }) = args.first().map(unmarked)
        {
            args[0] = (**lent).clone();
        }
        *method = types.method_named(&types.of(receiver), method, args.len(), args.first()).into();
        return;
    }
    // (a list's: Rust's `.count()`, Python's `xs.count(x)`)
    if types.list_element(&types.of(receiver)).is_some() {
        *method = types.method_named(&types.of(receiver), method, args.len(), args.first()).into();
        return;
    }
    if !is_map(receiver, types) {
        return;
    }
    if matches!(method.as_str(), "get" | "get_mut" | "contains_key" | "remove" | "entry")
        && let Some(key) = args.first_mut()
    {
        lent_key(key, receiver, types);
    }
    let named = types.method_named(&types.of(receiver), method, args.len(), args.first());
    *method = named.into();
}

/// `e` with each of its maps' brackets made a call, and each map written out made (see the top).
fn expr(e: &mut Expr, ctx: &mut Ctx) {
    generics_in(e, ctx);
    // a tuple written out: its struct, of its values' types (see `tuples`)
    if let Expr::Call { name, args } = unmarked(e)
        && name == super::tuples::LITERAL
        && let Ty::Struct(tuple) = ctx.types.tuple_of(args)
    {
        let mut fields = Vec::new();
        for (i, mut value) in args.clone().into_iter().enumerate() {
            expr(&mut value, ctx);
            fields.push((Some(format!("_{i}").into()), value));
        }
        *e = Expr::StructLit { name: Some(tuple.as_str().into()), fields, call: false, at: 0, heap: super::ast::Heap::No };
        return;
    }
    // a loop's pair of values (see `tuples::EACH_PART`): a map's key or value, or a tuple's
    if let Expr::Call { name, args } = unmarked(e)
        && name == super::tuples::EACH_PART
        && let [all, at, Expr::Literal(Literal::Int(k))] = &args[..]
    {
        let (mut all, mut at, k) = (all.clone(), at.clone(), *k);
        let is_map = ctx.types.map_types(&ctx.types.of(&all)).is_some();
        expr(&mut all, ctx);
        expr(&mut at, ctx);
        *e = if is_map {
            method(all, if k == 0 { "key_at" } else { "value_at" }, vec![at])
        } else {
            let mut value = Expr::Unary { op: Token::Star, expr: Part::new(Expr::Binary { left: Part::new(all), op: Token::Plus, right: Part::new(at) }) };
            expr(&mut value, ctx);
            Expr::Field { base: Part::new(value), field: format!("_{k}").into() }
        };
        return;
    }
    // a tuple's value, by any language's name for it (`t.0`, `t.Item1`, `p.first`): its field
    // (see `tuples::field`); and Python's `t[0]`, a number written in the code
    if let Expr::Field { base, field } = e
        && let Some(Ty::Struct(tuple)) = ctx.types.of(base).record()
        && let Some(n) = super::tuples::numbered(&tuple)
        && let Some(canonical) = super::tuples::field(field, n)
    {
        *field = canonical;
        expr(base, ctx);
        return;
    }
    if let Expr::Unary { op: Token::Star, expr: inner } = unmarked(e)
        && let Expr::Binary { left, op: Token::Plus, right } = unmarked(inner)
        && let Some(n) = super::tuples::size_of(&ctx.types.of(left))
        && let Expr::Bounds { index, .. } = &**right
        && let Some(k) = tuple_index(index, n)
    {
        let mut base = (**left).clone();
        expr(&mut base, ctx);
        *e = Expr::Field { base: Part::new(base), field: format!("_{k}").into() };
        return;
    }
    // `__sf_kept(x)` (a map's key, a set's value, as it's put in): a list, set or map as a copy
    // of its own (its `__kept__`), anything else as it is
    if let Expr::Call { name, args } = unmarked(e)
        && name == KEPT
        && let [value] = &args[..]
    {
        let mut value = value.clone();
        expr(&mut value, ctx);
        let shared = super::lower::shared_name(&ctx.types.of(&value)).filter(|s| s.starts_with("List<") || s.starts_with("Set<") || s.starts_with("Map<"));
        *e = match shared {
            Some(_) => method(value, "__kept__", Vec::new()),
            None => value,
        };
        return;
    }
    if made_generic(e, &Ty::Unknown, ctx) {
        return;
    }
    // a set written out where no type says what it is: of its own
    if matches!(unmarked(e), Expr::Call { name, .. } if set_literal(name).is_some() || set_from(name).is_some())
        && let Some(made) = made_set(e, &Ty::Unknown, ctx)
    {
        *e = made;
        return;
    }
    // sets' operators: their methods (Rust's `&a | &b`: the sets)
    let lent_set = |e: &Expr, types: &Types| match unmarked(e) {
        Expr::Unary { op: Token::Ampersand, expr } if is_set(expr, types) => Some((**expr).clone()),
        _ => None,
    };
    if let Expr::Binary { left, op, right } = e
        && let Some((name, opposite)) = set_method(op)
        && (is_set(left, ctx.types) || lent_set(left, ctx.types).is_some())
    {
        let left = lent_set(left, ctx.types).unwrap_or_else(|| (**left).clone());
        let right = lent_set(right, ctx.types).unwrap_or_else(|| (**right).clone());
        let wanted = ctx.types.of(&left);
        let (mut left, mut right) = (left, right);
        expr(&mut left, ctx);
        given(&mut right, &wanted, ctx);
        let call = method(left, name, vec![right]);
        *e = if opposite { Expr::Unary { op: Token::Bang, expr: Part::new(call) } } else { call };
        return;
    }
    // (an array compared with a list: the list first, `xs == [1, 2]`'s way round)
    if let Expr::Binary { left, op: Token::EqualEqual | Token::BangEqual, right } = e
        && ctx.types.of(left).array().is_some()
        && super::lower::shared_name(&ctx.types.of(right)).is_some_and(|s| s.starts_with("List<"))
    {
        std::mem::swap(left, right);
    }
    // two lists or two maps of one type compared (`a == b`, `a != b`): by their values, as a
    // list's or a map's are as a key (Python's, Rust's), and `a | b` of maps a new one with
    // both's keys (Python's; `b`'s value where both have a key); a list or a map and `null` are
    // compared as they are
    if let Expr::Binary { left, op: op @ (Token::EqualEqual | Token::BangEqual | Token::Pipe | Token::Plus), right } = e
        && let left_type = ctx.types.of(left)
        && let Some(shared) = super::lower::shared_name(&left_type)
        && let queues = (matches!(op, Token::EqualEqual | Token::BangEqual) && ctx.types.queue_element(&left_type).is_some())
        && (shared.starts_with("List<") && *op != Token::Pipe || shared.starts_with("Map<") && *op != Token::Plus || queues)
        && (super::lower::shared_name(&ctx.types.of(right)).as_deref() == Some(shared.as_str())
            || shared.starts_with("Map<") && (is_literal(right) || is_empty_braces(right))
            // (a list and an array of its values' type: the array's values as a list)
            || shared.starts_with("List<") && *op != Token::Plus && ctx.types.of(right).array().is_some_and(|(element, _)| ctx.types.list_element(&left_type) == Some(element)))
    {
        // (and `a + b` of lists, Python's: a new list of `a`'s values, then `b`'s)
        let name = match op {
            Token::Pipe => "__or__",
            Token::Plus => "__add__",
            _ if queues => "__eq__",
            _ => "__key_eq__",
        };
        let opposite = *op == Token::BangEqual;
        let (mut left, mut right) = ((**left).clone(), (**right).clone());
        expr(&mut left, ctx);
        given(&mut right, &left_type, ctx);
        let call = method(left, name, vec![right]);
        *e = if opposite { Expr::Unary { op: Token::Bang, expr: Part::new(call) } } else { call };
        return;
    }
    // two arrays of one type of value put together (Python's `a + b`): the list of `a`'s values,
    // then `b`'s (see `arrays.sf`)
    if let Expr::Binary { left, op: Token::Plus, right } = e
        && let (Ty::Array(a, _), Ty::Array(b, _)) = (ctx.types.of(left), ctx.types.of(right))
        && a == b
    {
        let (mut left, mut right) = ((**left).clone(), (**right).clone());
        expr(&mut left, ctx);
        expr(&mut right, ctx);
        *e = method(method(left, "to_vec", Vec::new()), "__add__", vec![method(right, "to_vec", Vec::new())]);
        return;
    }
    // two `Counter`s added or taken from each other (Python's `a + b`, `a - b`): a new one, of the
    // keys left above 0 (see `maps.sf`)
    if let Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } = e
        && let Some((key, _)) = ctx.types.map_types(&ctx.types.of(left))
        && ctx.types.of(left) == ctx.types.of(right)
    {
        let function = format!("{}<{}>", if *op == Token::Plus { "map_counter_add" } else { "map_counter_sub" }, super::types::generic_arg(&key));
        let (mut left, mut right) = ((**left).clone(), (**right).clone());
        expr(&mut left, ctx);
        expr(&mut right, ctx);
        *e = Expr::Call { name: function.into(), args: vec![left, right] };
        return;
    }
    // a loop's value of a set (its value at place `i`, see `Parser::for_each`)
    if let Expr::Unary { op: Token::Star, expr: inner } = unmarked(e)
        && let Expr::Binary { left, op: Token::Plus, right } = unmarked(inner)
        && !matches!(**right, Expr::Bounds { .. })
        && is_set(left, ctx.types)
    {
        let (mut set, mut number) = ((**left).clone(), (**right).clone());
        expr(&mut set, ctx);
        expr(&mut number, ctx);
        *e = method(set, "value_at", vec![number]);
        return;
    }
    // Rust's `q.iter()` of a queue: itself
    if let Expr::Method { receiver, method, args } = unmarked(e)
        && matches!(method.as_str(), "iter" | "into_iter")
        && args.is_empty()
        && ctx.types.queue_element(&ctx.types.of(receiver)).is_some()
    {
        let mut queue = (**receiver).clone();
        expr(&mut queue, ctx);
        *e = queue;
        return;
    }
    // a queue's value number `i`: a loop's, or `q[i]`, which may be counted from the end, and given another value
    if let Expr::Unary { op: Token::Star, expr: inner } = unmarked(e)
        && let Expr::Binary { left, op: Token::Plus, right } = unmarked(inner)
        && ctx.types.queue_element(&ctx.types.of(left)).is_some()
    {
        let looped = matches!(&**left, Expr::Variable(v) if v.contains("_.items"));
        let (mut queue, mut number) = ((**left).clone(), (**right).clone());
        if let Expr::Bounds { index, .. } = number {
            number = (*index).clone();
        }
        expr(&mut queue, ctx);
        expr(&mut number, ctx);
        *e = if looped { method(queue, "value_at", vec![number]) } else { Expr::Unary { op: Token::Star, expr: Part::new(method(queue, "__at__", vec![number])) } };
        return;
    }
    // a struct written out: a field that's a set given values in braces
    if let Expr::StructLit { name: Some(strukt), fields, .. } = e {
        for (field_name, value) in fields.iter_mut() {
            if let Some(field_name) = field_name
                && set_written(value)
                && let Some(ty) = ctx.types.defs().field_type(strukt, field_name).map(|t| Ty::from_declared(&t))
                && set_type(&ty).is_some()
                && let Some(made) = made_set(value, &ty, ctx)
            {
                *value = made;
            }
        }
    }
    // Go's `clear(m)`: `m.clear()`
    if let Expr::Call { name, args } = e
        && name == "clear"
        && let [map] = &args[..]
        && is_map(map, ctx.types)
    {
        let mut map = map.clone();
        expr(&mut map, ctx);
        *e = method(map, "clear", Vec::new());
        return;
    }
    rust_ways(e, ctx.types);
    // a map's `m.size`, `d.Count` (a call of its method), an entry's `kv.Key` (its field)
    if let Expr::Field { base, field } = e
        && let Some((name, call)) = ctx.types.map_property(&ctx.types.of(base), field)
    {
        let base = std::mem::replace(&mut **base, Expr::Variable(String::new().into()));
        *e = if call { method(base, name, Vec::new()) } else { Expr::Field { base: Part::new(base), field: name.into() } };
    }
    if let Some((map, key)) = lookup(e, ctx.types) {
        let mut map = map.clone();
        let mut key = key;
        // (Rust's `m[&k]`)
        lent_key(&mut key, &map, ctx.types);
        expr(&mut map, ctx);
        expr(&mut key, ctx);
        *e = method(map, "__getitem__", vec![key]);
        return;
    }
    if let Some((map, number)) = numbered(e, ctx.types) {
        let (mut map, mut number) = (map.clone(), number.clone());
        expr(&mut map, ctx);
        expr(&mut number, ctx);
        *e = method(map, "key_at", vec![number]);
        return;
    }
    // (`&m[k]`, and a method's receiver: the value where it is, which the method may change)
    if let Expr::Unary { op: Token::Ampersand, expr: inner } = e
        && let Some((map, key)) = lookup(inner, ctx.types)
    {
        let mut map = map.clone();
        let mut key = key;
        expr(&mut map, ctx);
        expr(&mut key, ctx);
        *e = method(map, "__at__", vec![key]);
        return;
    }
    // a call's arguments: a map written out as one is of the parameter's type
    if matches!(e, Expr::Method { .. } | Expr::Call { .. }) && !is_literal(e) {
        let wanted = wanted_args(e, ctx.types);
        let args = match e {
            Expr::Method { args, .. } | Expr::Call { args, .. } => args,
            _ => unreachable!(),
        };
        for (i, arg) in args.iter_mut().enumerate() {
            if (is_literal(arg) || is_empty_braces(arg))
                && let Some(made) = wanted.get(i).and_then(|w| made(arg, w, ctx))
            {
                *arg = made;
            } else if set_written(arg)
                && let Some(made) = wanted.get(i).filter(|w| set_type(w).is_some()).and_then(|w| made_set(arg, w, ctx))
            {
                *arg = made;
            } else if wanted.get(i).is_some_and(|w| ctx.types.list_element(w).is_some()) && is_set(arg, ctx.types) {
                // a set's values where a list goes (C#'s `new HashSet<int>(other)`): a list of them
                *arg = method(arg.clone(), "to_list", Vec::new());
            } else if wanted.get(i).is_some_and(|w| ctx.types.list_element(w).is_some()) && ctx.types.queue_element(&ctx.types.of(arg)).is_some() {
                // (and a queue's: Python's `q.extend(other)`)
                *arg = method(arg.clone(), "to_list", Vec::new());
            } else if let Some(owner) = wanted.get(i).and_then(|w| set_type(w))
                && !is_set(arg, ctx.types)
            {
                // a list's or an array's values where a set goes (Java's `s.addAll(xs)`): a set of them
                let of = ctx.types.of(arg);
                let function = |name: &str| super::structs::method_function(owner, name);
                if ctx.types.list_element(&of).is_some() {
                    *arg = Expr::Call { name: function("from_list").into(), args: vec![arg.clone()] };
                } else if let Ty::Array(_, n) = of {
                    *arg = Expr::Call { name: function("from").into(), args: vec![arg.clone(), Expr::Literal(Literal::Int(n as i64))] };
                }
            }
        }
    }
    if let Expr::Method { receiver, .. } = e
        && let Some((map, key)) = lookup(receiver, ctx.types)
    {
        let place = at(map, key, ctx);
        **receiver = place;
    }
    for child in children_mut(e) {
        expr(child, ctx);
    }
}
