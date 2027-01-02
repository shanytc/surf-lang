//! A function whose last step is to call itself goes round a loop instead (`-O1` and up):
//!
//! ```text
//! fn count(n: *Node) -> int {
//!     return n.left == null ? 1 : 1 + count(n.left) + count(n.right);
//! }
//! ```
//!
//! What's added to the last call's result is added to a total kept so far, the parameters become the
//! call's arguments, and the function starts over: half the calls of a tree walked like this are gone,
//! and a list's length takes no stack at all. (Whole numbers wrap, so the order they're added in
//! changes nothing.)
//!
//! The calls that are left are put in place too, a few deep (more for speed, `-O2` and `-O3`): each a loop
//! inside the other's, which adds to the same total. (`fib(n - 1) + fib(n - 2)` is then a handful of
//! numbers `n`, each in a register, and a total: a call is made once in some tens of times.)
//!
//! A small function that calls itself, but not as its last step (one that makes a tree, or frees one), has what
//! it does put in place of those calls too, for speed (see `within`):
//!
//! ```text
//! fn free_tree(n: *Node) { if n.left != null { free_tree(n.left); free_tree(n.right); } delete n; }
//! ```
//!
//! Only where the values of one round can't be looked at by another: every parameter and variable is a
//! number or a pointer, and none has its address taken.

use crate::frontend::names::Name;
use crate::fast::HashMap;

