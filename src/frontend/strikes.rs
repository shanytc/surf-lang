//! The far part of what a loop strikes out in a big array, done a piece of the array at a time (`-O1` and up).
//!
//! ```text
//! while i * i <= n {
//!     if prime[i] { let j = i * i; while j <= n { prime[j] = false; j += i; } }
//!     i += 1;
//! }
//! ```
//!
//! Each round of the outer loop goes through all of the array, to write the same value here and there. Once that's bigger
//! than the caches, each of those writes waits for memory, though the processor had the same place's neighbours a moment
//! ago. But writes of one value can be done in any order. So the inner loop goes only as far as the first `PIECE` bytes;
//! where it would go on, and by how much each time, is noted; and after the outer loop `strings.sf`'s `__sf_strikes_slow` does
//! all that's noted for the next `PIECE` bytes, then for those after them, and so on: each piece is brought to the
//! nearest cache once.
//!
//! What the program sees is the same. The outer loop reads that array only where nothing noted is still to be written: an
//! index past the first piece has what's noted done first (so an index that's out of range stops the program with the
//! array as it would be), and so has the loop with checks that `list_loops` leaves for a limit out of range. And nothing
//! else in the outer loop reads or writes memory, calls a function, or leaves the function.

use crate::frontend::names::Name;
use super::cells::exprs_mut;
use super::list_loops::{assigned, bin, declared, int, mentions, param, plain_size, same, steady, var, INDEX_OF};
use super::lower::NONNULL;
use super::operators::each_expr;
use super::optimize::children_mut;
use super::{Expr, IRNode, Literal, Local, Part, Token, Type};
use crate::fast::HashSet;

/// The bytes done at a time: what the nearest cache holds, on every processor that runs 64-bit programs.
/// (`strings.sf`'s `__sf_strikes_slow` has the same number.)
const PIECE: i64 = 32768;
/// How many of the inner loop's rounds are noted at most: those after go all the way at once.
const MOST: i64 = 1024;
/// The bytes of an array worth it: the second cache holds less.
const BIG: i64 = 8 * PIECE;
/// The bytes of one that no second cache holds: each round of the inner loop waits for memory.
pub const HUGE: i64 = 1 << 21;

/// The function that does what's noted. (`_slow`: its code isn't put in the outer loop, whose own numbers need the registers.)
pub const STRIKES: &str = "__sf_strikes_slow";

/// What the inner loop is: `while counter <= limit { items[counter] = value; counter += by; }` (`<` if not `inclusive`).
struct Inner {
    items: Expr,
    counter: Name,
    limit: Expr,
    inclusive: bool,
    by: Expr,
    value: i64,
}

/// What a statement is that only says where the program is.
fn marker(n: &IRNode) -> bool {
    matches!(n, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_)))
}

fn number(e: &Expr) -> Option<i64> {
    match e {
        Expr::Literal(Literal::Int(n)) => Some(*n),
        Expr::Cast { expr, .. } => number(expr),
        _ => None,
    }
}

/// The statements of a loop's round, the last of them the step: one that writes to memory, and what the counter moves by.
fn strike(node: &IRNode) -> Option<(&Expr, &Expr, &str, &Expr)> {
    let IRNode::Loop { cond: Some(Expr::Binary { op: Token::Less | Token::LessEqual, .. }), body, step } = node else { return None };
    let mut all = body.iter().chain(step).filter(|n| !marker(n));
    let (Some(IRNode::Store { dst, value }), Some(IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right: by } }), None) = (all.next(), all.next(), all.next()) else { return None };
    let moves = matches!(&**left, Expr::Variable(v) if v == name) && number(by).is_none_or(|n| n > 1);
    (moves && number(value).is_some()).then_some((dst, value, name, by))
}

