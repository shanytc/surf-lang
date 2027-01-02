//! A list of texts that a function only adds to and goes through is kept as its texts one after the other
//! (`-O2`, `-O3`, `-Os`): `__sf_Texts` in `texts.sf`.
//!
//! ```text
//! let names: list[str] = [];
//! for line in lines { names.append(line.trim()); }
//! for name in names { total += len(name); }
//! ```
//!
//! As a list, each text has a block of its own, with how many hold it, its size and a 0 after it, and the list its
//! address: 32 bytes for one of 9 letters. C's are no smaller. One after the other they take 10, and going through
//! them reads what's next in memory. Here it's done where every use of the list is in sight, and is one of these: it's
//! made empty, a text is put at its end, one is read by its number, in order in a loop or outside any, it's gone
//! through, or its length is asked for. What's read is a text of its own: nothing can tell it from the one put in.

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};

use super::layout::{element, in_order, counters, item, written, each_local, APPEND};
use super::operators::each_expr;
use super::optimize::{children, children_mut};
use super::structs::Defs;
use super::{Expr, IRNode, Literal, Part, PrintArg, Token, Type};

/// What the list is then, and the functions of it that are used.
pub const TEXTS: &str = "__sf_Texts";
const NEW: &str = "__sf_m10__sf_Texts_new";
/// Where the next text is written, and that it's been, up to an address: one of `MOST` bytes at most, all ASCII.
pub const START: &str = "__sf_m10__sf_Texts_start";
pub const PUT: &str = "__sf_m10__sf_Texts_put";
pub const MOST: usize = 59;
/// Puts what's been built by the pieces' functions in it.
pub const ADD_BUILT: &str = "__sf_m10__sf_Texts_add_built";

/// One list in one function.
struct List {
    name: Name,
    /// the variables that stand for it in the loops that go through it
    also: HashSet<Name>,
    /// whether it's declared with no value
    bare: bool,
    /// how many loops deep it's made, texts are put in it at most, and are read
    made: usize,
    added: usize,
    read: usize,
}

/// The lists of the program's functions `nodes` that can be, made texts in a row.
pub fn together(nodes: &mut [IRNode], defs: &mut Defs) {
    // (a program with no such list where it's written has no `texts.sf`)
    if defs.strukt(TEXTS).is_none() {
        return;
    }
    let mut any = false;
    let mut once: Option<HashSet<Name>> = None;
    for at in 0..nodes.len() {
        if !written(&nodes[at]) {
            continue;
        }
        let IRNode::Function { name, body, .. } = &nodes[at] else { continue };
        let mut names: Vec<Name> = Vec::new();
        each_local(body, &mut |l| if element(&l.ty) == Some("string") && l.init.is_none() && l.data.is_none() { names.push(l.name.clone()) });
        names.sort();
        names.dedup();
        if names.is_empty() || !once.get_or_insert_with(|| run_once(nodes)).contains(name) {
            continue;
        }
        for list in names {
            let IRNode::Function { body, .. } = &nodes[at] else { continue };
            let Some(list) = uses(&list, body) else { continue };
            // (a lambda has the variables of the function around it by their names)
            if nodes.iter().enumerate().any(|(i, n)| i != at && matches!(n, IRNode::Function { body, .. } if mentions(body, &list))) {
                continue;
            }
            any = true;
            let IRNode::Function { body, .. } = &mut nodes[at] else { continue };
            let mut given = HashSet::default();
            Row { list: &list, given: &mut given }.block(body);
            // (what's read from it is the variable's own)
            defs.borrowed.retain(|v| !given.contains(v));
        }
    }
    crate::incremental::settle_whole("texts in a row", any);
}

/// The functions of the program that run once at most: `main`, and those only called outside loops by one that does, in
/// one place.
fn run_once(nodes: &[IRNode]) -> HashSet<Name> {
    let mut calls: HashMap<&str, Vec<(&str, bool)>> = HashMap::default();
    for n in nodes {
        if let IRNode::Function { name, body, .. } = n {
            calls_of(body, false, &mut |called, in_loop| calls.entry(called).or_default().push((name, in_loop)));
        }
    }
    let mut once: HashSet<Name> = HashSet::from_iter([Name::from("main")]);
    loop {
        let more: Vec<&str> = calls.iter().filter(|(f, by)| !once.contains(**f) && matches!(&by[..], [(caller, false)] if once.contains(*caller))).map(|(f, _)| *f).collect();
        if more.is_empty() {
            return once;
        }
        once.extend(more.into_iter().map(str::to_string).map(Name::from));
    }
}

