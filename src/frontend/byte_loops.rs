//! Loops that go through two runs of bytes as long as they're the same, made to step over sixteen
//! at a time (`-O2`, `-O3`).
//!
//! `while i < n { if a[i] != b[i] { return false; } i += 1; }` (and `while i < n && a[i] == b[i] {
//! i += 1; }`, and as a `for`) does nothing but add to `i` where the bytes are the same. So once a
//! round has found one the same, it goes over as many of the next sixteen as are, all looked at at
//! once. The loop as written goes on from there: it finds which byte differs, and does what it does.
//! Two that differ in their first byte cost no more than before.
//!
//! Where a loop of eight bytes at a time as written by hand (`while i + 8 <= n { if *((a + i) as
//! *u64) != *((b + i) as *u64) { return false; } i += 8; }`) stands before it, neither is gone
//! through if it's sixteen bytes or fewer and they're the same: only one jump then depends on `n`.
//!
//! The loop as written reads nothing after the first difference, and what's there may not be the
//! program's to read. But memory is a program's by whole pages, of 4096 bytes at least: sixteen
//! bytes that lie in the page of the first, which the loop does read, can be read.

use super::{Expr, IRNode, Literal, Part, Token, Type};
use super::lower::NONNULL;
use super::types::{Ty, Types};
use super::within::{LOOP, Within};

/// How two 64-bit numbers compare (see `runtime.sf`), below 0, 0 or above.
pub const WIDE_CMP: &str = "__sf_wide_cmp";

/// How many of the sixteen bytes at two places are the same before the first that differs, or the
/// number it's told if that's less (see `runtime.sf`).
pub const ALIKE: &str = "__sf_alike";

/// What a loop compares: the bytes at `a` and `b`, from number `i` up to `n`.
struct Same {
    a: Expr,
    b: Expr,
    i: Expr,
    n: Expr,
}

/// The loops of the program's functions `nodes` that compare bytes, with quicker ones before them.
pub fn byte_loops(nodes: &mut [IRNode], within: &Within, types: &Types) {
    super::optimize::on_threads(nodes, types, |types, part| {
        for node in part {
            if let IRNode::Function { name, body, .. } = node
                && !name.starts_with("__sf_")
                && within.has(name, LOOP)
            {
                block(body, types);
            }
        }
        false
    });
}

fn block(nodes: &mut Vec<IRNode>, types: &Types) {
    let mut at = 0;
    while at < nodes.len() {
        let mut from = None;
        let (done, rest) = nodes.split_at_mut(at);
        match &mut rest[0] {
            IRNode::Loop { cond: Some(cond), body, step } => match same(cond, body, step, types) {
                Some(same) => {
                    // (a loop's own step is taken to be all that changes its counter)
                    body.append(step);
                    body.push(over(&same));
                    from = done.iter().rposition(written).filter(|k| eights(&done[*k], &same)).map(|k| (k, same));
                }
                None => block(body, types),
            },
            IRNode::Loop { cond: None, body, .. } => block(body, types),
            IRNode::If { then_branch, else_branch, .. } => {
                block(then_branch, types);
                if let Some(nodes) = else_branch {
                    block(nodes, types);
                }
            }
            _ => {}
        }
        // (the two loops only where they aren't the same, or there's more)
        if let Some((k, same)) = from {
            let loops = nodes.drain(k..=at).collect();
            nodes.insert(k, at_once(&same, loops));
            at = k;
        }
        at += 1;
    }
}

/// Whether `node` is more than a mark of where a statement is.
fn written(node: &IRNode) -> bool {
    !matches!(node, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_)))
}

