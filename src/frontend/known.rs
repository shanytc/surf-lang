//! Functions given a function the program names where it calls them, `v.sort(|a, b| a.age < b.age)`: a copy of each
//! is made for the one it's given, which calls that by its name (so its code can go in the place of the call, as
//! C++'s templates and Rust's closures have it), not through the value.
//!
//! What's copied is a function that calls what it's given, or gives it to another that does (a sort its own merge,
//! which the copy calls a copy of too), and has no lambda in it. A lambda that sees no variables of the function it's
//! written in needs no value at all: the parameter isn't there in the copy, where nothing else is done with it.
//! For the smallest program (`-Os`), and at `-O0`, a function is copied only if all it's ever given are a few that are named: the
//! copies are then there in place of it.

use crate::frontend::names::Name;
use std::borrow::Cow;
use std::collections::VecDeque;

use super::optimize::{children, children_mut, visit};
use super::rules::{self, bare};
use super::structs::{self, Defs};
use super::{Expr, IRNode, Literal, Part, PrintArg, Token, Type};
use crate::fast::{HashMap, HashSet};
use crate::shared::VAR_NAME_EXTENSION;

/// How many copies there may be of one function, and how much of the program (statements and what's in them) it may
/// be: past that it calls what it's given through the value.
const COPIES: usize = 24;
const SIZE: usize = 900;

/// How many functions are copied, each for what it's always given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copies {
    None,
    /// Those only ever given a few that are named (`-Os`, and `-O0`, whose copies are longer than any other level's).
    Few,
    Many,
}

impl Copies {
    /// Those made at level `opt`. `whole`: all of the program is built each time (see `incremental::is_alone`); at `-O0` one
    /// that isn't has none, as a change to it would have all of it built again.
    pub fn at(opt: crate::backend::ir_translator::Opt, whole: bool) -> Copies {
        use crate::backend::ir_translator::Opt;
        match opt {
            Opt::O0 if !whole => Copies::None,
            Opt::O0 | Opt::Os => Copies::Few,
            _ => Copies::Many,
        }
    }
}

/// The most copies of one function where they're to be few (`-Os`, `-O0`).
const SMALL_COPIES: usize = 4;

/// What's known of a function that takes others.
struct Taker<'a> {
    params: &'a [(Name, Type)],
    returns: &'a Type,
    body: &'a [IRNode],
    /// its parameters' variables, for those that are functions
    vars: Vec<Option<Name>>,
    /// whether a copy can be made of it
    copied: bool,
    /// for each parameter: whether it's called here or where it's given on to
    called: Vec<bool>,
    /// and whether it's in anything else
    kept: Vec<bool>,
    /// (both by its own code alone, see `spread`)
    own: (Vec<bool>, Vec<bool>),
    /// (parameter, the function it's given to, as which argument)
    given: Vec<(usize, String, usize)>,
}

/// A function named where it's given: a lambda (`sees`: variables of the function around it) or one of the program's.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Named {
    function: Name,
    lambda: bool,
    sees: bool,
}

/// Whether the rule a sort is given says what it compares (see `rules`), and a value's key by it (`ranges.sf`).
const KEYED: &str = "__sf_keyed<";
const KEY_OF: &str = "__sf_key_of<";

fn named(e: &Expr) -> Option<Named> {
    let Expr::Call { name, args } = bare(e) else { return None };
    let lambda = name == structs::CLOSURE;
    let Some(Expr::Literal(Literal::String(function))) = args.first().filter(|_| lambda || name == structs::FUNCTION) else { return None };
    Some(Named { function: function.clone(), lambda, sees: args.len() > 1 })
}

/// What's between a function's name and the lambda's (or the function's) that a copy of it calls itself.
const WITH: &str = "__with_";

/// The function that `name` is a copy of, if it's one (see `copies`): its variables have that one's names.
pub fn copied(name: &str) -> Option<&str> {
    name.split_once(WITH).map(|(of, _)| of)
}

