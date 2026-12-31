//! What a loop's variable is lent. `for s in names` sees each value where the list keeps it: nothing copied, no
//! string counted once more and let go of again. That's right while the list keeps the value: if what the loop does
//! can take one out of a list (`names.clear()`, `names[0] = "x"`, or a function that does), its variable holds the
//! value itself.
//!
//! What can: a value that holds strings written over another; a list's, a map's or a set's methods other than those
//! that only add or look; what isn't seen here (a lambda, a trait's method, a thread, a destructor); and the
//! program's functions that do any of these, or call one that does.

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};

use super::ast::{Expr, PrintArg};
use super::ir::IRNode;
use super::parser::GLOBAL_PREFIX;
use super::structs::{self, Defs};
use super::token::Token;
use super::types::{MethodTarget, Ty, Types};

/// The loop variables that see a string where the list keeps it, and those that hold their own copy of a struct (the
/// others see it in the list, see `Defs::borrowed`).
#[derive(Default)]
pub struct Loans {
    pub lent: HashSet<Name>,
    pub kept: HashSet<Name>,
}

/// One loop with a variable to decide on.
struct Found {
    var: Name,
    /// a string, in the list the loop goes through
    text: bool,
    noisy: bool,
    calls: Vec<Name>,
}

/// See the module. (`nodes` as they're about to be lowered, `types` what's known of them.)
pub fn loans(nodes: &[IRNode], types: &Types, defs: &Defs) -> Loans {
    let look = Look { types, defs };
    let mut found = Vec::new();
    for node in nodes {
        if let IRNode::Function { body, .. } = node {
            look.loops(body, &mut found);
        }
    }
    if found.is_empty() {
        return Loans::default();
    }

    let functions: HashSet<&str> = nodes.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(name.as_str()) } else { None }).collect();
    let quiet = quiet(found.iter().filter(|f| !f.noisy).flat_map(|f| f.calls.iter().cloned()).collect(), nodes, types, defs);
    let quiet = crate::incremental::settle_functions("quiet", quiet);
    let is_quiet = |name: &Name| quiet.contains(name.as_str()) || !functions.contains(name.as_str()) && defs.of_runtime(name).is_none() && crate::incremental::stub_is("quiet", name).is_none() && !stirs(name);

    let mut loans = Loans::default();
    for f in found {
        let safe = !f.noisy && f.calls.iter().all(is_quiet);
        match (f.text, safe) {
            (true, true) => drop(loans.lent.insert(f.var)),
            (false, false) => drop(loans.kept.insert(f.var)),
            _ => {}
        }
    }
    loans
}

/// The functions among `to_see`, and those they call, that can't take anything out of a list: each by its own code, then by
/// what it calls.
pub fn quiet(mut to_see: Vec<Name>, nodes: &[IRNode], types: &Types, defs: &Defs) -> HashSet<Name> {
    let look = Look { types, defs };
    let functions: HashMap<&str, &[IRNode]> = nodes.iter().filter_map(|n| if let IRNode::Function { name, body, .. } = n { Some((name.as_str(), &body[..])) } else { None }).collect();
    let mut quiet: HashMap<Name, bool> = HashMap::default();
    let mut callers: HashMap<Name, Vec<Name>> = HashMap::default();
    while let Some(name) = to_see.pop() {
        if quiet.contains_key(&name) {
            continue;
        }
        // (one without its body here: as it's known to be)
        if let Some(known) = crate::incremental::stub_is("quiet", &name) {
            quiet.insert(name, known);
            continue;
        }
        if let Some(fact) = defs.of_runtime(&name) {
            quiet.insert(name, fact.quiet);
            continue;
        }
        let Some(body) = functions.get(name.as_str()) else {
            // (the C library's, and what the compiler knows by name)
            quiet.insert(name.clone(), !stirs(&name));
            continue;
        };
        if let Some(known) = super::runtime::stub(&name, body).map(|fact| fact.quiet).or_else(|| crate::ready::left_out(&name, body).map(|ready| ready.quiet())) {
            quiet.insert(name, known);
            continue;
        }
        let mut seen = Seen::default();
        look.stmts(body, &mut seen);
        quiet.insert(name.clone(), !seen.noisy);
        if !seen.noisy {
            for callee in seen.calls {
                callers.entry(callee.clone()).or_default().push(name.clone());
                to_see.push(callee);
            }
        }
    }
    let mut noisy: Vec<Name> = quiet.iter().filter(|(_, quiet)| !**quiet).map(|(name, _)| name.clone()).collect();
    while let Some(name) = noisy.pop() {
        for caller in callers.remove(&name).unwrap_or_default() {
            if quiet.insert(caller.clone(), false) == Some(true) {
                noisy.push(caller);
            }
        }
    }
    quiet.into_iter().filter(|(name, quiet)| *quiet && (functions.contains_key(name.as_str()) || defs.of_runtime(name).is_some() || crate::incremental::stub_is("quiet", name).is_some())).map(|(name, _)| name).collect()
}