use super::ir::Local;
use super::optimize::visit;
use super::types::{Ty, Types};
use super::within::{ITSELF, LOOP, Within as Has};
use super::{Expr, IRNode, Literal, Part, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;

/// The functions of `program` that end by calling themselves made loops; `types` are the program's, which
/// get the variables this adds. `wide`: the processor has 64-bit numbers; calls that are left are put
/// in place `deep` deep, where a function becomes no more than `room` big for it (see `size`), and no more than `whole` where
/// it doesn't end by one (see `within`).
pub fn loops(program: &mut [IRNode], has: &mut Has, types: &mut Types, wide: bool, (deep, room, whole): (usize, usize, usize)) {
    // (few do; what's asked of each alone first, by several threads: whether it does, and whether it's `on_its_own` but for its types)
    let mut those = has.those(program, ITSELF);
    let many = crate::fast::threads(those.len(), crate::fast::few(100));
    let fit = crate::fast::parts_mut_with(&mut those, many, |_| (), |(), part| {
        let fit = part.iter_mut().map(|node| {
            let IRNode::Function { name, params, body, .. } = &mut **node else { return None };
            if name == "main" || params.last().is_some_and(|(p, _)| p == "__sf_ret") || !calls_itself(body, name) {
                return None;
            }
            without_unused(body);
            Some(!takes_addresses(body))
        });
        fit.collect::<Vec<Option<bool>>>()
    });
    for (node, fit) in those.into_iter().zip(fit.into_iter().flatten()) {
        let (IRNode::Function { name, params, return_type, body }, Some(alone)) = (node, fit) else { continue };
        let vars: Vec<Name> = params.iter().map(|(p, _)| format!("{name}_{p}{VAR_NAME_EXTENSION}")).map(Name::from).collect();
        let kinds: Vec<Ty> = vars.iter().map(|v| types.var(v).resolved()).collect();
        let gives = Ty::from_declared(return_type).resolved();
        let sums = match gives {
            Ty::Int => true,
            Ty::I64 | Ty::U64 => wide,
            _ => false,
        };
        if !kinds.iter().all(|t| plain(t, wide)) || !(sums || gives == Ty::Void || plain(&gives, wide)) || !alone || !on_its_own(body, types, wide) {
            continue;
        }
        let total = Name::from(format!("{name}_.total{VAR_NAME_EXTENSION}"));
        let mut r = Rounds { name, vars: &vars, kinds: &kinds, gives: &gives, sums, types, total: &total, adds: false, jumps: 0, fine: true };
        // (once to see whether there's anything to add up, and once to do it)
        r.block(&mut body.clone(), 0, true);
        let mut round = body.clone();
        if r.jumps > 0 {
            r.block(&mut round, 0, true);
        }
        let (jumps, fine, adds) = (r.jumps, r.fine, r.adds);
        if jumps == 0 && whole > 0 && !super::runtime::is_runtime(name) {
            within(name, &vars, &kinds, &gives, body, types, whole);
        }
        if jumps == 0 || !fine {
            continue;
        }
        round.push(IRNode::Break(0));
        let mut made: Vec<(Name, Type)> = vars.iter().zip(&kinds).enumerate().map(|(i, (_, t))| (next(name, i).into(), t.declared())).collect();
        if adds {
            made.push((total.as_str().into(), return_type.clone()));
        }
        for (var, ty) in &made {
            types.declare(var, ty);
        }
        if deep > 0 && gives != Ty::Void && !super::runtime::is_runtime(name) {
            let mut own: Vec<(Name, Type)> = vars.iter().zip(&kinds).map(|(v, t)| (v.clone(), t.declared())).collect();
            own.extend(made.iter().filter(|(v, _)| *v != total).cloned());
            visit(&round, &mut |n| if let IRNode::VarDecl(locals) = n { own.extend(locals.iter().map(|l| (l.name.clone(), types.var(&l.name).declared()))) }, &mut |_| {});
            let once = round.clone();
            let room = room.saturating_sub(size(&once));
            let mut inside = Inside { name, vars: &vars, kinds: &kinds, gives: &gives, once: &once, own: &own, total: adds.then_some(&total), types: &mut *types, made: &mut made, copies: 0, room, deep };
            inside.block(&mut round, 0);
        }
        has.add(name, LOOP);
        *body = vec![
            IRNode::VarDecl(made.into_iter().map(|(name, ty)| Local { name, ty, init: None, data: None }).collect()),
            IRNode::Loop { cond: None, body: round, step: Vec::new() },
        ];
    }
}

/// How deep calls are put in place, how much of the program (statements and what's in them) a function that ends by calling
/// itself may become for it, and one that doesn't: made for speed; and for the shorter code (`-Os`). (For the
/// shorter code some 300 bytes make `fib` faster by an eighth and Ackermann's function by a fifth, and 60 parts a tree made
/// and freed by an eighth; the 320 for speed made a program that opens a mine field's empty places a third bigger.)
pub const FOR_SPEED: (usize, usize, usize) = (7, 400, 320);
pub const FOR_SHORT: (usize, usize, usize) = (7, 400, 60);

/// How many statements and expressions `nodes` are.
fn size(nodes: &[IRNode]) -> usize {
    let (mut statements, mut values) = (0, 0);
    visit(nodes, &mut |_| statements += 1, &mut |_| values += 1);
    statements + values
}

/// How deep what a function does is put in place of its calls of itself where it doesn't end by one.
const WITHIN: usize = 3;

/// Function `name`, which calls itself but not as its last step, with what it does in place of those calls, as deep as it
/// gets no bigger than `whole` (see `size`): fewer calls are left, one for each few of a tree's nodes.
fn within(name: &str, vars: &[Name], kinds: &[Ty], gives: &Ty, body: &mut Vec<IRNode>, types: &mut Types, whole: usize) {
    let mut once = body.clone();
    let mut apart = Apart { name, vars, kinds, gives, types: &mut *types, made: Vec::new(), calls: 0 };
    apart.block(&mut once);
    let (calls, mut own) = (apart.calls, apart.made);
    if calls == 0 {
        return;
    }
    for (var, ty) in &own {
        types.declare(var, ty);
    }
    let own_calls = own.clone();
    own.extend(vars.iter().zip(kinds).map(|(v, t)| (v.clone(), t.declared())));
    visit(&once, &mut |n| if let IRNode::VarDecl(locals) = n { own.extend(locals.iter().map(|l| (l.name.clone(), types.var(&l.name).declared()))) }, &mut |_| {});
    // (all that's called at one depth is put in place, or none of it)
    let (each, mut copies, mut all, mut deep) = (size(&once), 1, 0, 0);
    while deep < WITHIN {
        copies *= calls;
        all += copies * each;
        if all > whole {
            break;
        }
        deep += 1;
    }
    let to = own_calls.first().map(|(v, _)| v.clone()).unwrap_or_default();
    if deep == 0 || tailed(once.clone(), Some(&to)).is_none() {
        return;
    }
    let mut within = Within { name, vars, once: &once, own: &own, types, made: own_calls, copies: 0, deep };
    let mut whole = once.clone();
    within.block(&mut whole, 0);
    let made = std::mem::take(&mut within.made);
    if !made.is_empty() {
        whole.insert(0, IRNode::VarDecl(made.into_iter().map(|(name, ty)| Local { name, ty, init: None, data: None }).collect()));
    }
    *body = whole;
}

/// A function's calls of itself, each being made a statement of its own: `v = f(..);`, or `f(..);` where it gives nothing.
struct Apart<'a> {
    name: &'a str,
    vars: &'a [Name],
    kinds: &'a [Ty],
    gives: &'a Ty,
    types: &'a mut Types,
    /// the variables they give their results to
    made: Vec<(Name, Type)>,
    calls: usize,
}

