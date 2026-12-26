//! A struct read from a list only for some of its fields: those alone read, the struct never
//! copied (`-O1` and up, `-Os`).
//!
//! `for o in orders { total += o.price * o.quantity; }` says each order is copied into `o`, all of
//! it, and two of the copy's fields are read. Where `o` is only ever used a field at a time, the
//! fields can be read from where they are: at the place of the use, where nothing before it can
//! have changed the list (a call, a store), and otherwise right where the copy was, each into a
//! variable of its own.

use crate::fast::{HashMap, HashSet};
use crate::shared::VAR_NAME_EXTENSION;

use super::layout::{bytes, each_assign, each_local, element, item};
use super::operators::each_expr;
use super::optimize::{children, children_mut};
use super::structs::{Defs, StructDef, CONSTRUCTOR, DESTRUCTOR};
use super::{Expr, IRNode, Local, Part, PrintArg, Token, Type};

/// What a struct variable is read from.
struct From<'a> {
    strukt: &'a StructDef,
    list: String,
    index: String,
}

/// How a field of one is used after it's read.
#[derive(Default)]
struct Use {
    times: usize,
    /// where the list may have changed since
    late: bool,
    /// in a branch or a loop
    inside: bool,
    /// in what a branch that does nothing else adds to a sum: read before it, the sum needs no jump
    /// (see `walks::sums_without_jumps`)
    added: bool,
}

/// Read only the fields that are used, in each of the program's functions.
pub fn read(nodes: &mut [IRNode], defs: &Defs) {
    if defs.structs.is_empty() {
        return;
    }
    let globals: HashSet<String> = nodes.iter().filter_map(|n| match n { IRNode::VarDecl(all) => Some(all.iter().map(|l| l.name.clone())), _ => None }).flatten().collect();
    let mut global_lists = HashMap::default();
    for n in nodes.iter() {
        if let IRNode::VarDecl(all) = n {
            all.iter().for_each(|l| if let Some(s) = readable(&l.ty, defs) { global_lists.insert(l.name.clone(), s); });
        }
    }
    for n in nodes {
        let IRNode::Function { name, params, body, .. } = n else { continue };
        // (the lists in sight, by their variables)
        let mut lists: HashMap<String, &StructDef> = HashMap::default();
        for (param, ty) in params.iter() {
            if let Some(s) = readable(ty, defs) {
                lists.insert(format!("{name}_{param}{VAR_NAME_EXTENSION}"), s);
            }
        }
        each_local(body, &mut |l| if let Some(s) = readable(&l.ty, defs) { lists.insert(l.name.clone(), s); });
        if lists.is_empty() && global_lists.is_empty() {
            continue;
        }
        lists.extend(global_lists.iter().map(|(l, s)| (l.clone(), *s)));
        let mut sets: HashMap<&str, usize> = HashMap::default();
        let mut copies: Vec<(&str, &str)> = Vec::new();
        each_assign(body, &mut |to, value| {
            *sets.entry(to).or_default() += 1;
            if let Expr::Variable(from) = value {
                copies.push((to, from));
            }
        });
        loop {
            let before = lists.len();
            for (to, from) in &copies {
                // (set to more than one: what it holds isn't followed)
                if sets[to] == 1 && let Some(s) = lists.get(*from).copied() {
                    lists.entry(to.to_string()).or_insert(s);
                }
            }
            if lists.len() == before {
                break;
            }
        }
        let mut found: HashMap<String, From> = HashMap::default();
        each_assign(body, &mut |to, value| {
            if sets[to] == 1
                && !globals.contains(to)
                && let Some((list, Expr::Variable(index))) = item(value)
                && let Some(strukt) = lists.get(list)
            {
                found.insert(to.to_string(), From { strukt, list: list.to_string(), index: index.clone() });
            }
        });
        if found.is_empty() {
            continue;
        }
        // (every use of each in the function: they must all be ones that are understood)
        let mut uses: HashMap<String, usize> = HashMap::default();
        each_expr(body, &mut |e| if let Expr::Variable(v) = e && found.contains_key(v) { *uses.entry(v.clone()).or_default() += 1; });
        named(body, &mut |v| if found.contains_key(v) { *uses.entry(v.to_string()).or_default() += 1; });
        let mut change = Change { found, uses, globals: &globals, done: HashSet::default() };
        change.block(body);
        if !change.done.is_empty() {
            undeclare(body, &change.done);
        }
    }
}

