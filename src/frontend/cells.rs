//! Variables shared by a function and the lambdas written in it.
//!
//! A lambda sees the variables of the function around it, and they see the same variable: a
//! change made on either side shows on the other, and the variable lives as long as any lambda
//! that uses it, even after the function has returned (as in Python, JavaScript and Go).
//!
//! A captured variable that's never given a value after it's declared needs none of this: the
//! lambda keeps a copy, which is the same thing. One that is given a value later (anywhere after
//! its declaration, or in a lambda), or whose address is taken, is made a *cell* here, before
//! the program is lowered: a counted place on the heap that holds the variable's value, made
//! where the variable is declared. The variable becomes the cell's address (`n.cell`), every
//! use of it a read or a write through that address, and a lambda captures the address. The
//! cell is counted as a string is: the function lets go of it where the variable's scope ends,
//! each lambda's value holds it once, and it's freed with the last of them.
//!
//! A loop's counter that only the loop itself changes is copied too, by the lambdas made in the
//! loop's body: each sees the value of its own time around, as in JavaScript (`let`) and Go.

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};

use super::optimize::{children, children_mut, visit};
use super::structs::{self, Defs};
use super::types::{Known, Ty, Types};
use super::{Expr, IRNode, Local, Part, PrintArg, Token, Type};

/// `nodes` (the program as written) with each shared variable made a cell.
pub fn share(nodes: Vec<IRNode>, defs: &Defs, known: &mut Known) -> Vec<IRNode> {
    let mut nodes = bind(nodes, defs, known);
    // (a lambda is a function of its own, see `Parser::lifted`)
    if !nodes.iter().any(|n| matches!(n, IRNode::Function { name, .. } if name.starts_with("__sf_lambda"))) {
        return nodes;
    }
    // each captured variable: how many lambdas capture it
    let mut captured: HashMap<Name, usize> = HashMap::default();
    let found = crate::fast::parts(&nodes, |part| {
        let mut found: Vec<Name> = Vec::new();
        visit(part, &mut |_| {}, &mut |e| found.extend(captures(e).cloned()));
        found
    });
    for v in found.into_iter().flatten() {
        *captured.entry(v).or_default() += 1;
    }
    if captured.is_empty() {
        return nodes;
    }
    let types = known.types(&nodes, defs);
    let mut shared = HashSet::default();
    for node in &nodes {
        if let IRNode::Function { body, .. } = node {
            changed(body, &captured, types, &mut shared);
        }
    }
    if shared.is_empty() {
        return nodes;
    }
    let held: HashMap<Name, Type> = shared.iter().map(|v| (v.clone(), types.var(v).resolved().declared())).collect();
    for node in &mut nodes {
        if let IRNode::Function { name, params, body, .. } = node {
            rewrite(body, &held);
            // a parameter that's shared: its value goes into a cell as the function starts
            for (param, _) in params.iter().rev() {
                let var = format!("{name}_{param}{}", crate::shared::VAR_NAME_EXTENSION);
                if let Some(ty) = held.get(var.as_str()) {
                    let start = vec![
                        IRNode::VarDecl(vec![Local { name: cell(&var).into(), ty: Type::Cell(Box::new(ty.clone())), init: None, data: None }]),
                        IRNode::Assign { name: cell(&var).into(), value: new_cell(ty) },
                        IRNode::Store { dst: place(&var, ty), value: Expr::Variable(var.into()) },
                    ];
                    body.splice(0..0, start);
                }
            }
        }
    }
    nodes
}

