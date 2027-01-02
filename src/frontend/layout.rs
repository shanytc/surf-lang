//! A list of structs kept as two lists where its loops read only a few of the fields (`-O2`,
//! `-O3`): those fields in the one, the others in the other.
//!
//! `for i in 0..n { total += orders[i].price; }` has the processor read every byte of every order
//! to get at eight of them. With the prices (and what else such loops read) next to each other it
//! reads only those. C can't do it: a struct's bytes are where the program says, and a pointer to
//! one may be anywhere. Here it's done where every use of the program's lists of that struct (globals,
//! variables, what functions are passed), or at least of one function's own, is in sight, and is of
//! one field (`orders[i].price`, read or written), of a whole struct put in or gone through
//! (`orders.append(Order { ... })`, `for o in orders`, `o` used a field at a time), or of the
//! list's length: nothing then can tell where a field is.
//!
//! The list of each part is a `List` like any other: its functions are the ones of the list of
//! whole structs, copied for the part's type.

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};
use crate::shared::VAR_NAME_EXTENSION;

use super::operators::each_expr;
use super::optimize::{children, children_mut};
use super::preprocess::{library_code, library_struct};
use super::structs::{Defs, StructDef, CONSTRUCTOR};
use super::{Expr, Heap, IRNode, Literal, Local, Part, PrintArg, Token, Type};

type Functions = HashMap<Name, (Vec<(Name, Type)>, Type)>;

/// The smallest struct (in bytes) worth taking apart.
const LEAST: i64 = 24;

/// The methods that put a struct at a list's end, and those that do the same to both parts.
pub(super) const APPEND: [&str; 4] = ["append", "push", "push_back", "add"];
const BOTH: [&str; 2] = ["clear", "reserve"];

/// What's known of one struct's lists in one function.
struct Lists<'a> {
    strukt: &'a StructDef,
    /// the variables that hold a list of it
    lists: HashSet<Name>,
    /// the variables that only ever hold a struct read from one
    records: HashSet<Name>,
    /// the functions passed one, and which of their arguments are
    takes: HashMap<Name, Vec<usize>>,
}

/// Where a list is read: the field, how many loops are around it, and whether it's gone through in
/// order there.
struct Read {
    field: Name,
    depth: usize,
    in_order: bool,
}

/// Split the lists of the program's functions `nodes` it's worth it for.
pub fn split(nodes: &mut Vec<IRNode>, functions: &mut Functions, defs: &mut Defs) {
    super::texts::together(nodes, defs);
    let mut made: HashMap<Name, Name> = HashMap::default();
    // the whole program's, where every use of them allows it
    let own: Vec<usize> = (0..nodes.len()).filter(|i| written(&nodes[*i])).collect();
    let mut structs = Vec::new();
    let (all, known) = (&*nodes, &*defs);
    let found = crate::fast::parts(&own, |part| {
        let found = part.iter().flat_map(|i| match &all[*i] {
            IRNode::Function { params, body, .. } => {
                let mut found = listed(body, known);
                found.extend(params.iter().filter_map(|(_, ty)| plain_element(ty, known)));
                found
            }
            other => listed(std::slice::from_ref(other), known),
        });
        found.collect::<Vec<Name>>()
    });
    found.into_iter().flatten().for_each(|f| if !structs.contains(&f) { structs.push(f) });
    if structs.is_empty() {
        crate::incremental::settle_whole("lists in two parts", false);
        return;
    }
    let depths = depths(nodes, &own);
    for strukt in structs {
        let Some(def) = defs.structs.iter().find(|s| s.name == strukt).cloned() else { continue };
        if !everywhere(&def, nodes, &own, &depths, &mut made, functions, defs) {
            for at in &own {
                in_one(&def, *at, nodes, &mut made, functions, defs);
            }
        }
    }
    crate::incremental::settle_whole("lists in two parts", !made.is_empty());
}

/// Whether `node` is the program's own: not Surf's runtime's, nor its libraries'.
pub(super) fn written(node: &IRNode) -> bool {
    match node {
        IRNode::Function { name, .. } => match super::structs::method_parts(name) {
            // (`List<Order>`'s are the library's `List`'s)
            Some((owner, _)) => !library_struct(owner.split('<').next().unwrap_or(owner)) && !library_code(name),
            None => name == super::parser::GLOBALS_FUNCTION || !library_code(name) && !name.starts_with("__sf_"),
        },
        _ => true,
    }
}