/// Whether `nodes` have a loop in a loop that may be one of those: `__sf_strikes_slow` is kept for it until it's known.
pub fn likely(nodes: &[IRNode]) -> bool {
    fn within(nodes: &[IRNode], inside: bool) -> bool {
        nodes.iter().any(|n| match n {
            IRNode::Loop { body, step, .. } => (inside && (strike(n).is_some() || counted(body, step))) || within(body, true) || within(step, true),
            IRNode::If { then_branch, else_branch, .. } => within(then_branch, inside) || else_branch.as_deref().is_some_and(|e| within(e, inside)),
            _ => false,
        })
    }
    // (or one through a range, whose rounds are counted: `list_loops` makes it one of those)
    fn counted(body: &[IRNode], step: &[IRNode]) -> bool {
        let mut stores = body.iter().filter(|n| !marker(n));
        matches!((stores.next(), stores.next(), step), (Some(IRNode::Store { value, .. }), None, [IRNode::Assign { .. }, IRNode::Assign { .. }]) if number(value).is_some())
    }
    within(nodes, false)
}

/// Lowered program `nodes` with those loops made so.
pub fn strikes(nodes: &mut Vec<IRNode>, least: i64) {
    let mut any = false;
    if !nodes.iter().any(|n| matches!(n, IRNode::Function { name, .. } if name == STRIKES)) {
        return;
    }
    let likely = crate::fast::parts(nodes, |part| part.iter().map(|n| matches!(n, IRNode::Function { name, body, .. } if !name.starts_with("__sf_") && likely(body))).collect::<Vec<bool>>());
    for (node, _) in nodes.iter_mut().zip(likely.into_iter().flatten()).filter(|(_, likely)| *likely) {
        if let IRNode::Function { name, params, body, .. } = node {
            let mut taken = HashSet::default();
            each_expr(body, &mut |e| {
                if let Expr::Unary { op: Token::Ampersand, expr } = e
                    && let Expr::Variable(v) = &**expr
                {
                    taken.insert(v.clone());
                }
            });
            let mut own: HashSet<Name> = params.iter().map(|(p, _)| param(name, p)).map(Name::from).collect();
            declared(body, &mut own);
            own.retain(|v| !taken.contains(v));
            let mut bytes: HashSet<Name> = params.iter().filter(|(_, ty)| to_bytes(ty)).map(|(p, _)| param(name, p)).map(Name::from).collect();
            pointers(body, &mut bytes);
            let whole = body.clone();
            let mut pass = Pass { own, bytes, whole, function: name.clone(), made: 0, declared: Vec::new(), least };
            *body = pass.nodes(std::mem::take(body));
            if !pass.declared.is_empty() {
                any = true;
                body.insert(0, IRNode::VarDecl(pass.declared));
            }
        }
    }
    if !any {
        nodes.retain(|n| !matches!(n, IRNode::Function { name, .. } if name == STRIKES));
    }
}

/// Whether `ty` is a pointer to numbers of one byte.
fn to_bytes(ty: &Type) -> bool {
    matches!(ty, Type::Pointer(to) if plain_size(to) == 1)
}

/// The variables `nodes` declare as such pointers.
fn pointers(nodes: &[IRNode], names: &mut HashSet<Name>) {
    for node in nodes {
        match node {
            IRNode::VarDecl(locals) => names.extend(locals.iter().filter(|l| to_bytes(&l.ty)).map(|l| l.name.clone())),
            IRNode::If { then_branch, else_branch, .. } => {
                pointers(then_branch, names);
                pointers(else_branch.as_deref().unwrap_or_default(), names);
            }
            IRNode::Loop { body, .. } => pointers(body, names),
            _ => {}
        }
    }
}

struct Pass {
    /// the function's variables that nothing has the address of
    own: HashSet<Name>,
    /// those declared as pointers to bytes
    bytes: HashSet<Name>,
    /// the function as it was
    whole: Vec<IRNode>,
    function: Name,
    made: usize,
    declared: Vec<Local>,
    /// the bytes an array has to be known to have (0: any may be)
    least: i64,
}

/// The variables an outer loop so made has.
struct Names {
    /// where the inner loop would go on and what it moves by, for each of those noted
    noted: Name,
    /// how many are
    count: Name,
    /// how many may be: `MOST`, or none once the outer loop is past the first piece
    most: Name,
    /// how far the inner loop goes in the round at hand: its limit, or the first piece's end
    upto: Name,
    /// the greatest of the limits noted
    far: Name,
}

