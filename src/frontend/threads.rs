//! Threads: what the compiler does for a program that starts them (see `threads.sf`, the
//! library that starts and waits for them).
//!
//! A program that starts threads may have two of them holding the same string, list or lambda,
//! so the runtime's counting of who holds each is done with atomic steps (`__sf_str_retain_mt`
//! and the others in `strings.sf`, called in place of the usual ones); and each `print` takes a
//! lock while it prints, so what two threads print never mixes within one `print`. A program
//! without threads is made exactly as it would be without this.

use super::optimize::children_mut;
use super::{Expr, IRNode};

/// The function of `threads.sf` that starts a thread: a program that has it starts threads.
pub const START: &str = "__sf_thread_start";

/// The lock each `print` takes in a program with threads, and lets go of (see `threads.sf`).
const PRINT_LOCK: &str = "__sf_print_lock";
const PRINT_UNLOCK: &str = "__sf_print_unlock";

/// The runtime's functions that a program with threads calls in place of others.
const THREADED: [(&str, &str); 3] =
    [("__sf_str_retain", "__sf_str_retain_mt"), ("__sf_str_release", "__sf_str_release_mt"), ("__sf_str_offset", "__sf_str_offset_mt")];

/// Whether lowered program `nodes` starts threads.
pub fn starts_threads(nodes: &[IRNode]) -> bool {
    nodes.iter().any(|n| matches!(n, IRNode::Function { name, .. } if name == START))
}

/// Lowered program `nodes` made ready for threads, if it starts any: its counting atomic, and
/// each `print` whole.
pub fn prepare(nodes: &mut [IRNode]) {
    if !starts_threads(nodes) {
        return;
    }
    for node in nodes.iter_mut() {
        if let IRNode::Function { name, body, .. } = node {
            // (the functions that take and let go of the lock print nothing themselves)
            let locking = name != PRINT_LOCK && name != PRINT_UNLOCK;
            *body = threaded(std::mem::take(body), locking);
        }
    }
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
            out.push(IRNode::Call { name: PRINT_LOCK.to_string(), args: Vec::new() });
        }
        out.push(stmt);
        if print {
            out.push(IRNode::Call { name: PRINT_UNLOCK.to_string(), args: Vec::new() });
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

fn rename(name: &mut String) {
    if let Some((_, threaded)) = THREADED.iter().find(|(plain, _)| name == plain) {
        *name = threaded.to_string();
    }
}