/// How many loops are around each function at most, those around its calls and its callers' (up
/// to `DEEP`: one that calls itself).
fn depths(nodes: &[IRNode], own: &[usize]) -> HashMap<Name, usize> {
    const DEEP: usize = 6;
    fn calls(nodes: &[IRNode], depth: usize, found: &mut Vec<(Name, usize)>) {
        for n in nodes {
            match n {
                IRNode::Loop { cond, body, step } => {
                    if let Some(cond) = cond {
                        calls(&[IRNode::Eval(cond.clone())], depth + 1, found);
                    }
                    calls(body, depth + 1, found);
                    calls(step, depth + 1, found);
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    calls(&[IRNode::Eval(cond.clone())], depth, found);
                    calls(then_branch, depth, found);
                    if let Some(nodes) = else_branch {
                        calls(nodes, depth, found);
                    }
                }
                n => {
                    if let IRNode::Call { name, .. } = n {
                        found.push((name.clone(), depth));
                    }
                    each_expr(std::slice::from_ref(n), &mut |e| {
                        if let Expr::Call { name, .. } = e {
                            found.push((name.clone(), depth));
                        }
                    });
                }
            }
        }
    }
    let mut sites = Vec::new();
    for i in own {
        if let IRNode::Function { name, body, .. } = &nodes[*i] {
            let mut found = Vec::new();
            calls(body, 0, &mut found);
            sites.extend(found.into_iter().map(|(called, depth)| (name.clone(), called, depth)));
        }
    }
    let mut depths: HashMap<Name, usize> = HashMap::default();
    loop {
        let mut changed = false;
        for (caller, called, depth) in &sites {
            let at = (depths.get(caller).copied().unwrap_or(0) + depth).min(DEEP);
            if at > depths.get(called).copied().unwrap_or(0) {
                depths.insert(called.clone(), at);
                changed = true;
            }
        }
        if !changed {
            return depths;
        }
    }
}

/// Whether `ty` has a list of `list`'s name (`List<Order>`) somewhere in it.
fn names(ty: &Type, list: &str) -> bool {
    match ty {
        Type::Struct(s) | Type::Trait(s) => s.contains(list),
        Type::Pointer(t) | Type::Cell(t) | Type::Array(t, _) | Type::Vector(t, _) => names(t, list),
        Type::Function(params, returns) => params.iter().any(|t| names(t, list)) || names(returns, list),
        _ => false,
    }
}

/// Split every list of `def`s in the program, if each use of each allows it: whether it was done.
fn everywhere(def: &StructDef, nodes: &mut Vec<IRNode>, own: &[usize], depths: &HashMap<Name, usize>, made: &mut HashMap<Name, Name>, functions: &mut Functions, defs: &mut Defs) -> bool {
    let list = format!("List<{}>", def.name);
    let ours = |ty: &Type| element(ty) == Some(&def.name);
    // (a list kept in another struct, or in a list)
    if defs.structs.iter().any(|s| s.name != list && s.fields.iter().any(|f| names(&f.ty, &list))) || defs.enums.iter().any(|e| e.variants.iter().any(|v| v.fields.iter().any(|f| names(&f.ty, &list)))) {
        return false;
    }
    let mut lists = Lists { strukt: def, lists: HashSet::default(), records: HashSet::default(), takes: HashMap::default() };
    let mut fine = true;
    for i in own {
        let mut locals = |l: &Local| {
            if ours(&l.ty) {
                lists.lists.insert(l.name.clone());
            } else {
                fine &= !names(&l.ty, &list);
            }
        };
        match &nodes[*i] {
            IRNode::Function { name, params, return_type, body } => {
                each_local(body, &mut locals);
                fine &= !names(return_type, &list);
                for (at, (param, ty)) in params.iter().enumerate() {
                    if !names(ty, &list) {
                        continue;
                    }
                    // (a method's: called by its struct's name, or a trait's)
                    fine &= ours(ty) && super::structs::method_parts(name).is_none() && functions.get(name).is_some_and(|(p, _)| p.len() == params.len());
                    lists.lists.insert(format!("{name}_{param}{VAR_NAME_EXTENSION}").into());
                    lists.takes.entry(name.clone()).or_default().push(at);
                }
            }
            IRNode::VarDecl(all) => all.iter().for_each(locals),
            _ => return false,
        }
    }
    if !fine {
        return false;
    }
    let bodies: Vec<(&[IRNode], usize)> = own
        .iter()
        .map(|i| match &nodes[*i] {
            IRNode::Function { name, body, .. } => (&body[..], depths.get(name).copied().unwrap_or(0)),
            other => (std::slice::from_ref(other), 0),
        })
        .collect();
    bodies.iter().for_each(|(body, _)| lists.follow(body));
    // (a function that's passed one, itself a value: called with one list where that's done)
    for (body, _) in &bodies {
        each_expr(body, &mut |e| fine &= !matches!(e, Expr::Variable(v) if lists.takes.contains_key(v)));
    }
    // (nor may one made for the program, not looked at here, use one)
    for (_, n) in nodes.iter().enumerate().filter(|(i, _)| own.binary_search(i).is_err()) {
        if let IRNode::Function { body, .. } = n {
            each_assign(body, &mut |name, _| fine &= !lists.ours(name));
            each_expr(body, &mut |e| fine &= !matches!(e, Expr::Variable(v) if lists.ours(v)));
        }
    }
    let Some(hot) = lists.worth(&bodies).filter(|_| fine) else { return false };
    let wanted = lists.wanted(&bodies, &hot);
    let Some(parts) = parts(def, &hot, made, nodes, functions, defs) else { return false };
    lists.see(defs);
    let mut split = Split { lists: &lists, hot: &hot, parts: &parts, function: String::new().into(), temps: 0, wanted };
    let paired = |params: &mut Vec<(Name, Type)>| {
        *params = std::mem::take(params)
            .into_iter()
            .flat_map(|(name, ty)| {
                if ours(&ty) {
                    vec![(format!("{name}{HOT}").into(), list_of(&parts[0])), (format!("{name}{COLD}").into(), list_of(&parts[1]))]
                } else {
                    vec![(name, ty)]
                }
            })
            .collect();
    };
    for i in own {
        match &mut nodes[*i] {
            IRNode::Function { name, params, body, .. } => {
                split.function.clone_from(name);
                *body = split.block(std::mem::take(body));
                if lists.takes.contains_key(name) {
                    paired(params);
                    if let Some((params, _)) = functions.get_mut(name) {
                        paired(params);
                    }
                }
            }
            other => {
                let node = std::mem::replace(other, IRNode::Return(None));
                let mut out = Vec::new();
                split.node(node, &mut out);
                // (a declaration stays one)
                *other = out.pop().expect("a statement for each");
            }
        }
    }
    true
}

