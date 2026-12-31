//! Texts built in loops: a loop that does nothing with a string but add to it (`text += c`,
//! `text += str(n)`, `text += ": "`) writes each piece at a place kept in a variable, which lives in
//! a register, up to a limit kept in another. What the string's block says of itself (how many bytes
//! and characters, the 0 after them) is written once, after the loop, rather than read and written
//! again for every piece, where each would wait for the one before.
//!
//! For string `s`, `at` is where its next byte goes and `end` where its room ends, both 0 while
//! that isn't known (`s` is short, or not only held here). A piece that doesn't fit, or isn't ASCII,
//! is added as anywhere else, `s` made whole first, and `at` and `end` worked out again.

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};

use super::optimize::visit;
use super::{Expr, IRNode, Literal, Local, Part, PrintArg, Token, Type};

/// The ways of adding to a string variable (`s = way(s, piece)`, see `lower`).
const ADDS: [&str; 4] = ["__sf_str_append_char", "__sf_str_append_int", "__sf_str_append_wide", "__sf_str_append"];

fn bytes() -> Type {
    Type::Pointer(Box::new(Type::U8))
}

fn var(name: &str) -> Expr {
    Expr::Variable(name.into())
}

fn int(n: i64) -> Expr {
    Expr::Literal(Literal::Int(n))
}

fn call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call { name: name.into(), args }
}

fn bin(left: Expr, op: Token, right: Expr) -> Expr {
    Expr::Binary { left: Part::new(left), op, right: Part::new(right) }
}

fn cast(e: Expr, ty: Type) -> Expr {
    Expr::Cast { expr: Part::new(e), ty }
}

fn nothing() -> Expr {
    cast(int(0), bytes())
}

fn assign(name: &str, value: Expr) -> IRNode {
    IRNode::Assign { name: name.into(), value }
}

fn when(cond: Expr, then_branch: Vec<IRNode>, else_branch: Option<Vec<IRNode>>) -> IRNode {
    IRNode::If { cond, then_branch, else_branch }
}

/// The string variable a statement adds to, if that's what it does.
fn adds(node: &IRNode) -> Option<&Name> {
    let IRNode::Assign { name, value: Expr::Call { name: way, args } } = node else { return None };
    (ADDS.contains(&way.as_str()) && matches!(args.first(), Some(Expr::Variable(v)) if v == name)).then_some(name)
}

/// The rounds from which a loop runs long enough for the shorter code to be made so too.
const LONG: i64 = 1000;

/// Whether loop `node` says it runs long: `i < 60000000`.
fn runs_long(node: &IRNode) -> bool {
    matches!(node, IRNode::Loop { cond: Some(Expr::Binary { op: Token::Less | Token::LessEqual, right, .. }), .. } if matches!(&**right, Expr::Literal(Literal::Int(n)) if *n >= LONG))
}

/// The program's functions in lowered program `nodes` with their loops that build texts made so (for the
/// shorter code, `small`, only those that say they run long).
pub fn builders(nodes: &mut [IRNode], small: bool) {
    crate::fast::parts_mut(nodes, |part| {
        for node in part {
            if let IRNode::Function { name, body, .. } = node
                && !super::runtime::is_runtime(name)
            {
                let mut made = 0;
                *body = loops(std::mem::take(body), name, &HashSet::default(), &mut made, small);
            }
        }
    });
}