impl Pass {
    fn nodes(&mut self, nodes: Vec<IRNode>) -> Vec<IRNode> {
        let mut out = Vec::with_capacity(nodes.len());
        for node in nodes {
            match node {
                IRNode::Loop { cond, body, step } => {
                    let node = IRNode::Loop { cond, body, step };
                    if let Some(made) = self.outer(&node) {
                        out.extend(made);
                        continue;
                    }
                    let IRNode::Loop { cond, body, step } = node else { unreachable!() };
                    out.push(IRNode::Loop { cond, body: self.nodes(body), step });
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    let then_branch = self.nodes(then_branch);
                    out.push(IRNode::If { cond, then_branch, else_branch: else_branch.map(|e| self.nodes(e)) });
                }
                other => out.push(other),
            }
        }
        out
    }

    fn fresh(&mut self, what: &str, ty: Type) -> String {
        self.made += 1;
        let name = format!("{}_.{what}{}_strikes", self.function, self.made);
        self.declared.push(Local { name: name.as_str().into(), ty, init: None, data: None });
        name
    }

    /// Outer loop `node` made so, if it's one, with what goes before and after it.
    fn outer(&mut self, node: &IRNode) -> Option<Vec<IRNode>> {
        let IRNode::Loop { cond: Some(cond), body, step } = node else { return None };
        let mut changed = Vec::new();
        assigned(std::slice::from_ref(node), &mut changed);
        let mut found = Vec::new();
        self.inner(body, &changed, &mut found);
        let [inner] = &found[..] else { return None };
        if self.least > 0 && number(&inner.limit).is_none_or(|n| n < self.least) {
            return None;
        }
        // (the counter's last value, not worked out for those noted, is one nobody reads)
        if !self.fresh_each_round(body, &inner.counter) {
            return None;
        }
        let quiet = |e: &Expr| self.reads(e, inner, &[]).is_some_and(|r| r.is_empty());
        if !quiet(cond) || !step.iter().all(|n| matches!(n, IRNode::Assign { name, value } if self.own.contains(name) && quiet(value))) {
            return None;
        }
        let had = self.declared.len();
        let names = Names {
            noted: self.fresh("noted", Type::Array(Box::new(Type::Int), 3 * MOST as usize)).into(),
            count: self.fresh("count", Type::Int).into(),
            most: self.fresh("most", Type::Int).into(),
            upto: self.fresh("upto", Type::Int).into(),
            far: self.fresh("far", Type::Int).into(),
        };
        let Some(body) = self.statements(body, inner, &names, 0, &[]) else {
            self.declared.truncate(had);
            return None;
        };
        Some(vec![
            IRNode::Assign { name: names.count.clone(), value: int(0) },
            IRNode::Assign { name: names.most.clone(), value: int(MOST) },
            IRNode::Assign { name: names.far.clone(), value: int(0) },
            IRNode::Loop { cond: Some(cond.clone()), body, step: step.clone() },
            self.done(inner, &names, false),
        ])
    }

    /// The inner loops among `nodes` and in their branches, of an outer one that changes `changed`.
    fn inner(&self, nodes: &[IRNode], changed: &[Name], found: &mut Vec<Inner>) {
        for node in nodes {
            match node {
                IRNode::If { then_branch, else_branch, .. } => {
                    self.inner(then_branch, changed, found);
                    self.inner(else_branch.as_deref().unwrap_or_default(), changed, found);
                }
                IRNode::Loop { cond: Some(Expr::Binary { left, op, right: limit }), .. } => {
                    if let Some((dst, value, counter, by)) = strike(node)
                        && let Expr::Unary { op: Token::Star, expr: at } = dst
                        && let Expr::Binary { left: items, op: Token::Plus, right: index } = &**at
                        && matches!(&**index, Expr::Variable(v) if v == counter)
                        && matches!(&**left, Expr::Variable(v) if v == counter)
                        && self.of_bytes(items)
                        && matches!(bare(items), Expr::Variable(v) if self.own.contains(v) && !changed.contains(v))
                        && self.own.contains(counter)
                        && self.plain(limit)
                        && steady(limit, &[counter.into()])
                        && self.plain(by)
                        && steady(by, &[counter.into()])
                    {
                        found.push(Inner {
                            items: (**items).clone(),
                            counter: counter.into(),
                            limit: (**limit).clone(),
                            inclusive: *op == Token::LessEqual,
                            by: by.clone(),
                            value: number(value).unwrap_or_default(),
                        });
                    }
                }
                _ => {}
            }
        }
    }

