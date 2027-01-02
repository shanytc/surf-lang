//! What's in each function of a lowered program, looked at once. Most of what's done to a program is about something few of its
//! functions have (a loop, a list's value, a check, a text that isn't ASCII), and is done to those that have it: going through all
//! the others, step after step, took longer than what was done.

use super::lower::{FN_ADDRESS, INDEX, NONNULL};
use super::names::Name;
use super::{Expr, IRNode, Literal, PrintArg, Token, Type};
use crate::fast::HashMap;
use crate::shared::VAR_NAME_EXTENSION;

/// A loop.
pub const LOOP: u32 = 1;
/// Something `optimize::speed` has an answer for.
pub const CHOSEN: u32 = 1 << 1;
/// A list's value (`__sf_list_at`).
pub const LISTED: u32 = 1 << 2;
/// A call of itself.
pub const ITSELF: u32 = 1 << 3;
/// The address of a function.
pub const ADDRESS: u32 = 1 << 4;
/// A call of `__sf_floats` (see `optimize::floats`).
pub const FLOATS: u32 = 1 << 5;
/// Something checked as the program runs: an index (`INDEX`), a pointer (`NONNULL`), or a divisor (a division that says where
/// it's written, `At`). `--no-checks` leaves none of these.
pub const CHECKED: u32 = 1 << 6;
/// A call of a function of the shared library's.
pub const SHARED: u32 = 1 << 7;
/// A text or character that isn't ASCII, or the type `char` (see `common::prints_unicode`).
pub const UNICODE: u32 = 1 << 8;
/// An expression that isn't one of those all code is made of: `lir::supported` has to look at it closer.
pub const ODD: u32 = 1 << 9;

/// What's in one function.
#[derive(Default)]
pub struct In {
    /// which of those there are
    pub has: u32,
    /// how many statements and expressions, each in another one too
    pub parts: usize,
    /// what it calls, each once, and how many calls of it there are; and what of that is called for what it gives
    pub called: Vec<Name>,
    pub times: Vec<u32>,
    pub read: Vec<Name>,
    /// the variables it names that aren't by its own name (the program's, and one that's a function), each once; and those of
    /// them whose address is taken (`&v`)
    pub others: Vec<Name>,
    pub addressed: Vec<Name>,
    /// the functions whose address is taken as a function's value (`FN_ADDRESS`), each once
    pub functions: Vec<Name>,
    /// its parameters' variables, and which are named
    pub params: Vec<Name>,
    pub named: Vec<bool>,
}

impl In {
    fn of(name: &Name, params: &[(Name, Type)], body: &[IRNode]) -> In {
        let params: Vec<Name> = params.iter().map(|(p, _)| format!("{name}_{p}{VAR_NAME_EXTENSION}").into()).collect();
        let mut found = In { named: vec![false; params.len()], params, ..In::default() };
        found.nodes(name, body);
        found.called.sort_unstable_by_key(|n| n.as_str().as_ptr());
        let (mut called, mut times): (Vec<Name>, Vec<u32>) = Default::default();
        for name in std::mem::take(&mut found.called) {
            match times.last_mut() {
                Some(times) if called.last() == Some(&name) => *times += 1,
                _ => {
                    called.push(name);
                    times.push(1);
                }
            }
        }
        (found.called, found.times) = (called, times);
        for names in [&mut found.read, &mut found.others, &mut found.addressed, &mut found.functions] {
            names.sort_unstable_by_key(|n| n.as_str().as_ptr());
            names.dedup();
        }
        found
    }

    /// Variable `v` is named.
    fn name(&mut self, own: &Name, v: &Name) {
        if let Some(i) = self.params.iter().position(|p| p == v) {
            self.named[i] = true;
        } else if self.others.last() != Some(v) && !is_own(own, v) {
            self.others.push(*v);
        }
    }

    fn call(&mut self, own: &Name, name: &Name) {
        self.called.push(*name);
        if name == own {
            self.has |= ITSELF;
        }
        self.has |= says(name.as_str());
    }

