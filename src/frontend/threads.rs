//! Threads: what the compiler does for a program that starts them (see `threads.sf`, the
//! library that starts and waits for them).
//!
//! A program that starts threads may have two of them holding the same string, list or lambda,
//! so the runtime's counting of who holds each is done with atomic steps (`__sf_str_retain_mt`
//! and the others in `strings.sf`, called in place of the usual ones); and each `print` takes a
//! lock while it prints, so what two threads print never mixes within one `print`. A program
//! without threads is made exactly as it would be without this.


use super::names::Name;
use super::optimize::children_mut;
use super::structs::Defs;
use super::types::{Known, Types};
use super::{Expr, IRNode, Local, Part, Token, Type};

/// The function of `threads.sf` that starts a thread: a program that has it starts threads.
pub const START: &str = "__sf_thread_start";

/// The lock each `print` takes in a program with threads, and lets go of (see `threads.sf`).
const PRINT_LOCK: &str = "__sf_print_lock";
const PRINT_UNLOCK: &str = "__sf_print_unlock";

/// The runtime's functions that a program with threads calls in place of others.
const THREADED: [(&str, &str); 12] = [
    ("__sf_str_retain", "__sf_str_retain_mt"),
    ("__sf_str_release", "__sf_str_release_mt"),
    ("__sf_str_offset", "__sf_str_offset_mt"),
    ("__sf_str_append", "__sf_str_append_mt"),
    ("__sf_str_append_char", "__sf_str_append_char_mt"),
    ("__sf_str_append_at", "__sf_str_append_at_mt"),
    ("__sf_str_append_char_at", "__sf_str_append_char_at_mt"),
    ("__sf_str_append_int", "__sf_str_append_int_mt"),
    ("__sf_str_append_wide", "__sf_str_append_wide_mt"),
    ("__sf_str_append_int_at", "__sf_str_append_int_at_mt"),
    ("__sf_str_append_over", "__sf_str_append_over_mt"),
    ("__sf_str_reset", "__sf_str_reset_mt"),
];

/// Whether lowered program `nodes` starts threads.
pub fn starts_threads(nodes: &[IRNode]) -> bool {
    nodes.iter().any(|n| matches!(n, IRNode::Function { name, .. } if name == START))
}

/// Lowered program `nodes` made ready for threads, if it starts any: its counting atomic, and
/// each `print` whole.
pub fn prepare(nodes: &mut [IRNode]) {
    if starts_threads(nodes) {
        counting_atomic(nodes);
    }
}

/// The functions `nodes` of a program that starts threads made ready for them.
pub fn counting_atomic(nodes: &mut [IRNode]) {
    for node in nodes.iter_mut() {
        if let IRNode::Function { name, body, .. } = node {
            // (the functions that take and let go of the lock print nothing themselves)
            let locking = name != PRINT_LOCK && name != PRINT_UNLOCK;
            *body = threaded(std::mem::take(body), locking);
        }
    }
}

/// The runtime's function that a program with threads calls where others call `name`.
pub fn threaded_name(name: &str) -> &str {
    THREADED.iter().find(|(plain, _)| *plain == name).map_or(name, |(_, threaded)| threaded)
}

/// `stmts` with the runtime's calls in place for threads, and each `print` locked if `locking`.
fn threaded(stmts: Vec<IRNode>, locking: bool) -> Vec<IRNode> {
    let mut out = Vec::with_capacity(stmts.len());
    for mut stmt in stmts {
        match &mut stmt {
            IRNode::If { then_branch, else_branch, .. } => {
                *then_branch = threaded(std::mem::take(then_branch), locking);
                if let Some(else_branch) = else_branch {
                    *else_branch = threaded(std::mem::take(else_branch), locking);
                }
            }
            IRNode::Loop { body, step, .. } => {
                *body = threaded(std::mem::take(body), locking);
                *step = threaded(std::mem::take(step), locking);
            }
            IRNode::Call { name, .. } => rename(name),
            _ => {}
        }
        super::cells::exprs_mut(std::slice::from_mut(&mut stmt), &mut |e| in_expr(e));
        let print = locking && matches!(stmt, IRNode::Print { .. });
        if print {
            out.push(IRNode::Call { name: PRINT_LOCK.into(), args: Vec::new() });
        }
        out.push(stmt);
        if print {
            out.push(IRNode::Call { name: PRINT_UNLOCK.into(), args: Vec::new() });
        }
    }
    out
}