impl Apart<'_> {
    fn block(&mut self, list: &mut Vec<IRNode>) {
        let mut out = Vec::with_capacity(list.len());
        for mut node in std::mem::take(list) {
            match &mut node {
                IRNode::If { cond, then_branch, else_branch } => {
                    self.pull(cond, &mut out, &mut true);
                    self.block(then_branch);
                    if let Some(other) = else_branch {
                        self.block(other);
                    }
                }
                IRNode::Loop { body, .. } => self.block(body),
                IRNode::Return(Some(Expr::Ternary { cond, then, otherwise })) if [&**then, &**otherwise].iter().any(|e| calls_itself(&[IRNode::Eval((*e).clone())], self.name)) => {
                    let mut both = IRNode::If {
                        cond: (**cond).clone(),
                        then_branch: vec![IRNode::Return(Some((**then).clone()))],
                        else_branch: Some(vec![IRNode::Return(Some((**otherwise).clone()))]),
                    };
                    let mut list = vec![std::mem::replace(&mut both, IRNode::Return(None))];
                    self.block(&mut list);
                    out.extend(list);
                    continue;
                }
                // (`n.left = depth > 0 ? make(depth - 1) : null`)
                IRNode::Assign { value, .. } | IRNode::Store { value, .. } if chosen(value, self.name) => {
                    let mut list = vec![apart(node)];
                    self.block(&mut list);
                    out.extend(list);
                    continue;
                }
                IRNode::Assign { value, .. } | IRNode::Return(Some(value)) | IRNode::Eval(value) => self.pull(value, &mut out, &mut true),
                // (where it goes says where that is by itself: nothing a call changes)
                IRNode::Store { dst, value } if still(dst) => self.pull(value, &mut out, &mut true),
                IRNode::Call { name, args } => {
                    let mut clean = true;
                    for arg in args.iter_mut() {
                        self.pull(arg, &mut out, &mut clean);
                    }
                    if name == self.name && *self.gives == Ty::Void && self.fine(args) {
                        self.calls += 1;
                    }
                }
                _ => {}
            }
            out.push(node);
        }
        *list = out;
    }

    fn fine(&self, args: &[Expr]) -> bool {
        args.len() == self.vars.len() && args.iter().zip(self.kinds).all(|(a, t)| fits(self.types, a, t))
    }

    /// The calls in `e` that nothing else is worked out before (`clean`: so far) but numbers of the function's own
    /// variables, made statements of `out`, a variable in the place of each.
    fn pull(&mut self, e: &mut Expr, out: &mut Vec<IRNode>, clean: &mut bool) {
        match e {
            Expr::Literal(_) | Expr::Sizeof(_) => {}
            Expr::Variable(v) => *clean &= v.starts_with(self.name) && !v.starts_with(super::parser::GLOBAL_PREFIX),
            Expr::At { expr, .. } | Expr::Cast { expr, .. } | Expr::Unary { op: Token::Minus | Token::Tilde | Token::Bang, expr } => self.pull(expr, out, clean),
            Expr::Binary { left, op: Token::Plus | Token::Minus | Token::Star | Token::Ampersand | Token::Pipe | Token::Caret, right } => {
                self.pull(left, out, clean);
                self.pull(right, out, clean);
            }
            Expr::Call { name, args } => {
                for arg in args.iter_mut() {
                    self.pull(arg, out, clean);
                }
                if *clean && name == self.name && *self.gives != Ty::Void && self.fine(args) {
                    self.calls += 1;
                    let to = format!("{}_.call{}{VAR_NAME_EXTENSION}", self.name, self.calls);
                    self.made.push((to.as_str().into(), self.gives.declared()));
                    out.push(IRNode::Assign { name: to.as_str().into(), value: std::mem::replace(e, Expr::Variable(to.into())) });
                } else {
                    *clean = false;
                }
            }
            _ => *clean = false,
        }
    }
}

