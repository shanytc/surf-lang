//! What a program has of Surf's libraries that nothing in it comes to call, left out before anything is done with it.

use super::optimize::{called_without, visit};
use super::{Expr, IRNode, Literal, Token};
use crate::fast::HashMap;

/// The methods of lists, maps, sets and queues that the steps from here on have calls of where the program names none: of
/// lists; and of the others besides (see `generics::FORESEEN`).
const OF_LISTS: &[&str] = &["destructor", "drop", "new", "__next__sf", "__room__", "len", "__key_eq__", "__key_hash__", "__kept__", "__become__", "__unread__"];
const OF_OTHERS: &[&str] = &[
    "size", "entry_at", "erase_at", "find_entry", "keys", "values", "get_or_zeros", "intersection_update", "difference_update", "symmetric_difference_update", "bounded", "from_bounded",
];

/// Leave empty the branches of each `if` in `program` that numbers written there say never run (`if (DEBUG == 1)` where
/// that's a 0): all that was to be said of them has been, and what only they call is reached by nothing. At least those
/// that `generics::never_run` finds. Gives what was there. (Done once all types are known: what never runs may say one.)
pub fn leave_never_run(program: &mut [IRNode]) -> Vec<IRNode> {
    fn number(e: &Expr) -> Option<i64> {
        match e {
            Expr::Literal(Literal::Int(n)) => Some(*n),
            Expr::At { expr, .. } => number(expr),
            _ => None,
        }
    }
    fn answer(e: &Expr) -> Option<bool> {
        match e {
            Expr::At { expr, .. } => answer(expr),
            Expr::Binary { left, op: op @ (Token::AndAnd | Token::OrOr), right } => match (answer(left)?, op) {
                (true, Token::OrOr) => Some(true),
                (false, Token::AndAnd) => Some(false),
                _ => answer(right),
            },
            Expr::Binary { left, op, right } => {
                let (a, b) = (number(left)?, number(right)?);
                match op {
                    Token::EqualEqual => Some(a == b),
                    Token::BangEqual => Some(a != b),
                    Token::Less => Some(a < b),
                    Token::LessEqual => Some(a <= b),
                    Token::Greater => Some(a > b),
                    Token::GreaterEqual => Some(a >= b),
                    _ => None,
                }
            }
            e => number(e).map(|n| n != 0),
        }
    }
    // (what's declared there may be used elsewhere: it stays)
    fn declared(block: &[IRNode], all: &mut Vec<IRNode>) {
        for node in block {
            match node {
                IRNode::VarDecl(_) => all.push(node.clone()),
                IRNode::If { then_branch, else_branch, .. } => {
                    declared(then_branch, all);
                    else_branch.iter().for_each(|other| declared(other, all));
                }
                IRNode::Loop { body, step, .. } => {
                    declared(body, all);
                    declared(step, all);
                }
                _ => {}
            }
        }
    }
    fn leave(block: &mut Vec<IRNode>, left: &mut Vec<IRNode>) {
        let mut stays = Vec::new();
        declared(block, &mut stays);
        left.append(&mut std::mem::replace(block, stays));
    }
    fn within(block: &mut [IRNode], left: &mut Vec<IRNode>) {
        for node in block {
            match node {
                IRNode::If { cond, then_branch, else_branch } => {
                    match answer(cond) {
                        Some(true) => else_branch.iter_mut().for_each(|other| leave(other, left)),
                        Some(false) => leave(then_branch, left),
                        None => {}
                    }
                    within(then_branch, left);
                    else_branch.iter_mut().for_each(|other| within(other, left));
                }
                IRNode::Loop { body, .. } => within(body, left),
                _ => {}
            }
        }
    }
    let left = crate::fast::parts_mut(program, |part| {
        let mut left = Vec::new();
        for node in part {
            if let IRNode::Function { body, .. } = node {
                within(body, &mut left);
            }
        }
        left
    });
    left.into_iter().flatten().collect()
}

