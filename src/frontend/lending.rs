//! Struct parameters a function only reads are lent to it, as strings are: the caller passes the
//! address of its own value (a variable's place, or a value it just made and cleans up after the
//! statement), with nothing copied or held once more for the call, and the function doesn't
//! clean the parameter up where it returns. A parameter the function gives a new value, changes
//! a field of, takes the address of, or hands to anything that might change it is given to the
//! function as before: a copy of its own, which it cleans up.
//!
//! Only structs without a destructor are lent (one with a destructor is moved where it goes,
//! which a loan can't be), and not a class others are made from (a copy of one for a parameter
//! of its base class is that class, which the value lent wouldn't be). And only to functions called by
//! name: one also called through a function value, a trait's or a class's dispatch, or a
//! constructor's maker is given its arguments by code that passes on what it got, as its own.

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};

use super::ast::{Expr, PrintArg, Type};
use super::ir::IRNode;
use super::structs::{self, Defs};
use super::token::Token;
use super::types::{MethodTarget, Ty, Types};
use crate::shared::VAR_NAME_EXTENSION;

fn param_var(func: &str, param: &str) -> String {
    format!("{func}_{param}{VAR_NAME_EXTENSION}")
}

/// For each function lent some of its parameters: which ones (by position, `self` first if it
/// has one); and the methods that only read `self`. `captured` is what each lambda captures (a
/// parameter a lambda captures isn't lent).
pub fn lent(nodes: &[IRNode], types: &Types, defs: &Defs, captured: &HashMap<Name, Vec<Name>>) -> (HashMap<Name, Vec<bool>>, HashSet<Name>) {
    type Function<'n> = (&'n str, (&'n [(Name, Type)], &'n [IRNode]));
    let functions: Vec<Function> = nodes
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, params, body, .. } => Some((name.as_str(), (&params[..], &body[..]))),
            _ => None,
        })
        .collect();
    // (the methods among them)
    let methods: HashMap<&str, &[IRNode]> = functions.iter().filter(|(_, (params, _))| params.first().is_some_and(|(p, _)| p == "self")).map(|(name, (_, body))| (*name, *body)).collect();
    // functions called with what other code was given, as it was: function values (and
    // lambdas), traits' default methods
    let mut forwarded: HashSet<Name> = crate::fast::parts(nodes, |part| {
        let mut found = HashSet::default();
        values(part, &mut found);
        found
    })
    .into_iter()
    .flatten()
    .collect();
    for t in &defs.traits {
        forwarded.extend(t.methods.iter().filter_map(|m| m.default.clone()));
    }
    let trait_methods: HashSet<&str> = defs.traits.iter().flat_map(|t| t.methods.iter().map(|m| m.name.as_str())).collect();
    let dispatched = |name: &str| {
        forwarded.contains(name)
            || structs::method_parts(name).is_some_and(|(owner, method)| {
                method == structs::CONSTRUCTOR
                    || method == structs::DESTRUCTOR
                    || trait_methods.contains(method)
                    || defs.is_polymorphic(owner)
                    || !defs.subclasses(owner).is_empty()
                    || defs.bases.contains_key(owner)
            })
    };
    let captured: HashSet<Name> = captured.values().flatten().copied().collect();

    // the methods that only read `self` (each is assumed to, until it's seen not to)
    let mut readers: HashSet<Name> = methods.keys().map(|name| Name::from(*name)).collect();
    // (one without its body here: as it's known to be)
    readers.retain(|f| crate::incremental::stub_is("self readers", f) != Some(false));
    readers.retain(|f| crate::ready::left_out(f, methods[f.as_str()]).is_none_or(|ready| ready.reads_self()));
    loop {
        let check = Check { types, defs, readers: &readers };
        let changing: Vec<Name> = readers.iter().filter(|f| !check.stmts(methods[f.as_str()], &param_var(f, "self"))).cloned().collect();
        if changing.is_empty() {
            break;
        }
        for f in changing {
            readers.remove(&f);
        }
    }

    let check = Check { types, defs, readers: &readers };
    let mut lends = HashMap::default();
    for (name, (params, body)) in &functions {
        if let Some(ready) = crate::ready::left_out(name, body) {
            if let Some(mut lent) = ready.lent() {
                lent.resize(params.len(), false);
                lends.insert(Name::from(*name), lent);
            }
            continue;
        }
        // (most functions take no struct, as is seen from what's written)
        let struct_written = |ty: &Type| ty.has_holes() || matches!(Ty::from_declared(ty), Ty::Struct(_));
        if !params.iter().any(|(p, ty)| p != "self" && struct_written(ty)) || dispatched(name) {
            continue;
        }
        let flags: Vec<bool> = params
            .iter()
            .map(|(p, _)| {
                let var = param_var(name, p);
                let ty = types.var(&var);
                p != "self"
                    && matches!(&ty, Ty::Struct(s) if !defs.is_polymorphic(s))
                    && ty.in_memory()
                    && !types.has_destructor(&ty)
                    && !captured.contains(var.as_str())
                    && check.stmts(body, &var)
            })
            .collect();
        if flags.contains(&true) {
            lends.insert(Name::from(*name), flags);
        }
    }
    (lends, readers)
}