/// Whether a function that isn't the program's may run other code of the program's, or let go of what a list holds.
fn stirs(name: &str) -> bool {
    const WORDS: [&str; 11] = ["call", "delete", "forget", "drop", "release", "thread", "mutex", "lock", "cond", "wait", "signal"];
    let name = name.to_ascii_lowercase();
    WORDS.iter().any(|word| name.contains(word)) || matches!(name.as_str(), "qsort" | "bsearch" | "atexit")
}

/// A `List`'s methods that take nothing out of it.
const LIST: &[&str] = &[
    "append", "push", "push_back", "len", "size", "is_empty", "empty", "contains", "includes", "has", "count", "index", "index_of", "get", "at", "slice", "copy", "clone", "reverse", "reserve", "place", "begin", "end", "to_list",
];
/// A map's or a set's that take nothing out of it.
const LOOKS: &[&str] = &[
    "len", "size", "is_empty", "empty", "contains", "contains_key", "has", "count", "get", "get_or_zeros", "get_ok", "at", "keys", "values", "key_at", "value_at", "entry_at", "copy", "clone", "find", "__contains__", "__getitem__", "__at__", "is_subset", "is_superset", "is_disjoint", "to_list",
];
/// Those that put a value in, over the one that was there (a map's: a set's value stays).
const PUTS: &[&str] = &["add", "insert", "put", "set", "__setitem__", "setdefault", "__added_at__", "try_emplace", "emplace"];

/// What some statements were seen to do.
#[derive(Default)]
struct Seen {
    noisy: bool,
    calls: Vec<Name>,
}

struct Look<'a> {
    types: &'a Types,
    defs: &'a Defs,
}