/// Whether `value` is one of two, chosen by a condition, and one of them calls `function`.
fn chosen(value: &Expr, function: &str) -> bool {
    match value {
        Expr::Cast { expr, .. } => chosen(expr, function),
        Expr::Ternary { then, otherwise, .. } => [then, otherwise].into_iter().any(|e| calls_itself(&[IRNode::Eval((**e).clone())], function)),
        _ => false,
    }
}

/// `to = c ? a : b` (see `chosen`) as `if c { to = a } else { to = b }`.
fn apart(mut node: IRNode) -> IRNode {
    fn value(node: &mut IRNode) -> &mut Expr {
        let (IRNode::Assign { value, .. } | IRNode::Store { value, .. }) = node else { unreachable!("a value is given") };
        let mut value = value;
        while let Expr::Cast { expr, .. } = value {
            value = expr;
        }
        value
    }
    let Expr::Ternary { cond, then, otherwise } = std::mem::replace(value(&mut node), Expr::Literal(Literal::Int(0))) else { unreachable!("one of two") };
    let mut other = node.clone();
    (*value(&mut node), *value(&mut other)) = ((*then).clone(), (*otherwise).clone());
    IRNode::If { cond: (*cond).clone(), then_branch: vec![node], else_branch: Some(vec![other]) }
}

/// `body` without the arrays it declares and never names (numbers of 64 bits on their way, which are known now).
fn without_unused(body: &mut [IRNode]) {
    let mut named: crate::fast::HashSet<Name> = Default::default();
    super::optimize::names(body, &mut |name| _ = named.insert(*name));
    for node in body {
        if let IRNode::VarDecl(locals) = node {
            locals.retain(|l| !matches!(l.ty, Type::Array(..)) || l.init.is_some() || l.data.is_some() || named.contains(&l.name));
        }
    }
}

/// Whether `dst`, where something is stored, is where one of the function's own variables points, or near it.
fn still(dst: &Expr) -> bool {
    fn near(e: &Expr) -> bool {
        match e {
            Expr::Literal(_) => true,
            Expr::Variable(v) => !v.starts_with(super::parser::GLOBAL_PREFIX),
            Expr::Binary { left, op: Token::Plus | Token::Minus, right } => near(left) && near(right),
            Expr::Cast { expr, .. } | Expr::At { expr, .. } => near(expr),
            _ => false,
        }
    }
    match dst {
        Expr::Unary { op: Token::Star, expr } | Expr::Field { base: expr, .. } | Expr::At { expr, .. } => near(expr),
        _ => near(dst),
    }
}

/// What a function does, being put in place of its calls of itself: `v = f(..);` and `f(..);`.
struct Within<'a> {
    name: &'a str,
    vars: &'a [Name],
    once: &'a [IRNode],
    own: &'a [(Name, Type)],
    types: &'a mut Types,
    made: Vec<(Name, Type)>,
    copies: usize,
    deep: usize,
}

impl Within<'_> {
    fn block(&mut self, list: &mut Vec<IRNode>, level: usize) {
        if level == self.deep {
            return;
        }
        let mut out = Vec::with_capacity(list.len());
        for mut node in std::mem::take(list) {
            let call = match &mut node {
                IRNode::If { then_branch, else_branch, .. } => {
                    self.block(then_branch, level);
                    if let Some(other) = else_branch {
                        self.block(other, level);
                    }
                    None
                }
                IRNode::Loop { body, .. } => {
                    self.block(body, level);
                    None
                }
                IRNode::Assign { name: to, value: Expr::Call { name, args } } if name == self.name && args.len() == self.vars.len() => Some((Some(to.clone()), std::mem::take(args))),
                IRNode::Call { name, args } if name == self.name && args.len() == self.vars.len() => Some((None, std::mem::take(args))),
                _ => None,
            };
            match call {
                Some((to, args)) => self.put(to.as_deref(), args, level, &mut out),
                None => out.push(node),
            }
        }
        *list = out;
    }

    /// What the function does with `args`, what it gives given to `to`.
    fn put(&mut self, to: Option<&str>, args: Vec<Expr>, level: usize, out: &mut Vec<IRNode>) {
        self.copies += 1;
        let names: HashMap<Name, Name> =
            self.own.iter().enumerate().map(|(i, (v, _))| (*v, format!("{}_.in{}x{i}{VAR_NAME_EXTENSION}", self.name, self.copies).into())).collect();
        for (v, ty) in self.own {
            self.types.declare(&names[v], ty);
            self.made.push((names[v].clone(), ty.clone()));
        }
        for (arg, v) in args.into_iter().zip(self.vars) {
            out.push(IRNode::Assign { name: names[v.as_str()].clone(), value: arg });
        }
        let mut body = self.once.to_vec();
        renamed(&mut body, &names);
        let (mut body, _) = tailed(body, to).expect("looked at before");
        self.block(&mut body, level + 1);
        out.extend(body);
    }
}