/// The functions that only work out a value: one `return`, of what reads places and works out numbers, and calls only
/// functions that do no more. Nothing changes while one runs, so a struct it's lent may be any place at all (`a[i]`, a
/// field of what a pointer sees), not only a variable no one else can change.
pub fn still(nodes: &[IRNode], types: &Types, defs: &Defs) -> HashSet<Name> {
    let given: HashMap<&str, &Expr> = nodes
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, body, .. } => {
                // (what only says where the statement after it is written isn't one)
                let mut own = body.iter().filter(|s| !matches!(s, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_))));
                match (own.next(), own.next()) {
                    (Some(IRNode::Return(Some(value))), None) => Some((name.as_str(), value)),
                    _ => None,
                }
            }
            _ => None,
        })
        .collect();
    let mut still: HashSet<Name> = given.keys().filter(|f| crate::incremental::stub_is("still", f) != Some(false)).map(|f| f.to_string()).map(Name::from).collect();
    // (the runtime's left without their bodies: as they're known to be)
    let mut known: HashSet<Name> = nodes
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, body, .. } if super::runtime::stub(name, body).map(|fact| fact.still).or_else(|| crate::ready::left_out(name, body).map(|ready| ready.still())) == Some(true) => Some(name.clone()),
            _ => None,
        })
        .collect();
    if let Some(math) = defs.runtime {
        known.extend(super::runtime::functions(math).filter(|(_, fact)| fact.still).map(|(name, _)| Name::from(name)));
    }
    still.extend(known.iter().cloned());
    loop {
        let loud: Vec<Name> = still.iter().filter(|f| !known.contains(*f) && crate::incremental::stub_is("still", f).is_none() && !only_reads(given[f.as_str()], types, defs, &still)).cloned().collect();
        if loud.is_empty() {
            return still;
        }
        for f in loud {
            still.remove(&f);
        }
    }
}

/// Whether working out `e` only reads places, and calls none but functions of `still`.
fn only_reads(e: &Expr, types: &Types, defs: &Defs, still: &HashSet<Name>) -> bool {
    let plain = |e: &Expr| {
        let ty = types.of(e);
        ty.is_number() || matches!(ty, Ty::Bool | Ty::Char | Ty::Ptr(_))
    };
    let each = |list: &[Expr]| list.iter().all(|e| only_reads(e, types, defs, still));
    match e {
        Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => true,
        Expr::At { expr, .. } => only_reads(expr, types, defs, still),
        Expr::Field { base, field } => matches!(types.of(base).record(), Some(Ty::Struct(s)) if defs.field_type(&s, field).is_some()) && only_reads(base, types, defs, still),
        Expr::Unary { op: Token::Minus | Token::Tilde | Token::Bang, expr } => plain(expr) && only_reads(expr, types, defs, still),
        Expr::Unary { op: Token::Star, expr } => matches!(types.of(expr), Ty::Ptr(_)) && only_reads(expr, types, defs, still),
        Expr::Binary { left, right, .. } => plain(left) && plain(right) && only_reads(left, types, defs, still) && only_reads(right, types, defs, still),
        Expr::Ternary { cond, then, otherwise } => plain(then) && plain(otherwise) && [cond, then, otherwise].iter().all(|e| only_reads(e, types, defs, still)),
        Expr::Call { name, args } => still.contains(name) && each(args),
        Expr::Method { receiver, method, args } => {
            matches!(types.method_target(&types.of(receiver), method), MethodTarget::Struct { method: m, .. } if m.receiver && still.contains(&m.function)) && only_reads(receiver, types, defs, still) && each(args)
        }
        _ => false,
    }
}