    fn nodes(&mut self, own: &Name, nodes: &[IRNode]) {
        self.parts += nodes.len();
        for node in nodes {
            match node {
                IRNode::Function { body, .. } => self.nodes(own, body),
                IRNode::VarDecl(locals) => {
                    for l in locals {
                        self.name(own, &l.name);
                        let text = match &l.init {
                            Some(Literal::String(s)) => !s.is_ascii(),
                            Some(Literal::Char(c)) => *c > 127,
                            _ => false,
                        };
                        if text || is_char(&l.ty) {
                            self.has |= UNICODE;
                        }
                    }
                }
                IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(None) => {}
                IRNode::Assign { name, value } => {
                    self.name(own, name);
                    self.expr(own, value);
                }
                // (a statement's: what it gives isn't read)
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) => {
                    self.call(own, name);
                    self.given(name, args);
                    self.parts += 1;
                    args.iter().for_each(|a| self.expr(own, a));
                }
                IRNode::Eval(e) | IRNode::Return(Some(e)) => self.expr(own, e),
                IRNode::Print { args, .. } => {
                    for arg in args {
                        match arg {
                            PrintArg::Expr(e) => self.expr(own, e),
                            PrintArg::Literal(l) => self.literal(l),
                            PrintArg::Variable(v) => self.name(own, v),
                        }
                    }
                }
                IRNode::Loop { cond, body, step } => {
                    self.has |= LOOP;
                    cond.iter().for_each(|e| self.expr(own, e));
                    self.nodes(own, body);
                    self.nodes(own, step);
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    self.expr(own, cond);
                    self.nodes(own, then_branch);
                    self.nodes(own, else_branch.as_deref().unwrap_or_default());
                }
                IRNode::Store { dst, value } => {
                    self.expr(own, dst);
                    self.expr(own, value);
                }
            }
        }
    }

    fn literal(&mut self, l: &Literal) {
        if matches!(l, Literal::String(s) if !s.is_ascii()) || matches!(l, Literal::Char(c) if *c > 127) {
            self.has |= UNICODE;
        }
    }

    /// What a call of `name` is given that says something of it.
    fn given(&mut self, name: &Name, args: &[Expr]) {
        if args.is_empty() && matches!(name.as_str(), "__sf_fma" | "__sf_shared" | "__sf_linux" | "__sf_collections" | "__sf_checks") {
            self.has |= CHOSEN;
        }
        if let [Expr::Literal(Literal::String(function))] = args
            && name == FN_ADDRESS
        {
            self.functions.push(*function);
        }
    }

    fn expr(&mut self, own: &Name, e: &Expr) {
        // (the last of those inside one is gone on with here)
        let mut e = e;
        loop {
            self.parts += 1;
            e = match e {
                Expr::Variable(v) => {
                    self.name(own, v);
                    if v.as_str().starts_with(super::optimize::BLOCKS_OFF) {
                        self.has |= CHOSEN;
                    }
                    return;
                }
                Expr::Literal(l) => return self.literal(l),
                Expr::Sizeof(ty) => {
                    if matches!(ty, Type::Pointer(_)) {
                        self.has |= CHOSEN;
                    }
                    return;
                }
                Expr::Binary { left, op, right } => {
                    if !is_usual(op) {
                        self.has |= ODD;
                    }
                    self.expr(own, left);
                    right
                }
                Expr::Unary { op, expr } => {
                    match (op, &**expr) {
                        (Token::Star | Token::Minus | Token::Bang, _) | (Token::Ampersand, Expr::Unary { op: Token::Star, .. }) => {}
                        (Token::Ampersand, Expr::Variable(v)) => {
                            if !is_own(own, v) {
                                self.addressed.push(*v);
                            }
                        }
                        _ => self.has |= ODD,
                    }
                    expr
                }
                Expr::Cast { expr, ty } => {
                    if is_char(ty) {
                        self.has |= UNICODE;
                    }
                    expr
                }
                Expr::At { expr, .. } => {
                    if matches!(&**expr, Expr::Binary { op: Token::IntDiv | Token::Percent | Token::Slash, .. }) {
                        self.has |= CHECKED;
                    }
                    expr
                }
                Expr::Call { name, args } => {
                    self.call(own, name);
                    self.given(name, args);
                    if self.read.last() != Some(name) {
                        self.read.push(*name);
                    }
                    let Some((last, args)) = args.split_last() else { return };
                    args.iter().for_each(|a| self.expr(own, a));
                    last
                }
                e => {
                    if !matches!(e, Expr::Ternary { .. }) {
                        self.has |= ODD;
                    }
                    return super::optimize::children(e).for_each(|inner| self.expr(own, inner));
                }
            };
        }
    }
}

/// Whether variable `v` is one of function `own`'s, by its name.
fn is_own(own: &Name, v: &Name) -> bool {
    v.as_str().starts_with(own.as_str()) && v.as_str().ends_with(VAR_NAME_EXTENSION)
}

/// An operator on two values that's one of the processor's, or a few of its instructions.
fn is_usual(op: &Token) -> bool {
    use Token::*;
    matches!(op, Plus | Minus | Star | Slash | Percent | IntDiv | AndAnd | OrOr | Ampersand | Pipe | Caret | Shl | Shr | Less | LessEqual | Greater | GreaterEqual | EqualEqual | BangEqual)
}

/// What a call of `name` says by itself.
fn says(name: &str) -> u32 {
    let Some(rest) = name.strip_prefix("__sf_") else {
        return if name.starts_with("surf") && super::runtime::shared_function(name).is_some() { SHARED } else { 0 };
    };
    match rest {
        "soon" | "speed" => CHOSEN,
        "list_at" => LISTED,
        "floats" => FLOATS,
        _ if name == FN_ADDRESS => ADDRESS,
        _ if name == INDEX || name == NONNULL => CHECKED,
        _ => 0,
    }
}