/// `e`, and what's inside it, with the runtime's calls in place for threads.
fn in_expr(e: &mut Expr) {
    if let Expr::Call { name, .. } = e {
        rename(name);
    }
    for child in children_mut(e) {
        in_expr(child);
    }
}

/// Program `nodes` (as read) with each loop through a channel (`for v in rx`, Go's
/// `for v := range ch`: see `Parser::for_each`) made one that receives each value until the
/// channel is closed and empty; and Go's `for i := range xs` through anything else giving the
/// index (see `parser::GO_RANGE`).
pub fn channel_loops(nodes: Vec<IRNode>, defs: &Defs, known: &mut Known) -> Vec<IRNode> {
    let marked = crate::fast::any(&nodes, |n| {
        let mut marked = false;
        super::optimize::visit(std::slice::from_ref(n), &mut |_| {}, &mut |e| {
            marked |= matches!(e, Expr::Call { name, .. } if name == super::parser::GO_RANGE || name == super::parser::CPP_EACH || name == super::parser::CPP_PLACE)
        });
        marked
    });
    if !marked && !defs.structs.iter().any(|s| s.name.starts_with("Channel<")) {
        return nodes;
    }
    let types = known.types(&nodes, defs);
    nodes
        .into_iter()
        .map(|node| match node {
            IRNode::Function { name, params, return_type, body } => {
                let mut body = cpp_loops(through(body, types), types);
                // Go's `len(ch)`: how many values it holds
                super::cells::exprs_mut(&mut body, &mut |e| channel_len(e, types));
                IRNode::Function { name, params, return_type, body }
            }
            other => other,
        })
        .collect()
}

/// `nodes` with C++'s loops' markers made what they are, now that what each loop goes through is
/// known (see `Parser::cpp_range`): `CPP_EACH` a map's pair at the place (its entry) or an array's
/// value, and `CPP_PLACE` (where `auto&` puts back what's in its variable) the map's value there,
/// given the pair's second part, or the array's value.
fn cpp_loops(nodes: Vec<IRNode>, types: &Types) -> Vec<IRNode> {
    let marker = |e: &Expr, name: &str| match e {
        Expr::Call { name: marker, args } if marker == name && args.len() >= 2 => Some((args[0].clone(), args[1].clone(), types.map_types(&types.of(&args[0])).is_some(), args.get(2).cloned())),
        _ => None,
    };
    let element = |all: Expr, at: Expr| Expr::Unary { op: Token::Star, expr: Part::new(Expr::Binary { left: Part::new(all), op: Token::Plus, right: Part::new(at) }) };
    nodes
        .into_iter()
        .map(|node| match node {
            IRNode::Assign { name, value } => match marker(&value, super::parser::CPP_EACH) {
                Some((all, at, true, _)) => IRNode::Assign { name, value: Expr::Method { receiver: Part::new(all), method: ("entry_at").into(), args: vec![at].into() } },
                Some((all, at, false, _)) => IRNode::Assign { name, value: element(all, at) },
                None => IRNode::Assign { name, value },
            },
            IRNode::Store { dst, value } => match marker(&dst, super::parser::CPP_PLACE) {
                Some((all, at, true, _)) => IRNode::Store {
                    dst: Expr::Unary { op: Token::Star, expr: Part::new(Expr::Method { receiver: Part::new(all), method: ("__value_at__").into(), args: vec![at].into() }) },
                    value: Expr::Field { base: Part::new(value), field: ("second").into() },
                },
                Some((all, at, false, location)) => {
                    let location = match location {
                        Some(Expr::Literal(super::Literal::String(text))) => text,
                        _ => String::new().into(),
                    };
                    let index = Expr::Bounds { index: Part::new(at), at: location };
                    IRNode::Store { dst: element(all, index), value }
                }
                None => IRNode::Store { dst, value },
            },
            IRNode::If { cond, then_branch, else_branch } => IRNode::If { cond, then_branch: cpp_loops(then_branch, types), else_branch: else_branch.map(|b| cpp_loops(b, types)) },
            IRNode::Loop { cond, body, step } => IRNode::Loop { cond, body: cpp_loops(body, types), step: cpp_loops(step, types) },
            other => other,
        })
        .collect()
}

/// `e`, and what's inside it, with `len(ch)` of a channel its `ch.len()`.
fn channel_len(e: &mut Expr, types: &Types) {
    if let Expr::Call { name, args } = e
        && name == "len"
        && args.len() == 1
        && types.channel_element(&types.of(&args[0])).is_some()
    {
        let channel = args.remove(0);
        *e = Expr::Method { receiver: Part::new(channel), method: ("len").into(), args: Vec::new().into() };
    }
    for child in children_mut(e) {
        channel_len(child, types);
    }
}