/// The struct `ty` is a list of, if reading one does nothing but copy it.
fn readable<'a>(ty: &Type, defs: &'a Defs) -> Option<&'a StructDef> {
    let name = element(ty)?;
    let s = defs.structs.iter().find(|s| s.name == name)?;
    (s.newtype.is_none()
        && s.fields.iter().all(|f| bytes(&f.ty).is_some() || f.ty == Type::String)
        && !defs.bases.contains_key(name)
        && [CONSTRUCTOR, DESTRUCTOR, "deref"].iter().all(|m| !defs.methods.contains_key(&(name.to_string(), m.to_string()))))
    .then_some(s)
}

/// Calls `f` with each variable printed by its name.
fn named(nodes: &[IRNode], f: &mut impl FnMut(&str)) {
    for n in nodes {
        match n {
            IRNode::Print { args, .. } => args.iter().for_each(|a| if let PrintArg::Variable(v) = a { f(v) }),
            IRNode::Loop { body, step, .. } => {
                named(body, f);
                named(step, f);
            }
            IRNode::If { then_branch, else_branch, .. } => {
                named(then_branch, f);
                if let Some(nodes) = else_branch {
                    named(nodes, f);
                }
            }
            _ => {}
        }
    }
}

/// Takes the declarations of `gone` away.
fn undeclare(nodes: &mut Vec<IRNode>, gone: &HashSet<String>) {
    for n in nodes.iter_mut() {
        match n {
            IRNode::VarDecl(all) => all.retain(|l| !gone.contains(&l.name)),
            IRNode::Loop { body, step, .. } => {
                undeclare(body, gone);
                undeclare(step, gone);
            }
            IRNode::If { then_branch, else_branch, .. } => {
                undeclare(then_branch, gone);
                if let Some(nodes) = else_branch {
                    undeclare(nodes, gone);
                }
            }
            _ => {}
        }
    }
    nodes.retain(|n| !matches!(n, IRNode::VarDecl(all) if all.is_empty()));
}

struct Change<'a> {
    found: HashMap<String, From<'a>>,
    uses: HashMap<String, usize>,
    globals: &'a HashSet<String>,
    done: HashSet<String>,
}

impl Change<'_> {
    fn block(&mut self, nodes: &mut Vec<IRNode>) {
        let mut at = 0;
        while at < nodes.len() {
            if let IRNode::Assign { name, value } = &nodes[at]
                && let Some(from) = self.found.get(name)
                && let Some(fields) = self.fields(name, from, &nodes[at + 1..])
            {
                let (name, whole) = (name.clone(), value.clone());
                let mut given = HashMap::default();
                let mut made = Vec::new();
                for f in &from.strukt.fields {
                    let Some(used) = fields.get(&f.name) else { continue };
                    let read = Expr::Field { base: Part::new(whole.clone()), field: f.name.clone() };
                    // (read where it's used: only if it's needed, and into nothing)
                    if !used.added && !used.late && (used.times == 1 || used.inside) {
                        given.insert(f.name.clone(), read);
                        continue;
                    }
                    let own = format!("{}.{}{VAR_NAME_EXTENSION}", name.strip_suffix(VAR_NAME_EXTENSION).unwrap_or(&name), f.name);
                    made.push(IRNode::VarDecl(vec![Local { name: own.clone(), ty: f.ty.clone(), init: None, data: None }]));
                    made.push(IRNode::Assign { name: own.clone(), value: read });
                    given.insert(f.name.clone(), Expr::Variable(own));
                }
                nodes[at + 1..].iter_mut().for_each(|n| put_node(n, &name, &given));
                nodes.splice(at..=at, made);
                self.done.insert(name);
                continue;
            }
            match &mut nodes[at] {
                IRNode::Loop { body, step, .. } => {
                    self.block(body);
                    self.block(step);
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    self.block(then_branch);
                    if let Some(nodes) = else_branch {
                        self.block(nodes);
                    }
                }
                _ => {}
            }
            at += 1;
        }
    }

    /// The fields of `name` (just read `from` a list) that `after` uses, if it's used no other way,
    /// nor anywhere else.
    fn fields(&self, name: &str, from: &From, after: &[IRNode]) -> Option<HashMap<String, Use>> {
        let mut look = Look { name, from, globals: self.globals, fields: HashMap::default(), late: false, inside: 0, added: false };
        look.block(after)?;
        let seen: usize = look.fields.values().map(|u| u.times).sum();
        (seen > 0 && self.uses.get(name) == Some(&seen)).then_some(look.fields)
    }
}