/// Whether `e` is a place (`v`, `a[i]`, `p->next.job`), found by reading alone.
pub fn place(e: &Expr) -> bool {
    fn reads(e: &Expr) -> bool {
        match e {
            Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => true,
            Expr::At { expr, .. } | Expr::Cast { expr, .. } => reads(expr),
            Expr::Bounds { index, .. } => reads(index),
            Expr::Field { base, .. } => reads(base),
            Expr::Unary { op: Token::Minus | Token::Tilde | Token::Bang | Token::Star, expr } => reads(expr),
            Expr::Binary { left, right, .. } => reads(left) && reads(right),
            _ => false,
        }
    }
    match e {
        Expr::At { expr, .. } => place(expr),
        Expr::Variable(_) => true,
        Expr::Field { base, .. } => reads(base),
        Expr::Unary { op: Token::Star, expr } => reads(expr),
        _ => false,
    }
}

/// Whether `e` calls nothing and makes nothing: no other value's working out is changed by it.
pub fn calls_nothing(e: &Expr) -> bool {
    !matches!(e, Expr::Call { .. } | Expr::Method { .. } | Expr::StructLit { .. } | Expr::ArrayLit { .. } | Expr::Variant { .. } | Expr::Bind { .. }) && super::optimize::children(e).into_iter().all(calls_nothing)
}

/// The functions `nodes` use as values (`#function`, `#closure`), added to `found`.
fn values(nodes: &[IRNode], found: &mut HashSet<Name>) {
    super::operators::each_expr(nodes, &mut |e| {
        if let Expr::Call { name, args } = e
            && (name == structs::FUNCTION || name == structs::CLOSURE)
            && let Some(Expr::Literal(super::ast::Literal::String(f))) = args.first()
        {
            found.insert(f.clone());
        }
    });
}

/// Whether `e` mentions variable `var`.
pub fn mentions(e: &Expr, var: &str) -> bool {
    matches!(e, Expr::Variable(v) if v == var) || super::optimize::children(e).into_iter().any(|c| mentions(c, var))
}

/// Whether `e` is variable `var` itself.
fn is(e: &Expr, var: &str) -> bool {
    match e {
        Expr::Variable(v) => v == var,
        Expr::At { expr, .. } => is(expr, var),
        _ => false,
    }
}

struct Check<'a> {
    types: &'a Types,
    defs: &'a Defs,
    /// the methods that only read `self`
    readers: &'a HashSet<Name>,
}