/// Split the lists of `def`s that are the own of function `nodes[at]`.
fn in_one(def: &StructDef, at: usize, nodes: &mut Vec<IRNode>, made: &mut HashMap<Name, Name>, functions: &mut Functions, defs: &mut Defs) {
    let IRNode::Function { name, body, .. } = &nodes[at] else { return };
    let mut lists = Lists { strukt: def, lists: HashSet::default(), records: HashSet::default(), takes: HashMap::default() };
    each_local(body, &mut |l| {
        if element(&l.ty) == Some(&def.name) {
            lists.lists.insert(l.name.clone());
        }
    });
    if lists.lists.is_empty() {
        return;
    }
    lists.follow(body);
    let bodies = [(&body[..], 0)];
    let Some(hot) = lists.worth(&bodies) else { return };
    let (name, wanted) = (name.clone(), lists.wanted(&bodies, &hot));
    let Some(parts) = parts(def, &hot, made, nodes, functions, defs) else { return };
    lists.see(defs);
    let mut split = Split { lists: &lists, hot: &hot, parts: &parts, function: name, temps: 0, wanted };
    let IRNode::Function { body, .. } = &mut nodes[at] else { return };
    *body = split.block(std::mem::take(body));
}

/// The type of a list of `part`s.
fn list_of(part: &str) -> Type {
    Type::Cell(Box::new(Type::Struct(format!("List<{part}>").into())))
}

/// The struct `ty` is a list of, if it's one that can be taken apart.
fn plain_element(ty: &Type, defs: &Defs) -> Option<Name> {
    let name = element(ty)?;
    defs.structs.iter().any(|s| s.name == name && simple(s, defs)).then(|| name.to_string()).map(Name::from)
}

/// The structs `body`'s variables hold lists of, that can be taken apart: plain ones, of values
/// each kept in the struct itself.
fn listed(body: &[IRNode], defs: &Defs) -> Vec<Name> {
    let mut found: Vec<Name> = Vec::new();
    each_local(body, &mut |local| {
        if let Some(name) = plain_element(&local.ty, defs)
            && !found.contains(&name)
        {
            found.push(name);
        }
    });
    found
}

pub(super) fn element(ty: &Type) -> Option<&str> {
    let Type::Cell(inner) = ty else { return None };
    let Type::Struct(name) = &**inner else { return None };
    name.strip_prefix("List<")?.strip_suffix('>')
}

fn simple(s: &StructDef, defs: &Defs) -> bool {
    s.newtype.is_none()
        && s.fields.len() > 1
        && !s.name.contains(['<', '(', '.'])
        && s.fields.iter().all(|f| bytes(&f.ty).is_some())
        && !defs.bases.contains_key(&s.name)
        && !defs.bases.values().any(|(base, _)| *base == s.name)
        && !defs.methods.has(&s.name, CONSTRUCTOR)
        && !defs.methods.has(&s.name, "destructor")
}

/// How many bytes a value of a plain type takes.
pub(super) fn bytes(ty: &Type) -> Option<i64> {
    Some(match ty {
        Type::I8 | Type::U8 | Type::Bool => 1,
        Type::I16 | Type::U16 => 2,
        Type::Int | Type::U32 | Type::F32 | Type::Char | Type::Enum(_) => 4,
        Type::Float | Type::I64 | Type::U64 => 8,
        _ => return None,
    })
}

/// How many bytes a struct of `fields` takes.
fn size<'f>(fields: impl Iterator<Item = &'f Type>) -> i64 {
    let (mut at, mut most) = (0, 1);
    for n in fields.filter_map(bytes) {
        at = (at + n - 1) / n * n + n;
        most = most.max(n);
    }
    (at + most - 1) / most * most
}