/// `list` with what it returns given to `to` instead, and nothing done after; and whether it always returns. None where
/// it returns out of a loop, or in one of several ways that go on.
fn tailed(list: Vec<IRNode>, to: Option<&str>) -> Option<(Vec<IRNode>, bool)> {
    fn returns(list: &[IRNode]) -> bool {
        let mut any = false;
        visit(list, &mut |n| any |= matches!(n, IRNode::Return(_)), &mut |_| {});
        any
    }
    let mut out = Vec::with_capacity(list.len());
    let mut rest = list.into_iter();
    while let Some(node) = rest.next() {
        match node {
            IRNode::Return(value) => {
                if let (Some(value), Some(to)) = (value, to) {
                    out.push(IRNode::Assign { name: to.into(), value });
                }
                return Some((out, true));
            }
            IRNode::If { cond, then_branch, else_branch } if returns(&then_branch) || else_branch.as_ref().is_some_and(|b| returns(b)) => {
                let other = else_branch.unwrap_or_default();
                let (some, others) = (returns(&then_branch), returns(&other));
                let (mut a, a_ends) = tailed(then_branch, to)?;
                let (mut b, b_ends) = tailed(other, to)?;
                if some != a_ends || others != b_ends {
                    return None;
                }
                let (after, ends) = if a_ends && b_ends { (Vec::new(), true) } else { tailed(rest.collect(), to)? };
                if a_ends { b.extend(after) } else { a.extend(after) }
                out.push(IRNode::If { cond, then_branch: a, else_branch: (!b.is_empty()).then_some(b) });
                return Some((out, ends));
            }
            IRNode::Loop { ref body, .. } if returns(body) => return None,
            node => out.push(node),
        }
    }
    Some((out, false))
}

/// A function's rounds, being put in place of its calls of itself.
struct Inside<'a> {
    name: &'a str,
    vars: &'a [Name],
    kinds: &'a [Ty],
    gives: &'a Ty,
    /// what's done in one round
    once: &'a [IRNode],
    /// the variables a copy has of its own: the parameters, those kept aside, and those declared inside
    own: &'a [(Name, Type)],
    /// where the function adds up what it gives, if it does
    total: Option<&'a Name>,
    types: &'a mut Types,
    made: &'a mut Vec<(Name, Type)>,
    copies: usize,
    room: usize,
    deep: usize,
}