/// `nodes` with those copies, which `functions` gets the signatures of.
pub fn copies(mut nodes: Vec<IRNode>, functions: &mut Cow<super::lower::Functions>, defs: &mut Cow<Defs>, copies: Copies) -> Vec<IRNode> {
    if copies == Copies::None {
        return nodes;
    }
    let small = copies == Copies::Few;
    one_of_each_lambda(&mut nodes);
    let mut takers: HashMap<&str, Taker> = HashMap::default();
    for node in &nodes {
        if let IRNode::Function { name, params, return_type, body } = node
            && params.iter().any(|(_, ty)| matches!(ty, Type::Function(..)))
            && !body.is_empty()
            && !name.starts_with("__sf_lambda")
        {
            takers.insert(name, taker(name, params, return_type, body));
        }
    }
    if takers.is_empty() {
        return nodes;
    }
    let mut bodies: Vec<Option<Vec<IRNode>>> = Vec::with_capacity(nodes.len());
    let (mut new, mut known, mut types, mut keys);
    let mut first = true;
    loop {
        spread(&mut takers);
        let mut made = Made { takers: &takers, asked: HashMap::default(), order: VecDeque::new(), known: HashMap::default(), types: HashMap::default(), nodes: &nodes, defs: &*defs, keys: HashMap::default() };
        bodies.clear();
        for node in &nodes {
            bodies.push(match node {
                IRNode::Function { body, .. } if gives(body, &takers) => {
                    let mut body = body.clone();
                    made.body(&mut body, &HashMap::default());
                    Some(body)
                }
                _ => None,
            });
        }
        new = made.rest();
        let asked = made.asked;
        (known, types, keys) = (made.known, made.types, made.keys);
        let most = if small { SMALL_COPIES } else { COPIES };
        if !first || !(small || asked.values().any(|all| all.len() > most)) {
            break;
        }
        first = false;
        // (only those given few others; and for the smallest program none that's there as it is, too)
        let mut plain = HashSet::default();
        if small {
            for (body, node) in bodies.iter().zip(&nodes) {
                match (body, node) {
                    (Some(body), _) => calls(body, &mut plain),
                    (None, IRNode::Function { name, body, .. }) if !takers.contains_key(name.as_str()) => calls(body, &mut plain),
                    _ => {}
                }
            }
        }
        for (name, t) in &mut takers {
            t.copied &= !plain.contains(*name) && asked.get(*name).is_some_and(|all| all.len() <= most);
        }
    }
    if new.is_empty() {
        return nodes;
    }
    crate::incremental::settle_whole("copies for functions", !new.is_empty());
    let (functions, defs) = (functions.to_mut(), defs.to_mut());
    drop(takers);
    for (node, body) in nodes.iter_mut().zip(bodies) {
        if let (IRNode::Function { body: old, .. }, Some(body)) = (&mut *node, body) {
            *old = body;
        }
        // (a lambda called by its name says itself what it takes: what it's given as said it before)
        if let IRNode::Function { name, params, return_type, .. } = node
            && name.starts_with("__sf_lambda")
            && let Some(Type::Function(takes, gives)) = types.get(name.as_str())
        {
            for ((_, ty), said) in params.iter_mut().skip(1).zip(takes) {
                if *ty == Type::Infer {
                    ty.clone_from(said);
                }
            }
            if *return_type == Type::Infer {
                return_type.clone_from(gives);
            }
            functions.insert(name.clone(), (params.clone(), return_type.clone()));
        }
    }
    // (what's said of the variables of what was there: a copy's name begins with that of what it's a copy of, so what's
    // said of the copies is added after the last of them, or each would double it)
    let mut made: HashMap<&str, Vec<Name>> = HashMap::default();
    for (from, node) in &new {
        if let IRNode::Function { name, .. } = node {
            made.entry(from).or_default().push(format!("{name}_").into());
        }
    }
    let copied: HashSet<Name> = made.keys().map(|from| from.to_string()).map(Name::from).collect();
    let made: Vec<(Name, Vec<Name>)> = made.into_iter().map(|(from, all)| (format!("{from}_").into(), all)).collect();
    for set in [&mut defs.borrowed, &mut defs.lent] {
        let mut more = Vec::new();
        for v in set.iter() {
            for (old, all) in &made {
                if let Some(rest) = v.strip_prefix(old.as_str()) {
                    more.extend(all.iter().map(|now| format!("{now}{rest}")));
                }
            }
        }
        set.extend(more.into_iter().map(Name::from));
    }
    for (_, node) in new {
        let IRNode::Function { name, params, return_type, .. } = &node else { continue };
        functions.insert(name.clone(), (params.clone(), return_type.clone()));
        nodes.push(node);
    }
    for node in keys.into_values().flatten().flatten() {
        if let IRNode::Function { name, params, return_type, .. } = &node {
            functions.insert(name.clone(), (params.clone(), return_type.clone()));
            nodes.push(node);
        }
    }
    defs.known.extend(known);
    without_copied(nodes, &copied)
}