/// Leave out the bodies of the methods of the libraries' structs that nothing in `program`, as it was read, comes to call:
/// every step after would do its work on them for nothing. What stands there instead is what does where one wasn't
/// written in the first place (see `generics::UNWRITTEN`): a program that turns out to come to one is read again, whole.
pub fn leave_unreached(program: &mut [IRNode], adds_lists: bool) {
    // (its name, and whether it's called where nothing says so; the libraries' other structs have more to do with
    // operators than names)
    let of_library = |name| of_library(name, adds_lists);
    fn of_library(name: &str, adds_lists: bool) -> Option<(&str, bool)> {
        let (owner, method) = super::structs::method_parts(name)?;
        let implied = match owner.split_once('<')?.0 {
            "List" => OF_LISTS.contains(&method) || adds_lists && method == "__add__",
            "Map" | "Set" | "deque" => method.starts_with("__") || OF_LISTS.contains(&method) || OF_OTHERS.contains(&method) || super::generics::FORESEEN.contains(&method),
            _ => return None,
        };
        Some((method, implied))
    }
    let mut functions: HashMap<&str, usize> = HashMap::default();
    let mut methods: HashMap<&str, Vec<usize>> = HashMap::default();
    let mut reached = vec![true; program.len()];
    for (i, node) in program.iter().enumerate() {
        let IRNode::Function { name, body, .. } = node else { continue };
        functions.insert(name, i);
        if let Some((method, implied)) = of_library(name) {
            methods.entry(method).or_default().push(i);
            reached[i] = implied || called_without(body).is_some();
        }
    }
    // (one without `main` is a library's, all of it)
    if reached.iter().all(|r| *r) || !functions.contains_key("main") {
        return;
    }
    let mut todo: Vec<usize> = (0..program.len()).filter(|i| reached[*i]).collect();
    while let Some(i) = todo.pop() {
        let IRNode::Function { name, body, .. } = &program[i] else { continue };
        // (the code made ahead calls those it needs by name)
        if let Some(ready) = crate::ready::left_out(name, body) {
            let needed = ready.needs().filter_map(|name| functions.get(name)).filter(|i| !std::mem::replace(&mut reached[**i], true));
            todo.extend(needed);
            continue;
        }
        let found = std::cell::RefCell::new((&mut reached, &mut todo));
        let reach = |i: usize| {
            let (reached, todo) = &mut *found.borrow_mut();
            if !std::mem::replace(&mut reached[i], true) {
                todo.push(i);
            }
        };
        let named = |name: &str| {
            if let Some(i) = functions.get(name) {
                reach(*i);
            }
        };
        let method_named = |name: &str| methods.get(name).into_iter().flatten().for_each(|i| reach(*i));
        visit(
            body,
            &mut |node| {
                if let IRNode::Call { name, .. } = node {
                    named(name);
                }
            },
            &mut |e| match e {
                Expr::Method { method, args, .. } => {
                    method_named(method);
                    match method.as_str() {
                        "count" | "Count" => method_named("count_of"),
                        // (`xs[1:3]`)
                        super::matrices::INDEX if args.iter().any(super::matrices::is_slice) => method_named("__sliced__"),
                        _ => {}
                    }
                }
                Expr::ArrayLit { .. } => ["from", "filled"].into_iter().for_each(method_named),
                Expr::Call { name, .. } | Expr::Variable(name) => named(name),
                Expr::Literal(Literal::String(name)) => named(name),
                _ => {}
            },
        );
    }
    for (node, reached) in program.iter_mut().zip(reached) {
        let IRNode::Function { body, .. } = node else { continue };
        if !reached {
            // (the methods it calls, those of its own struct after a `.`)
            let mut stub = super::generics::UNWRITTEN.to_string();
            visit(body, &mut |_| {}, &mut |e| {
                if let Expr::Method { receiver, method, .. } = e {
                    stub.push(' ');
                    if matches!(&**receiver, Expr::Variable(v) if v.ends_with(".self_var") || v.ends_with("_self_var")) {
                        stub.push('.');
                    }
                    stub.push_str(method);
                }
            });
            if stub == super::generics::UNWRITTEN {
                stub.push(' ');
            }
            *body = vec![IRNode::Call { name: stub.into(), args: Vec::new() }];
        }
    }
}