/// `stmts` with each loop that builds texts made so, but for those in `done` (whose loop around has
/// it already).
fn loops(stmts: Vec<IRNode>, function: &str, done: &HashSet<Name>, made: &mut usize, small: bool) -> Vec<IRNode> {
    let mut out = Vec::with_capacity(stmts.len());
    for stmt in stmts {
        match stmt {
            IRNode::If { cond, then_branch, else_branch } => {
                let then_branch = loops(then_branch, function, done, made, small);
                let else_branch = else_branch.map(|b| loops(b, function, done, made, small));
                out.push(IRNode::If { cond, then_branch, else_branch });
            }
            IRNode::Loop { .. } => {
                let mut built: Vec<Name> = built_in(&stmt).into_iter().filter(|s| !done.contains(s)).collect();
                if small && !runs_long(&stmt) {
                    built.clear();
                }
                built.sort();
                let IRNode::Loop { cond, body, step } = stmt else { unreachable!() };
                let mut places: HashMap<Name, (Name, Name)> = HashMap::default();
                for s in &built {
                    *made += 1;
                    let (at, end) = (format!("{function}_.w{made}_var"), format!("{function}_.e{made}_var"));
                    out.push(IRNode::VarDecl([&at, &end].into_iter().map(|name| Local { name: name.as_str().into(), ty: bytes(), init: None, data: None }).collect()));
                    out.push(assign(&at, nothing()));
                    out.push(assign(&end, nothing()));
                    places.insert(s.clone(), (at.into(), end.into()));
                }
                let mut done = done.clone();
                done.extend(built.iter().cloned());
                let body = added(loops(body, function, &done, made, small), &places, function, made);
                let step = added(step, &places, function, made);
                out.push(IRNode::Loop { cond, body, step });
                for s in &built {
                    out.push(close(s, &places[s].0));
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// The string variables loop `node` does nothing with but add to them. (None if it goes on from
/// inside another loop around it, past what follows it.)
fn built_in(node: &IRNode) -> Vec<Name> {
    let mut names: HashMap<Name, usize> = HashMap::default();
    let mut other: HashSet<Name> = HashSet::default();
    let mut mentions: HashMap<Name, usize> = HashMap::default();
    visit(
        std::slice::from_ref(node),
        &mut |n| match n {
            IRNode::Assign { name, .. } => match adds(n) {
                Some(s) => *names.entry(s.clone()).or_default() += 1,
                None => {
                    other.insert(name.clone());
                }
            },
            IRNode::VarDecl(locals) => other.extend(locals.iter().map(|l| l.name.clone())),
            IRNode::Print { args, .. } => other.extend(args.iter().filter_map(|a| if let PrintArg::Variable(v) = a { Some(v.clone()) } else { None })),
            _ => {}
        },
        &mut |e| {
            if let Expr::Variable(v) = e {
                *mentions.entry(v.clone()).or_default() += 1;
            }
        },
    );
    if names.is_empty() || leaves(std::slice::from_ref(node), 0) {
        return Vec::new();
    }
    names.into_iter().filter(|(s, n)| !other.contains(s) && mentions.get(s) == Some(n)).map(|(s, _)| s).collect()
}

/// Whether a `break` or `continue` in `nodes`, inside `depth` loops, goes to a loop around them all.
fn leaves(nodes: &[IRNode], depth: usize) -> bool {
    nodes.iter().any(|n| match n {
        IRNode::Break(k) | IRNode::Continue(k) => *k >= depth,
        IRNode::Loop { body, step, .. } => leaves(body, depth + 1) || leaves(step, depth + 1),
        IRNode::If { then_branch, else_branch, .. } => leaves(then_branch, depth) || else_branch.as_deref().is_some_and(|b| leaves(b, depth)),
        _ => false,
    })
}

/// String `s` made whole: its sizes and the 0 after it, if `at` is where its next byte would go.
fn close(s: &str, at: &str) -> IRNode {
    when(bin(var(at), Token::BangEqual, nothing()), vec![IRNode::Call { name: ("__sf_str_close").into(), args: vec![var(s), var(at)] }], None)
}

/// `stmts` with each piece added to a string of `places` written where its next byte goes.
fn added(stmts: Vec<IRNode>, places: &HashMap<Name, (Name, Name)>, function: &str, made: &mut usize) -> Vec<IRNode> {
    let mut out = Vec::with_capacity(stmts.len());
    for stmt in stmts {
        match stmt {
            IRNode::If { cond, then_branch, else_branch } => {
                let then_branch = added(then_branch, places, function, made);
                let else_branch = else_branch.map(|b| added(b, places, function, made));
                out.push(IRNode::If { cond, then_branch, else_branch });
            }
            IRNode::Loop { cond, body, step } => {
                let body = added(body, places, function, made);
                let step = added(step, places, function, made);
                out.push(IRNode::Loop { cond, body, step });
            }
            stmt => match adds(&stmt).and_then(|s| places.get(s)) {
                Some((at, end)) => piece(stmt, at, end, function, made, &mut out),
                None => out.push(stmt),
            },
        }
    }
    out
}

/// The least and the greatest that whole number `e` can be, if that's seen from how it's made, whatever its variables hold
/// and of whatever type: `97 + x % 26` is 72 to 122 (and, `x` never below 0, 97 at least). Of a number that wraps
/// round on the way, what's left of it in 32 bits.
fn range(e: &Expr) -> Option<(i64, i64)> {
    const FAR: i64 = 1 << 20;
    let near = |(least, most): (i64, i64)| (least >= -FAR && most <= FAR).then_some((least, most));
    match e {
        Expr::Literal(Literal::Int(n)) => near((*n, *n)),
        Expr::Literal(Literal::Char(n)) => near((i64::from(*n), i64::from(*n))),
        Expr::At { expr, .. } => range(expr),
        Expr::Cast { expr, ty } => match ty {
            Type::Int | Type::U32 | Type::Char | Type::I64 | Type::U64 => range(expr),
            // (what's the same in a byte, signed or not)
            Type::U8 | Type::I8 | Type::U16 | Type::I16 => range(expr).filter(|(least, most)| *least >= 0 && *most < 128),
            _ => None,
        },
        Expr::Binary { left, op, right } => match (op, &**right) {
            // (of either sign, as what's divided)
            (Token::Percent, Expr::Literal(Literal::Int(n @ 1..=FAR))) => Some((1 - n, n - 1)),
            (Token::Ampersand, Expr::Literal(Literal::Int(n @ 0..=FAR))) => Some((0, *n)),
            (Token::Plus, _) => range(left).zip(range(right)).and_then(|(a, b)| near((a.0 + b.0, a.1 + b.1))),
            (Token::Minus, _) => range(left).zip(range(right)).and_then(|(a, b)| near((a.0 - b.1, a.1 - b.0))),
            _ => None,
        },
        // (what's left over of a 64-bit number divided by one written: its lower half, read as an int)
        Expr::Unary { op: Token::Star, expr } => match &**expr {
            Expr::Cast { expr, ty: Type::Pointer(to) } if matches!(**to, Type::Int | Type::U32) => match &**expr {
                Expr::Call { name, args } if name == "__sf_wide_div" => match &args[..] {
                    [_, Expr::Call { name: number, args: by }, _, _, Expr::Literal(Literal::Int(1)), ..] if number == "__sf_wide_set" => match by[..] {
                        [_, Expr::Literal(Literal::Int(n @ 1..=FAR)), Expr::Literal(Literal::Int(0))] => Some((1 - n, n - 1)),
                        _ => None,
                    },
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        },
        Expr::Ternary { then, otherwise, .. } => range(then).zip(range(otherwise)).map(|(a, b)| (a.0.min(b.0), a.1.max(b.1))),
        _ => None,
    }
}

/// Statement `stmt`, which adds a piece to a string, writing it at `at` if it fits before `end`.
fn piece(stmt: IRNode, at: &str, end: &str, function: &str, made: &mut usize, out: &mut Vec<IRNode>) {
    let IRNode::Assign { name: s, value: Expr::Call { name: way, mut args } } = stmt else { unreachable!("see `adds`") };
    // (what's added is worked out once)
    *made += 1;
    let what = format!("{function}_.p{made}_var");
    let ty = match way.as_str() {
        "__sf_str_append" => bytes(),
        "__sf_str_append_wide" => Type::U64,
        _ => Type::Int,
    };
    // (a character seen to be ASCII: nothing to ask of it)
    let ascii = way == "__sf_str_append_char" && range(&args[1]).is_some_and(|(least, most)| least >= 0 && most < 128);
    let simple = matches!(args[1], Expr::Literal(_)) || way == "__sf_str_append_wide";
    if !simple {
        out.push(IRNode::VarDecl(vec![Local { name: what.as_str().into(), ty, init: None, data: None }]));
        out.push(assign(&what, std::mem::replace(&mut args[1], var(&what))));
    }
    let given = args[1].clone();
    // the place after the piece, once it's written there; 0 if it couldn't be
    let next = format!("{function}_.n{made}_var");
    let character = way == "__sf_str_append_char";
    let written = match way.as_str() {
        "__sf_str_append_int" => call("__sf_str_write_int", vec![var(at), var(end), given.clone()]),
        "__sf_str_append_wide" => call("__sf_str_write_wide", vec![var(at), var(end), given.clone(), args[2].clone()]),
        _ => call("__sf_str_write", vec![var(at), var(end), given.clone()]),
    };
    // (one function for each kind of piece, not put in place of its calls: a loop comes to it when the room is full)
    args.insert(1, var(at));
    let otherwise = vec![
        IRNode::Assign { name: s.clone(), value: Expr::Call { name: format!("{}_slow", way.replace("__sf_str_append", "__sf_str_built")).into(), args } },
        assign(at, call("__sf_str_open", vec![var(&s)])),
        assign(end, call("__sf_str_open_end", vec![var(&s), var(at)])),
    ];
    // (a character: one byte, or it isn't written)
    if character {
        let fits = if ascii { bin(var(at), Token::Less, var(end)) } else { call("__sf_str_fits_char", vec![var(at), var(end), given.clone()]) };
        let write = vec![IRNode::Store { dst: var(at), value: cast(given, Type::U8) }, assign(at, bin(var(at), Token::Plus, int(1)))];
        out.push(when(fits, write, Some(otherwise)));
        return;
    }
    out.push(IRNode::VarDecl(vec![Local { name: next.as_str().into(), ty: bytes(), init: None, data: None }]));
    out.push(assign(&next, written));
    out.push(when(bin(var(&next), Token::BangEqual, nothing()), vec![assign(at, var(&next))], Some(otherwise)));
}