/// `nodes` without those of the functions `copied` that nothing names any more, now that there are the copies: all that's done
/// from here on would be done for each, and nothing calls them (see `optimize::drop_unreached`). (No lambda is written in one,
/// which would be left without the variables it sees: see `taker`.)
fn without_copied(mut nodes: Vec<IRNode>, copied: &HashSet<Name>) -> Vec<IRNode> {
    // (a method is named without what it's of)
    let taker = |n: &IRNode| matches!(n, IRNode::Function { name, .. } if copied.contains(name) && structs::method_parts(name).is_none());
    let mut named: HashSet<Name> = HashSet::default();
    for part in crate::fast::parts(&nodes, |part| {
        let mut named = HashSet::default();
        for node in part {
            match node {
                IRNode::Function { body, .. } if !taker(node) => calls(body, &mut named),
                _ => {}
            }
        }
        named
    }) {
        named.extend(part);
    }
    // (and those that these name)
    let mut left: Vec<&IRNode> = nodes.iter().filter(|n| taker(n)).collect();
    loop {
        let before = left.len();
        left.retain(|n| {
            let IRNode::Function { name, body, .. } = n else { return false };
            let kept = named.contains(name);
            if kept {
                calls(body, &mut named);
            }
            !kept
        });
        if left.len() == before {
            break;
        }
    }
    let gone: HashSet<Name> = left.into_iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(name.clone()) } else { None }).collect();
    nodes.retain(|n| !matches!(n, IRNode::Function { name, .. } if gone.contains(name)));
    nodes
}

/// Of lambdas that are the same (`|a: int, b: int| a < b`, in a library's function and in another), and see no variables of
/// where they're written, one for all: so there's one copy too of a function given them.
fn one_of_each_lambda(nodes: &mut Vec<IRNode>) {
    let mut first: HashMap<Name, Name> = HashMap::default();
    let mut same: HashMap<Name, Name> = HashMap::default();
    for node in nodes.iter() {
        // (one whose types aren't written may be of others where it's given)
        if let IRNode::Function { name, params, return_type, body } = node
            && name.starts_with("__sf_lambda")
            && let [IRNode::Return(Some(value))] = &body[..]
            && params.iter().skip(1).all(|(_, ty)| *ty != Type::Infer)
        {
            let own = format!("{name}_");
            let all = format!("{params:?} {return_type:?} {value:?}").replace(&own, "_");
            if !all.contains("__sf_lambda") {
                match first.get(all.as_str()) {
                    Some(one) => { same.insert(name.clone(), one.clone()); }
                    None => { first.insert(all.into(), name.clone()); }
                }
            }
        }
    }
    if same.is_empty() {
        return;
    }
    // (those that see variables are given these too: another's place isn't theirs)
    let mut sees: HashSet<Name> = HashSet::default();
    let closure = |e: &Expr| match e {
        Expr::Call { name, args } if name == structs::CLOSURE => if let Some(Expr::Literal(Literal::String(function))) = args.first() { Some((function.clone(), args.len())) } else { None },
        _ => None,
    };
    visit(nodes, &mut |_| {}, &mut |e| if let Some((function, 2..)) = closure(e) { sees.insert(function); });
    same.retain(|name, one| !sees.contains(name) && !sees.contains(one));
    for node in nodes.iter_mut() {
        if let IRNode::Function { body, .. } = node {
            super::cells::exprs_mut(body, &mut |e| rename(e, &same));
        }
    }
    nodes.retain(|n| !matches!(n, IRNode::Function { name, .. } if same.contains_key(name)));
}

/// The lambdas of `same` in `e` the ones they're the same as.
fn rename(e: &mut Expr, same: &HashMap<Name, Name>) {
    if let Expr::Call { name, args } = e
        && name == structs::CLOSURE
        && let Some(Expr::Literal(Literal::String(function))) = args.first_mut()
        && let Some(one) = same.get(function)
    {
        function.clone_from(one);
    }
    children_mut(e).into_iter().for_each(|c| rename(c, same));
}

/// What's known of the parameters of `takers` given on to others: called where what they're given to calls them, and in
/// something else where they're not in a copy of that.
fn spread(takers: &mut HashMap<&str, Taker>) {
    for t in takers.values_mut() {
        (t.called, t.kept) = t.own.clone();
    }
    loop {
        let mut more = Vec::new();
        for (name, t) in takers.iter() {
            for (i, to, j) in &t.given {
                let other = takers.get(to.as_str()).filter(|o| o.copied && o.called.get(*j) == Some(&true));
                let (called, kept) = (other.is_some(), other.is_none_or(|o| o.kept[*j]));
                if (called && !t.called[*i]) || (kept && !t.kept[*i]) {
                    more.push((name.to_string(), *i, called, kept));
                }
            }
        }
        if more.is_empty() {
            return;
        }
        for (name, i, called, kept) in more {
            let t = takers.get_mut(name.as_str()).expect("one of them");
            t.called[i] |= called;
            t.kept[i] |= kept;
        }
    }
}