impl Inside<'_> {
    fn block(&mut self, list: &mut Vec<IRNode>, level: usize) {
        let mut out = Vec::with_capacity(list.len());
        for mut node in std::mem::take(list) {
            match &mut node {
                IRNode::If { then_branch, else_branch, .. } => {
                    self.block(then_branch, level);
                    if let Some(other) = else_branch {
                        self.block(other, level);
                    }
                }
                IRNode::Loop { body, .. } => self.block(body, level),
                IRNode::Assign { name: to, value } if level < self.deep => {
                    if let Some((args, added)) = self.call(to, value) {
                        let args = args.to_vec();
                        let to = to.clone();
                        self.put(&to, &args, added, level, &mut out);
                        continue;
                    }
                }
                _ => {}
            }
            out.push(node);
        }
        *list = out;
    }

    /// The arguments of the call that's all of `value`, given to `to`, or that's added to it.
    fn call<'e>(&self, to: &str, value: &'e Expr) -> Option<(&'e [Expr], bool)> {
        let (call, added) = match value {
            Expr::Binary { left, op: Token::Plus, right } if self.total.is_some() && matches!(&**left, Expr::Variable(v) if v == to) => (&**right, true),
            _ => (value, false),
        };
        let Expr::Call { name, args } = call else { return None };
        let fine = name == self.name
            && size(self.once) <= self.room
            && self.types.var(to).resolved() == *self.gives
            && args.len() == self.vars.len()
            && args.iter().zip(self.kinds).all(|(a, t)| fits(self.types, a, t));
        fine.then_some((args, added))
    }

    /// The function's rounds with `args`, what it gives put in (or `added` to) `to`.
    fn put(&mut self, to: &str, args: &[Expr], added: bool, level: usize, out: &mut Vec<IRNode>) {
        self.room -= size(self.once);
        self.copies += 1;
        let names: HashMap<Name, Name> =
            self.own.iter().enumerate().map(|(i, (v, _))| (*v, format!("{}_.in{}x{i}{VAR_NAME_EXTENSION}", self.name, self.copies).into())).collect();
        for (v, ty) in self.own {
            self.types.declare(&names[v], ty);
            self.made.push((names[v].clone(), ty.clone()));
        }
        for (arg, v) in args.iter().zip(self.vars) {
            out.push(IRNode::Assign { name: names[v.as_str()].clone(), value: arg.clone() });
        }
        if self.total.is_some() && !added {
            out.push(IRNode::Assign { name: to.into(), value: Expr::Literal(Literal::Int(0)) });
        }
        let mut names = names;
        if let Some(total) = self.total {
            names.insert(total.clone(), to.into());
        }
        let mut body = self.once.to_vec();
        // (named first: `to` may be the very variable that a copy has one of its own for)
        renamed(&mut body, &names);
        given(&mut body, to, 0);
        self.block(&mut body, level + 1);
        out.push(IRNode::Loop { cond: None, body, step: Vec::new() });
    }
}

/// In `list`, `depth` loops deep in a copy of a function, what's returned given to `to` instead (which holds what
/// was added up so far, where the function does that: it's in what's returned), and the copy left.
fn given(list: &mut Vec<IRNode>, to: &str, depth: usize) {
    let mut out = Vec::with_capacity(list.len());
    for mut node in std::mem::take(list) {
        match &mut node {
            IRNode::Return(Some(value)) => {
                out.push(IRNode::Assign { name: to.into(), value: value.clone() });
                out.push(IRNode::Break(depth));
                continue;
            }
            IRNode::If { then_branch, else_branch, .. } => {
                given(then_branch, to, depth);
                if let Some(other) = else_branch {
                    given(other, to, depth);
                }
            }
            IRNode::Loop { body, .. } => given(body, to, depth + 1),
            _ => {}
        }
        out.push(node);
    }
    *list = out;
}

/// The variables of `list` called by their other names.
fn renamed(list: &mut [IRNode], names: &HashMap<Name, Name>) {
    fn name(v: &mut Name, names: &HashMap<Name, Name>) {
        if let Some(other) = names.get(v.as_str()) {
            v.clone_from(other);
        }
    }
    fn expr(e: &mut Expr, names: &HashMap<Name, Name>) {
        match e {
            Expr::Variable(v) | Expr::Bind { name: v, .. } => name(v, names),
            _ => {}
        }
        for inner in super::optimize::children_mut(e) {
            expr(inner, names);
        }
    }
    for node in list {
        match node {
            IRNode::Function { .. } | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(None) => {}
            IRNode::VarDecl(locals) => locals.iter_mut().for_each(|l| name(&mut l.name, names)),
            IRNode::Assign { name: v, value } => {
                name(v, names);
                expr(value, names);
            }
            IRNode::Print { args, .. } => {
                for arg in args {
                    match arg {
                        super::PrintArg::Variable(v) => name(v, names),
                        super::PrintArg::Expr(e) => expr(e, names),
                        super::PrintArg::Literal(_) => {}
                    }
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    expr(cond, names);
                }
                renamed(body, names);
                renamed(step, names);
            }
            IRNode::If { cond, then_branch, else_branch } => {
                expr(cond, names);
                renamed(then_branch, names);
                renamed(else_branch.as_deref_mut().unwrap_or_default(), names);
            }
            IRNode::Call { args, .. } => args.iter_mut().for_each(|a| expr(a, names)),
            IRNode::Return(Some(value)) | IRNode::Eval(value) => expr(value, names),
            IRNode::Store { dst, value } => {
                expr(dst, names);
                expr(value, names);
            }
        }
    }
}

