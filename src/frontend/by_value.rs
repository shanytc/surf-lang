//! 64-bit numbers given to functions, and given back, in registers.
//!
//! `lower` keeps an `i64` or `u64` in memory and hands functions its address, and that of the place for
//! what they give back, as a 32-bit processor needs. On a 64-bit one the number itself fits a register:
//! once the calls worth putting in place are, each function still called is given the number (as a pointer,
//! the 8-byte value the generators know) and keeps it in a variable of its own; one that gives back a
//! 64-bit number returns it so, and its caller puts it where the call said. A variable whose address went
//! only to calls then needs no place in memory.
//!
//! Not for functions called by others than the program's own calls: those whose address is taken, and a
//! library's.

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};

use super::ast::{Expr, Literal, Part, PrintArg, Type};
use super::ir::{IRNode, Local};
use super::lower::FN_ADDRESS;
use super::optimize::{children_mut, visit};
use super::token::Token;
use super::types::Types;
use super::within::{ADDRESS, Within};

/// The place of a function's result, the last parameter of one that gives back what's kept in memory.
const RET: &str = "__sf_ret";

/// What's handed over as a number: which parameters, and whether the result is.
pub type Plan = HashMap<Name, (Vec<bool>, bool)>;

fn var_of(function: &str, param: &str) -> String {
    format!("{function}_{param}{}", crate::shared::VAR_NAME_EXTENSION)
}

/// The function's own variable for the number of `var`.
fn own(var: &str) -> String {
    format!("{var}.whole")
}

/// What `lower`'s functions say, by this name, of function `name`: which of its parameters, and whether its result,
/// are 64-bit numbers as it's written (their address and that of a list of them are the same once lowered).
pub fn written(name: &str) -> String {
    format!("{name}.written")
}

pub fn is_wide(ty: &Type) -> bool {
    matches!(ty, Type::I64 | Type::U64)
}

/// Whether `ty` is what `lower` makes of a 64-bit number handed over: the address of its 8 bytes.
pub fn is_place(ty: &Type) -> bool {
    matches!(ty, Type::Pointer(to) if matches!(&**to, Type::Array(of, 8) if **of == Type::U8))
}

/// The functions of `program` to change, by the types they're written with (`functions`); their own variables
/// are declared. `by_name`: those the code generator knows by name, and calls or makes itself.
pub fn plan(program: &[IRNode], within: &Within, functions: &HashMap<Name, (Vec<(Name, Type)>, Type)>, types: &mut Types, by_name: impl Fn(&str) -> bool) -> Plan {
    let mut plan = Plan::default();
    let addressed = crate::fast::parts(program, |part| {
        let mut addressed: Vec<Name> = Vec::new();
        for node in part.iter().filter(|n| !matches!(n, IRNode::Function { name, .. } if !within.has(name, ADDRESS))) {
            visit(std::slice::from_ref(node), &mut |_| {}, &mut |e| {
                if let Expr::Call { name, args } = e
                    && name == FN_ADDRESS
                    && let [Expr::Literal(Literal::String(f))] = &args[..]
                {
                    addressed.push(*f);
                }
            });
        }
        addressed
    });
    let addressed: HashSet<Name> = addressed.into_iter().flatten().collect();
    // (a program built again may take the address of one that others call this way: it's made whole then)
    let addressed = crate::incremental::settle_names("by address", addressed);
    for node in program {
        let IRNode::Function { name, params, .. } = node else { continue };
        let Some((written, returns)) = functions.get(written(name).as_str()) else { continue };
        // (one of a program of C's takes them as C's do, wherever it's called from)
        if name == "main" || by_name(name) || addressed.contains(name.as_str()) && !name.ends_with(super::clib::OWN) {
            continue;
        }
        let result = is_wide(returns) && params.last().is_some_and(|(p, ty)| p == RET && is_place(ty));
        let given: Vec<bool> = params
            .iter()
            .enumerate()
            .map(|(i, (p, ty))| is_place(ty) && written.get(i).is_some_and(|(w, t)| w == p && is_wide(t)))
            .collect();
        if result || given.contains(&true) {
            plan.insert(name.clone(), (given, result));
        }
    }
    let settled = crate::incremental::settle_functions("by value", plan.keys().cloned().map(String::from).map(Name::from).collect());
    plan.retain(|name, _| settled.contains(name.as_str()));
    let place = Type::Array(Box::new(Type::U8), 8);
    for node in program {
        if let IRNode::Function { name, params, .. } = node
            && let Some((given, result)) = plan.get(name)
        {
            for (i, (p, _)) in params.iter().enumerate() {
                if given[i] || (*result && p == RET) {
                    types.declare(&own(&var_of(name, p)), &place);
                }
            }
        }
    }
    plan
}

fn cast(e: Expr, ty: Type) -> Expr {
    Expr::Cast {
        expr: Part::new(e),
        ty: Type::Pointer(Box::new(ty)),
    }
}

/// The number at address `e` as an 8-byte value (marked as a 64-bit number's: see `lower`'s `wide_from`).
pub fn number(e: Expr) -> Expr {
    let address = cast(cast(e, Type::Float), Type::Pointer(Box::new(Type::U8)));
    Expr::Unary {
        op: Token::Star,
        expr: Part::new(address),
    }
}