/// Whether `body` gives a function it names to one of `takers`.
fn gives(body: &[IRNode], takers: &HashMap<&str, Taker>) -> bool {
    let found = std::cell::Cell::new(false);
    let call = |name: &str, args: &[Expr]| {
        if !found.get() && takers.contains_key(name) && args.iter().any(|a| named(a).is_some()) {
            found.set(true);
        }
    };
    visit(
        body,
        &mut |n| {
            if let IRNode::Call { name, args } = n {
                call(name, args);
            }
        },
        &mut |e| {
            // (`xs.map(f)`: the list's function, given the list first)
            let called: Option<(&Name, &[Expr])> = match e {
                Expr::Call { name, args } => Some((name, args)),
                Expr::Method { method: name, args, .. } => Some((name, args)),
                _ => None,
            };
            if let Some((name, args)) = called {
                call(name, args);
            }
        },
    );
    found.get()
}

/// The names of the functions `body` calls, or gives as values, added to `found`.
fn calls(body: &[IRNode], found: &mut HashSet<Name>) {
    let mut stated = Vec::new();
    visit(
        body,
        &mut |n| {
            if let IRNode::Call { name, .. } = n {
                stated.push(name.clone());
            }
        },
        &mut |e| match e {
            Expr::Call { name, args } if name == structs::FUNCTION => {
                if let Some(Expr::Literal(Literal::String(function))) = args.first() {
                    found.insert(function.clone());
                }
            }
            Expr::Call { name, .. } | Expr::Method { method: name, .. } => {
                found.insert(name.clone());
            }
            _ => {}
        },
    );
    found.extend(stated);
}

fn taker<'a>(name: &str, params: &'a [(Name, Type)], returns: &'a Type, body: &'a [IRNode]) -> Taker<'a> {
    let vars: Vec<Option<Name>> = params.iter().map(|(p, ty)| matches!(ty, Type::Function(..)).then(|| format!("{name}_{p}{VAR_NAME_EXTENSION}").into())).collect();
    let none = vec![false; vars.len()];
    let mut t = Taker { params, returns, body, vars, copied: true, called: none.clone(), kept: none, own: Default::default(), given: Vec::new() };
    fn expr(e: &Expr, t: &mut Taker, size: &mut usize) {
        *size += 1;
        let which = |t: &Taker, e: &Expr| if let Expr::Variable(v) = bare(e) { t.vars.iter().position(|p| p.as_ref() == Some(v)) } else { None };
        match e {
            Expr::Variable(_) => {
                if let Some(i) = which(t, e) {
                    t.kept[i] = true;
                }
            }
            Expr::Call { name, .. } if name == structs::CLOSURE => t.copied = false,
            Expr::Unary { op: Token::Ampersand, expr } if which(t, expr).is_some() => t.copied = false,
            Expr::Method { receiver, method, args } if method == structs::CALL_VALUE && which(t, receiver).is_some() => {
                let i = which(t, receiver).expect("a parameter");
                t.called[i] = true;
                args.iter().for_each(|a| expr(a, t, size));
            }
            Expr::Call { name, args } => given(name, args, 0, t, size),
            Expr::Method { receiver, method, args } if which(t, receiver).is_none() => {
                expr(receiver, t, size);
                given(method, args, 1, t, size);
            }
            _ => children(e).into_iter().for_each(|c| expr(c, t, size)),
        }
    }
    // (`before`: how many the function gets before those, a method what it's of)
    fn given(name: &str, args: &[Expr], before: usize, t: &mut Taker, size: &mut usize) {
        // (what's asked of the function there, which isn't a use of its value)
        let asked = usize::from(name.starts_with(KEYED) || name.starts_with(KEY_OF));
        if let Some(Expr::Variable(v)) = args.first().filter(|_| name.starts_with(KEY_OF)).map(bare)
            && let Some(i) = t.vars.iter().position(|p| p.as_ref() == Some(v))
        {
            t.called[i] = true;
        }
        for (j, a) in args.iter().enumerate().skip(asked) {
            match bare(a) {
                Expr::Variable(v) if t.vars.iter().any(|p| p.as_ref() == Some(v)) => {
                    let i = t.vars.iter().position(|p| p.as_ref() == Some(v)).expect("one of them");
                    t.given.push((i, name.to_string(), j + before));
                }
                _ => expr(a, t, size),
            }
        }
    }
    fn block(body: &[IRNode], t: &mut Taker, size: &mut usize) {
        for node in body {
            *size += 1;
            match node {
                IRNode::Function { .. } => t.copied = false,
                IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(None) => {}
                IRNode::Assign { name, value } => {
                    if t.vars.iter().any(|p| p.as_ref() == Some(name)) {
                        t.copied = false;
                    }
                    expr(value, t, size);
                }
                IRNode::Eval(e) | IRNode::Return(Some(e)) => expr(e, t, size),
                IRNode::Print { args, .. } => args.iter().for_each(|a| match a {
                    PrintArg::Expr(e) => expr(e, t, size),
                    PrintArg::Variable(v) => {
                        if let Some(i) = t.vars.iter().position(|p| p.as_ref() == Some(v)) {
                            t.kept[i] = true;
                        }
                    }
                    PrintArg::Literal(_) => {}
                }),
                IRNode::Loop { cond, body, step } => {
                    cond.iter().for_each(|c| expr(c, t, size));
                    block(body, t, size);
                    block(step, t, size);
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    expr(cond, t, size);
                    block(then_branch, t, size);
                    block(else_branch.as_deref().unwrap_or_default(), t, size);
                }
                IRNode::Call { name, args } => given(name, args, 0, t, size),
                IRNode::Store { dst, value } => {
                    expr(dst, t, size);
                    expr(value, t, size);
                }
            }
        }
    }
    let mut size = 0;
    block(body, &mut t, &mut size);
    t.copied &= size <= SIZE;
    t.own = (t.called.clone(), t.kept.clone());
    t
}