/// `stmts` with their loops through channels made so (see `channel_loops`).
fn through(stmts: Vec<IRNode>, types: &Types) -> Vec<IRNode> {
    let mut out: Vec<IRNode> = Vec::with_capacity(stmts.len());
    for stmt in stmts {
        match stmt {
            IRNode::If { cond, then_branch, else_branch } => {
                out.push(IRNode::If { cond, then_branch: through(then_branch, types), else_branch: else_branch.map(|e| through(e, types)) });
            }
            IRNode::Loop { cond, body, step } => {
                let body = through(body, types);
                let step = through(step, types);
                // `at < len(all)`, the values taken from `all` (see `Parser::for_each`)
                let all = match &cond {
                    Some(Expr::Binary { left, op: Token::Less, right }) => match (&**left, &**right) {
                        (Expr::Variable(_), Expr::Call { name, args }) if name == "len" => match args.as_slice() {
                            [Expr::Variable(all)] => Some(all.clone()),
                            _ => None,
                        },
                        _ => None,
                    },
                    _ => None,
                };
                let channel = all.as_ref().is_some_and(|all| types.channel_element(&types.var(all)).is_some());
                match (all, body.split_first()) {
                    (Some(all), Some((IRNode::Assign { name: value, .. }, rest))) if channel => {
                        // (`for v in &rx`: `rx`)
                        if let Some(IRNode::Assign { value: items, .. }) = out.iter_mut().rev().find(|n| matches!(n, IRNode::Assign { name, .. } if *name == all))
                            && let Expr::Unary { op: Token::Ampersand, expr } = items
                        {
                            *items = std::mem::replace(&mut **expr, Expr::Variable(String::new().into()));
                        }
                        let ok = format!("{all}.got");
                        out.push(IRNode::VarDecl(vec![Local { name: ok.as_str().into(), ty: Type::Infer, init: None, data: None }]));
                        out.push(IRNode::Assign { name: ok.as_str().into(), value: Expr::Cast { expr: Part::new(Expr::Literal(super::Literal::Int(0))), ty: Type::Bool } });
                        let address = Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(ok.as_str().into())) };
                        let received = Expr::Method { receiver: Part::new(Expr::Variable(all)), method: ("receive_ok").into(), args: vec![address].into() };
                        let mut each = vec![
                            IRNode::Assign { name: value.clone(), value: received },
                            IRNode::If { cond: Expr::Unary { op: Token::Bang, expr: Part::new(Expr::Variable(ok.into())) }, then_branch: vec![IRNode::Break(0)], else_branch: None },
                        ];
                        each.extend(rest.iter().cloned());
                        out.push(IRNode::Loop { cond: None, body: each, step });
                    }
                    _ => {
                        // Go's `for i := range xs`: the index; `for i, x := range xs`, the index
                        // and the value; `for k, v := range m`, a map's key and its value
                        let marked = |marker: &str| marker == super::parser::GO_RANGE || marker == super::parser::GO_VALUE;
                        let body = body
                            .into_iter()
                            .map(|n| match n {
                                IRNode::Assign { name, value: Expr::Call { name: marker, mut args } } if marked(&marker) && args.len() == 2 => {
                                    let (at, all) = (args.remove(1), args.remove(0));
                                    let map = types.map_types(&types.of(&all)).is_some();
                                    let value = match (marker == super::parser::GO_RANGE, map) {
                                        (true, false) => at,
                                        (true, true) => Expr::Method { receiver: Part::new(all), method: ("key_at").into(), args: vec![at].into() },
                                        (false, true) => Expr::Method { receiver: Part::new(all), method: ("value_at").into(), args: vec![at].into() },
                                        (false, false) => Expr::Unary { op: Token::Star, expr: Part::new(Expr::Binary { left: Part::new(all), op: Token::Plus, right: Part::new(at) }) },
                                    };
                                    IRNode::Assign { name, value }
                                }
                                other => other,
                            })
                            .collect();
                        out.push(IRNode::Loop { cond, body, step });
                    }
                }
            }
            other => out.push(other),
        }
    }
    out
}

fn rename(name: &mut Name) {
    if let Some((_, threaded)) = THREADED.iter().find(|(plain, _)| name == plain) {
        *name = Name::from(*threaded);
    }
}