/// Each function called in `nodes`, or named, and whether that's in a loop.
fn calls_of<'n>(nodes: &'n [IRNode], in_loop: bool, f: &mut impl FnMut(&'n str, bool)) {
    fn expr<'n>(e: &'n Expr, in_loop: bool, f: &mut impl FnMut(&'n str, bool)) {
        match e {
            Expr::Call { name, .. } => f(name, in_loop),
            // (a function as a value: called who knows how often)
            Expr::Variable(name) => f(name, true),
            _ => {}
        }
        children(e).into_iter().for_each(|c| expr(c, in_loop, f));
    }
    for n in nodes {
        match n {
            IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => expr(value, in_loop, f),
            IRNode::Store { dst, value } => {
                expr(dst, in_loop, f);
                expr(value, in_loop, f);
            }
            IRNode::Call { name, args } => {
                f(name, in_loop);
                args.iter().for_each(|a| expr(a, in_loop, f));
            }
            IRNode::Print { args, .. } => args.iter().for_each(|a| if let PrintArg::Expr(e) = a { expr(e, in_loop, f) }),
            IRNode::If { cond, then_branch, else_branch } => {
                expr(cond, in_loop, f);
                calls_of(then_branch, in_loop, f);
                calls_of(else_branch.as_deref().unwrap_or_default(), in_loop, f);
            }
            IRNode::Loop { cond, body, step } => {
                cond.iter().for_each(|c| expr(c, true, f));
                calls_of(body, true, f);
                calls_of(step, true, f);
            }
            // (a function in a function)
            IRNode::Function { body, .. } => calls_of(body, true, f),
            _ => {}
        }
    }
}

/// Whether `e` is a text made there, which nothing else holds (one that something does takes 8 bytes more in a list, and a
/// copy of it here).
fn made_here(e: &Expr) -> bool {
    match e {
        Expr::At { expr, .. } => made_here(expr),
        Expr::Call { name, .. } => name == super::strings::FORMAT,
        Expr::Cast { ty: Type::String, .. } | Expr::Binary { op: Token::Plus, .. } => true,
        _ => false,
    }
}

/// The list a value is read from and its number there, if `e` reads one: `*(list + index)`, or as C++'s `for (auto& s :
/// list)` does.
fn read(e: &Expr) -> Option<(&str, &Expr)> {
    match e {
        Expr::Call { name, args } if name == super::parser::CPP_EACH => match &args[..] {
            [Expr::Variable(list), index] => Some((list, index)),
            _ => None,
        },
        _ => item(e),
    }
}

fn mentions(body: &[IRNode], list: &List) -> bool {
    let mut found = false;
    each_expr(body, &mut |e| found |= matches!(e, Expr::Variable(v) if list.ours(v)));
    found
}

/// List `name` of function body `body`, if each of its uses is one that can be, and it's worth it.
fn uses(name: &str, body: &[IRNode]) -> Option<List> {
    let mut list = List { name: name.into(), also: HashSet::default(), bare: false, made: usize::MAX, added: 0, read: 0 };
    // (the copies of it that the loops through it have)
    let mut given: HashMap<Name, usize> = HashMap::default();
    super::layout::each_assign(body, &mut |to, value| {
        *given.entry(to.into()).or_default() += 1;
        if matches!(value, Expr::Variable(v) if v == name) {
            list.also.insert(to.into());
        }
    });
    // (`std::vector<std::string> v;`: empty from where it's declared)
    list.bare = !given.contains_key(name);
    if !list.bare && given.get(name) != Some(&1) || list.also.iter().any(|v| given.get(v) != Some(&1) || !v.contains("_.items")) {
        return None;
    }
    list.block(body, &mut Vec::new())?;
    // (one filled in a loop, made once: a few texts are put in a list of their own sooner than in a block; and not one whose texts are read again and again, each time made anew)
    (list.made == 0 && list.added > 0 && list.read <= list.added).then_some(list)
}

impl List {
    fn ours(&self, v: &str) -> bool {
        v == self.name || self.also.contains(v)
    }

    fn block(&mut self, nodes: &[IRNode], loops: &mut Vec<HashSet<Name>>) -> Option<()> {
        for n in nodes {
            match n {
                IRNode::VarDecl(locals) => {
                    if locals.iter().any(|l| self.ours(&l.name) && (l.init.is_some() || l.data.is_some())) {
                        return None;
                    }
                    if self.bare && locals.iter().any(|l| l.name == self.name) {
                        self.made = loops.len();
                    }
                }
                IRNode::Assign { name, value } if *name == self.name => match value {
                    Expr::ArrayLit { elems, len: 0, elem: None, .. } if elems.is_empty() => self.made = loops.len(),
                    _ => return None,
                },
                IRNode::Assign { name, value: Expr::Variable(v) } if self.also.contains(name) && *v == self.name => {}
                IRNode::Eval(Expr::Method { receiver, method, args }) if matches!(&**receiver, Expr::Variable(v) if *v == self.name) => {
                    let ([value], true) = (&args[..], APPEND.contains(&method.as_str()) && args.iter().all(made_here)) else { return None };
                    self.expr(value, loops)?;
                    self.added = self.added.max(loops.len());
                }
                IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => self.expr(value, loops)?,
                IRNode::Store { dst, value } => {
                    if read(dst).is_some_and(|(v, _)| self.ours(v)) {
                        return None;
                    }
                    self.expr(dst, loops)?;
                    self.expr(value, loops)?;
                }
                IRNode::Call { args, .. } => args.iter().try_for_each(|a| self.expr(a, loops))?,
                IRNode::Print { args, .. } => {
                    for a in args {
                        match a {
                            PrintArg::Expr(e) => self.expr(e, loops)?,
                            PrintArg::Variable(v) if self.ours(v) => return None,
                            _ => {}
                        }
                    }
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    self.expr(cond, loops)?;
                    self.block(then_branch, loops)?;
                    self.block(else_branch.as_deref().unwrap_or_default(), loops)?;
                }
                IRNode::Loop { cond, body, step } => {
                    loops.push(counters(step));
                    if let Some(cond) = cond {
                        self.expr(cond, loops)?;
                    }
                    self.block(body, loops)?;
                    self.block(step, loops)?;
                    loops.pop();
                }
                IRNode::Function { body, .. } => {
                    if mentions(body, self) {
                        return None;
                    }
                }
                IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) => {}
            }
        }
        Some(())
    }

    fn expr(&mut self, e: &Expr, loops: &[HashSet<Name>]) -> Option<()> {
        match e {
            Expr::Variable(v) if self.ours(v) => None,
            Expr::Call { name, args } if name == "len" && matches!(&args[..], [Expr::Variable(v)] if self.ours(v)) => Some(()),
            Expr::Unary { op: Token::Ampersand, expr } => {
                (!mentions(&[IRNode::Eval((**expr).clone())], self)).then_some(())
            }
            e => {
                if let Some((v, index)) = read(e)
                    && self.ours(v)
                {
                    if !loops.is_empty() && !in_order(index, loops) {
                        return None;
                    }
                    self.read = self.read.max(loops.len());
                    let index = if let Expr::Bounds { index, .. } = index { index } else { index };
                    return self.expr(index, loops);
                }
                children(e).into_iter().try_for_each(|c| self.expr(c, loops))
            }
        }
    }
}