struct Made<'t, 'a> {
    takers: &'t HashMap<&'t str, Taker<'a>>,
    /// the copies asked for of each function: what each is given, and its name
    asked: HashMap<Name, Vec<(Vec<Option<Named>>, Name)>>,
    /// those still to be made
    order: VecDeque<(Name, Vec<Option<Named>>, Name)>,
    /// see `Defs::known`
    known: HashMap<Name, Name>,
    /// the functions called by their names, with the types they're given as
    types: HashMap<Name, Type>,
    /// the program, and the keys looked for in it (see `rules::key`)
    nodes: &'t [IRNode],
    defs: &'t Defs,
    keys: HashMap<Name, Option<Vec<IRNode>>>,
}

impl Made<'_, '_> {
    /// The copies asked for, and those these ask for, each with the name of what it's a copy of.
    fn rest(&mut self) -> Vec<(Name, IRNode)> {
        let mut out = Vec::new();
        while let Some((from, given, name)) = self.order.pop_front() {
            let t = &self.takers[from.as_str()];
            let (old, now) = (format!("{from}_"), format!("{name}_"));
            let mut body = t.body.to_vec();
            super::by_cpu::renamed(&mut body, false, &|v| v.strip_prefix(&old).filter(|rest| rest.ends_with(VAR_NAME_EXTENSION)).map(|rest| format!("{now}{rest}")).map(Name::from));
            let mut here: HashMap<Name, Named> = HashMap::default();
            let mut params = Vec::new();
            for (i, (param, ty)) in t.params.iter().enumerate() {
                let Some(what) = &given[i] else {
                    params.push((param.clone(), ty.clone()));
                    continue;
                };
                let var = format!("{now}{param}{VAR_NAME_EXTENSION}");
                self.types.insert(what.function.clone(), ty.clone());
                if what.sees || t.kept[i] {
                    params.push((param.clone(), ty.clone()));
                }
                if what.sees {
                    self.known.insert(var.as_str().into(), what.function.clone());
                }
                here.insert(var.into(), what.clone());
            }
            self.body(&mut body, &here);
            out.push((from, IRNode::Function { name, params, return_type: t.returns.clone(), body }));
        }
        out
    }