/// Whether the loop `node` compares the same two of `same`, eight bytes at a time.
fn eights(node: &IRNode, same: &Same) -> bool {
    let is = |e: &Expr, wanted: &Expr| match (e, wanted) {
        (Expr::Variable(a), Expr::Variable(b)) => a == b,
        (Expr::Literal(Literal::Int(a)), Expr::Literal(Literal::Int(b))) => a == b,
        _ => false,
    };
    // (`i + 8`)
    let further = |e: &Expr| matches!(e, Expr::Binary { left, op: Token::Plus, right } if is(left, &same.i) && matches!(**right, Expr::Literal(Literal::Int(8))));
    let place = |e: &Expr, p: &Expr| matches!(e, Expr::Cast { expr, .. } if matches!(&**expr, Expr::Binary { left, op: Token::Plus, right } if is(left, p) && is(right, &same.i)));
    let IRNode::Loop { cond: Some(Expr::Binary { left, op: Token::LessEqual, right }), body, step } = node else { return false };
    let check = |n: &IRNode| matches!(n, IRNode::Eval(Expr::Call { name, args }) if name == NONNULL && args.first().is_some_and(|p| is(p, &same.a) || is(p, &same.b)));
    let nodes: Vec<&IRNode> = body.iter().chain(step).filter(|n| written(n)).skip_while(|n| check(n)).collect();
    // (what it does where eight differ doesn't matter: it's gone through as written then)
    let [IRNode::If { cond: test, else_branch: None, .. }, IRNode::Assign { name, value }] = &nodes[..] else { return false };
    let Some((Expr::Call { name: compare, args }, Expr::Literal(Literal::Int(0)))) = equal(test, &Token::BangEqual) else { return false };
    let both = matches!(&args[..], [x, y, _] if (place(x, &same.a) && place(y, &same.b)) || (place(x, &same.b) && place(y, &same.a)));
    further(left) && is(right, &same.n) && compare == WIDE_CMP && both && is(&Expr::Variable(name.clone()), &same.i) && further(value)
}

/// `loops`, which compare the two of `same`, gone through only if there are more than sixteen bytes
/// or some differ.
fn at_once(same: &Same, loops: Vec<IRNode>) -> IRNode {
    let Expr::Variable(counter) = &same.i else { unreachable!("a counter is a variable") };
    // (a null pointer is told of by the loops, and only if there's a byte to compare)
    let there = |p: &Expr| binary(p.clone(), Token::BangEqual, int(0));
    let some = binary(same.i.clone(), Token::Less, same.n.clone());
    // (what's left as an unsigned number: from far below 0, more than an int holds)
    let more = Expr::Call { name: ("__sf_u32_less").into(), args: vec![alike(same, int(16)), left(same)] };
    let whole = vec![some, there(&same.a), there(&same.b), in_page(&same.a, same), in_page(&same.b, same), binary(more, Token::EqualEqual, int(0))];
    IRNode::If { cond: all(whole), then_branch: vec![IRNode::Assign { name: counter.clone(), value: same.n.clone() }], else_branch: Some(loops) }
}

/// What the loop compares, if it does nothing but add 1 to its counter where two bytes are the same.
fn same(cond: &Expr, body: &[IRNode], step: &[IRNode], types: &Types) -> Option<Same> {
    // (beside the checks that the pointers aren't null)
    let mut checks: Vec<Expr> = Vec::new();
    let mut nodes: Vec<&IRNode> = Vec::new();
    for node in body.iter().chain(step).filter(|n| written(n)) {
        match node {
            IRNode::Eval(check @ Expr::Call { name, .. }) if name == NONNULL && nodes.is_empty() => checks.push(check.clone()),
            _ => nodes.push(node),
        }
    }
    // (`i < n && a[i] == b[i]`, or the difference in the body)
    let (counted, compared, next) = match (cond, &nodes[..]) {
        (Expr::Binary { left, op: Token::AndAnd, right }, [next]) => (&**left, equal(right, &Token::EqualEqual)?, next),
        (cond, [IRNode::If { cond: test, then_branch, else_branch: None }, next]) if matches!(then_branch.last(), Some(IRNode::Return(_) | IRNode::Break(_))) => (cond, equal(test, &Token::BangEqual)?, next),
        _ => return None,
    };
    let Expr::Binary { left: i, op: Token::Less, right: n } = counted else { return None };
    let Expr::Variable(counter) = &**i else { return None };
    let IRNode::Assign { name, value: Expr::Binary { left: from, op: Token::Plus, right: by } } = next else { return None };
    if name != counter || !matches!(&**from, Expr::Variable(v) if v == counter) || !matches!(**by, Expr::Literal(Literal::Int(1))) || types.var(counter) != Ty::Int {
        return None;
    }
    match &**n {
        Expr::Variable(limit) if types.var(limit) == Ty::Int && limit != counter => {}
        Expr::Literal(Literal::Int(limit)) if *limit >= 4 => {}
        _ => return None,
    }
    let mut byte = |e: &Expr| -> Option<Expr> {
        let Expr::Unary { op: Token::Star, expr } = e else { return None };
        let Expr::Binary { left: pointer, op: Token::Plus, right: index } = &**expr else { return None };
        let index = match &**index {
            Expr::Bounds { index, .. } => index,
            other => other,
        };
        let pointer = match &**pointer {
            Expr::Call { name, args } if name == NONNULL => {
                checks.push((**pointer).clone());
                args.first()?
            }
            other => other,
        };
        let Expr::Variable(p) = pointer else { return None };
        let bytes = matches!(types.var(p), Ty::Ptr(to) if matches!(*to, Ty::U8 | Ty::I8));
        (bytes && matches!(index, Expr::Variable(v) if v == counter)).then(|| pointer.clone())
    };
    let (a, b) = (byte(compared.0)?, byte(compared.1)?);
    // (the loop's step comes to stand in its body: nothing may go on to it from within)
    if let Some(IRNode::If { then_branch, .. }) = nodes.first()
        && goes_on(then_branch)
    {
        return None;
    }
    // (where the two that differ are looked at again, `return a[i] < b[i];`, it's which comes first
    // that's asked, as when sorting: most differ in the first byte or two)
    if let Some(IRNode::If { then_branch, .. }) = nodes.first() {
        let mut again = false;
        super::operators::each_expr(then_branch, &mut |e| again |= matches!(e, Expr::Unary { op: Token::Star, .. }));
        if again {
            return None;
        }
    }
    let known = |check: &Expr| matches!(check, Expr::Call { args, .. } if matches!(args.first(), Some(Expr::Variable(v)) if [&a, &b].iter().any(|p| matches!(p, Expr::Variable(p) if p == v))));
    if !checks.iter().all(known) {
        return None;
    }
    Some(Same { a, b, i: (**i).clone(), n: (**n).clone() })
}

