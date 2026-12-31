//! Surf's math functions made twice in a program that may run on any 64-bit CPU: as every one of
//! them runs them, and for those with AVX2 and FMA (a product and a sum in one step), which work
//! them out quicker, as Microsoft's and GNU's C libraries have them. The program looks once, as it
//! starts, at what its CPU has. Both give the double nearest the true value, so nothing it prints
//! depends on it.
//!
//! `__sf_exp` becomes a choice between `__sf_exp__any` (what it was) and `__sf_exp__fma`: a copy
//! of it, with copies of the functions it's made of, that `x64` makes for `Cpu::Avx2` (see
//! `runtime::fused`). What's behind the first stages, which few calls come to, isn't copied.

use crate::frontend::names::Name;
use super::optimize::{children_mut, visit};
use super::runtime::{self, ANY, FUSED};
use super::{Expr, IRNode, Literal, Part, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;
use crate::fast::{HashMap, HashSet};

/// What the program knows of its CPU: whether it has AVX2 and FMA (`math.sf`).
const HAS_FMA: &str = "__sf_cpu_fused";

/// The same global as the code names it: the loops done with AVX2 where there is one ask it too (see
/// `CodeGen::wider`), in programs without math as well.
pub const FLAG: &str = "__sf_g___sf_cpu_fused";

pub type Functions = HashMap<Name, (Vec<(Name, Type)>, Type)>;

/// Whether `name`, a function of `math.sf`, is left as it is: one the code generator makes itself
/// where it's called (for the CPU its caller is made for), or one that seldom runs.
fn shared(name: &str) -> bool {
    runtime::cold(name)
        || name.contains("_slow")
        || matches!(
            name,
            "__sf_both" | "__sf_double" | "__sf_exponent" | "__sf_fabs" | "__sf_fine_power" | "__sf_fine_test" | "__sf_fraction" | "__sf_head" | "__sf_high"
                | "__sf_kept_low" | "__sf_low" | "__sf_mantissa" | "__sf_muladd" | "__sf_nmuladd" | "__sf_off_one" | "__sf_power" | "__sf_prod_error"
                | "__sf_rounded" | "__sf_signed" | "__sf_whole" | "__sf_whole_part"
        )
}

/// The functions `body` calls.
fn called(body: &[IRNode]) -> HashSet<Name> {
    let names = std::cell::RefCell::new(HashSet::default());
    visit(
        body,
        &mut |n| {
            if let IRNode::Call { name, .. } = n {
                names.borrow_mut().insert(name.clone());
            }
        },
        &mut |e| match e {
            Expr::Call { name, args } if name == super::lower::FN_ADDRESS => {
                if let Some(Expr::Literal(Literal::String(function))) = args.first() {
                    names.borrow_mut().insert(function.clone());
                }
            }
            Expr::Call { name, .. } => {
                names.borrow_mut().insert(name.clone());
            }
            _ => {}
        },
    );
    names.into_inner()
}

/// The functions reached from `from`, going on past those `on` holds for.
fn reached(bodies: &HashMap<&str, &[IRNode]>, from: &str, on: impl Fn(&str) -> bool) -> HashSet<Name> {
    let mut found = HashSet::from_iter([Name::from(from)]);
    let mut todo = vec![Name::from(from)];
    while let Some(name) = todo.pop() {
        let Some(body) = bodies.get(name.as_str()) else { continue };
        for next in called(body) {
            if on(&next) && found.insert(next) {
                todo.push(next);
            }
        }
    }
    found
}

/// The names in `body` that `to` gives others for replaced by them (variables' and functions'), and
/// (`fused`) `__sf_fma()` by 1.
pub(super) fn renamed(body: &mut [IRNode], fused: bool, to: &dyn Fn(&str) -> Option<Name>) {
    fn expr(e: &mut Expr, fused: bool, to: &dyn Fn(&str) -> Option<Name>) {
        match e {
            Expr::Call { name, args } if fused && name == "__sf_fma" && args.is_empty() => {
                *e = Expr::Literal(Literal::Int(1));
                return;
            }
            Expr::Variable(name) | Expr::Call { name, .. } => {
                if let Some(other) = to(name) {
                    *name = other;
                }
            }
            _ => {}
        }
        for c in children_mut(e) {
            expr(c, fused, to);
        }
    }
    fn names(body: &mut [IRNode], to: &dyn Fn(&str) -> Option<Name>) {
        for node in body {
            match node {
                IRNode::Assign { name, .. } | IRNode::Call { name, .. } => {
                    if let Some(other) = to(name) {
                        *name = other;
                    }
                }
                IRNode::VarDecl(locals) => {
                    for local in locals {
                        if let Some(other) = to(&local.name) {
                            local.name = other;
                        }
                    }
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    names(then_branch, to);
                    names(else_branch.as_deref_mut().unwrap_or_default(), to);
                }
                IRNode::Loop { body, step, .. } => {
                    names(body, to);
                    names(step, to);
                }
                _ => {}
            }
        }
    }
    names(body, to);
    super::cells::exprs_mut(body, &mut |e| expr(e, fused, to));
}

/// Program `nodes`, whose functions are `functions`, with each math function it uses made for both
/// kinds of CPU (see the top of this file); `None` if it uses none.
pub fn math_by_cpu(nodes: &[IRNode], functions: &Functions) -> Option<(Vec<IRNode>, Functions)> {
    let chosen = |f: &str| runtime::shared_math(f).is_some_and(|c| c != "sincos");
    if !nodes.iter().any(|n| matches!(n, IRNode::Function { name, .. } if chosen(name))) && !crate::incremental::settle_flag("by cpu", false) {
        return None;
    }
    let bodies: HashMap<&str, &[IRNode]> = nodes.iter().filter_map(|n| if let IRNode::Function { name, body, .. } = n { Some((name.as_str(), &body[..])) } else { None }).collect();
    if !bodies.contains_key("main") {
        return None;
    }
    let mut chosen: Vec<Name> = reached(&bodies, "main", |_| true).into_iter().filter(|f| chosen(f)).collect();
    for again in crate::incremental::roots() {
        chosen.extend(reached(&bodies, &again, |_| true).into_iter().filter(|f| runtime::shared_math(f).is_some_and(|c| c != "sincos")));
    }
    chosen.retain(|f| !crate::incremental::is_stub(f));
    chosen.sort();
    chosen.dedup();
    if !crate::incremental::settle_flag("by cpu", !chosen.is_empty()) {
        return None;
    }
    let globals: HashSet<&str> = nodes.iter().filter_map(|n| if let IRNode::VarDecl(locals) = n { Some(locals.iter().map(|l| l.name.as_str())) } else { None }).flatten().collect();
    let flag = globals.iter().find(|g| g.strip_prefix(super::parser::GLOBAL_PREFIX) == Some(HAS_FMA))?.to_string();
    let copied: HashSet<Name> = chosen.iter().flat_map(|f| reached(&bodies, f, |name| runtime::math(name) && !shared(name))).collect();
    // (a function's own variables have its name before theirs)
    let own = |variable: &str, function: &str| !globals.contains(variable) && variable.ends_with(VAR_NAME_EXTENSION) && variable.strip_prefix(function).is_some_and(|rest| rest.starts_with('_'));
    let mut functions = functions.clone();
    let mut out = Vec::with_capacity(nodes.len() + copied.len() + chosen.len());
    for node in nodes {
        let IRNode::Function { name, params, return_type, body } = node else {
            out.push(node.clone());
            continue;
        };
        if name == "main" {
            let mut body = body.clone();
            body.insert(0, IRNode::Assign { name: flag.as_str().into(), value: Expr::Call { name: runtime::CPU_FUSED.into(), args: Vec::new() } });
            out.push(IRNode::Function { name: name.clone(), params: params.clone(), return_type: return_type.clone(), body });
            continue;
        }
        let mut add = |to: &str, fused: bool, calls: &dyn Fn(&str) -> Option<Name>| {
            let mut body = body.clone();
            renamed(&mut body, fused, &|n| if own(n, name) { Some(format!("{to}{}", &n[name.len()..]).into()) } else { calls(n) });
            if let Some(signature) = functions.get(name).cloned() {
                functions.insert(to.into(), signature);
            }
            out.push(IRNode::Function { name: to.into(), params: params.clone(), return_type: return_type.clone(), body });
        };
        if copied.contains(name) {
            add(&format!("{name}{FUSED}"), true, &|n| copied.contains(n).then(|| format!("{n}{FUSED}")).map(Name::from));
        }
        if chosen.contains(name) {
            // (what it was keeps `__sf_fma()`, which is 0 for it)
            let to = format!("{name}{ANY}");
            add(&to, false, &|_| None);
            let args: Vec<Expr> = params.iter().map(|(p, _)| Expr::Variable(format!("{name}_{p}{VAR_NAME_EXTENSION}").into())).collect();
            let choice = |of: String| IRNode::Return(Some(Expr::Call { name: of.into(), args: args.clone() }));
            let has = Expr::Binary { left: Part::new(Expr::Variable(flag.as_str().into())), op: Token::BangEqual, right: Part::new(Expr::Literal(Literal::Int(0))) };
            let body = vec![IRNode::If { cond: has, then_branch: vec![choice(format!("{name}{FUSED}"))], else_branch: Some(vec![choice(to)]) }];
            out.push(IRNode::Function { name: name.clone(), params: params.clone(), return_type: return_type.clone(), body });
            continue;
        }
        out.push(node.clone());
    }
    Some((out, functions))
}