/// `nodes` with each method taken as a value (`let f = counter.add;`, a method's name where a
/// field would be) made a lambda that calls it: `|a| counter.add(a)`, which captures `counter`
/// (and so shares it, as any lambda that calls a method of a captured struct does).
fn bind(mut nodes: Vec<IRNode>, defs: &Defs, known: &mut Known) -> Vec<IRNode> {
    let methods: HashSet<&Name> = defs.methods.keys().map(|(_, method)| method).collect();
    if methods.is_empty() {
        return nodes;
    }
    // (Surf's libraries take none of their own methods as values, but have fields named as some methods are)
    let any = crate::fast::any(&nodes, |n| {
        if matches!(n, IRNode::Function { name, .. } if super::runtime::is_runtime(name) || super::preprocess::library_function(name)) {
            return false;
        }
        let mut any = false;
        visit(std::slice::from_ref(n), &mut |_| {}, &mut |e| any |= matches!(e, Expr::Field { field, .. } if methods.contains(field)));
        any
    });
    if !any {
        return nodes;
    }
    let types = known.types(&nodes, defs);
    let mut made = Vec::new();
    fn in_expr(e: &mut Expr, types: &Types, defs: &Defs, made: &mut Vec<IRNode>) {
        for inner in children_mut(e) {
            in_expr(inner, types, defs, made);
        }
        let Expr::Field { base, field } = e else { return };
        let Some(Ty::Struct(strukt)) = types.of(base).record() else { return };
        if defs.field(&strukt, field).is_some() {
            return;
        }
        let Some(method) = defs.method(&strukt, field).filter(|m| m.receiver) else { return };
        let name = format!("__sf_lambda_m{}", made.len() + 1);
        let takes = types.param_types(&method.function).unwrap_or_default();
        let mut params = vec![(Name::from(structs::ENV), Type::Pointer(Box::new(Type::U8)))];
        let mut args = Vec::new();
        for (i, ty) in takes.iter().skip(1).enumerate() {
            params.push((format!("a{i}").into(), ty.declared()));
            args.push(Expr::Variable(format!("{name}_a{i}{}", crate::shared::VAR_NAME_EXTENSION).into()));
        }
        let gives = types.returns(&method.function).resolved();
        let called = Expr::Method { receiver: base.clone(), method: field.clone(), args: args.into() };
        let body = if gives == Ty::Void { vec![IRNode::Eval(called)] } else { vec![IRNode::Return(Some(called))] };
        // the variables the struct is reached through
        let mut captured = Vec::new();
        fn variables(e: &Expr, found: &mut Vec<Name>) {
            if let Expr::Variable(v) = e
                && !v.starts_with("__sf_g_")
                && !found.contains(v)
            {
                found.push(v.clone());
            }
            for inner in children(e) {
                variables(inner, found);
            }
        }
        variables(base, &mut captured);
        made.push(IRNode::Function { name: name.as_str().into(), params, return_type: gives.declared(), body });
        let mut closure = vec![Expr::Literal(super::Literal::String(name.into()))];
        closure.extend(captured.into_iter().map(Expr::Variable));
        *e = Expr::Call { name: structs::CLOSURE.into(), args: closure };
    }
    for node in &mut nodes {
        if let IRNode::Function { body, .. } = node {
            exprs_mut(body, &mut |e| in_expr(e, &types, defs, &mut made));
        }
    }
    nodes.append(&mut made);
    nodes
}

/// Every value written in `stmts` (each whole: what's inside it isn't visited), given to `f`.
pub(crate) fn exprs_mut(stmts: &mut [IRNode], f: &mut dyn FnMut(&mut Expr)) {
    for s in stmts {
        match s {
            IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => f(value),
            IRNode::Store { dst, value } => {
                f(dst);
                f(value);
            }
            // (but not what a call by address says it gives, as `sizeof` that type: see `lower::CALL`)
            IRNode::Call { name, args } => {
                let typed = usize::from(name == super::lower::CALL || name == super::lower::CALL_CODE);
                args.iter_mut().skip(typed).for_each(&mut *f);
            }
            IRNode::Print { args, .. } => args.iter_mut().for_each(|a| {
                if let PrintArg::Expr(e) = a {
                    f(e);
                }
            }),
            IRNode::If { cond, then_branch, else_branch } => {
                f(cond);
                exprs_mut(then_branch, f);
                if let Some(else_branch) = else_branch {
                    exprs_mut(else_branch, f);
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    f(cond);
                }
                exprs_mut(body, f);
                exprs_mut(step, f);
            }
            IRNode::VarDecl(_) | IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Function { .. } => {}
        }
    }
}