pub(super) fn each_local(nodes: &[IRNode], f: &mut impl FnMut(&Local)) {
    for n in nodes {
        match n {
            IRNode::VarDecl(locals) => locals.iter().for_each(&mut *f),
            IRNode::Loop { body, step, .. } => {
                each_local(body, f);
                each_local(step, f);
            }
            IRNode::If { then_branch, else_branch, .. } => {
                each_local(then_branch, f);
                if let Some(nodes) = else_branch {
                    each_local(nodes, f);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn each_assign<'n>(nodes: &'n [IRNode], f: &mut impl FnMut(&'n str, &'n Expr)) {
    for n in nodes {
        match n {
            IRNode::Assign { name, value } => f(name, value),
            IRNode::Loop { body, step, .. } => {
                each_assign(body, f);
                each_assign(step, f);
            }
            IRNode::If { then_branch, else_branch, .. } => {
                each_assign(then_branch, f);
                if let Some(nodes) = else_branch {
                    each_assign(nodes, f);
                }
            }
            _ => {}
        }
    }
}

/// `list[index]` (`*(list + index)`): the list's variable and the index.
pub(super) fn item(e: &Expr) -> Option<(&str, &Expr)> {
    let Expr::Unary { op: Token::Star, expr } = e else { return None };
    let Expr::Binary { left, op: Token::Plus, right } = &**expr else { return None };
    let Expr::Variable(list) = &**left else { return None };
    Some((list, right))
}

fn unchecked(e: &Expr) -> &Expr {
    match e {
        Expr::Bounds { index, .. } => index,
        _ => e,
    }
}

impl<'a> Lists<'a> {
    /// Adds `body`'s other variables that hold one of the lists, or a struct read from one.
    fn follow(&mut self, body: &[IRNode]) {
        // (a loop's copy of the variable, `items = orders`, is that same list; and what's read from
        // one a struct)
        loop {
            let before = self.lists.len() + self.records.len();
            each_assign(body, &mut |name, value| match value {
                Expr::Variable(v) if self.lists.contains(v) => {
                    self.lists.insert(name.into());
                }
                e if item(e).is_some_and(|(list, _)| self.lists.contains(list)) => {
                    self.records.insert(name.into());
                }
                _ => {}
            });
            if self.lists.len() + self.records.len() == before {
                return;
            }
        }
    }

    /// The parts' variables that see what others own do as the wholes did (see `Defs::borrowed`).
    fn see(&self, defs: &mut Defs) {
        let borrowed: Vec<Name> = self.records.iter().chain(&self.lists).filter(|r| defs.borrowed.contains(*r)).cloned().collect();
        for r in borrowed {
            defs.borrowed.insert(part_name(&r, true).into());
            defs.borrowed.insert(part_name(&r, false).into());
        }
    }

    fn ours(&self, v: &str) -> bool {
        self.lists.contains(v) || self.records.contains(v)
    }

    /// The fields to keep apart, if every use of the lists allows it and it's worth it.
    /// `bodies`: the functions', and how many loops are around each.
    fn worth(&self, bodies: &[(&[IRNode], usize)]) -> Option<HashSet<Name>> {
        // (a variable that's a list in one place and a struct in another isn't made sense of)
        if self.lists.iter().any(|l| self.records.contains(l)) || size(self.strukt.fields.iter().map(|f| &f.ty)) < LEAST {
            return None;
        }
        let mut reads = Vec::new();
        // (each struct variable: whether it's read from a list in order, and how deep)
        let mut from = HashMap::default();
        for (body, depth) in bodies {
            let first = reads.len();
            self.block(body, &mut Vec::new(), &mut reads, &mut from)?;
            reads[first..].iter_mut().for_each(|r| r.depth += depth);
        }
        let deepest = reads.iter().filter(|r| r.in_order).map(|r| r.depth).max()?;
        // (gone through once, right after it's made, a list isn't worth making two of)
        if deepest < 2 {
            return None;
        }
        let hot: HashSet<Name> = reads.iter().filter(|r| r.in_order && r.depth == deepest).map(|r| r.field.clone()).collect();
        // (a struct read here and there, whole or nearly, is two places to wait for, not one)
        if reads.iter().any(|r| !r.in_order && r.depth >= deepest && !hot.contains(&r.field)) {
            return None;
        }
        let all = size(self.strukt.fields.iter().map(|f| &f.ty));
        let apart = size(self.strukt.fields.iter().filter(|f| hot.contains(&f.name)).map(|f| &f.ty));
        (apart * 2 <= all).then_some(hot)
    }

    /// Looks at each use in `nodes`, in the loops whose counters are `loops`; None if one stands in
    /// the way.
    fn block(&self, nodes: &[IRNode], loops: &mut Vec<HashSet<Name>>, reads: &mut Vec<Read>, from: &mut HashMap<Name, bool>) -> Option<()> {
        for n in nodes {
            match n {
                IRNode::VarDecl(locals) => {
                    if locals.iter().any(|l| self.ours(&l.name) && (l.init.is_some() || l.data.is_some())) {
                        return None;
                    }
                }
                IRNode::Assign { name, value } if self.lists.contains(name) => match value {
                    Expr::ArrayLit { elems, len: 0, elem: None, .. } if elems.is_empty() => {}
                    Expr::Variable(v) if self.lists.contains(v) => {}
                    _ => return None,
                },
                IRNode::Assign { name, value } if self.records.contains(name) => {
                    let (list, index) = item(value)?;
                    if !self.lists.contains(list) {
                        return None;
                    }
                    self.expr(index, loops, reads, from)?;
                    let in_order = in_order(index, loops);
                    if from.insert(name.clone(), in_order).is_some_and(|before| before != in_order) {
                        return None;
                    }
                }
                IRNode::Eval(Expr::Method { receiver, method, args }) if matches!(&**receiver, Expr::Variable(v) if self.lists.contains(v)) => {
                    if APPEND.contains(&method.as_str()) {
                        let [value] = &args[..] else { return None };
                        for value in self.fields_of(value)? {
                            self.expr(value, loops, &mut Vec::new(), from)?;
                        }
                    } else if BOTH.contains(&method.as_str()) {
                        for a in args {
                            // (worked out twice)
                            if !matches!(a, Expr::Literal(_)) && !matches!(a, Expr::Variable(v) if !self.ours(v)) {
                                return None;
                            }
                        }
                    } else {
                        return None;
                    }
                }
                IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => self.expr(value, loops, reads, from)?,
                IRNode::Store { dst, value } => {
                    self.expr(dst, loops, reads, from)?;
                    self.expr(value, loops, reads, from)?;
                }
                IRNode::Call { name, args } => self.args(name, args, loops, reads, from)?,
                IRNode::Print { args, .. } => {
                    for a in args {
                        match a {
                            PrintArg::Expr(e) => self.expr(e, loops, reads, from)?,
                            PrintArg::Variable(v) if self.ours(v) => return None,
                            _ => {}
                        }
                    }
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    self.expr(cond, loops, reads, from)?;
                    self.block(then_branch, loops, reads, from)?;
                    if let Some(nodes) = else_branch {
                        self.block(nodes, loops, reads, from)?;
                    }
                }
                IRNode::Loop { cond, body, step } => {
                    loops.push(counters(step));
                    if let Some(cond) = cond {
                        self.expr(cond, loops, reads, from)?;
                    }
                    self.block(body, loops, reads, from)?;
                    self.block(step, loops, reads, from)?;
                    loops.pop();
                }
                IRNode::Function { .. } => {
                    let mut seen = false;
                    each_expr(std::slice::from_ref(n), &mut |e| seen |= matches!(e, Expr::Variable(v) if self.ours(v)));
                    if seen {
                        return None;
                    }
                }
                IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) => {}
            }
        }
        Some(())
    }

    fn expr(&self, e: &Expr, loops: &[HashSet<Name>], reads: &mut Vec<Read>, from: &HashMap<Name, bool>) -> Option<()> {
        match e {
            Expr::Variable(v) if self.ours(v) => None,
            Expr::Field { base, field } => {
                let in_order = match &**base {
                    // (one read before it's known where from, in a loop's later part: not in sight)
                    Expr::Variable(r) if self.records.contains(r) => *from.get(r)?,
                    base => match item(base) {
                        Some((list, index)) if self.lists.contains(list) => {
                            self.expr(index, loops, reads, from)?;
                            in_order(index, loops)
                        }
                        _ => return self.expr(base, loops, reads, from),
                    },
                };
                if !self.strukt.fields.iter().any(|f| f.name == *field) {
                    return None;
                }
                reads.push(Read { field: field.clone(), depth: loops.len(), in_order });
                Some(())
            }
            // (a field's address: something else may look around from there)
            Expr::Unary { op: Token::Ampersand, expr } => {
                let mut seen = false;
                each_expr(&[IRNode::Eval((**expr).clone())], &mut |e| seen |= matches!(e, Expr::Variable(v) if self.ours(v)));
                (!seen).then_some(())
            }
            Expr::Call { name, args } if name == "len" && matches!(&args[..], [Expr::Variable(v)] if self.lists.contains(v)) => Some(()),
            Expr::Call { name, args } => self.args(name, args, loops, reads, from),
            // (what a method is called on may be changed through its address)
            Expr::Method { receiver, args, .. } => {
                let mut seen = false;
                each_expr(&[IRNode::Eval((**receiver).clone())], &mut |e| seen |= matches!(e, Expr::Variable(v) if self.ours(v)));
                if seen {
                    return None;
                }
                args.iter().try_for_each(|a| self.expr(a, loops, reads, from))
            }
            _ => children(e).into_iter().try_for_each(|c| self.expr(c, loops, reads, from)),
        }
    }

    /// The same for a call: a list only where the function is one that's passed it.
    fn args(&self, name: &str, args: &[Expr], loops: &[HashSet<Name>], reads: &mut Vec<Read>, from: &HashMap<Name, bool>) -> Option<()> {
        let takes = self.takes.get(name).map_or(&[][..], |t| &t[..]);
        for (at, a) in args.iter().enumerate() {
            match a {
                Expr::Variable(v) if self.lists.contains(v) => {
                    if !takes.contains(&at) {
                        return None;
                    }
                }
                _ if takes.contains(&at) => return None,
                a => self.expr(a, loops, reads, from)?,
            }
        }
        // (one left out, given by default)
        takes.iter().all(|at| *at < args.len()).then_some(())
    }

    /// The parts of each struct variable that are used, by the variable's name for the part.
    fn wanted(&self, bodies: &[(&[IRNode], usize)], hot: &HashSet<Name>) -> HashSet<Name> {
        let mut wanted = HashSet::default();
        let mut each = |e: &Expr| {
            if let Expr::Field { base, field } = e
                && let Expr::Variable(r) = &**base
                && self.records.contains(r)
            {
                wanted.insert(part_name(r, hot.contains(field)));
            }
        };
        bodies.iter().for_each(|(body, _)| each_expr(body, &mut each));
        // (one never used is read all the same: its index is checked)
        for r in &self.records {
            if !wanted.contains(&part_name(r, false)) {
                wanted.insert(part_name(r, true));
            }
        }
        wanted
    }

    /// What each field of the struct `value` is given, in the order they're worked out in.
    fn fields_of<'e>(&self, value: &'e Expr) -> Option<Vec<&'e Expr>> {
        match value {
            Expr::StructLit { name, fields, heap: Heap::No, .. } if name.as_ref().is_none_or(|n| *n == self.strukt.name) => {
                (fields.len() <= self.strukt.fields.len()).then(|| fields.iter().map(|(_, e)| e).collect())
            }
            _ => None,
        }
    }
}

/// The variables a loop's step counts up or down.
pub(super) fn counters(step: &[IRNode]) -> HashSet<Name> {
    step.iter()
        .filter_map(|n| match n {
            IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus | Token::Minus, right } }
                if matches!(&**left, Expr::Variable(v) if v == name) && matches!(**right, Expr::Literal(Literal::Int(-2..=2))) =>
            {
                Some(name.clone())
            }
            _ => None,
        })
        .collect()
}