    /// Whether `e` is a pointer to bytes, by what it says itself.
    fn of_bytes(&self, e: &Expr) -> bool {
        match e {
            Expr::Cast { ty, .. } => to_bytes(ty),
            Expr::Variable(v) => self.bytes.contains(v),
            _ => false,
        }
    }

    /// Whether every variable in `e` is the function's own, none of whose addresses anything has.
    fn plain(&self, e: &Expr) -> bool {
        match e {
            Expr::Variable(v) => self.own.contains(v),
            Expr::Literal(_) => true,
            Expr::Binary { left, op: Token::Plus | Token::Minus | Token::Star, right } => self.plain(left) && self.plain(right),
            _ => false,
        }
    }

    /// Whether `v`, the inner loop's counter (or the variable it's copied to after it), is set in each round of `body`
    /// before anything reads it, and named nowhere else in the function.
    fn fresh_each_round(&self, body: &[IRNode], v: &str) -> bool {
        let here = mentions(body, v);
        if here == 0 {
            return false;
        }
        // (the list of statements that has them all, as deep as there's one)
        for node in body {
            if mentions(std::slice::from_ref(node), v) == here
                && let IRNode::If { cond, then_branch, else_branch } = node
            {
                let mut named = false;
                each_expr(&[IRNode::Eval(cond.clone())], &mut |e| named |= matches!(e, Expr::Variable(x) if x == v));
                let other = else_branch.as_deref().unwrap_or_default();
                return !named && if mentions(then_branch, v) == here { self.fresh_each_round(then_branch, v) } else { mentions(other, v) == here && self.fresh_each_round(other, v) };
            }
        }
        if mentions(&self.whole, v) != here {
            return false;
        }
        let Some(first) = body.iter().position(|n| mentions(std::slice::from_ref(n), v) != 0) else { return false };
        if !matches!(&body[first], IRNode::Assign { name, value } if name == v && !names(value, v)) {
            return false;
        }
        // (what it's copied to after the loop, in turn)
        body[first..].iter().all(|n| match n {
            IRNode::Assign { name, value: Expr::Variable(from) } if from == v && name != v => self.copied(name),
            _ => true,
        })
    }