/// The variables a lambda written as `e` captures (see `structs::CLOSURE`).
fn captures(e: &Expr) -> impl Iterator<Item = &Name> {
    let args = match e {
        Expr::Call { name, args } if name == structs::CLOSURE => &args[1..],
        _ => &[],
    };
    args.iter().filter_map(|a| if let Expr::Variable(v) = a { Some(v) } else { None })
}

/// The name of the variable that holds shared variable `var`'s cell.
fn cell(var: &str) -> String {
    format!("{var}.cell")
}

/// Whether `var` is the cell a shared variable lives in (see `share`).
pub fn is_cell(var: &str) -> bool {
    var.ends_with(".cell")
}

/// A new cell for a value of type `ty`.
fn new_cell(ty: &Type) -> Expr {
    Expr::Call { name: structs::CELL.into(), args: vec![Expr::Sizeof(ty.clone())] }
}

/// Shared variable `var` (of type `ty`) where it's read or written: what its cell holds.
fn place(var: &str, ty: &Type) -> Expr {
    let address = Expr::Cast { expr: Part::new(Expr::Variable(cell(var).into())), ty: Type::Pointer(Box::new(ty.clone())) };
    Expr::Unary { op: Token::Star, expr: Part::new(address) }
}

/// The variable a place is part of: `p` for `p`, `p.x`, `p.x[2]`, `*p`.
fn root(e: &Expr) -> Option<&Name> {
    match e {
        Expr::Variable(v) => Some(v),
        Expr::Field { base: inner, .. } | Expr::Unary { op: Token::Star, expr: inner } | Expr::At { expr: inner, .. } | Expr::Cast { expr: inner, .. } => root(inner),
        Expr::Binary { left, op: Token::Plus | Token::Minus, .. } => root(left),
        _ => None,
    }
}

/// The captured variables that `stmts` change after they're declared, added to `shared`.
fn changed(stmts: &[IRNode], captured: &HashMap<Name, usize>, types: &Types, shared: &mut HashSet<Name>) {
    // what a value says: a variable whose address is taken, or that a method is called on (if
    // it's kept in memory, the method may change it)
    fn in_expr(e: &Expr, captured: &HashMap<Name, usize>, types: &Types, shared: &mut HashSet<Name>) {
        match e {
            Expr::Unary { op: Token::Ampersand, expr } => {
                if let Some(v) = root(expr)
                    && captured.contains_key(v)
                    && (matches!(**expr, Expr::Variable(_)) || types.var(v).in_memory())
                {
                    shared.insert(v.clone());
                }
            }
            Expr::Method { receiver, method, .. } if method != structs::CALL_VALUE => {
                if let Some(v) = root(receiver)
                    && captured.contains_key(v)
                    && types.var(v).in_memory()
                {
                    shared.insert(v.clone());
                }
            }
            _ => {}
        }
        for inner in children(e) {
            in_expr(inner, captured, types, shared);
        }
    }
    for (i, s) in stmts.iter().enumerate() {
        match s {
            IRNode::Assign { name, value } => {
                // (its first value, given where it's declared, isn't a change)
                let first = i > 0 && matches!(&stmts[i - 1], IRNode::VarDecl(locals) if locals.iter().any(|l| l.name == *name));
                if !first && captured.contains_key(name) {
                    shared.insert(name.clone());
                }
                // (a function written inside another that calls itself: the lambda captures the
                // variable it's about to be kept in)
                if captures(value).any(|v| v == name) {
                    shared.insert(name.clone());
                }
                in_expr(value, captured, types, shared);
            }
            IRNode::Store { dst, value } => {
                if let Some(v) = root(dst)
                    && captured.contains_key(v)
                    && types.var(v).in_memory()
                {
                    shared.insert(v.clone());
                }
                in_expr(dst, captured, types, shared);
                in_expr(value, captured, types, shared);
            }
            IRNode::Eval(e) | IRNode::Return(Some(e)) => in_expr(e, captured, types, shared),
            IRNode::Call { args, .. } => args.iter().for_each(|a| in_expr(a, captured, types, shared)),
            IRNode::Print { args, .. } => args.iter().for_each(|a| {
                if let PrintArg::Expr(e) = a {
                    in_expr(e, captured, types, shared);
                }
            }),
            IRNode::If { cond, then_branch, else_branch } => {
                in_expr(cond, captured, types, shared);
                changed(then_branch, captured, types, shared);
                if let Some(else_branch) = else_branch {
                    changed(else_branch, captured, types, shared);
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    in_expr(cond, captured, types, shared);
                }
                changed(body, captured, types, shared);
                // a counter the loop's step changes: each lambda made in the body has its own
                // time around's value, if every lambda that captures it is made there
                let mut in_body: HashMap<Name, usize> = HashMap::default();
                visit(body, &mut |_| {}, &mut |e| {
                    for v in captures(e) {
                        *in_body.entry(v.clone()).or_default() += 1;
                    }
                });
                let mut rest = Vec::new();
                for s in step {
                    match s {
                        IRNode::Assign { name, value } if captured.get(name).is_some_and(|all| in_body.get(name) == Some(all)) => {
                            in_expr(value, captured, types, shared);
                        }
                        other => rest.push(other.clone()),
                    }
                }
                changed(&rest, captured, types, shared);
            }
            IRNode::VarDecl(_) | IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Function { .. } => {}
        }
    }
}