impl Look<'_> {
    /// The loops in `stmts` whose variables are to be decided on, added to `found`.
    fn loops(&self, stmts: &[IRNode], found: &mut Vec<Found>) {
        for s in stmts {
            match s {
                IRNode::If { then_branch, else_branch, .. } => {
                    self.loops(then_branch, found);
                    if let Some(other) = else_branch {
                        self.loops(other, found);
                    }
                }
                IRNode::Loop { cond, body, step } => {
                    self.of_loop(cond.as_ref(), body, step, found);
                    self.loops(body, found);
                }
                _ => {}
            }
        }
    }

    fn of_loop(&self, cond: Option<&Expr>, body: &[IRNode], step: &[IRNode], found: &mut Vec<Found>) {
        let own = body.iter().take_while(|s| matches!(s, IRNode::Assign { name, .. } if self.defs.borrowed.contains(name))).count();
        for s in &body[..own] {
            let IRNode::Assign { name, value } = s else { unreachable!("counted above") };
            let ty = self.types.var(name);
            let text = ty == Ty::Str;
            // (what a value with a destructor holds can't be held twice)
            if !text && !(matches!(ty, Ty::Struct(_) | Ty::Array(..)) && self.types.needs_drop(&ty) && !self.types.has_destructor(&ty)) {
                continue;
            }
            // (a string at a place in a list or an array this function has: `*(names + at)`)
            let from = match unmarked(value) {
                Expr::Unary { op: Token::Star, expr } => match unmarked(expr) {
                    Expr::Binary { left, op: Token::Plus, .. } => match unmarked(left) {
                        Expr::Variable(from) => Some(from),
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            };
            let from = from.filter(|v| !v.starts_with(GLOBAL_PREFIX) && !super::cells::is_cell(v) && holds_values(&self.types.var(v)));
            if text && (from.is_none() || super::cells::is_cell(name)) {
                continue;
            }
            let mut seen = Seen { noisy: from.is_none(), calls: Vec::new() };
            if let Some(from) = from {
                let (mut given, mut taken) = (false, false);
                super::optimize::visit(
                    body,
                    &mut |n| given |= matches!(n, IRNode::Assign { name: other, .. } if other == from),
                    &mut |e| taken |= matches!(e, Expr::Unary { op: Token::Ampersand, expr } if matches!(unmarked(expr), Expr::Variable(v) if v == from || v == name)),
                );
                seen.noisy = given || taken;
                self.stmts(&body[own..], &mut seen);
                self.stmts(step, &mut seen);
                if let Some(cond) = cond {
                    self.expr(cond, &mut seen);
                }
            }
            found.push(Found { var: name.clone(), text, noisy: seen.noisy, calls: seen.calls });
        }
    }

    fn stmts(&self, stmts: &[IRNode], seen: &mut Seen) {
        for s in stmts {
            if seen.noisy {
                return;
            }
            match s {
                IRNode::VarDecl(locals) => seen.noisy |= locals.iter().any(|l| self.types.has_destructor(&self.types.var(&l.name))),
                IRNode::Assign { name, value } => {
                    let ty = self.types.var(name);
                    seen.noisy |= matches!(ty, Ty::Fn(..)) || self.types.has_destructor(&ty) || name.starts_with(GLOBAL_PREFIX) && ty != Ty::Str && self.types.needs_drop(&ty);
                    self.expr(value, seen);
                }
                IRNode::Store { dst, value } => {
                    seen.noisy |= self.types.needs_drop(&self.types.of(value)) || self.types.needs_drop(&self.types.of(dst));
                    self.expr(dst, seen);
                    self.expr(value, seen);
                }
                IRNode::Eval(e) | IRNode::Return(Some(e)) => self.expr(e, seen),
                IRNode::Print { args, .. } => {
                    for a in args {
                        if let PrintArg::Expr(e) = a {
                            self.shown(e, seen);
                            self.expr(e, seen);
                        } else if let PrintArg::Variable(v) = a {
                            seen.noisy |= !plain(&self.types.var(v));
                        }
                    }
                }
                IRNode::Call { name, args } => {
                    self.call(name, args, seen);
                    args.iter().for_each(|a| self.expr(a, seen));
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    self.expr(cond, seen);
                    self.stmts(then_branch, seen);
                    if let Some(other) = else_branch {
                        self.stmts(other, seen);
                    }
                }
                IRNode::Loop { cond, body, step } => {
                    if let Some(cond) = cond {
                        self.expr(cond, seen);
                    }
                    self.stmts(body, seen);
                    self.stmts(step, seen);
                }
                IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(None) => {}
                IRNode::Function { .. } => seen.noisy = true,
            }
        }
    }

    /// `e` made text: a struct's own way of it is a method of the program's.
    fn shown(&self, e: &Expr, seen: &mut Seen) {
        seen.noisy |= !plain(&self.types.of(e));
    }

    fn call(&self, name: &str, args: &[Expr], seen: &mut Seen) {
        use super::parser::{CPP_EACH, CPP_PLACE, GO_RANGE, GO_VALUE};
        use super::{maps, matrices, tuples};
        if name.starts_with('#') {
            const KNOWN: &[&str] = &[
                tuples::EACH_PART, tuples::LITERAL, GO_RANGE, GO_VALUE, CPP_EACH, CPP_PLACE, maps::LITERAL, maps::MADE, maps::SET_LITERAL, maps::SET_FROM, matrices::INDEX, matrices::SLICE, structs::VALUE, structs::ENUM_TAG,
            ];
            seen.noisy |= !KNOWN.contains(&name) && structs::new_generic(name).is_none();
            return;
        }
        if matches!(name, "str" | "repr" | "format") || name.starts_with("__sf_to_string") || name.starts_with("__sf_format") {
            args.iter().for_each(|a| self.shown(a, seen));
        }
        seen.calls.push(name.into());
    }

    fn expr(&self, e: &Expr, seen: &mut Seen) {
        if seen.noisy {
            return;
        }
        match e {
            Expr::Call { name, args } => self.call(name, args, seen),
            Expr::StructLit { name, call: true, .. } => match name.as_ref().and_then(|n| self.defs.methods.get(n, structs::CONSTRUCTOR)) {
                Some(made) => seen.calls.push(made.function.clone()),
                None => seen.noisy |= name.is_none(),
            },
            Expr::Binary { left, op: Token::Plus, right } => {
                let (a, b) = (self.types.of(left), self.types.of(right));
                seen.noisy |= a == Ty::Str && !plain(&b) || b == Ty::Str && !plain(&a);
            }
            Expr::Method { receiver, method, .. } => self.method(&self.types.of(receiver), method, seen),
            _ => {}
        }
        for c in super::optimize::children(e) {
            self.expr(c, seen);
        }
    }

    fn method(&self, of: &Ty, method: &str, seen: &mut Seen) {
        if let Some(Ty::Struct(s)) = held(of)
            && !self.defs.own_collections
        {
            let known = |names: &[&str]| names.contains(&method);
            if s.starts_with("List<") {
                seen.noisy |= !known(LIST);
                return;
            }
            if s.starts_with("Set<") {
                seen.noisy |= !known(LOOKS) && !known(PUTS);
                return;
            }
            if s.starts_with("Map<") {
                // (a value put over another: that one's let go of)
                let entry = self.defs.strukt(&s).and_then(|d| held(&Ty::from_declared(&d.fields.first()?.ty)));
                let lets_go = match entry {
                    Some(Ty::Struct(entry)) => self.defs.field(&entry, "second").is_none_or(|f| self.types.needs_drop(&Ty::from_declared(&f.ty))),
                    _ => true,
                };
                seen.noisy |= !known(LOOKS) && (lets_go || !known(PUTS));
                return;
            }
        }
        match self.types.method_target(of, method) {
            MethodTarget::Struct { strukt, method } if !self.defs.is_polymorphic(&strukt) => seen.calls.push(method.function.clone()),
            MethodTarget::Function(name) | MethodTarget::Array(name) => seen.calls.push(name.into()),
            MethodTarget::Float | MethodTarget::Len | MethodTarget::Text(_) | MethodTarget::Enum(_) => {}
            _ => seen.noisy = true,
        }
    }
}

/// What a variable that shares a value, or points to it, holds or points to.
fn held(ty: &Ty) -> Option<Ty> {
    match ty {
        Ty::Cell(inner) | Ty::Ptr(inner) => held(inner),
        other => Some(other.clone()),
    }
}

/// Whether a variable of this type has values of its own, or holds those of a list others hold too.
fn holds_values(ty: &Ty) -> bool {
    match ty {
        Ty::Array(..) => true,
        Ty::Struct(s) => s.starts_with("List<"),
        Ty::Cell(inner) => matches!(&**inner, Ty::Struct(s) if s.starts_with("List<")),
        _ => false,
    }
}

/// Numbers, text and the like: shown without a method of the program's.
fn plain(ty: &Ty) -> bool {
    ty.is_number() || matches!(ty, Ty::Str | Ty::Bool | Ty::Char | Ty::Enum(_) | Ty::Ptr(_) | Ty::Unknown)
}

fn unmarked(e: &Expr) -> &Expr {
    match e {
        Expr::At { expr, .. } => unmarked(expr),
        Expr::Bounds { index, .. } => unmarked(index),
        other => other,
    }
}