/// Whether `index` goes through a list in order in the innermost loop.
pub(super) fn in_order(index: &Expr, loops: &[HashSet<Name>]) -> bool {
    let Some(counters) = loops.last() else { return false };
    match unchecked(index) {
        Expr::Variable(v) => counters.contains(v),
        Expr::Binary { left, op: Token::Plus | Token::Minus, right } => matches!((&**left, &**right), (Expr::Variable(v), Expr::Literal(Literal::Int(_))) if counters.contains(v)),
        _ => false,
    }
}

const HOT: &str = "__sf_hot";
const COLD: &str = "__sf_cold";

fn part_name(var: &str, hot: bool) -> Name {
    let part = if hot { HOT } else { COLD };
    match var.strip_suffix(VAR_NAME_EXTENSION) {
        Some(start) => format!("{start}{part}{VAR_NAME_EXTENSION}").into(),
        None => format!("{var}{part}").into(),
    }
}

/// The structs of the two parts and their lists' functions, made if they aren't yet: the parts'
/// names, the fields kept apart first.
fn parts(def: &StructDef, hot: &HashSet<Name>, made: &mut HashMap<Name, Name>, nodes: &mut Vec<IRNode>, functions: &mut Functions, defs: &mut Defs) -> Option<[String; 2]> {
    let key = format!("{} {}", def.name, def.fields.iter().filter(|f| hot.contains(&f.name)).map(|f| f.name.as_str()).collect::<Vec<_>>().join(" "));
    let number = made.len();
    let base = made.entry(key.into()).or_insert_with(|| format!("{}__sf_{number}", def.name).into()).clone();
    let names = [format!("{base}h"), format!("{base}c")];
    if defs.structs.iter().any(|s| s.name == names[0]) {
        return Some(names);
    }
    for (name, wanted) in names.iter().zip([true, false]) {
        let mut part = def.clone();
        part.name = name.as_str().into();
        part.fields.retain(|f| hot.contains(&f.name) == wanted);
        // (the biggest first: no room lost between them)
        part.fields.sort_by_key(|f| -bytes(&f.ty).unwrap_or(0));
        defs.structs.push(part);
        copied(&def.name, name, nodes, functions, defs)?;
    }
    Some(names)
}

