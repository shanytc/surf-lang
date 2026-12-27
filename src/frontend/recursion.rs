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
//! Only where the values of one round can't be looked at by another: every parameter and variable is a
//! number or a pointer, and none has its address taken.

use crate::fast::HashMap;

use super::ir::Local;
use super::optimize::visit;
use super::types::{Ty, Types};
use super::{Expr, IRNode, Literal, Part, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;

/// The functions of `program` that end by calling themselves made loops; `types` are the program's, which
/// get the variables this adds. `wide`: the processor has 64-bit numbers; calls that are left are put
/// in place `deep` deep, where a function becomes no more than `room` big for it (see `size`).
pub fn loops(program: &mut [IRNode], types: &mut Types, wide: bool, (deep, room): (usize, usize)) {
    for node in program {
        let IRNode::Function { name, params, return_type, body } = node else { continue };
        if name == "main" || !calls_itself(body, name) || params.last().is_some_and(|(p, _)| p == "__sf_ret") {
            continue;
        }
        let vars: Vec<String> = params.iter().map(|(p, _)| format!("{name}_{p}{VAR_NAME_EXTENSION}")).collect();
        let kinds: Vec<Ty> = vars.iter().map(|v| types.var(v).resolved()).collect();
        let gives = Ty::from_declared(return_type).resolved();
        let sums = match gives {
            Ty::Int => true,
            Ty::I64 | Ty::U64 => wide,
            _ => false,
        };
        if !kinds.iter().all(|t| plain(t, wide)) || !(sums || gives == Ty::Void || plain(&gives, wide)) || !on_its_own(body, types, wide) {
            continue;
        }
        let total = format!("{name}_.total{VAR_NAME_EXTENSION}");
        let mut r = Rounds { name, vars: &vars, kinds: &kinds, gives: &gives, sums, types, total: &total, adds: false, jumps: 0, fine: true };
        // (once to see whether there's anything to add up, and once to do it)
        r.block(&mut body.clone(), 0, true);
        let mut round = body.clone();
        if r.jumps > 0 {
            r.block(&mut round, 0, true);
        }
        let (jumps, fine, adds) = (r.jumps, r.fine, r.adds);
        if jumps == 0 || !fine {
            continue;
        }
        round.push(IRNode::Break(0));
        let mut made: Vec<(String, Type)> = vars.iter().zip(&kinds).enumerate().map(|(i, (_, t))| (next(name, i), t.declared())).collect();
        if adds {
            made.push((total.clone(), return_type.clone()));
        }
        for (var, ty) in &made {
            types.declare(var, ty);
        }
        if deep > 0 && gives != Ty::Void && !super::runtime::is_runtime(name) {
            let mut own: Vec<(String, Type)> = vars.iter().zip(&kinds).map(|(v, t)| (v.clone(), t.declared())).collect();
            own.extend(made.iter().filter(|(v, _)| *v != total).cloned());
            visit(&round, &mut |n| if let IRNode::VarDecl(locals) = n { own.extend(locals.iter().map(|l| (l.name.clone(), types.var(&l.name).declared()))) }, &mut |_| {});
            let once = round.clone();
            let room = room.saturating_sub(size(&once));
            let mut inside = Inside { name, vars: &vars, kinds: &kinds, gives: &gives, once: &once, own: &own, total: adds.then_some(&total), types: &mut *types, made: &mut made, copies: 0, room, deep };
            inside.block(&mut round, 0);
        }
        *body = vec![
            IRNode::VarDecl(made.into_iter().map(|(name, ty)| Local { name, ty, init: None, data: None }).collect()),
            IRNode::Loop { cond: None, body: round, step: Vec::new() },
        ];
    }
}

/// How deep calls are put in place, and how much of the program (statements and what's in them) a function may
/// become for it: made for speed, and else (`-O1`, `-Os`).
pub const FOR_SPEED: (usize, usize) = (7, 400);
pub const FOR_SIZE: (usize, usize) = (3, 120);

/// How many statements and expressions `nodes` are.
fn size(nodes: &[IRNode]) -> usize {
    let (mut statements, mut values) = (0, 0);
    visit(nodes, &mut |_| statements += 1, &mut |_| values += 1);
    statements + values
}

/// A function's rounds, being put in place of its calls of itself.
struct Inside<'a> {
    name: &'a str,
    vars: &'a [String],
    kinds: &'a [Ty],
    gives: &'a Ty,
    /// what's done in one round
    once: &'a [IRNode],
    /// the variables a copy has of its own: the parameters, those kept aside, and those declared inside
    own: &'a [(String, Type)],
    /// where the function adds up what it gives, if it does
    total: Option<&'a String>,
    types: &'a mut Types,
    made: &'a mut Vec<(String, Type)>,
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
        let names: HashMap<String, String> =
            self.own.iter().enumerate().map(|(i, (v, _))| (v.clone(), format!("{}_.in{}x{i}{VAR_NAME_EXTENSION}", self.name, self.copies))).collect();
        for (v, ty) in self.own {
            self.types.declare(&names[v], ty);
            self.made.push((names[v].clone(), ty.clone()));
        }
        for (arg, v) in args.iter().zip(self.vars) {
            out.push(IRNode::Assign { name: names[v].clone(), value: arg.clone() });
        }
        if self.total.is_some() && !added {
            out.push(IRNode::Assign { name: to.to_string(), value: Expr::Literal(Literal::Int(0)) });
        }
        let mut names = names;
        if let Some(total) = self.total {
            names.insert(total.clone(), to.to_string());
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
                out.push(IRNode::Assign { name: to.to_string(), value: value.clone() });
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
fn renamed(list: &mut [IRNode], names: &HashMap<String, String>) {
    fn name(v: &mut String, names: &HashMap<String, String>) {
        if let Some(other) = names.get(v) {
            v.clone_from(other);
        }
    }
    fn expr(e: &mut Expr, names: &HashMap<String, String>) {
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
/// `plain`, and their addresses aren't taken.
fn on_its_own(body: &[IRNode], types: &Types, wide: bool) -> bool {
    let (mut variables, mut addresses) = (true, true);
    visit(
        body,
        &mut |n| {
            if let IRNode::VarDecl(locals) = n {
                variables &= locals.iter().all(|l| l.data.is_none() && plain(&types.var(&l.name).resolved(), wide));
            }
        },
        &mut |e| addresses &= !matches!(e, Expr::Unary { op: Token::Ampersand, .. }),
    );
    variables && addresses
}

struct Rounds<'a> {
    name: &'a str,
    vars: &'a [String],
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
                out.push(IRNode::Assign { name: self.total.to_string(), value: self.with_total(e) });
            }
            self.round(args, depth, out);
            return;
        }
        self.fine &= !self.adds || self.addable(value);
        out.push(IRNode::Return(Some(if self.adds { self.with_total(value) } else { value.clone() })));
    }

    fn with_total(&self, e: &Expr) -> Expr {
        Expr::Binary { left: Part::new(Expr::Variable(self.total.to_string())), op: Token::Plus, right: Part::new(e.clone()) }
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
                out.push(IRNode::Assign { name: aside.clone(), value: arg.clone() });
                later.push(IRNode::Assign { name: var.clone(), value: Expr::Variable(aside) });
            } else {
                out.push(IRNode::Assign { name: var.clone(), value: arg.clone() });
            }
        }
        out.extend(later);
        out.push(IRNode::Continue(depth));
    }
}
