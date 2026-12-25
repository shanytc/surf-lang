//! Data races found as the program is read: a variable that a thread changes while something
//! else uses it, which gives different results from run to run (or worse).
//!
//! A simple check of what's surely one. A lambda run on other threads (given to `thread::spawn`,
//! `go`, C++'s `std::thread`, Python's `threading.Thread`, or a parallel loop: see `threads.sf`)
//! that gives a variable of the function around it a new value is an error when
//! - it's a parallel loop's body, which threads run at the same time;
//! - the thread is started in a loop, so several run at once;
//! - or the function uses the variable after starting the thread.
//!
//! What's left alone: globals; what a variable holds being changed (an array's values, a struct's
//! fields: two threads may change different ones); a lambda that takes a lock (what it changes
//! is taken to be what the lock keeps); atomics, locks, channels, OpenMP's reductions, whose
//! changes aren't a variable given a new value.

use crate::fast::{HashMap, HashSet};

use super::*;
use crate::frontend::structs;

/// The functions of `threads.sf` that run a lambda on a thread of its own.
const STARTS: [&str; 4] = ["thread_spawn", "thread_spawn_void", "__sf_go", "__sf_thread_made"];

/// Those that run it in a parallel loop's pieces, on several threads at once.
const PARALLEL: [&str; 14] = [
    "__sf_parallel",
    "par_map",
    "par_filter",
    "par_for_each",
    "par_reduce",
    "par_range_for_each",
    "par_range_map",
    "par_range_filter",
    "par_mut_for_each",
    "pool_map",
    "par_transform",
    "par_sum",
    "par_min",
    "par_max",
];

/// Why a change is a race.
enum Why {
    Parallel,
    InLoop,
    UsedAfter,
}

impl Parser {
    /// The races in program `nodes` (see the module's description).
    pub(super) fn races(&self, nodes: &[IRNode]) -> Vec<Diagnostic> {
        if self.lambda_writes.is_empty() {
            return Vec::new();
        }
        let bodies: HashMap<&str, &[IRNode]> = nodes
            .iter()
            .filter_map(|n| match n {
                IRNode::Function { name, body, .. } => Some((name.as_str(), body.as_slice())),
                _ => None,
            })
            .collect();
        let mut errors = Vec::new();
        let mut reported: HashSet<String> = HashSet::default();
        for node in nodes {
            let IRNode::Function { name: func, body, .. } = node else { continue };
            // the lambdas kept in variables (`let work = || ...;`, and the hidden ones that `go f()`
            // and `std::thread t(f)` keep what they call in)
            let mut held: HashMap<String, String> = HashMap::default();
            crate::frontend::optimize::visit(
                body,
                &mut |n| {
                    if let IRNode::Assign { name, value } = n {
                        let lambda = closure_name(value).or_else(|| match value {
                            Expr::Variable(v) => held.get(v).cloned(),
                            _ => None,
                        });
                        if let Some(lambda) = lambda {
                            held.insert(name.clone(), lambda);
                        }
                    }
                },
                &mut |_| {},
            );
            let mut order = Vec::new();
            flatten(body, false, &mut order);
            for (k, (stmt, in_loop)) in order.iter().enumerate() {
                for (lambda, parallel) in started(stmt, &held) {
                    let lambdas = self.run_with(&lambda, &bodies, &held);
                    if lambdas.iter().any(|l| bodies.get(l.as_str()).is_some_and(|b| takes_lock(b))) {
                        continue;
                    }
                    for (writer, var, span) in &self.lambda_writes {
                        // (C's and C++'s atomics are changed in atomic steps: see `rewrite_atomics`)
                        if !lambdas.contains(writer) || !var.starts_with(&format!("{func}_")) || self.in_library(*span) || reported.contains(var) || self.atomic_vars.contains(var) {
                            continue;
                        }
                        let why = if parallel {
                            Why::Parallel
                        } else if *in_loop {
                            Why::InLoop
                        } else if order[k + 1..].iter().any(|(later, _)| uses(later, var)) {
                            Why::UsedAfter
                        } else {
                            continue;
                        };
                        reported.insert(var.clone());
                        errors.push(self.race(var, *span, func, why));
                    }
                }
            }
        }
        errors
    }

    /// Lambda `lambda` and the lambdas run with it: those it makes, and those kept in the
    /// variables it uses (what `go f()` calls), and theirs in turn.
    fn run_with(&self, lambda: &str, bodies: &HashMap<&str, &[IRNode]>, held: &HashMap<String, String>) -> Vec<String> {
        let mut all = vec![lambda.to_string()];
        let mut k = 0;
        while k < all.len() {
            let Some(body) = bodies.get(all[k].as_str()) else {
                k += 1;
                continue;
            };
            let mut found = Vec::new();
            crate::frontend::optimize::visit(body, &mut |_| {}, &mut |e| {
                if let Some(made) = closure_name(e) {
                    found.push(made);
                }
                if let Expr::Variable(v) = e
                    && let Some(kept) = held.get(v)
                {
                    found.push(kept.clone());
                }
            });
            for f in found {
                if !all.contains(&f) {
                    all.push(f);
                }
            }
            k += 1;
        }
        all
    }

    /// Whether `span` is in one of Surf's libraries (`threads.sf`, ...), whose own lambdas are
    /// left alone.
    pub(super) fn in_library(&self, span: Span) -> bool {
        let sources = &self.lexer.sources;
        sources.files.get(sources.file_at(span.start)).is_some_and(|f| crate::frontend::preprocess::LIBRARIES.contains(&f.name.as_str()))
    }