/// The list of `old` structs, with its functions, once more for `new` ones.
fn copied(old: &str, new: &str, nodes: &mut Vec<IRNode>, functions: &mut Functions, defs: &mut Defs) -> Option<()> {
    let (list, other) = (format!("List<{old}>"), format!("List<{new}>"));
    let mut whole = defs.structs.iter().find(|s| s.name == list)?.clone();
    let names = Renamed { old: old.into(), new: new.into(), marked: (format!("{}{list}", list.len()).into(), format!("{}{other}", other.len()).into()), list: list.into(), other: other.into() };
    whole.name = names.other.clone();
    whole.fields.iter_mut().for_each(|f| names.ty(&mut f.ty));
    defs.structs.push(whole);
    let methods: Vec<_> = defs.methods.iter().filter(|((s, _), _)| *s == names.list).map(|((_, m), method)| (m.clone(), method.clone())).collect();
    for (m, mut method) in methods {
        names.name(&mut method.function);
        defs.methods.insert((names.other.clone(), m), method);
    }
    let impls: Vec<_> = defs.impls.iter().filter(|(s, _, _)| *s == names.list).cloned().collect();
    defs.impls.extend(impls.into_iter().map(|(_, of, at)| (names.other.clone(), of, at)));
    let kept: Vec<_> = functions.iter().filter(|(f, _)| f.contains(names.marked.0.as_str())).map(|(f, s)| (f.clone(), s.clone())).collect();
    for (mut f, (mut params, mut returns)) in kept {
        names.name(&mut f);
        params.iter_mut().for_each(|(_, ty)| names.ty(ty));
        names.ty(&mut returns);
        functions.insert(f, (params, returns));
    }
    let bodies: Vec<IRNode> = nodes.iter().filter(|n| matches!(n, IRNode::Function { name, .. } if name.contains(names.marked.0.as_str()))).cloned().collect();
    let borrowed: Vec<Name> = defs.borrowed.iter().filter(|v| v.contains(names.marked.0.as_str())).cloned().collect();
    for mut v in borrowed {
        names.name(&mut v);
        defs.borrowed.insert(v);
    }
    for mut node in bodies {
        names.node(&mut node);
        nodes.push(node);
    }
    Some(())
}