    /// The same of `v`, which a counter is copied to, in the whole of the function.
    fn copied(&self, v: &str) -> bool {
        // (the innermost list of statements that names it everywhere it's named)
        fn list<'a>(nodes: &'a [IRNode], v: &str, all: usize) -> &'a [IRNode] {
            for node in nodes {
                let parts: Vec<&'a [IRNode]> = match node {
                    IRNode::If { then_branch, else_branch, .. } => vec![then_branch, else_branch.as_deref().unwrap_or_default()],
                    IRNode::Loop { body, step, .. } => vec![body, step],
                    _ => continue,
                };
                if let Some(part) = parts.into_iter().find(|p| mentions(p, v) == all) {
                    return list(part, v, all);
                }
            }
            nodes
        }
        let nodes = list(&self.whole, v, mentions(&self.whole, v));
        nodes.iter().find(|n| mentions(std::slice::from_ref(n), v) != 0).is_some_and(|n| matches!(n, IRNode::Assign { name, value } if name == v && !names(value, v)))
    }

    /// The indexes that `e` reads the array at, if it reads no other memory, calls nothing, and divides by nothing that may be
    /// 0: only by numbers and by `above`, variables known to be above it.
    fn reads(&self, e: &Expr, inner: &Inner, above: &[&str]) -> Option<Vec<Expr>> {
        match e {
            Expr::Literal(_) => Some(Vec::new()),
            Expr::Variable(v) => self.own.contains(v).then(Vec::new),
            Expr::Cast { expr, .. } | Expr::Unary { op: Token::Minus | Token::Tilde | Token::Bang, expr } => self.reads(expr, inner, above),
            Expr::Binary { left, op, right } => {
                let by = matches!(&**right, Expr::Variable(v) if above.contains(&v.as_str())) || number(right).is_some_and(|n| n != 0);
                if !by && matches!(op, Token::Slash | Token::Percent | Token::IntDiv) {
                    return None;
                }
                let mut found = self.reads(left, inner, above)?;
                found.extend(self.reads(right, inner, above)?);
                Some(found)
            }
            Expr::Unary { op: Token::Star, expr } => {
                let mut at = &**expr;
                while let Expr::Cast { expr, ty: Type::Pointer(to) } = at
                    && plain_size(to) == 1
                {
                    at = expr;
                }
                let Expr::Binary { left, op: Token::Plus, right } = at else { return None };
                if !same(bare(left), bare(&inner.items)) || !self.of_bytes(left) {
                    return None;
                }
                let index = match &**right {
                    Expr::Call { name, args } if name == INDEX_OF => args.first()?,
                    other => other,
                };
                self.plain(index).then(|| vec![index.clone()])
            }
            _ => None,
        }
    }

    /// What does what's noted, if anything is; with the rest of the outer loop to be done as written, if it `goes_on`.
    fn done(&self, inner: &Inner, names: &Names, goes_on: bool) -> IRNode {
        let bytes = |e: Expr| Expr::Cast { expr: Part::new(e), ty: Type::Pointer(Box::new(Type::U8)) };
        let mut then_branch = vec![IRNode::Call { name: STRIKES.into(), args: vec![bytes(bare(&inner.items).clone()), self.noted(names), var(&names.count), var(&names.far), int(inner.value)] }];
        if goes_on {
            then_branch.push(IRNode::Assign { name: names.count.clone(), value: int(0) });
            then_branch.push(IRNode::Assign { name: names.most.clone(), value: int(0) });
        }
        IRNode::If { cond: bin(var(&names.count), Token::Greater, int(0)), then_branch, else_branch: None }
    }

    fn noted(&self, names: &Names) -> Expr {
        Expr::Cast { expr: Part::new(Expr::Unary { op: Token::Ampersand, expr: Part::new(var(&names.noted)) }), ty: Type::Pointer(Box::new(Type::Int)) }
    }

    /// Statements `nodes` of the outer loop (in `depth` branches), as they are in one made so.
    fn statements(&self, nodes: &[IRNode], inner: &Inner, names: &Names, depth: usize, above: &[&str]) -> Option<Vec<IRNode>> {
        let is_it = |n: &IRNode| strike(n).is_some_and(|(dst, _, counter, _)| counter == inner.counter && matches!(dst, Expr::Unary { expr, .. } if matches!(&**expr, Expr::Binary { right, .. } if matches!(&**right, Expr::Variable(_)))));
        let mut out = Vec::new();
        let mut i = 0;
        while i < nodes.len() {
            let node = &nodes[i];
            i += 1;
            // (an index past the first piece has what's noted done before)
            let guarded = |e: &Expr, out: &mut Vec<IRNode>| -> Option<()> {
                for index in self.reads(e, inner, above)? {
                    let past = bin(bin(index, Token::Ampersand, int(-PIECE)), Token::BangEqual, int(0));
                    out.push(IRNode::If { cond: past, then_branch: vec![self.done(inner, names, true)], else_branch: None });
                }
                Some(())
            };
            match node {
                n if marker(n) => out.push(n.clone()),
                IRNode::VarDecl(locals) if locals.iter().all(|l| l.data.is_none()) => out.push(node.clone()),
                IRNode::Assign { name, value } if self.own.contains(name) && !above.contains(&name.as_str()) => {
                    guarded(value, &mut out)?;
                    out.push(node.clone());
                }
                // (a pointer that isn't null in the first round is none in the others)
                IRNode::Eval(Expr::Call { name, args }) if name == NONNULL && args.first().is_some_and(|a| same(bare(a), bare(&inner.items))) => out.push(node.clone()),
                IRNode::Eval(e) => {
                    guarded(e, &mut out)?;
                    out.push(node.clone());
                }
                IRNode::Break(0) => out.push(node.clone()),
                IRNode::Continue(0) => out.push(node.clone()),
                // the inner loop, and the rounds before it that `list_loops` does four at a time
                IRNode::If { .. } if nodes.get(i).is_some_and(is_it) && self.is_fours(node, inner) => {
                    self.nearer(&[node, &nodes[i]], inner, names, &mut out);
                    i += 1;
                }
                n if is_it(n) => self.nearer(&[n], inner, names, &mut out),
                IRNode::If { cond, then_branch, else_branch } => {
                    guarded(cond, &mut out)?;
                    // (what the test says is above 0 is, in the branch, if that changes it nowhere)
                    let mut more = above.to_vec();
                    if let Expr::Binary { left, op: Token::Greater, right } = cond
                        && let Expr::Variable(v) = &**left
                        && same(right, &int(0))
                        && self.own.contains(v)
                        && !given(then_branch, v)
                    {
                        more.push(v);
                    }
                    let then_branch = self.statements(then_branch, inner, names, depth + 1, &more)?;
                    let else_branch = match else_branch {
                        Some(e) => Some(self.statements(e, inner, names, depth + 1, above)?),
                        None => None,
                    };
                    out.push(IRNode::If { cond: cond.clone(), then_branch, else_branch });
                }
                // (the same loop with a check of each index, which may stop the program: with nothing noted left)
                IRNode::Loop { cond: Some(cond), body, step } if depth > 0 && self.reads(cond, inner, above).is_some_and(|r| r.is_empty()) => {
                    let mut stores = 0;
                    let all = body.iter().chain(step).all(|n| match n {
                        IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, value } => {
                            stores += 1;
                            matches!(bare(expr), Expr::Binary { left, op: Token::Plus, right } if same(bare(left), bare(&inner.items)) && self.of_bytes(left)
                                && matches!(&**right, Expr::Call { name, args } if name == INDEX_OF && args.first().is_some_and(|a| self.plain(a))))
                                && number(value) == Some(inner.value)
                        }
                        IRNode::Assign { name, value } => self.own.contains(name) && !above.contains(&name.as_str()) && self.plain(value),
                        n => marker(n),
                    });
                    if !all || stores != 1 {
                        return None;
                    }
                    out.push(self.done(inner, names, true));
                    out.push(node.clone());
                }
                _ => return None,
            }
        }
        Some(out)
    }

    /// Whether `node` is what `list_loops` puts before the inner loop: its rounds four at a time (see `by_fours`).
    fn is_fours(&self, node: &IRNode, inner: &Inner) -> bool {
        let IRNode::If { cond: Expr::Binary { op: Token::Less, .. }, then_branch, else_branch: None } = node else { return false };
        let Some((IRNode::Loop { cond: Some(Expr::Binary { left, op, right }), body, step }, before)) = then_branch.split_last() else { return false };
        let limited = matches!(&**left, Expr::Variable(v) if *v == inner.counter) && (*op == Token::LessEqual) == inner.inclusive;
        let given = |v: &Expr| before.iter().find_map(|n| matches!((n, v), (IRNode::Assign { name, .. }, Expr::Variable(v)) if name == v).then(|| if let IRNode::Assign { value, .. } = n { value } else { unreachable!() }));
        let times = |k: i64| bin(inner.by.clone(), Token::Star, int(k));
        // (up to three rounds short of the limit, by four)
        let most = given(right).is_some_and(|e| same(e, &bin(inner.limit.clone(), Token::Minus, times(3))));
        let by_four = matches!(&step[..], [IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } }] if *name == inner.counter && matches!(&**left, Expr::Variable(v) if *v == inner.counter) && given(right).is_some_and(|e| same(e, &times(4))));
        let stores = body.len() == 4
            && body.iter().enumerate().all(|(k, n)| {
                let IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, value } = n else { return false };
                let Expr::Binary { left, op: Token::Plus, right } = &**expr else { return false };
                let at = bare(left);
                number(value) == Some(inner.value)
                    && matches!(&**right, Expr::Variable(v) if *v == inner.counter)
                    && if k == 0 { same(at, bare(&inner.items)) } else { given(at).is_some_and(|e| matches!(bare(e), Expr::Binary { left, op: Token::Plus, right } if same(bare(left), bare(&inner.items)) && same(right, &times(k as i64)))) }
            });
        limited && most && by_four && stores && before.iter().all(|n| matches!(n, IRNode::Assign { name, .. } if self.own.contains(name)))
    }

    /// The inner loop, `parts` of it one after the other, up to the first piece's end, and where it would go on noted.
    fn nearer(&self, parts: &[&IRNode], inner: &Inner, names: &Names, out: &mut Vec<IRNode>) {
        // (not once there's no room for more, nor for places further apart than a piece is long; and where the last of them ends,
        // past the limit, is an int too)
        let both = |a: Expr, b: Expr| bin(a, Token::AndAnd, b);
        let limit = || inner.limit.clone();
        let near = both(bin(limit(), Token::GreaterEqual, int(BIG)), bin(limit(), Token::Less, int(i64::from(i32::MAX) - PIECE)));
        let room = both(bin(var(&names.count), Token::Less, var(&names.most)), bin(inner.by.clone(), Token::LessEqual, int(PIECE)));
        let last = if inner.inclusive { PIECE - 1 } else { PIECE };
        out.push(IRNode::Assign { name: names.upto.clone(), value: limit() });
        out.push(IRNode::If { cond: both(near, room), then_branch: vec![IRNode::Assign { name: names.upto.clone(), value: int(last) }], else_branch: None });
        for part in parts {
            let mut part = [(*part).clone()];
            exprs_mut(&mut part, &mut |e| limited(e, inner, &names.upto));
            out.extend(part);
        }
        let place = |more: Expr| Expr::Unary { op: Token::Star, expr: Part::new(bin(self.noted(names), Token::Plus, more)) };
        let first = bin(var(&names.count), Token::Star, int(3));
        let op = if inner.inclusive { Token::LessEqual } else { Token::Less };
        let end = if inner.inclusive { bin(limit(), Token::Plus, int(1)) } else { limit() };
        let then_branch = vec![
            IRNode::Store { dst: place(first.clone()), value: var(&inner.counter) },
            IRNode::Store { dst: place(bin(first.clone(), Token::Plus, int(1))), value: inner.by.clone() },
            IRNode::Store { dst: place(bin(first, Token::Plus, int(2))), value: end.clone() },
            IRNode::Assign { name: names.count.clone(), value: bin(var(&names.count), Token::Plus, int(1)) },
            IRNode::If { cond: bin(var(&names.far), Token::Less, end.clone()), then_branch: vec![IRNode::Assign { name: names.far.clone(), value: end }], else_branch: None },
        ];
        out.push(IRNode::If { cond: bin(var(&inner.counter), op, inner.limit.clone()), then_branch, else_branch: None });
    }
}