/// Whether `arg` can be given to a parameter that's a `t`: it's of that type, or a number.
fn fits(types: &Types, arg: &Expr, t: &Ty) -> bool {
    types.of(arg).resolved() == *t || (matches!(arg, Expr::Literal(Literal::Int(_))) && matches!(t, Ty::Int | Ty::I64 | Ty::U64 | Ty::U32))
}

/// The variable that holds function `name`'s argument `i` for the next round while the others are worked out.
fn next(name: &str, i: usize) -> String {
    format!("{name}_.next{i}{VAR_NAME_EXTENSION}")
}

fn calls_itself(body: &[IRNode], function: &str) -> bool {
    let (mut called, mut stated) = (false, false);
    visit(
        body,
        &mut |n| stated |= matches!(n, IRNode::Call { name, .. } if name == function),
        &mut |e| called |= matches!(e, Expr::Call { name, .. } if name == function),
    );
    called || stated
}

/// Whether a `t` is a number or a pointer, which a register holds.
fn plain(t: &Ty, wide: bool) -> bool {
    match t {
        Ty::Int | Ty::U32 | Ty::Char | Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 | Ty::Bool | Ty::Float | Ty::F32 | Ty::Ptr(_) => true,
        Ty::I64 | Ty::U64 => wide,
        _ => false,
    }
}

/// Whether nothing a call of the function leaves behind can be looked at by another: its variables are
/// `plain`, and their addresses aren't taken (see `takes_addresses`).
fn on_its_own(body: &[IRNode], types: &Types, wide: bool) -> bool {
    body.iter().all(|n| match n {
        IRNode::VarDecl(locals) => locals.iter().all(|l| l.data.is_none() && plain(&types.var(&l.name).resolved(), wide)),
        IRNode::If { then_branch, else_branch, .. } => on_its_own(then_branch, types, wide) && on_its_own(else_branch.as_deref().unwrap_or(&[]), types, wide),
        IRNode::Loop { body, step, .. } => on_its_own(body, types, wide) && on_its_own(step, types, wide),
        _ => true,
    })
}

/// Whether the address of anything is taken in `body`.
fn takes_addresses(body: &[IRNode]) -> bool {
    let mut any = false;
    visit(body, &mut |_| {}, &mut |e| any |= matches!(e, Expr::Unary { op: Token::Ampersand, .. }));
    any
}

struct Rounds<'a> {
    name: &'a str,
    vars: &'a [Name],
    kinds: &'a [Ty],
    gives: &'a Ty,
    /// whether what it gives can be added up
    sums: bool,
    types: &'a Types,
    total: &'a str,
    /// whether something is added to the total
    adds: bool,
    /// how many calls became rounds
    jumps: usize,
    /// whether every other result can have the total added
    fine: bool,
}