/// The value `value` put at `to`, whose address that gives.
fn put(to: Expr, value: Expr) -> Expr {
    Expr::Call {
        name: ("__sf_wide_from_pointer").into(),
        args: vec![to, value],
    }
}

/// The functions of `plan` and every call of them changed.
pub fn apply(program: &mut [IRNode], plan: &Plan) {
    if plan.is_empty() {
        return;
    }
    crate::fast::parts_mut(program, |part| part.iter_mut().for_each(|node| changed(node, plan)));
}

fn changed(node: &mut IRNode, plan: &Plan) {
    let IRNode::Function { name, params, body, .. } = node else {
        statement(
            node,
            &Inside {
                plan,
                own: &HashMap::default(),
                result: None,
            },
        );
        return;
    };
    // (what stands for a function made ahead says what's so of it once this is done: see `ready`)
    if crate::ready::stands_in(body) {
        if plan.get(name.as_str()).is_some_and(|(_, gives)| *gives) {
            params.pop();
        }
        return;
    }
    let mut mine: HashMap<Name, Expr> = HashMap::default();
    let mut start = Vec::new();
    let mut result = None;
    if let Some((given, gives)) = plan.get(name.as_str()) {
        let mut locals = Vec::new();
        for (i, (p, ty)) in params.iter().enumerate() {
            let var = var_of(name, p);
            let ret = *gives && p == RET;
            if !ret && !given.get(i).copied().unwrap_or(false) {
                continue;
            }
            let at = Expr::Cast {
                expr: Part::new(Expr::Unary {
                    op: Token::Ampersand,
                    expr: Part::new(Expr::Variable(own(&var).into())),
                }),
                ty: ty.clone(),
            };
            locals.push(Local {
                name: own(&var).into(),
                ty: Type::Array(Box::new(Type::U8), 8),
                init: None,
                data: None,
            });
            if ret {
                result = Some(at.clone());
            } else {
                start.push(IRNode::Eval(put(at.clone(), Expr::Variable(var.as_str().into()))));
            }
            mine.insert(var.into(), at);
        }
        if *gives {
            params.pop();
        }
        start.insert(0, IRNode::VarDecl(locals));
    }
    let inside = Inside {
        plan,
        own: &mine,
        result: result.as_ref(),
    };
    for node in body.iter_mut() {
        statement(node, &inside);
    }
    body.splice(0..0, start);
    // (one that comes to its end gives what its place holds, as it did)
    if let Some(result) = result
        && !matches!(body.last(), Some(IRNode::Return(_)))
    {
        body.push(IRNode::Return(Some(number(result))));
    }
}

struct Inside<'a> {
    plan: &'a Plan,
    /// the function's parameters that are numbers now, and where each is kept
    own: &'a HashMap<Name, Expr>,
    /// where its result is made, if it gives back the number there
    result: Option<&'a Expr>,
}

fn expression(e: &mut Expr, inside: &Inside) {
    for inner in children_mut(e) {
        expression(inner, inside);
    }
    match e {
        Expr::Variable(name) => {
            if let Some(at) = inside.own.get(name.as_str()) {
                *e = at.clone();
            }
        }
        Expr::Call { name, args } => {
            let Some((given, gives)) = inside.plan.get(name.as_str()) else { return };
            let to = if *gives { args.pop() } else { None };
            for (arg, _) in args.iter_mut().zip(given).filter(|(_, given)| **given) {
                *arg = number(std::mem::replace(arg, Expr::Literal(Literal::Int(0))));
            }
            if let Some(to) = to {
                let made = std::mem::replace(e, Expr::Literal(Literal::Int(0)));
                *e = put(to, made);
            }
        }
        _ => {}
    }
}

fn statement(node: &mut IRNode, inside: &Inside) {
    let each = |nodes: &mut Vec<IRNode>| nodes.iter_mut().for_each(|n| statement(n, inside));
    match node {
        IRNode::Function { body, .. } => each(body),
        IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) => {}
        IRNode::Assign { value, .. } | IRNode::Eval(value) => expression(value, inside),
        IRNode::Print { args, .. } => {
            for arg in args {
                if let PrintArg::Expr(e) = arg {
                    expression(e, inside);
                }
            }
        }
        IRNode::Loop { cond, body, step } => {
            if let Some(cond) = cond {
                expression(cond, inside);
            }
            each(body);
            each(step);
        }
        IRNode::If { cond, then_branch, else_branch } => {
            expression(cond, inside);
            each(then_branch);
            if let Some(other) = else_branch {
                each(other);
            }
        }
        IRNode::Call { name, args } => {
            let mut call = Expr::Call {
                name: std::mem::take(name),
                args: std::mem::take(args),
            };
            expression(&mut call, inside);
            let Expr::Call { name, args } = call else { unreachable!("a call stays one") };
            *node = IRNode::Call { name, args };
        }
        IRNode::Return(value) => {
            if let Some(e) = value {
                expression(e, inside);
                if inside.result.is_some() {
                    *e = number(std::mem::replace(e, Expr::Literal(Literal::Int(0))));
                }
            }
        }
        IRNode::Store { dst, value } => {
            expression(dst, inside);
            expression(value, inside);
        }
    }
}