    /// The name of the function that gives the keys of values in the order of rule `what`, if it has any.
    fn key(&mut self, what: &Named) -> Option<Name> {
        if what.sees {
            return None;
        }
        if !self.keys.contains_key(&what.function) {
            let held = if let Some(Type::Function(takes, _)) = self.types.get(&what.function) { takes.first().cloned() } else { None };
            let found = self.nodes.iter().find_map(|n| match n {
                IRNode::Function { name, params, body, .. } if *name == what.function => rules::key(name, params, body, held.as_ref()?, self.defs),
                _ => None,
            });
            self.keys.insert(what.function.clone(), found);
        }
        match self.keys[&what.function].as_ref()?.last()? {
            IRNode::Function { name, .. } => Some(name.clone()),
            _ => None,
        }
    }

    /// The calls in `body` made calls of copies, where they give a function that's named (by itself, or by the
    /// parameter `here` says it for), and calls of those by their names.
    fn body(&mut self, body: &mut [IRNode], here: &HashMap<Name, Named>) {
        self.statements(body, here);
        super::cells::exprs_mut(body, &mut |e| self.expr(e, here));
    }

    /// The calls that are statements in `body` (see `body`, which does the rest).
    fn statements(&mut self, body: &mut [IRNode], here: &HashMap<Name, Named>) {
        for node in body {
            match node {
                IRNode::Call { name, args } => self.call(name, args, 0, here),
                IRNode::If { then_branch, else_branch, .. } => {
                    self.statements(then_branch, here);
                    self.statements(else_branch.as_deref_mut().unwrap_or_default(), here);
                }
                IRNode::Loop { body, step, .. } => {
                    self.statements(body, here);
                    self.statements(step, here);
                }
                _ => {}
            }
        }
    }

    fn expr(&mut self, e: &mut Expr, here: &HashMap<Name, Named>) {
        for c in children_mut(e) {
            self.expr(c, here);
        }
        match e {
            Expr::Call { name, args } if name.starts_with(KEYED) || name.starts_with(KEY_OF) => {
                let of = args.first().and_then(|a| if let Expr::Variable(v) = bare(a) { here.get(v).cloned() } else { None });
                let key = of.and_then(|what| self.key(&what));
                *e = match key {
                    _ if name.starts_with(KEYED) => Expr::Literal(Literal::Int(key.is_some().into())),
                    Some(key) => Expr::Call { name: key, args: args.split_off(1) },
                    None => Expr::Cast { expr: Part::new(Expr::Literal(Literal::Int(0))), ty: Type::U64 },
                };
            }
            Expr::Call { name, args } => self.call(name, args, 0, here),
            Expr::Method { receiver, method, args } if method == structs::CALL_VALUE => {
                let Expr::Variable(v) = bare(receiver) else { return };
                let Some(what) = here.get(v).filter(|what| !what.sees) else { return };
                let mut args = std::mem::take(&mut **args);
                if what.lambda {
                    let nothing = Expr::Cast { expr: Part::new(Expr::Literal(Literal::Int(0))), ty: Type::Pointer(Box::new(Type::U8)) };
                    args.insert(0, nothing);
                }
                *e = Expr::Call { name: what.function.clone(), args };
            }
            Expr::Method { method, args, .. } => self.call(method, args, 1, here),
            _ => {}
        }
    }

    /// The call `name(args)` made one of a copy of that function, if it gives one that's named. (`before`: how many it
    /// gets before `args`, a method what it's of.)
    fn call(&mut self, name: &mut Name, args: &mut Vec<Expr>, before: usize, here: &HashMap<Name, Named>) {
        let Some(t) = self.takers.get(name.as_str()).filter(|t| t.copied && args.len() + before == t.params.len()) else { return };
        let mut given: Vec<Option<Named>> = vec![None; before];
        given.extend(args.iter().zip(&t.called[before..]).map(|(a, called)| {
            if !called {
                return None;
            }
            match bare(a) {
                Expr::Variable(v) => here.get(v).cloned(),
                a => named(a),
            }
        }));
        if given.iter().all(Option::is_none) {
            return;
        }
        let all = self.asked.entry(name.as_str().into()).or_default();
        let copy = match all.iter().find(|(what, _)| *what == given) {
            Some((_, copy)) => copy.clone(),
            None => {
                let mut copy = name.to_string();
                for what in given.iter().flatten() {
                    copy.push_str(WITH);
                    copy.push_str(&what.function);
                }
                all.push((given.clone(), copy.as_str().into()));
                self.order.push_back((name.as_str().into(), given.clone(), copy.as_str().into()));
                copy.into()
            }
        };
        let mut i = before;
        args.retain(|_| {
            i += 1;
            given[i - 1].as_ref().is_none_or(|what| what.sees || t.kept[i - 1])
        });
        *name = copy.as_str().into();
    }
}
