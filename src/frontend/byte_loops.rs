//! Loops that go through two runs of bytes as long as they're the same, made to step over eight at
//! a time (`-O2`, `-O3`).
//!
//! `while i < n { if a[i] != b[i] { return false; } i += 1; }` (and `while i < n && a[i] == b[i] {
//! i += 1; }`, and as a `for`) does nothing but add to `i` where the bytes are the same. So before
//! it goes a loop that compares eight at a time and adds 8, and then, of the four to seven left,
//! the first four and the last four at once. The loop as written goes on from there: it finds
//! which byte differs, or the few left, and does what it does.
//!
//! The loop as written reads nothing after the first difference, and what's there may not be the
//! program's to read. But memory is a program's by whole pages, of 4096 bytes at least: eight
//! bytes that lie in the page of the first, which the loop does read, can be read. (The four to
//! seven left are in those eight.)

use super::{Expr, IRNode, Literal, Part, Token, Type};
use super::lower::NONNULL;
use super::types::{Ty, Types};

/// How two 64-bit numbers compare (see `runtime.sf`), below 0, 0 or above.
pub const WIDE_CMP: &str = "__sf_wide_cmp";

/// What a loop compares: the bytes at `a` and `b`, from number `i` up to `n`.
struct Same {
    a: Expr,
    b: Expr,
    i: Expr,
    n: Expr,
    /// the checks that neither is null
    checks: Vec<Expr>,
}

/// The loops of the program's functions `nodes` that compare bytes, with quicker ones before them.
pub fn byte_loops(nodes: &mut [IRNode], types: &Types) {
    for node in nodes {
        if let IRNode::Function { name, body, .. } = node
            && !name.starts_with("__sf_")
        {
            block(body, types);
        }
    }
}

fn block(nodes: &mut Vec<IRNode>, types: &Types) {
    let mut at = 0;
    while at < nodes.len() {
        let mut before = None;
        let (done, rest) = nodes.split_at_mut(at);
        match &mut rest[0] {
            IRNode::Loop { cond: Some(cond), body, step } => {
                before = same(cond, body, step, types).map(|same| {
                    let few = done.iter().rev().find(|n| written(n)).is_some_and(|n| few_left(n, &same));
                    quick(same, few)
                });
                if before.is_none() {
                    block(body, types);
                }
            }
            IRNode::Loop { cond: None, body, .. } => block(body, types),
            IRNode::If { then_branch, else_branch, .. } => {
                block(then_branch, types);
                if let Some(nodes) = else_branch {
                    block(nodes, types);
                }
            }
            _ => {}
        }
        if let Some(node) = before {
            nodes.insert(at, node);
            at += 1;
        }
        at += 1;
    }
}

/// Whether `node` is more than a mark of where a statement is.
fn written(node: &IRNode) -> bool {
    !matches!(node, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_)))
}

/// Whether fewer than 8 bytes are left after `node`: it's a loop that goes on while there are
/// that many (`while i + 8 <= n`, whose way out is there alone).
fn few_left(node: &IRNode, same: &Same) -> bool {
    fn leaves(nodes: &[IRNode], depth: usize) -> bool {
        nodes.iter().any(|n| match n {
            IRNode::Break(loops) => *loops >= depth,
            IRNode::Loop { body, step, .. } => leaves(body, depth + 1) || leaves(step, depth + 1),
            IRNode::If { then_branch, else_branch, .. } => leaves(then_branch, depth) || else_branch.as_ref().is_some_and(|nodes| leaves(nodes, depth)),
            _ => false,
        })
    }
    let is = |e: &Expr, wanted: &Expr| match (e, wanted) {
        (Expr::Variable(a), Expr::Variable(b)) => a == b,
        (Expr::Literal(Literal::Int(a)), Expr::Literal(Literal::Int(b))) => a == b,
        _ => false,
    };
    let IRNode::Loop { cond: Some(Expr::Binary { left, op: Token::LessEqual, right }), body, step } = node else { return false };
    let Expr::Binary { left: i, op: Token::Plus, right: by } = &**left else { return false };
    is(i, &same.i) && is(right, &same.n) && matches!(**by, Expr::Literal(Literal::Int(1..=8))) && !leaves(body, 0) && !leaves(step, 0)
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
    Some(Same { a, b, i: (**i).clone(), n: (**n).clone(), checks })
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

/// What goes before the loop; without the loop of eight bytes at a time if there are `few` left.
fn quick(Same { a, b, i, n, checks }: Same, few: bool) -> IRNode {
    let place = |p: &Expr| binary(p.clone(), Token::Plus, i.clone());
    let read = |place: Expr| Expr::Unary { op: Token::Star, expr: Part::new(Expr::Cast { expr: Part::new(place), ty: Type::Pointer(Box::new(Type::Int)) }) };
    let left = || binary(n.clone(), Token::Minus, i.clone());
    // (the eight bytes there are in one page)
    let whole = |p: &Expr| {
        let address = Expr::Cast { expr: Part::new(place(p)), ty: Type::Int };
        binary(binary(address, Token::Ampersand, int(4095)), Token::LessEqual, int(4088))
    };
    let alike = |at: &dyn Fn(&Expr) -> Expr| binary(read(at(&a)), Token::EqualEqual, read(at(&b)));
    // (64-bit numbers, as `lower` compares them: by where they are)
    let wide = |p: &Expr| Expr::Cast { expr: Part::new(place(p)), ty: Type::Pointer(Box::new(Type::Array(Box::new(Type::U8), 8))) };
    let eight = binary(Expr::Call { name: WIDE_CMP.to_string(), args: vec![wide(&a), wide(&b), int(0)] }, Token::EqualEqual, int(0));
    let last = |p: &Expr| binary(binary(p.clone(), Token::Plus, n.clone()), Token::Minus, int(4));
    let Expr::Variable(counter) = &i else { unreachable!("a counter is a variable") };
    let eights = IRNode::Loop {
        cond: Some(all(vec![binary(left(), Token::GreaterEqual, int(8)), whole(&a), whole(&b), eight])),
        body: vec![IRNode::Assign { name: counter.clone(), value: binary(i.clone(), Token::Plus, int(8)) }],
        step: Vec::new(),
    };
    // (4 to 7 left: with more, where a difference ended the loop above, those between wouldn't
    // be looked at)
    let some = binary(binary(left(), Token::Ampersand, int(-4)), Token::EqualEqual, int(4));
    let rest = IRNode::If {
        cond: all(vec![some.clone(), whole(&a), whole(&b), alike(&place), alike(&last)]),
        then_branch: vec![IRNode::Assign { name: counter.clone(), value: n.clone() }],
        else_branch: None,
    };
    // (`n - i` is what's left only where `i < n`: else it may be too far below 0 for an int)
    let any = binary(i.clone(), Token::Less, n.clone());
    let checks = checks.into_iter().map(IRNode::Eval);
    if few {
        IRNode::If { cond: all(vec![some, any]), then_branch: checks.chain([rest]).collect(), else_branch: None }
    } else {
        IRNode::If { cond: any, then_branch: checks.chain([eights, rest]).collect(), else_branch: None }
    }
}