/// Whether `t` is a character's type, or has one in it.
pub fn is_char(t: &Type) -> bool {
    match t {
        Type::Char => true,
        Type::Array(inner, _) | Type::Pointer(inner) => is_char(inner),
        _ => false,
    }
}

/// What's in the functions of a program.
pub struct Within {
    all: HashMap<Name, In>,
    /// the functions in the order they're in the program, with what `has` and `parts` say of each: most of what's asked is asked of
    /// one after another
    order: Vec<(Name, u32, usize)>,
}

impl Within {
    /// What's in `node`, which isn't a function.
    pub fn outside(node: &IRNode) -> In {
        In::of(&"?".into(), &[], std::slice::from_ref(node))
    }

    pub fn of(nodes: &[IRNode]) -> Within {
        let found = crate::fast::parts(nodes, |part| {
            let each = part.iter().filter_map(|n| if let IRNode::Function { name, params, body, .. } = n { Some((*name, In::of(name, params, body))) } else { None });
            each.collect::<Vec<_>>()
        });
        let mut all: HashMap<Name, In> = HashMap::default();
        all.reserve(nodes.len());
        let mut order: Vec<(Name, u32, usize)> = Vec::with_capacity(nodes.len());
        let mut functions = found.into_iter().flatten();
        for n in nodes {
            // (what isn't a function has a place too)
            if !matches!(n, IRNode::Function { .. }) {
                order.push(Default::default());
                continue;
            }
            let (name, i) = functions.next().expect("one for each");
            order.push((name, i.has, i.parts));
            all.insert(name, i);
        }
        Within { all, order }
    }

    /// Whether any of `what` is in any function.
    pub fn any(&self, what: u32) -> bool {
        self.all.values().any(|i| i.has & what != 0)
    }

    /// Each function, and what's in it.
    pub fn all(&self) -> impl Iterator<Item = (&Name, &In)> {
        self.all.iter()
    }

    /// What's in function `name`, if that's known.
    pub fn get(&self, name: &str) -> Option<&In> {
        self.all.get(name)
    }

    /// Whether any of `what` is in function `name`, or may be: what isn't known may.
    pub fn has(&self, name: &str, what: u32) -> bool {
        self.all.get(name).is_none_or(|i| i.has & what != 0)
    }

    /// What's in `name`, the function that's `place` in the program, and how many parts it has: what isn't known may have all.
    fn at(&self, place: usize, name: &Name) -> (u32, usize) {
        match self.order.get(place) {
            Some((known, has, parts)) if known == name => (*has, *parts),
            _ => self.all.get(name.as_str()).map_or((u32::MAX, 0), |i| (i.has, i.parts)),
        }
    }

    /// How many parts each of `nodes` has (none of what isn't a function, or isn't known).
    pub fn parts(&self, nodes: &[IRNode]) -> Vec<usize> {
        nodes.iter().enumerate().map(|(place, n)| if let IRNode::Function { name, .. } = n { self.at(place, name).1 } else { 0 }).collect()
    }

    /// The functions of `nodes` any of `what` is in, each with how many parts it has.
    fn weighed<'n>(&self, nodes: &'n mut [IRNode], what: u32) -> Vec<(usize, &'n mut IRNode)> {
        self.check(nodes, what);
        let those = nodes.iter_mut().enumerate().filter_map(|(place, n)| {
            let IRNode::Function { name, .. } = &*n else { return None };
            let (has, parts) = self.at(place, name);
            (has & what != 0).then_some((parts, n))
        });
        those.collect()
    }

    /// `what` may be in function `name` from now on.
    pub fn add(&mut self, name: &str, what: u32) {
        if let Some(i) = self.all.get_mut(name) {
            i.has |= what;
            self.order.iter_mut().filter(|(known, ..)| known == name).for_each(|(_, has, _)| *has |= what);
        }
    }

    /// The functions of `nodes` any of `what` is in.
    pub fn those<'n>(&self, nodes: &'n mut [IRNode], what: u32) -> Vec<&'n mut IRNode> {
        self.weighed(nodes, what).into_iter().map(|(_, n)| n).collect()
    }

    /// `work` done to the functions of `nodes` any of `what` is in, some at a time, on several threads.
    pub fn each(&self, nodes: &mut [IRNode], what: u32, work: impl Fn(&mut [&mut IRNode]) + Sync) {
        crate::fast::heaviest_first(self.weighed(nodes, what), work);
    }

    /// Nothing of `what` is in a function that hasn't it here: looked at only where the compiler checks itself.
    fn check(&self, nodes: &[IRNode], what: u32) {
        if cfg!(debug_assertions) {
            for n in nodes {
                if let IRNode::Function { name, params, body, .. } = n {
                    let now = In::of(name, params, body).has & what;
                    assert!(self.all.get(name.as_str()).is_none_or(|i| i.has & now == now), "{name}: {now:b} isn't all told of");
                }
            }
        }
    }
}