/// A walk through what follows the read, in the order it runs.
struct Look<'a> {
    name: &'a str,
    from: &'a From<'a>,
    globals: &'a HashSet<String>,
    fields: HashMap<String, Use>,
    late: bool,
    inside: usize,
    /// (see `Use`)
    added: bool,
}

impl Look<'_> {
    fn block(&mut self, nodes: &[IRNode]) -> Option<()> {
        nodes.iter().try_for_each(|n| self.node(n))
    }

    fn node(&mut self, n: &IRNode) -> Option<()> {
        match n {
            IRNode::Loop { cond, body, step } => {
                // (what's changed in one round is seen in the next)
                self.late |= changes(std::slice::from_ref(n), self.from, self.globals);
                self.inside += 1;
                if let Some(cond) = cond {
                    self.expr(cond)?;
                }
                self.block(body)?;
                self.block(step)?;
                self.inside -= 1;
            }
            IRNode::If { cond, then_branch, else_branch } => {
                self.late |= calls(cond);
                self.expr(cond)?;
                self.inside += 1;
                let before = self.late;
                self.added = else_branch.is_none() && self.within(cond) && adds(then_branch);
                self.block(then_branch)?;
                self.added = false;
                let then = std::mem::replace(&mut self.late, before);
                if let Some(nodes) = else_branch {
                    self.block(nodes)?;
                }
                self.late |= then;
                self.inside -= 1;
            }
            IRNode::Store { dst, value } => {
                self.late |= calls(dst) || calls(value);
                // (a field of the copy written: the list's own stays as it was)
                let mut root = dst;
                while let Expr::Field { base, .. } | Expr::At { expr: base, .. } = root {
                    root = base;
                }
                if matches!(root, Expr::Variable(v) if v == self.name) {
                    return None;
                }
                self.expr(dst)?;
                self.expr(value)?;
                self.late = true;
            }
            IRNode::Function { .. } => return None,
            n => {
                let after = changes(std::slice::from_ref(n), self.from, self.globals);
                // (what's called may change it before the rest is read)
                self.late |= after && !matches!(n, IRNode::Assign { value, .. } if !calls(value));
                match n {
                    IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => self.expr(value)?,
                    IRNode::Call { args, .. } => args.iter().try_for_each(|a| self.expr(a))?,
                    IRNode::Print { args, .. } => {
                        for a in args {
                            if let PrintArg::Expr(e) = a {
                                self.expr(e)?;
                            }
                        }
                    }
                    _ => {}
                }
                self.late |= after;
            }
        }
        Some(())
    }

    fn expr(&mut self, e: &Expr) -> Option<()> {
        match e {
            Expr::Variable(v) if v == self.name => None,
            Expr::Field { base, field } if matches!(&**base, Expr::Variable(v) if v == self.name) => {
                // (a string is held by what it's read into: left to the copy)
                let f = self.from.strukt.fields.iter().find(|f| f.name == *field)?;
                bytes(&f.ty)?;
                let used = self.fields.entry(field.clone()).or_default();
                used.times += 1;
                used.late |= self.late;
                used.inside |= self.inside > 0;
                used.added |= self.added;
                Some(())
            }
            // (the copy's own address, and what may be changed through it)
            Expr::Unary { op: Token::Ampersand, expr } if self.within(expr) => None,
            Expr::Method { receiver, .. } if self.within(receiver) => None,
            _ => children(e).into_iter().try_for_each(|c| self.expr(c)),
        }
    }

    fn within(&self, e: &Expr) -> bool {
        matches!(e, Expr::Variable(v) if v == self.name) || children(e).into_iter().any(|c| self.within(c))
    }
}