/// Whether a `continue` is anywhere in `nodes`.
fn goes_on(nodes: &[IRNode]) -> bool {
    nodes.iter().any(|n| match n {
        IRNode::Continue(_) => true,
        IRNode::Loop { body, step, .. } => goes_on(body) || goes_on(step),
        IRNode::If { then_branch, else_branch, .. } => goes_on(then_branch) || else_branch.as_ref().is_some_and(|nodes| goes_on(nodes)),
        _ => false,
    })
}

/// The two sides of comparison `e`, if its operator is `wanted`.
fn equal<'e>(e: &'e Expr, wanted: &Token) -> Option<(&'e Expr, &'e Expr)> {
    match e {
        Expr::Binary { left, op, right } if op == wanted => Some((left, right)),
        _ => None,
    }
}

fn int(n: i64) -> Expr {
    Expr::Literal(Literal::Int(n))
}

fn binary(left: Expr, op: Token, right: Expr) -> Expr {
    Expr::Binary { left: Part::new(left), op, right: Part::new(right) }
}

fn all(tests: Vec<Expr>) -> Expr {
    tests.into_iter().reduce(|a, b| binary(a, Token::AndAnd, b)).expect("a test")
}

/// Where in `p` the counter is.
fn place(p: &Expr, same: &Same) -> Expr {
    binary(p.clone(), Token::Plus, same.i.clone())
}

/// How many bytes are left.
fn left(same: &Same) -> Expr {
    binary(same.n.clone(), Token::Minus, same.i.clone())
}

/// How many of the next sixteen are the same, or `most` if that's less.
fn alike(same: &Same, most: Expr) -> Expr {
    Expr::Call { name: ALIKE.into(), args: vec![place(&same.a, same), place(&same.b, same), most] }
}

/// Whether the sixteen bytes there are in one page: 16 further on isn't in the first 16 of the next
/// one. (Those that end where the page does are taken not to be: one place of 4096.)
fn in_page(p: &Expr, same: &Same) -> Expr {
    let further = Expr::Cast { expr: Part::new(binary(place(p, same), Token::Plus, int(16))), ty: Type::Int };
    binary(binary(further, Token::Ampersand, int(4080)), Token::BangEqual, int(0))
}

/// What goes at the end of a round, `i` one more by then: as many of the next sixteen gone over as
/// are the same.
fn over(same: &Same) -> IRNode {
    let Expr::Variable(counter) = &same.i else { unreachable!("a counter is a variable") };
    // (none left, or more than an int holds: from far below 0)
    let some = binary(left(same), Token::Greater, int(0));
    let further = binary(same.i.clone(), Token::Plus, alike(same, left(same)));
    IRNode::If { cond: all(vec![some, in_page(&same.a, same), in_page(&same.b, same)]), then_branch: vec![IRNode::Assign { name: counter.clone(), value: further }], else_branch: None }
}