/// Whether `nodes` give variable `v` a value.
fn given(nodes: &[IRNode], v: &str) -> bool {
    let mut names = Vec::new();
    assigned(nodes, &mut names);
    names.iter().any(|n| n == v)
}

/// `e` without the casts around it.
fn bare(e: &Expr) -> &Expr {
    match e {
        Expr::Cast { expr, .. } => bare(expr),
        e => e,
    }
}

/// Whether `e` names variable `v`.
fn names(e: &Expr, v: &str) -> bool {
    let mut named = false;
    each_expr(&[IRNode::Eval(e.clone())], &mut |e| named |= matches!(e, Expr::Variable(x) if x == v));
    named
}

/// `e`, a part of the inner loop's or of its rounds by fours, with `upto` for its limit.
fn limited(e: &mut Expr, inner: &Inner, upto: &str) {
    let is_limit = |x: &Expr| same(x, &inner.limit);
    if let Expr::Binary { left, op, right } = e {
        let test = matches!(op, Token::Less | Token::LessEqual) && matches!(&**left, Expr::Variable(v) if *v == inner.counter);
        if test && is_limit(right) {
            **right = var(upto);
            return;
        }
        if *op == Token::Minus && is_limit(left) && same(right, &bin(inner.by.clone(), Token::Star, int(3))) {
            **left = var(upto);
            return;
        }
    }
    for c in children_mut(e) {
        limited(c, inner, upto);
    }
}