/// The function's statements with the list its texts in a row.
struct Row<'a> {
    list: &'a List,
    /// the variables given a text read from it
    given: &'a mut HashSet<Name>,
}

impl Row<'_> {
    fn block(&mut self, nodes: &mut Vec<IRNode>) {
        let list = self.list;
        nodes.retain(|n| !matches!(n, IRNode::Assign { name, .. } if list.also.contains(name)));
        if list.bare
            && let Some(at) = nodes.iter().position(|n| matches!(n, IRNode::VarDecl(locals) if locals.iter().any(|l| l.name == list.name)))
        {
            let new = Expr::ArrayLit { elems: Vec::new().into(), len: 0, repeat: false, elem: None, at: 0 };
            nodes.insert(at + 1, IRNode::Assign { name: list.name.clone(), value: new });
        }
        for n in nodes {
            match n {
                IRNode::VarDecl(locals) => {
                    locals.retain(|l| !list.also.contains(&l.name));
                    for l in locals.iter_mut().filter(|l| l.name == list.name) {
                        l.ty = Type::Struct(TEXTS.into());
                    }
                }
                IRNode::Assign { name, value } if *name == list.name => *value = Expr::Call { name: NEW.into(), args: Vec::new() },
                IRNode::Assign { name, value } => {
                    if read(value).is_some_and(|(v, _)| list.ours(v)) {
                        self.given.insert(name.clone());
                    }
                    self.expr(value);
                }
                IRNode::Eval(Expr::Method { receiver, method, args }) if matches!(&**receiver, Expr::Variable(v) if *v == list.name) => {
                    *method = ("add").into();
                    args.iter_mut().for_each(|a| self.expr(a));
                }
                IRNode::Eval(value) | IRNode::Return(Some(value)) => self.expr(value),
                IRNode::Store { dst, value } => {
                    self.expr(dst);
                    self.expr(value);
                }
                IRNode::Call { args, .. } => args.iter_mut().for_each(|a| self.expr(a)),
                IRNode::Print { args, .. } => args.iter_mut().for_each(|a| if let PrintArg::Expr(e) = a { self.expr(e) }),
                IRNode::If { cond, then_branch, else_branch } => {
                    self.expr(cond);
                    self.block(then_branch);
                    if let Some(other) = else_branch {
                        self.block(other);
                    }
                }
                IRNode::Loop { cond, body, step } => {
                    if let Some(cond) = cond {
                        self.expr(cond);
                    }
                    self.block(body);
                    self.block(step);
                }
                _ => {}
            }
        }
    }

    fn expr(&mut self, e: &mut Expr) {
        let list = || Expr::Variable(self.list.name.clone());
        if let Expr::Call { name, args } = e
            && name == "len"
            && matches!(&args[..], [Expr::Variable(v)] if self.list.ours(v))
        {
            *e = Expr::Field { base: Part::new(list()), field: ("count").into() };
            return;
        }
        if let Some((v, index)) = read(e)
            && self.list.ours(v)
        {
            let (method, args) = match index {
                Expr::Bounds { index, at } => ("at_index", vec![(**index).clone(), Expr::Literal(Literal::String(at.clone()))]),
                index => ("get", vec![index.clone()]),
            };
            *e = Expr::Method { receiver: Part::new(list()), method: method.into(), args: args.into() };
            if let Expr::Method { args, .. } = e {
                self.expr(&mut args[0]);
            }
            return;
        }
        children_mut(e).into_iter().for_each(|c| self.expr(c));
    }
}