/// The names that change in a list's functions copied for another struct.
struct Renamed {
    old: Name,
    new: Name,
    list: Name,
    other: Name,
    /// the list's name as its functions' names have it, after how long it is
    marked: (Name, Name),
}

impl Renamed {
    fn name(&self, name: &mut Name) {
        if name.contains(self.marked.0.as_str()) {
            *name = name.replace(&*self.marked.0, &self.marked.1).into();
        }
    }

    fn ty(&self, ty: &mut Type) {
        match ty {
            Type::Struct(s) if *s == self.old => *s = self.new.clone(),
            Type::Struct(s) if s.contains(&*self.list) => *s = s.replace(&*self.list, &self.other).into(),
            Type::Pointer(t) | Type::Cell(t) | Type::Array(t, _) | Type::Vector(t, _) => self.ty(t),
            Type::Function(params, returns) => {
                params.iter_mut().for_each(|t| self.ty(t));
                self.ty(returns);
            }
            _ => {}
        }
    }

    fn expr(&self, e: &mut Expr) {
        match e {
            Expr::Variable(v) => self.name(v),
            Expr::Call { name, .. } => self.name(name),
            Expr::Sizeof(ty) | Expr::Cast { ty, .. } => self.ty(ty),
            Expr::ArrayLit { elem: Some(ty), .. } => self.ty(ty),
            Expr::StructLit { name: Some(name), .. } => {
                if *name == self.old {
                    *name = self.new.clone();
                } else if *name == self.list {
                    *name = self.other.clone();
                }
            }
            Expr::Bind { name, .. } => self.name(name),
            _ => {}
        }
        children_mut(e).into_iter().for_each(|c| self.expr(c));
    }

    fn block(&self, nodes: &mut [IRNode]) {
        nodes.iter_mut().for_each(|n| self.node(n));
    }

    fn node(&self, n: &mut IRNode) {
        match n {
            IRNode::Function { name, params, return_type, body } => {
                self.name(name);
                params.iter_mut().for_each(|(_, ty)| self.ty(ty));
                self.ty(return_type);
                self.block(body);
            }
            IRNode::VarDecl(locals) => locals.iter_mut().for_each(|l| {
                self.name(&mut l.name);
                self.ty(&mut l.ty);
            }),
            IRNode::Assign { name, value } => {
                self.name(name);
                self.expr(value);
            }
            IRNode::Print { args, .. } => args.iter_mut().for_each(|a| match a {
                PrintArg::Variable(v) => self.name(v),
                PrintArg::Expr(e) => self.expr(e),
                PrintArg::Literal(_) => {}
            }),
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    self.expr(cond);
                }
                self.block(body);
                self.block(step);
            }
            IRNode::If { cond, then_branch, else_branch } => {
                self.expr(cond);
                self.block(then_branch);
                if let Some(nodes) = else_branch {
                    self.block(nodes);
                }
            }
            IRNode::Call { name, args } => {
                self.name(name);
                args.iter_mut().for_each(|a| self.expr(a));
            }
            IRNode::Return(Some(e)) | IRNode::Eval(e) => self.expr(e),
            IRNode::Store { dst, value } => {
                self.expr(dst);
                self.expr(value);
            }
            IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) => {}
        }
    }
}

/// The function's statements with its lists in two parts.
struct Split<'a> {
    lists: &'a Lists<'a>,
    hot: &'a HashSet<Name>,
    parts: &'a [String; 2],
    function: Name,
    temps: usize,
    /// see `Lists::wanted`
    wanted: HashSet<Name>,
}