impl Check<'_> {
    /// Whether `body` only reads struct variable `var`: never gives it a new value or changes
    /// what's in it, never takes its address, and gives it only where a copy of it goes.
    fn stmts(&self, body: &[IRNode], var: &str) -> bool {
        body.iter().all(|s| match s {
            IRNode::Assign { name, value } => name != var && (is(value, var) || self.expr(value, var)),
            // (a write through an address worked out from `var`, `self.data.items[i] = x` or
            // `o[j * self.rows + i] = x`, writes where a field points, not in `var`)
            IRNode::Store { dst, value } => {
                let through = matches!(dst, Expr::Unary { op: Token::Star, expr } if self.expr(expr, var));
                (!mentions(dst, var) || through) && (is(value, var) || self.expr(value, var))
            }
            IRNode::Eval(e) => self.expr(e, var),
            IRNode::Return(Some(e)) => is(e, var) || self.expr(e, var),
            IRNode::Call { name, args } => self.call(name, args, var),
            IRNode::Print { args, .. } => args.iter().all(|a| match a {
                PrintArg::Expr(e) if is(e, var) => self.shown(var),
                PrintArg::Expr(e) => self.expr(e, var),
                PrintArg::Variable(v) => v != var || self.shown(var),
                PrintArg::Literal(_) => true,
            }),
            IRNode::If { cond, then_branch, else_branch } => {
                self.expr(cond, var) && self.stmts(then_branch, var) && else_branch.as_ref().is_none_or(|b| self.stmts(b, var))
            }
            IRNode::Loop { cond, body, step } => cond.as_ref().is_none_or(|c| self.expr(c, var)) && self.stmts(body, var) && self.stmts(step, var),
            IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(None) => true,
            IRNode::Function { .. } => false,
        })
    }

    /// Whether what `e` does with `var` only reads it.
    fn expr(&self, e: &Expr, var: &str) -> bool {
        match e {
            Expr::Variable(v) => v != var,
            Expr::At { expr, .. } => self.expr(expr, var),
            Expr::Unary { op: Token::Ampersand, expr } => !mentions(expr, var),
            // a field read: of `var`, or of a field of it
            Expr::Field { base, .. } => self.read(base, var),
            Expr::Method { receiver, method, args } => {
                let ty = self.types.of(receiver);
                let target = self.types.method_target(&ty, method);
                let params = match &target {
                    MethodTarget::Struct { method: m, .. } => self.types.param_types(&m.function),
                    MethodTarget::Function(f) | MethodTarget::Array(f) => self.types.param_types(f),
                    _ => None,
                };
                // (an array's function takes the array and its length first, and may change it)
                let before = if matches!(target, MethodTarget::Array(_)) { 2 } else { 1 };
                let receiver_reads = if is(receiver, var) {
                    match &target {
                        MethodTarget::Struct { method: m, .. } => m.receiver && self.readers.contains(&m.function),
                        MethodTarget::Function(_) => params.as_ref().and_then(|p| p.first()) == Some(&ty),
                        _ => false,
                    }
                } else {
                    // (a method of one of its fields may change that field)
                    !mentions(receiver, var)
                };
                let wanted = |i: usize| params.as_ref().and_then(|p| p.get(i + before));
                receiver_reads && args.iter().enumerate().all(|(i, a)| self.arg(a, var, wanted(i)))
            }
            Expr::Call { name, args } => self.call(name, args, var),
            Expr::Cast { expr, ty: Type::String } if is(expr, var) => self.shown(var),
            _ => super::optimize::children(e).into_iter().all(|c| self.expr(c, var)),
        }
    }

    /// Whether call `name(args)` only reads `var`.
    fn call(&self, name: &str, args: &[Expr], var: &str) -> bool {
        if name == "__sf_format" {
            return args.iter().all(|a| if is(a, var) { self.shown(var) } else { self.expr(a, var) });
        }
        // (a key's hash and two keys compared, `__sf_hash(&k)` and `__sf_same(&a, &b)`, only read
        // what's there: see `maps.sf`)
        if matches!(name, "__sf_hash" | "__sf_same") {
            return args.iter().all(|a| match a {
                Expr::Unary { op: Token::Ampersand, expr } if is(expr, var) => true,
                a => self.expr(a, var),
            });
        }
        let params = self.types.param_types(name);
        args.iter().enumerate().all(|(i, a)| self.arg(a, var, params.as_ref().and_then(|p| p.get(i))))
    }

    /// Whether argument `a`, for a parameter of type `wanted`, only reads `var`: `var` itself
    /// goes only where a struct of its type is taken (a copy, or lent on).
    fn arg(&self, a: &Expr, var: &str, wanted: Option<&Ty>) -> bool {
        if is(a, var) {
            return wanted.is_some_and(|w| *w == self.types.var(var));
        }
        if wanted.is_some_and(Ty::is_ptr) && mentions(a, var) {
            // (a pointer read from a field, `m.data.items`: where it points isn't `var` itself,
            // as an array field's or `&var`'s would be)
            return matches!(self.types.of(a), Ty::Ptr(_)) && self.expr(a, var);
        }
        self.expr(a, var)
    }

    /// Whether `base`, read a field of, only reads `var`.
    fn read(&self, base: &Expr, var: &str) -> bool {
        match base {
            _ if is(base, var) => true,
            Expr::Field { base, .. } => self.read(base, var),
            Expr::At { expr, .. } => self.read(expr, var),
            _ => self.expr(base, var),
        }
    }

    /// Whether showing `var` (`print`, `str`, a format's placeholder) only reads it: its struct's
    /// method that makes it a string does, if it has one.
    fn shown(&self, var: &str) -> bool {
        match self.types.var(var) {
            Ty::Struct(s) => match super::operators::display(self.defs, &s) {
                Some(m) => self.defs.method(&s, &m).is_some_and(|m| self.readers.contains(&m.function)),
                None => true,
            },
            _ => false,
        }
    }
}