    /// The error for variable `var`, changed at `span` by a thread started in function `func`.
    fn race(&self, var: &str, span: Span, func: &str, why: Why) -> Diagnostic {
        let name = self.vars.get(var).map_or_else(|| var.to_string(), |v| v.source.clone());
        let declared = self.vars.get(var).map(|v| v.span);
        let (message, help) = match why {
            Why::Parallel => (
                format!("`{name}` is changed by a parallel loop's pieces at the same time"),
                format!("for a sum, make it a reduction (OpenMP's `reduction(+:{name})`, rayon's `.sum()`); else make it an atomic, or keep it behind a lock"),
            ),
            Why::InLoop => (
                format!("`{name}` is changed by threads started in a loop, at the same time"),
                format!("make `{name}` an atomic (`AtomicI64::new(0)`, `std::atomic<int>`), keep it behind a lock (`Mutex::new(...)`, `std::mutex`), or send what each thread finds on a channel"),
            ),
            Why::UsedAfter => (
                format!("`{name}` is changed by a thread while `{}` uses it too", structs::display_name(func)),
                format!("make `{name}` an atomic (`AtomicI64::new(0)`, `std::atomic<int>`), keep it behind a lock (`Mutex::new(...)`, `std::mutex`), or have the thread give it back (`t.join()`, a channel)"),
            ),
        };
        let error = Diagnostic::error(message).label(span, "changed here, on another thread");
        let error = match declared {
            Some(at) => error.secondary(at, format!("`{name}` is declared here")),
            None => error,
        };
        error.help(help)
    }
}

/// The lambda's function, if `e` is a lambda where it's written.
fn closure_name(e: &Expr) -> Option<String> {
    match e {
        Expr::Call { name, args } if name == structs::CLOSURE => match args.first() {
            Some(Expr::Literal(Literal::String(f))) => Some(f.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// `stmts` (and those inside them) in order, each with whether it's in a loop.
fn flatten<'a>(stmts: &'a [IRNode], in_loop: bool, out: &mut Vec<(&'a IRNode, bool)>) {
    for s in stmts {
        out.push((s, in_loop));
        match s {
            IRNode::If { then_branch, else_branch, .. } => {
                flatten(then_branch, in_loop, out);
                if let Some(e) = else_branch {
                    flatten(e, in_loop, out);
                }
            }
            IRNode::Loop { body, step, .. } => {
                flatten(body, true, out);
                flatten(step, true, out);
            }
            _ => {}
        }
    }
}

/// The expressions of statement `s` itself (not those of the statements inside it).
fn own_exprs(s: &IRNode) -> Vec<&Expr> {
    match s {
        IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => vec![value],
        IRNode::Store { dst, value } => vec![dst, value],
        IRNode::Call { args, .. } => args.iter().collect(),
        IRNode::Print { args, .. } => args
            .iter()
            .filter_map(|a| match a {
                PrintArg::Expr(e) => Some(e),
                _ => None,
            })
            .collect(),
        IRNode::If { cond, .. } => vec![cond],
        IRNode::Loop { cond, .. } => cond.iter().collect(),
        _ => Vec::new(),
    }
}

/// The lambdas statement `s` runs on other threads, each with whether it's a parallel loop's
/// body.
fn started(s: &IRNode, held: &HashMap<String, String>) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    let mut look = |name: &str, args: &[Expr]| {
        let base = name.split('<').next().unwrap_or(name);
        let parallel = PARALLEL.contains(&base);
        if !parallel && !STARTS.contains(&base) {
            return;
        }
        for a in args {
            let lambda = closure_name(a).or_else(|| match a {
                Expr::Variable(v) => held.get(v).cloned(),
                _ => None,
            });
            if let Some(lambda) = lambda {
                found.push((lambda, parallel));
            }
        }
    };
    if let IRNode::Call { name, args } = s {
        look(name, args);
    }
    for e in own_exprs(s) {
        visit_expr(e, &mut |e| match e {
            Expr::Call { name, args } => look(name, args),
            Expr::Method { method, args, .. } => look(method, args),
            _ => {}
        });
    }
    found
}

/// Whether statement `s` (with those inside it) uses variable `var`.
fn uses(s: &IRNode, var: &str) -> bool {
    if matches!(s, IRNode::Assign { name, .. } if name == var) {
        return true;
    }
    if let IRNode::Print { args, .. } = s
        && args.iter().any(|a| matches!(a, PrintArg::Variable(v) if v == var))
    {
        return true;
    }
    let mut found = false;
    for e in own_exprs(s) {
        visit_expr(e, &mut |e| found |= matches!(e, Expr::Variable(v) if v == var));
    }
    found
}

/// Whether a lambda's `body` takes a lock: `m.lock()`, Go's `mu.Lock()`, Python's `with lock:`,
/// C++'s `std::lock_guard`, C's `pthread_mutex_lock`, OpenMP's `critical`.
fn takes_lock(body: &[IRNode]) -> bool {
    let found = std::cell::Cell::new(false);
    crate::frontend::optimize::visit(
        body,
        &mut |n| {
            if let IRNode::Call { name, .. } = n
                && locking_function(name)
            {
                found.set(true);
            }
        },
        &mut |e| match e {
            Expr::Method { method, .. } if matches!(method.as_str(), "lock" | "try_lock" | "acquire" | "__enter__" | "RLock" | "TryLock") => found.set(true),
            Expr::Call { name, .. } if locking_function(name) => found.set(true),
            _ => {}
        },
    );
    found.get()
}

fn locking_function(name: &str) -> bool {
    matches!(name, "__sf_omp_lock" | "__sf_pthread_mutex_lock" | "__sf_mtx_lock" | "__sf_lock") || name.contains("LockGuard")
}

/// Calls `f` with `e` and every expression inside it.
fn visit_expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    for inner in crate::frontend::optimize::children(e) {
        visit_expr(inner, f);
    }
}