/// `stmts` with each shared variable (in `held`, with its type) a cell.
fn rewrite(stmts: &mut Vec<IRNode>, held: &HashMap<Name, Type>) {
    fn in_expr(e: &mut Expr, held: &HashMap<Name, Type>) {
        match e {
            Expr::Variable(v) => {
                if let Some(ty) = held.get(v) {
                    *e = place(v, ty);
                }
            }
            // (a lambda captures the cell itself)
            Expr::Call { name, args } if name == structs::CLOSURE => {
                for a in args.iter_mut().skip(1) {
                    if let Expr::Variable(v) = a
                        && held.contains_key(v)
                    {
                        *v = cell(v).into();
                    }
                }
            }
            _ => {
                for inner in children_mut(e) {
                    in_expr(inner, held);
                }
            }
        }
    }
    let mut i = 0;
    while i < stmts.len() {
        let mut after = Vec::new();
        let mut stored = None;
        match &mut stmts[i] {
            IRNode::VarDecl(locals) => {
                for local in locals.iter_mut() {
                    let Some(ty) = held.get(&local.name) else { continue };
                    let named = cell(&local.name);
                    let var = std::mem::replace(&mut local.name, named.into());
                    local.ty = Type::Cell(Box::new(ty.clone()));
                    after.push(IRNode::Assign { name: cell(&var).into(), value: new_cell(ty) });
                    if let Some(first) = local.init.take() {
                        after.push(IRNode::Store { dst: place(&var, ty), value: Expr::Literal(first) });
                    }
                }
            }
            IRNode::Assign { name, value } => {
                in_expr(value, held);
                if let Some(ty) = held.get(name) {
                    stored = Some(IRNode::Store { dst: place(name, ty), value: value.clone() });
                }
            }
            IRNode::Store { dst, value } => {
                in_expr(dst, held);
                in_expr(value, held);
            }
            IRNode::Eval(e) | IRNode::Return(Some(e)) => in_expr(e, held),
            IRNode::Call { args, .. } => args.iter_mut().for_each(|a| in_expr(a, held)),
            IRNode::Print { args, .. } => args.iter_mut().for_each(|a| match a {
                PrintArg::Expr(e) => in_expr(e, held),
                PrintArg::Variable(v) => {
                    if let Some(ty) = held.get(v) {
                        *a = PrintArg::Expr(place(v, ty));
                    }
                }
                PrintArg::Literal(_) => {}
            }),
            IRNode::If { cond, then_branch, else_branch } => {
                in_expr(cond, held);
                rewrite(then_branch, held);
                if let Some(else_branch) = else_branch {
                    rewrite(else_branch, held);
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    in_expr(cond, held);
                }
                rewrite(body, held);
                rewrite(step, held);
            }
            IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Function { .. } => {}
        }
        if let Some(stored) = stored {
            stmts[i] = stored;
        }
        let added = after.len();
        stmts.splice(i + 1..i + 1, after);
        i += 1 + added;
    }
}