impl Rounds<'_> {
    /// Statements `list`, `depth` loops deep; `last`: the function ends after them.
    fn block(&mut self, list: &mut Vec<IRNode>, depth: usize, last: bool) {
        let mut out = Vec::with_capacity(list.len());
        let mut rest = std::mem::take(list).into_iter().peekable();
        while let Some(mut node) = rest.next() {
            let ends = match rest.peek() {
                None => last,
                Some(n) => matches!(n, IRNode::Return(None)),
            };
            match &mut node {
                IRNode::Return(Some(value)) => {
                    self.returned(value, depth, &mut out);
                    continue;
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    self.block(then_branch, depth, ends);
                    if let Some(other) = else_branch {
                        self.block(other, depth, ends);
                    }
                }
                IRNode::Loop { body, .. } => self.block(body, depth + 1, false),
                IRNode::Call { name, args } if ends && *self.gives == Ty::Void && name == self.name && self.passable(args) => {
                    self.round(args, depth, &mut out);
                    continue;
                }
                _ => {}
            }
            out.push(node);
        }
        *list = out;
    }

    /// `return value;`
    fn returned(&mut self, value: &Expr, depth: usize, out: &mut Vec<IRNode>) {
        if let Expr::Ternary { cond, then, otherwise } = value
            && (self.ends(then) || self.ends(otherwise))
        {
            let (mut a, mut b) = (Vec::new(), Vec::new());
            self.returned(then, depth, &mut a);
            self.returned(otherwise, depth, &mut b);
            out.push(IRNode::If { cond: (**cond).clone(), then_branch: a, else_branch: Some(b) });
            return;
        }
        if let Some((added, args)) = self.last_call(value) {
            for e in added {
                self.adds = true;
                let mut terms = Vec::new();
                self.terms(e, &mut terms);
                for e in terms {
                    out.push(IRNode::Assign { name: self.total.into(), value: self.with_total(e) });
                }
            }
            self.round(args, depth, out);
            return;
        }
        self.fine &= !self.adds || self.addable(value);
        out.push(IRNode::Return(Some(if self.adds { self.with_total(value) } else { value.clone() })));
    }

    /// What `e` adds up, where a call of the function is among it: added one by one, so the call's result is all of what
    /// one of them adds (see `Inside::call`): `1 + count(n.left)`.
    fn terms<'e>(&self, e: &'e Expr, terms: &mut Vec<&'e Expr>) {
        match e {
            Expr::Binary { left, op: Token::Plus, right } if self.addable(left) && self.addable(right) && calls_itself(&[IRNode::Eval(e.clone())], self.name) => {
                self.terms(left, terms);
                self.terms(right, terms);
            }
            _ => terms.push(e),
        }
    }

    fn with_total(&self, e: &Expr) -> Expr {
        Expr::Binary { left: Part::new(Expr::Variable(self.total.into())), op: Token::Plus, right: Part::new(e.clone()) }
    }

    /// Whether `value` (which the function returns) ends with a call of it.
    fn ends(&self, value: &Expr) -> bool {
        match value {
            Expr::Ternary { then, otherwise, .. } => self.ends(then) || self.ends(otherwise),
            _ => self.last_call(value).is_some(),
        }
    }

    /// `value` as things to add, in order, to the result of a last call with the arguments given.
    fn last_call<'e>(&self, value: &'e Expr) -> Option<(Vec<&'e Expr>, &'e [Expr])> {
        match value {
            Expr::Call { name, args } if name == self.name && self.passable(args) => Some((Vec::new(), args)),
            Expr::Binary { left, op: Token::Plus, right } if self.sums => {
                if let Some((mut added, args)) = self.last_call(right) {
                    if !self.addable(left) {
                        return None;
                    }
                    added.insert(0, left);
                    return Some((added, args));
                }
                // (`1 + f(x) + n`: what the call can't change may as well be added before it)
                let fixed = matches!(&**right, Expr::Literal(_)) || matches!(&**right, Expr::Variable(v) if v.starts_with(&format!("{}_", self.name)));
                if !fixed || !self.addable(right) {
                    return None;
                }
                let (mut added, args) = self.last_call(left)?;
                added.push(right);
                Some((added, args))
            }
            _ => None,
        }
    }

    /// Whether `e` can be added to the total: it's of the type the function gives, or a number.
    fn addable(&self, e: &Expr) -> bool {
        self.sums && (matches!(e, Expr::Literal(Literal::Int(_))) || self.types.of(e).resolved() == *self.gives)
    }

    /// Whether a call's arguments can be given to the parameters: each is of its parameter's type.
    fn passable(&self, args: &[Expr]) -> bool {
        args.len() == self.vars.len()
            && args.iter().zip(self.kinds).all(|(a, t)| fits(self.types, a, t))
    }

    /// The parameters given `args`, and the function begun again.
    fn round(&mut self, args: &[Expr], depth: usize, out: &mut Vec<IRNode>) {
        self.jumps += 1;
        let mut later = Vec::new();
        for (i, (arg, var)) in args.iter().zip(self.vars).enumerate() {
            if matches!(arg, Expr::Variable(v) if v == var) {
                continue;
            }
            // (kept aside while an argument after it still needs the parameter as it is)
            let needed = args[i + 1..].iter().any(|a| {
                let mut named = false;
                visit(&[IRNode::Eval(a.clone())], &mut |_| {}, &mut |e| named |= matches!(e, Expr::Variable(v) if v == var));
                named
            });
            if needed {
                let aside = next(self.name, i);
                out.push(IRNode::Assign { name: aside.as_str().into(), value: arg.clone() });
                later.push(IRNode::Assign { name: var.as_str().into(), value: Expr::Variable(aside.into()) });
            } else {
                out.push(IRNode::Assign { name: var.as_str().into(), value: arg.clone() });
            }
        }
        out.extend(later);
        out.push(IRNode::Continue(depth));
    }
}