impl Split<'_> {
    /// Both parts of each list among a call's arguments.
    fn args(&self, name: &str, args: &mut Vec<Expr>) {
        if self.lists.takes.contains_key(name) {
            *args = std::mem::take(args)
                .into_iter()
                .flat_map(|a| match a {
                    Expr::Variable(v) if self.lists.lists.contains(&v) => vec![Expr::Variable(part_name(&v, true).into()), Expr::Variable(part_name(&v, false).into())],
                    a => vec![a],
                })
                .collect();
        }
    }

    fn expr(&self, e: &mut Expr) {
        match e {
            Expr::Field { base, field } => {
                let hot = self.hot.contains(field);
                match &mut **base {
                    Expr::Variable(r) if self.lists.records.contains(r) => {
                        *r = part_name(r, hot).into();
                        return;
                    }
                    Expr::Unary { op: Token::Star, expr } => {
                        if let Expr::Binary { left, op: Token::Plus, right } = &mut **expr
                            && let Expr::Variable(l) = &mut **left
                            && self.lists.lists.contains(l)
                        {
                            *l = part_name(l, hot).into();
                            self.expr(right);
                            return;
                        }
                    }
                    _ => {}
                }
            }
            Expr::Call { name, args } if name == "len" => {
                if let [Expr::Variable(v)] = &mut args[..]
                    && self.lists.lists.contains(v)
                {
                    *v = part_name(v, true).into();
                    return;
                }
            }
            Expr::Call { name, args } => self.args(name, args),
            _ => {}
        }
        children_mut(e).into_iter().for_each(|c| self.expr(c));
    }

    fn block(&mut self, nodes: Vec<IRNode>) -> Vec<IRNode> {
        let mut out = Vec::with_capacity(nodes.len());
        for n in nodes {
            self.node(n, &mut out);
        }
        out
    }

    fn node(&mut self, n: IRNode, out: &mut Vec<IRNode>) {
        let lists = self.lists;
        match n {
            IRNode::VarDecl(locals) => {
                let mut kept = Vec::new();
                for l in locals {
                    if !lists.ours(&l.name) {
                        kept.push(l);
                        continue;
                    }
                    for (hot, part) in [(true, &self.parts[0]), (false, &self.parts[1])] {
                        let ty = if element(&l.ty).is_some() { list_of(part) } else { l.ty.clone() };
                        kept.push(Local { name: part_name(&l.name, hot).into(), ty, init: None, data: None });
                    }
                }
                out.push(IRNode::VarDecl(kept));
            }
            IRNode::Assign { name, value } if lists.ours(&name) => {
                for hot in [true, false] {
                    if lists.records.contains(&name) && !self.wanted.contains(part_name(&name, hot).as_str()) {
                        continue;
                    }
                    let mut value = value.clone();
                    match &mut value {
                        Expr::Variable(v) => *v = part_name(v, hot).into(),
                        Expr::Unary { expr, .. } => {
                            if let Expr::Binary { left, right, .. } = &mut **expr {
                                if let Expr::Variable(l) = &mut **left {
                                    *l = part_name(l, hot).into();
                                }
                                self.expr(right);
                            }
                        }
                        _ => {}
                    }
                    out.push(IRNode::Assign { name: part_name(&name, hot).into(), value });
                }
            }
            IRNode::Eval(Expr::Method { receiver, method, args }) if matches!(&*receiver, Expr::Variable(v) if lists.lists.contains(v)) => {
                let Expr::Variable(list) = &*receiver else { unreachable!("a list's variable") };
                let on = |hot: bool, args: Vec<Expr>| IRNode::Eval(Expr::Method { receiver: Part::new(Expr::Variable(part_name(list, hot).into())), method: method.clone(), args: args.into() });
                let Some(Expr::StructLit { fields, at, .. }) = args.first() else {
                    out.push(on(true, args.clone().into()));
                    out.push(on(false, args.into()));
                    return;
                };
                // (each value worked out in the order written, where it could matter)
                let plain = fields.iter().all(|(_, e)| plain(e));
                let mut given: [Vec<(Option<Name>, Expr)>; 2] = [Vec::new(), Vec::new()];
                let mut next = 0;
                for (name, value) in fields {
                    let i = name.as_ref().and_then(|n| lists.strukt.fields.iter().position(|f| f.name == *n)).unwrap_or(next);
                    next = i + 1;
                    let field = &lists.strukt.fields[i];
                    let mut value = value.clone();
                    self.expr(&mut value);
                    if !plain {
                        self.temps += 1;
                        let temp = format!("{}_.field{}{VAR_NAME_EXTENSION}", self.function, self.temps);
                        out.push(IRNode::VarDecl(vec![Local { name: temp.as_str().into(), ty: field.ty.clone(), init: None, data: None }]));
                        out.push(IRNode::Assign { name: temp.as_str().into(), value });
                        value = Expr::Variable(temp.into());
                    }
                    given[usize::from(!self.hot.contains(&field.name))].push((Some(field.name.clone()), value));
                }
                for ((hot, part), fields) in [(true, &self.parts[0]), (false, &self.parts[1])].into_iter().zip(given) {
                    out.push(on(hot, vec![Expr::StructLit { name: Some(part.as_str().into()), fields, call: false, at: *at, heap: Heap::No }]));
                }
            }
            IRNode::Loop { mut cond, body, step } => {
                if let Some(cond) = &mut cond {
                    self.expr(cond);
                }
                let (body, step) = (self.block(body), self.block(step));
                out.push(IRNode::Loop { cond, body, step });
            }
            IRNode::If { mut cond, then_branch, else_branch } => {
                self.expr(&mut cond);
                let then_branch = self.block(then_branch);
                let else_branch = else_branch.map(|nodes| self.block(nodes));
                out.push(IRNode::If { cond, then_branch, else_branch });
            }
            mut other => {
                match &mut other {
                    IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => self.expr(value),
                    IRNode::Store { dst, value } => {
                        self.expr(dst);
                        self.expr(value);
                    }
                    IRNode::Call { name, args } => {
                        self.args(name, args);
                        args.iter_mut().for_each(|a| self.expr(a));
                    }
                    IRNode::Print { args, .. } => args.iter_mut().for_each(|a| {
                        if let PrintArg::Expr(e) = a {
                            self.expr(e);
                        }
                    }),
                    _ => {}
                }
                out.push(other);
            }
        }
    }
}

/// Whether nothing can tell when `e` is worked out: it only reads, and can't stop the program.
fn plain(e: &Expr) -> bool {
    match e {
        Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => true,
        Expr::Binary { op, .. } if matches!(op, Token::Slash | Token::Percent) => false,
        Expr::Unary { op: Token::Star | Token::Ampersand, .. } => false,
        Expr::Binary { .. } | Expr::Unary { .. } | Expr::Cast { .. } => children(e).into_iter().all(plain),
        _ => false,
    }
}