/// Whether `nodes` only add a few numbers' sum or product to a variable.
fn adds(nodes: &[IRNode]) -> bool {
    fn few(e: &Expr, left: &mut usize) -> bool {
        *left = left.saturating_sub(1);
        *left > 0
            && match e {
                Expr::Literal(_) | Expr::Variable(_) => true,
                Expr::Field { base, .. } => matches!(**base, Expr::Variable(_)),
                Expr::Binary { left: l, op: Token::Plus | Token::Minus | Token::Star, right } => few(l, left) && few(right, left),
                _ => false,
            }
    }
    let mut nodes = nodes.iter().filter(|n| !matches!(n, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_))));
    let (Some(IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus | Token::Minus, right } }), None) = (nodes.next(), nodes.next()) else { return false };
    matches!(&**left, Expr::Variable(v) if v == name) && few(right, &mut 6)
}

/// Whether `e` runs code that isn't in sight.
fn calls(e: &Expr) -> bool {
    match e {
        Expr::Call { name, args } if name == "len" => args.iter().any(calls),
        Expr::Call { .. } | Expr::Method { .. } | Expr::StructLit { .. } | Expr::ArrayLit { .. } | Expr::Variant { .. } => true,
        _ => children(e).into_iter().any(calls),
    }
}

/// Whether `nodes` may change the list `from`, or what its variables hold.
fn changes(nodes: &[IRNode], from: &From, globals: &HashSet<String>) -> bool {
    nodes.iter().any(|n| match n {
        IRNode::Assign { name, value } => *name == from.list || *name == from.index || globals.contains(name) || calls(value),
        IRNode::Eval(e) | IRNode::Return(Some(e)) => calls(e),
        IRNode::Print { args, .. } => args.iter().any(|a| match a {
            // (a struct's own way to be printed is the program's)
            PrintArg::Expr(Expr::Field { base, .. }) => !matches!(**base, Expr::Variable(_)),
            PrintArg::Expr(Expr::Literal(_)) | PrintArg::Literal(_) => false,
            _ => true,
        }),
        IRNode::If { cond, then_branch, else_branch } => calls(cond) || changes(then_branch, from, globals) || else_branch.as_ref().is_some_and(|nodes| changes(nodes, from, globals)),
        IRNode::Loop { cond, body, step } => cond.as_ref().is_some_and(calls) || changes(body, from, globals) || changes(step, from, globals),
        IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::VarDecl(_) => false,
        IRNode::Store { .. } | IRNode::Call { .. } | IRNode::Function { .. } => true,
    })
}

/// Puts what's `given` for each field of `name` where it's used.
fn put(e: &mut Expr, name: &str, given: &HashMap<String, Expr>) {
    if let Expr::Field { base, field } = e
        && matches!(&**base, Expr::Variable(v) if v == name)
    {
        *e = given[field].clone();
        return;
    }
    children_mut(e).into_iter().for_each(|c| put(c, name, given));
}

fn put_node(n: &mut IRNode, name: &str, given: &HashMap<String, Expr>) {
    let each = |nodes: &mut Vec<IRNode>| nodes.iter_mut().for_each(|n| put_node(n, name, given));
    match n {
        IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => put(value, name, given),
        IRNode::Store { dst, value } => {
            put(dst, name, given);
            put(value, name, given);
        }
        IRNode::Call { args, .. } => args.iter_mut().for_each(|a| put(a, name, given)),
        IRNode::Print { args, .. } => args.iter_mut().for_each(|a| if let PrintArg::Expr(e) = a { put(e, name, given) }),
        IRNode::If { cond, then_branch, else_branch } => {
            put(cond, name, given);
            each(then_branch);
            if let Some(nodes) = else_branch {
                each(nodes);
            }
        }
        IRNode::Loop { cond, body, step } => {
            if let Some(cond) = cond {
                put(cond, name, given);
            }
            each(body);
            each(step);
        }
        IRNode::Function { .. } | IRNode::VarDecl(_) | IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) => {}
    }
}
