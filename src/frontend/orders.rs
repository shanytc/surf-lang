//! A program's own order of two values, each language's way, read as a rule that says which of the two goes first:
//! Rust's `v.sort_by(|a, b| b.age.cmp(&a.age).then(a.name.cmp(&b.name)))`, JavaScript's `v.sort((a, b) => a.x - b.x || a.y - b.y)`,
//! Java's `v.sort(Comparator.comparing(p -> p.age).reversed())` and `Collections.sort(v, F)`, C#'s `v.Sort((a, b) =>
//! b.CompareTo(a))` and `v.OrderBy(p => p.age).ThenBy(p => p.name)`, Go's `sort.Slice(v, func(i, j int) bool { ... })` and
//! `slices.SortFunc(v, F)`, Python's `v.sort(key=cmp_to_key(F))`. All are `v.sort_less(|a, b| ...)`, the rule
//! being as short as it can: `a.x < b.x || !(b.x < a.x) && a.y < b.y`, which a sort may need no comparing for (see `rules`).
//! An order that's no such thing is asked as it is: `F(a, b) < 0`.
//!
//! And Rust's `a.cmp(&b)` with its `Ordering`, Java's `Integer.compare(a, b)`, Go's `cmp.Compare(a, b)`, anywhere (see
//! `orders.sf`).

use crate::frontend::names::Name;
use super::algorithms::{call, declares, is, method, values, word, Imports, Tok};
use super::token::Token;
use crate::diagnostics::Span;

/// How two values are put in order, as what's written says.
enum Order {
    /// one of theirs against the other's: `a.x.cmp(&b.x)`, `a.x - b.x`
    By(Vec<Tok>, Vec<Tok>),
    Turned(Box<Order>),
    /// the second where they're the same by the first
    Then(Box<Order>, Box<Order>),
    If(Vec<Tok>, Box<Order>, Box<Order>),
    /// the same for any two: below 0, the first goes first
    Always(i32),
    /// a value that's below 0, or `Ordering::Less` if `named`, where the first goes first
    Other { value: Vec<Tok>, named: bool },
}

/// Whether the first goes before the second: for any two, for none, or where the tokens say.
#[derive(Clone)]
enum Before {
    Yes,
    No,
    Where(Vec<Tok>),
}

fn name(w: &str, at: Span) -> Tok {
    (Token::Identifier(w.into()), at)
}

fn at_of(e: &[Tok]) -> Span {
    e.first().map_or(Span::new(0, 0), |t| t.1)
}

/// `(e)`, but for one word or `a.b.c`.
fn grouped(e: &[Tok]) -> Vec<Tok> {
    if e.iter().all(|(t, _)| matches!(t, Token::Identifier(_) | Token::Dot | Token::NumberLiteral(_))) {
        return e.to_vec();
    }
    let at = at_of(e);
    let mut out = vec![(Token::LParen, at)];
    out.extend(e.iter().cloned());
    out.push((Token::RParen, at));
    out
}

fn joined(x: &[Tok], op: Token, y: &[Tok]) -> Vec<Tok> {
    let mut out = grouped(x);
    out.push((op, at_of(x)));
    out.extend(grouped(y));
    out
}

fn not(x: &[Tok]) -> Vec<Tok> {
    let at = at_of(x);
    let mut out = vec![(Token::Bang, at), (Token::LParen, at)];
    out.extend(x.iter().cloned());
    out.push((Token::RParen, at));
    out
}

impl Order {
    /// Whether the first goes first (`turned`: the second).
    fn before(&self, turned: bool) -> Before {
        use Before::{No, Where, Yes};
        match self {
            Order::By(p, q) => Where(if turned { joined(q, Token::Less, p) } else { joined(p, Token::Less, q) }),
            Order::Turned(o) => o.before(!turned),
            Order::Always(n) => {
                if (if turned { -n } else { *n }) < 0 {
                    Yes
                } else {
                    No
                }
            }
            Order::Then(first, then) => {
                let rest = match (first.before(!turned), then.before(turned)) {
                    (Yes, _) | (_, No) => No,
                    (No, rest) => rest,
                    (Where(after), Yes) => Where(not(&after)),
                    (Where(after), Where(rest)) => Where(joined(&not(&after), Token::AndAnd, &rest)),
                };
                match (first.before(turned), rest) {
                    (Yes, _) | (_, Yes) => Yes,
                    (No, rest) => rest,
                    (first, No) => first,
                    (Where(first), Where(rest)) => Where(joined(&first, Token::OrOr, &rest)),
                }
            }
            Order::If(cond, then, otherwise) => match (then.before(turned), otherwise.before(turned)) {
                (Yes, Yes) => Yes,
                (No, No) => No,
                (Yes, No) => Where(cond.clone()),
                (No, Yes) => Where(not(cond)),
                (Yes, Where(y)) => Where(joined(cond, Token::OrOr, &y)),
                (No, Where(y)) => Where(joined(&not(cond), Token::AndAnd, &y)),
                (Where(x), Yes) => Where(joined(&not(cond), Token::OrOr, &x)),
                (Where(x), No) => Where(joined(cond, Token::AndAnd, &x)),
                (Where(x), Where(y)) => {
                    let mut out = joined(cond, Token::Question, &x);
                    out.push((Token::Colon, at_of(cond)));
                    out.extend(grouped(&y));
                    Where(out)
                }
            },
            Order::Other { value, named } => {
                let at = at_of(value);
                let than = match (named, turned) {
                    (true, turned) => vec![name("Ordering", at), (Token::ColonColon, at), name(if turned { "Greater" } else { "Less" }, at)],
                    (false, _) => vec![(Token::NumberLiteral(("0").into()), at)],
                };
                let mut out = grouped(value);
                out.push((if *named { Token::EqualEqual } else if turned { Token::Greater } else { Token::Less }, at));
                out.extend(than);
                Where(out)
            }
        }
    }

    /// The rule as tokens.
    fn rule(&self, at: Span) -> Vec<Tok> {
        match self.before(false) {
            Before::Yes => vec![name("true", at)],
            Before::No => vec![name("false", at)],
            Before::Where(e) => e,
        }
    }
}

/// Whether a value may end with `t` (so that a `-` after it takes away, and doesn't turn a sign round).
fn ends_value(t: &Token) -> bool {
    match t {
        Token::Identifier(w) => !matches!(w.as_str(), "return" | "else" | "in" | "and" | "or" | "not"),
        Token::NumberLiteral(_) | Token::StringLiteral(_) | Token::CharLiteral(_) | Token::RParen | Token::RBracket => true,
        _ => false,
    }
}

/// The places in `e` that aren't inside brackets.
fn top(e: &[Tok]) -> Vec<usize> {
    let mut depth = 0i32;
    let mut out = Vec::new();
    for (k, (t, _)) in e.iter().enumerate() {
        match t {
            Token::LParen | Token::LBracket | Token::LBrace => {
                if depth == 0 {
                    out.push(k);
                }
                depth += 1;
            }
            Token::RParen | Token::RBracket | Token::RBrace => {
                depth -= 1;
                if depth == 0 {
                    out.push(k);
                }
            }
            _ if depth == 0 => out.push(k),
            _ => {}
        }
    }
    out
}

/// Where the bracket opened at `open` closes.
fn closes(e: &[Tok], open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (k, (t, _)) in e.iter().enumerate().skip(open) {
        match t {
            Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
            Token::RParen | Token::RBracket | Token::RBrace => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether `x` and `y` are written the same.
fn same(x: &[Tok], y: &[Tok]) -> bool {
    x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p.0 == q.0)
}

/// `e` without the `&` it may begin with, or brackets around all of it.
fn plain(mut e: &[Tok]) -> &[Tok] {
    loop {
        if is(e, 0, &Token::Ampersand) {
            e = &e[1..];
            if word(e, 0) == Some("mut") {
                e = &e[1..];
            }
        } else if is(e, 0, &Token::LParen) && closes(e, 0) == Some(e.len() - 1) && !top(&e[1..e.len() - 1]).iter().any(|&k| e[k + 1].0 == Token::Comma) {
            e = &e[1..e.len() - 1];
        } else {
            return e;
        }
    }
}

/// The two sides of a comparison: (the one said to be less, the other), for `<` and `>` alone.
fn compared(cond: &[Tok]) -> Option<(Vec<Tok>, Vec<Tok>)> {
    let cond = plain(cond);
    let places = top(cond);
    let mut ops = places.iter().filter(|&&k| matches!(cond[k].0, Token::Less | Token::Greater | Token::LessEqual | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual | Token::AndAnd | Token::OrOr | Token::Question));
    let (&k, None) = (ops.next()?, ops.next()) else { return None };
    let (p, q) = (plain(&cond[..k]).to_vec(), plain(&cond[k + 1..]).to_vec());
    match cond[k].0 {
        Token::Less => Some((p, q)),
        Token::Greater => Some((q, p)),
        _ => None,
    }
}

/// How `e` puts two values in order. `named`: what gives an order gives an `Ordering`, not a number.
fn order(e: &[Tok], named: bool) -> Order {
    let e = plain(e);
    let other = || Order::Other { value: e.to_vec(), named };
    let places = top(e);
    if e.is_empty() {
        return other();
    }
    let boxed = |e: &[Tok]| Box::new(order(e, named));
    // `c ? x : y`
    if let Some(n) = places.iter().position(|&k| e[k].0 == Token::Question) {
        let mut open = 0;
        let colon = places[n + 1..].iter().find(|&&k| {
            match e[k].0 {
                Token::Question => open += 1,
                Token::Colon if open == 0 => return true,
                Token::Colon => open -= 1,
                _ => {}
            }
            false
        });
        let Some(&colon) = colon else { return other() };
        return choice(&e[..places[n]], order(&e[places[n] + 1..colon], named), order(&e[colon + 1..], named), named);
    }
    // `if c { x } else { y }`
    if word(e, 0) == Some("if") {
        let Some(&open) = places.iter().find(|&&k| e[k].0 == Token::LBrace) else { return other() };
        let Some(close) = closes(e, open) else { return other() };
        if word(e, close + 1) != Some("else") {
            return other();
        }
        let rest = &e[close + 2..];
        let rest = if is(rest, 0, &Token::LBrace) && closes(rest, 0) == Some(rest.len() - 1) { &rest[1..rest.len() - 1] } else { rest };
        let then = &e[open + 1..close];
        if [then, rest].iter().any(|part| part.is_empty() || top(part).iter().any(|&k| part[k].0 == Token::SemiColon)) {
            return other();
        }
        return choice(&e[1..open], order(then, named), order(rest, named), named);
    }
    // `match first { Ordering::Equal => then, other => other }`
    if word(e, 0) == Some("match") {
        return matched(e, named).unwrap_or_else(other);
    }
    // (JavaScript's `first || then`)
    if let Some(&k) = places.iter().find(|&&k| e[k].0 == Token::OrOr) {
        return Order::Then(boxed(&e[..k]), boxed(&e[k + 1..]));
    }
    let binary = |k: usize| k > 0 && ends_value(&e[k - 1].0);
    if places.iter().any(|&k| matches!(e[k].0, Token::Less | Token::Greater | Token::LessEqual | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual | Token::AndAnd | Token::Pipe | Token::Caret | Token::Shl | Token::Shr | Token::Assign | Token::SemiColon)) {
        return other();
    }
    if let Some(&k) = places.iter().rfind(|&&k| matches!(e[k].0, Token::Plus | Token::Minus) && binary(k)) {
        return if e[k].0 == Token::Minus { Order::By(plain(&e[..k]).to_vec(), plain(&e[k + 1..]).to_vec()) } else { other() };
    }
    if places.iter().any(|&k| matches!(e[k].0, Token::Star | Token::Slash | Token::Percent | Token::IntDiv) && binary(k)) {
        return other();
    }
    if e[0].0 == Token::Minus {
        return Order::Turned(boxed(&e[1..]));
    }
    if let [(Token::NumberLiteral(n), _)] = e {
        return n.parse::<f64>().map_or_else(|_| other(), |n| Order::Always(i32::from(n > 0.0) - i32::from(n < 0.0)));
    }
    if e.len() >= 3 && word(e, e.len() - 3) == Some("Ordering") {
        match word(e, e.len() - 1) {
            Some("Less") => return Order::Always(-1),
            Some("Equal") => return Order::Always(0),
            Some("Greater") => return Order::Always(1),
            _ => {}
        }
    }
    // a call: what it's of, and what it's given
    let Some(&open) = places.iter().rfind(|&&k| e[k].0 == Token::LParen).filter(|&&k| k > 0 && closes(e, k) == Some(e.len() - 1)) else { return other() };
    let (Some(called), Some((given, _))) = (word(e, open - 1), values(e, open)) else { return other() };
    let by = |p: &[Tok], q: &[Tok]| Order::By(plain(p).to_vec(), plain(q).to_vec());
    if open >= 3 && matches!(e[open - 2].0, Token::Dot | Token::ColonColon) {
        let of = &e[..open - 2];
        let class = if of.len() == 1 { word(of, 0) } else { None };
        return match (called, &given[..]) {
            ("compare" | "Compare" | "CompareOrdinal", [p, q]) if class.is_some_and(compares) => by(p, q),
            ("Or", [first, rest @ ..]) if class == Some("cmp") => rest.iter().fold(order(first, named), |all, next| Order::Then(Box::new(all), boxed(next))),
            ("cmp" | "partial_cmp" | "total_cmp" | "compareTo" | "CompareTo" | "localeCompare", [q]) => by(of, q),
            ("unwrap", []) | ("expect" | "unwrap_or", [_]) if of.iter().any(|(t, _)| matches!(t, Token::Identifier(w) if w == "partial_cmp")) => order(of, named),
            ("reverse", []) => Order::Turned(boxed(of)),
            ("then", [next]) => Order::Then(boxed(of), boxed(next)),
            ("then_with", [next]) => match lambda(next) {
                Some(Lambda { params, body, block: false }) if params.is_empty() => Order::Then(boxed(of), boxed(&body)),
                _ => other(),
            },
            _ => other(),
        };
    }
    match (called, &given[..]) {
        ("strcmp" | "wcscmp", [p, q]) if open == 1 => by(p, q),
        _ => other(),
    }
}

/// The classes and packages with a function that compares two values: Java's `Integer.compare(a, b)`, ...
fn compares(class: &str) -> bool {
    matches!(class, "Integer" | "Long" | "Short" | "Byte" | "Double" | "Float" | "Character" | "Boolean" | "String" | "string" | "cmp" | "strings")
}

/// `cond ? then : otherwise`. (`p < q ? -1 : p > q ? 1 : rest` is `p` against `q`, then the rest.)
fn choice(cond: &[Tok], then: Order, otherwise: Order, named: bool) -> Order {
    if let (Some((less, more)), Order::Always(n)) = (compared(cond), &then)
        && *n != 0
    {
        let (p, q) = if *n < 0 { (less, more) } else { (more, less) };
        let by = Order::By(p.clone(), q.clone());
        match otherwise {
            // (`a < b ? -1 : 1`)
            Order::Always(m) if m != *n => return by,
            Order::By(x, y) if same(&x, &p) && same(&y, &q) => return by,
            // (the rest of `p > q ? 1 : rest` alone, read already: `p < q || (!(q < p) && rest)`)
            Order::If(ref cond, ref then, _) if matches!(**then, Order::Always(m) if m == -n) && compared(cond).is_some_and(|(x, y)| if *n < 0 { same(&x, &q) && same(&y, &p) } else { same(&x, &p) && same(&y, &q) }) => {
                let Order::If(_, _, rest) = otherwise else { unreachable!() };
                return Order::Then(Box::new(by), rest);
            }
            _ => return Order::If(plain(cond).to_vec(), Box::new(then), Box::new(otherwise)),
        }
    }
    Order::If(condition(cond, named), Box::new(then), Box::new(otherwise))
}

/// A condition as it is, but for one on an order: `a.x.cmp(&b.x) != 0` is `a.x != b.x`.
fn condition(cond: &[Tok], named: bool) -> Vec<Tok> {
    let cond = plain(cond);
    if let Some(&k) = top(cond).iter().find(|&&k| matches!(cond[k].0, Token::EqualEqual | Token::BangEqual))
        && let Order::Always(0) = order(&cond[k + 1..], named)
        && let Order::By(p, q) = order(&cond[..k], named)
    {
        return joined(&p, cond[k].0.clone(), &q);
    }
    cond.to_vec()
}

/// `match first { Ordering::Equal => then, other => other }`, the arms either way round.
fn matched(e: &[Tok], named: bool) -> Option<Order> {
    let open = *top(e).iter().find(|&&k| e[k].0 == Token::LBrace)?;
    let (arms, close) = values(e, open)?;
    if close + 1 != e.len() || arms.len() != 2 {
        return None;
    }
    let arm = |arm: &[Tok]| {
        let k = arm.windows(2).position(|w| w[0].0 == Token::Assign && w[1].0 == Token::Greater)?;
        Some((arm[..k].to_vec(), arm[k + 2..].to_vec()))
    };
    let (mut first, mut second) = (arm(&arms[0])?, arm(&arms[1])?);
    if word(&second.0, second.0.len().checked_sub(1)?) == Some("Equal") {
        std::mem::swap(&mut first, &mut second);
    }
    let equal = word(&first.0, first.0.len().checked_sub(1)?) == Some("Equal");
    (equal && second.0.len() == 1 && same(&second.0, &second.1)).then(|| Order::Then(Box::new(order(&e[1..open], named)), Box::new(order(&first.1, named))))
}

/// A lambda any language's way: its parameters without their types, and its body, the inside of its braces if it's a `block`.
struct Lambda {
    params: Vec<Vec<Tok>>,
    body: Vec<Tok>,
    block: bool,
}

/// `parts`, a lambda's parameters: `a`, `a: &P`, `&a`, `&(a, _)`, `const P a`, `P a`, `a P`.
fn parameters(parts: Vec<Vec<Tok>>, name_first: bool) -> Vec<Vec<Tok>> {
    let one = |part: Vec<Tok>| -> Vec<Tok> {
        let part: Vec<Tok> = part.into_iter().skip_while(|(t, _)| *t == Token::Ampersand || matches!(t, Token::Identifier(w) if w == "mut" || w == "final")).collect();
        if is(&part, 0, &Token::LParen) {
            return part.into_iter().filter(|(t, _)| *t != Token::Ampersand).collect();
        }
        let typed = part.iter().any(|(t, _)| *t == Token::Colon);
        let names = part.iter().filter(|(t, _)| matches!(t, Token::Identifier(_)));
        let found = if name_first || typed { names.clone().next() } else { names.clone().next_back() };
        found.cloned().into_iter().collect()
    };
    parts.into_iter().map(one).collect()
}

fn lambda(part: &[Tok]) -> Option<Lambda> {
    let part = if word(part, 0) == Some("move") { &part[1..] } else { part };
    let split = |e: &[Tok]| -> Vec<Vec<Tok>> {
        let mut out = vec![Vec::new()];
        let mut depth = 0i32;
        for tok in e {
            match tok.0 {
                Token::LParen | Token::LBracket | Token::Less => depth += 1,
                Token::RParen | Token::RBracket | Token::Greater => depth -= 1,
                Token::Comma if depth == 0 => {
                    out.push(Vec::new());
                    continue;
                }
                _ => {}
            }
            out.last_mut().expect("one at least").push(tok.clone());
        }
        out.retain(|p| !p.is_empty());
        out
    };
    let (params, mut from) = match part.first()?.0 {
        Token::OrOr => (Vec::new(), 1),
        Token::Pipe => {
            let close = part.iter().skip(1).position(|(t, _)| *t == Token::Pipe)? + 1;
            (parameters(split(&part[1..close]), true), close + 1)
        }
        Token::Identifier(ref w) if w == "lambda" => {
            let colon = part.iter().position(|(t, _)| *t == Token::Colon)?;
            (parameters(split(&part[1..colon]), true), colon + 1)
        }
        Token::Identifier(ref w) if w == "func" && is(part, 1, &Token::LParen) => {
            let close = closes(part, 1)?;
            let open = part.iter().enumerate().skip(close).find(|(_, (t, _))| *t == Token::LBrace)?.0;
            (parameters(split(&part[2..close]), true), open)
        }
        Token::LParen => {
            let close = closes(part, 0)?;
            let params = parameters(split(&part[1..close]), false);
            // (TypeScript's `(a, b): number => ...`)
            let arrow = (close + 1..part.len().min(close + 5)).find(|&k| part[k].0 == Token::Arrow || is(part, k, &Token::Assign) && is(part, k + 1, &Token::Greater))?;
            (params, arrow + if part[arrow].0 == Token::Arrow { 1 } else { 2 })
        }
        Token::Identifier(_) if is(part, 1, &Token::Arrow) => (vec![vec![part[0].clone()]], 2),
        Token::Identifier(_) if is(part, 1, &Token::Assign) && is(part, 2, &Token::Greater) => (vec![vec![part[0].clone()]], 3),
        _ => return None,
    };
    // (`|a, b| -> bool { ... }`)
    if is(part, from, &Token::Arrow) {
        from = part.iter().position(|(t, _)| *t == Token::LBrace)?;
    }
    let block = is(part, from, &Token::LBrace) && closes(part, from) == Some(part.len() - 1);
    let body = if block { &part[from + 1..part.len() - 1] } else { &part[from..] };
    // (`*a`, what a reference is to: the value itself here)
    let names: Vec<&Token> = params.iter().flatten().map(|(t, _)| t).filter(|t| matches!(t, Token::Identifier(_))).collect();
    let body = body.iter().enumerate().filter(|(k, (t, _))| !(*t == Token::Star && !(*k > 0 && ends_value(&body[k - 1].0)) && body.get(k + 1).is_some_and(|(next, _)| names.contains(&next)))).map(|(_, t)| t.clone()).collect();
    Some(Lambda { params, body, block })
}

/// `|a, b| body`.
fn written(params: &[Vec<Tok>], body: Vec<Tok>, block: bool, at: Span) -> Vec<Tok> {
    let mut out = vec![(Token::Pipe, at)];
    for (n, p) in params.iter().enumerate() {
        if n > 0 {
            out.push((Token::Comma, at));
        }
        out.extend(p.iter().cloned());
    }
    out.push((Token::Pipe, at));
    if block {
        out.push((Token::LBrace, at));
    }
    out.extend(body);
    if block {
        out.push((Token::RBrace, at));
    }
    out
}

/// A block that is one order after another, each asked where those before it say the two are the same: `if a.x != b.x {
/// return a.x - b.x; } return a.y - b.y;`, `if c := cmp.Compare(a.x, b.x); c != 0 { return c }; return ...`, `let o =
/// a.x.cmp(&b.x); if o != Ordering::Equal { return o; } a.y.cmp(&b.y)`. `None` if there's anything else in it.
fn chained(body: &[Tok], named: bool) -> Option<Order> {
    let body = &body[body.iter().take_while(|(t, _)| *t == Token::SemiColon).count()..];
    let ends = |from: usize| top(&body[from..]).into_iter().map(|k| k + from).find(|&k| body[k].0 == Token::SemiColon).unwrap_or(body.len());
    // whether `cond` asks if the order in variable `c` tells them apart, and `then` gives it if so
    let asked = |c: &str, cond: &[Tok], then: &[Tok]| {
        let cond = plain(cond);
        let told = word(cond, 0) == Some(c)
            && match cond.len() {
                1 => true,
                3 => is(cond, 1, &Token::BangEqual) && matches!(&cond[2].0, Token::NumberLiteral(n) if n == "0"),
                5 => (is(cond, 1, &Token::BangEqual) && word(cond, 4) == Some("Equal")) || word(cond, 2) == Some("is_ne"),
                _ => false,
            };
        told && word(then, 0) == Some("return") && word(then, 1) == Some(c) && then[2..].iter().all(|(t, _)| *t == Token::SemiColon)
    };
    // `if cond { then } rest`, `if (cond) then; rest`, from the `cond` at `from`: the three
    let parted = |from: usize| -> Option<(&[Tok], &[Tok], &[Tok])> {
        if is(body, from, &Token::LParen)
            && let Some(close) = closes(body, from)
            && word(body, close + 1) == Some("return")
        {
            let end = ends(close + 1);
            return Some((&body[from..=close], &body[close + 1..end], &body[end..]));
        }
        let open = top(&body[from..]).into_iter().map(|k| k + from).find(|&k| body[k].0 == Token::LBrace)?;
        let close = closes(body, open)?;
        Some((&body[from..open], &body[open + 1..close], &body[close + 1..]))
    };
    match word(body, 0)? {
        "return" => {
            let end = ends(1);
            body[end..].iter().all(|(t, _)| *t == Token::SemiColon).then(|| order(&body[1..end], named))
        }
        "if" => {
            if is(body, 2, &Token::ColonAssign) {
                let end = ends(3);
                let (cond, then, rest) = parted(end + 1)?;
                return asked(word(body, 1)?, cond, then).then_some(())
                    .and_then(|()| Some(Order::Then(Box::new(order(&body[3..end], named)), Box::new(chained(rest, named)?))));
            }
            let (cond, then, rest) = parted(1)?;
            let rest = if word(rest, 0) == Some("else") { &rest[1..] } else { rest };
            let rest = if is(rest, 0, &Token::LBrace) && closes(rest, 0) == Some(rest.len() - 1) { &rest[1..rest.len() - 1] } else { rest };
            Some(choice(cond, chained(then, named)?, chained(rest, named)?, named))
        }
        w => {
            // (`let o = first; if o != 0 { return o; } rest`)
            let at = if matches!(w, "let" | "const" | "var" | "int" | "auto") { 1 } else { 0 };
            let at = at + usize::from(word(body, at) == Some("mut"));
            if matches!(body.get(at + 1), Some((Token::Assign | Token::ColonAssign, _))) {
                let end = ends(at + 2);
                if word(body, end + 1) != Some("if") {
                    return None;
                }
                let c = word(body, at)?;
                let first = &body[at + 2..end];
                let whole = &body[end + 1..];
                let open = if is(whole, 1, &Token::LParen) && closes(whole, 1).is_some_and(|k| word(whole, k + 1) == Some("return")) { None } else { top(whole).into_iter().find(|&k| whole[k].0 == Token::LBrace) };
                let (cond, then, rest) = match open {
                    Some(open) => {
                        let close = closes(whole, open)?;
                        (&whole[1..open], &whole[open + 1..close], &whole[close + 1..])
                    }
                    None => {
                        let close = closes(whole, 1)?;
                        let end = top(&whole[close + 1..]).into_iter().map(|k| k + close + 1).find(|&k| whole[k].0 == Token::SemiColon)?;
                        (&whole[1..=close], &whole[close + 1..end], &whole[end..])
                    }
                };
                return asked(c, cond, then).then_some(()).and_then(|()| Some(Order::Then(Box::new(order(first, named)), Box::new(chained(rest, named)?))));
            }
            // the block's value
            (!top(body).iter().any(|&k| matches!(body[k].0, Token::SemiColon | Token::Assign) || word(body, k) == Some("return"))).then(|| order(body, named))
        }
    }
}

/// A block whose `return`s, and the value it may end with, give an order: they say whether the first goes first instead.
fn block(body: &[Tok], named: bool) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut k = 0;
    // (where what may be the block's value begins)
    let mut last = 0;
    let mut depth = 0i32;
    while k < body.len() {
        // (a function inside is its own)
        let inner = is(body, k, &Token::LBrace) && k > 0 && (matches!(body[k - 1].0, Token::Pipe | Token::Arrow) || k > 1 && body[k - 1].0 == Token::Greater && body[k - 2].0 == Token::Assign);
        if inner && let Some(close) = closes(body, k) {
            out.extend(body[k..=close].iter().cloned());
            k = close + 1;
            continue;
        }
        if word(body, k) == Some("return") && !(k > 0 && body[k - 1].0 == Token::Dot) {
            let mut end = k + 1;
            let mut inside = 0i32;
            while end < body.len() {
                match &body[end].0 {
                    Token::LParen | Token::LBracket | Token::LBrace => inside += 1,
                    Token::RParen | Token::RBracket | Token::RBrace => inside -= 1,
                    Token::SemiColon if inside == 0 => break,
                    Token::Identifier(w) if inside == 0 && end > k + 1 && matches!(w.as_str(), "return" | "let" | "const" | "var" | "for" | "while") => break,
                    _ => {}
                }
                if inside < 0 {
                    break;
                }
                end += 1;
            }
            let at = body[k].1;
            out.push(body[k].clone());
            out.extend(order(&body[k + 1..end], named).rule(at));
            k = end;
            last = out.len();
            continue;
        }
        match body[k].0 {
            Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
            Token::RBrace | Token::RParen | Token::RBracket => depth -= 1,
            _ => {}
        }
        out.push(body[k].clone());
        // (after `if c { ... }` another statement begins, or the value)
        let over = body[k].0 == Token::RBrace && k + 1 < body.len() && word(body, k + 1) != Some("else");
        if depth == 0 && (body[k].0 == Token::SemiColon || over) {
            last = out.len();
        }
        k += 1;
    }
    let tail = out.split_off(last);
    // (statements in braces, `if c { return x; }`, aren't its value)
    let statement = tail.is_empty() || tail.last().is_some_and(|(t, _)| *t == Token::SemiColon) || tail.iter().any(|(t, _)| matches!(t, Token::Identifier(w) if w == "return")) || tail.iter().all(|(t, _)| *t == Token::RBrace);
    if statement {
        out.extend(tail);
    } else {
        let at = at_of(&tail);
        out.extend(order(&tail, named).rule(at));
    }
    out
}

/// `body` with `&a` for each `a` of `params` given to a function that takes references (`lent`): Rust's `by_age(a, b)`,
/// where `a` is one already.
fn given_lent(body: &[Tok], params: &[Vec<Tok>], lent: &[Name]) -> Vec<Tok> {
    let mut out: Vec<Tok> = Vec::with_capacity(body.len() + 4);
    let mut calls = Vec::new();
    for (k, tok) in body.iter().enumerate() {
        match &tok.0 {
            Token::LParen => calls.push(k > 0 && word(body, k - 1).is_some_and(|f| lent.iter().any(|l| l == f))),
            Token::RParen => drop(calls.pop()),
            Token::Identifier(_)
                if calls.last() == Some(&true)
                    && matches!(body[k - 1].0, Token::LParen | Token::Comma)
                    && matches!(body.get(k + 1), Some((Token::RParen | Token::Comma, _)))
                    && params.iter().any(|p| p.len() == 1 && p[0].0 == tok.0) =>
            {
                out.push((Token::Ampersand, tok.1));
            }
            _ => {}
        }
        out.push(tok.clone());
    }
    out
}

const FIRST: &str = "__less_a";
const SECOND: &str = "__less_b";

/// What key `part` (a lambda of one value, `P::age`, or a function's name) is of the first value and of the second.
fn keyed(part: &[Tok]) -> Option<Order> {
    let of = |which: &str| -> Option<Vec<Tok>> {
        let at = at_of(part);
        if let Some(Lambda { params, body, block: false }) = lambda(part) {
            let [param] = &params[..] else { return None };
            let [(Token::Identifier(p), _)] = &param[..] else { return None };
            let named = |k: usize| word(&body, k) == Some(p) && !(k > 0 && matches!(body[k - 1].0, Token::Dot | Token::ColonColon));
            return Some((0..body.len()).map(|k| if named(k) { name(which, body[k].1) } else { body[k].clone() }).collect());
        }
        // (Java's `P::age`: `x.age()`)
        if part.len() == 3 && part[1].0 == Token::ColonColon {
            return Some(vec![name(which, at), (Token::Dot, at), part[2].clone(), (Token::LParen, at), (Token::RParen, at)]);
        }
        let path = part.iter().all(|(t, _)| matches!(t, Token::Identifier(_) | Token::Dot | Token::ColonColon));
        (path && !part.is_empty()).then(|| [part.to_vec(), vec![(Token::LParen, at), name(which, at), (Token::RParen, at)]].concat())
    };
    Some(Order::By(of(FIRST)?, of(SECOND)?))
}

/// Java's `Comparator.comparing(p -> p.age).reversed().thenComparing(P::name)` and its kin, `Comparator.naturalOrder()`,
/// `Collections.reverseOrder()`, C#'s `Comparer<int>.Create((a, b) => ...)`.
fn comparator(part: &[Tok]) -> Option<Order> {
    let part = plain(part);
    let places = top(part);
    let open = *places.iter().rfind(|&&k| part[k].0 == Token::LParen)?;
    if closes(part, open) != Some(part.len() - 1) || open < 3 || part[open - 2].0 != Token::Dot {
        return None;
    }
    let (given, _) = values(part, open)?;
    let of = &part[..open - 2];
    let whole = || Order::By(vec![name(FIRST, at_of(part))], vec![name(SECOND, at_of(part))]);
    let with = |given: &[Vec<Tok>]| -> Option<Order> {
        match given {
            [key] => keyed(key),
            // (`comparing(p -> p.age, Comparator.reverseOrder())`)
            [key, order] => match comparator(order)? {
                Order::Turned(_) => Some(Order::Turned(Box::new(keyed(key)?))),
                Order::By(..) => keyed(key),
                _ => None,
            },
            _ => None,
        }
    };
    match (word(of, 0), of.len(), word(part, open - 1)?) {
        (Some("Comparator" | "Collections"), 1, "naturalOrder") => Some(whole()),
        (Some("Comparator" | "Collections"), 1, "reverseOrder") if given.is_empty() => Some(Order::Turned(Box::new(whole()))),
        (Some("Collections"), 1, "reverseOrder") => Some(Order::Turned(Box::new(comparator(given.first()?)?))),
        (Some("Comparator"), 1, "comparing" | "comparingInt" | "comparingLong" | "comparingDouble") => with(&given),
        (_, _, "reversed") if given.is_empty() => Some(Order::Turned(Box::new(comparator(of)?))),
        (_, _, "thenComparing" | "thenComparingInt" | "thenComparingLong" | "thenComparingDouble") => {
            let next = if let [one] = &given[..] { comparator(one) } else { None };
            Some(Order::Then(Box::new(comparator(of)?), Box::new(match next {
                Some(next) => next,
                None => with(&given)?,
            })))
        }
        _ => None,
    }
}

/// What's made of an order of the program's: the method that sorts by it, and the rule it's given, if any. (Plain values
/// from the least up, or down, need none.)
fn sorting(part: &[Tok], named: bool, at: Span, lent: &[Name]) -> Option<(&'static str, Vec<Vec<Tok>>)> {
    if let [(Token::Identifier(w), _)] = part
        && matches!(w.as_str(), "null" | "undefined")
    {
        return Some(("sort", Vec::new()));
    }
    let sides = |params: &[Vec<Tok>], order: &Order| -> Option<&'static str> {
        let [a, b] = params else { return None };
        let (order, turned) = if let Order::Turned(o) = order { (&**o, true) } else { (order, false) };
        let Order::By(p, q) = order else { return None };
        if same(p, a) && same(q, b) {
            Some(if turned { "sort_down" } else { "sort" })
        } else if same(p, b) && same(q, a) {
            Some(if turned { "sort" } else { "sort_down" })
        } else {
            None
        }
    };
    let ends = [vec![name(FIRST, at)], vec![name(SECOND, at)]];
    if let Some(order) = comparator(part) {
        return Some(match sides(&ends, &order) {
            Some(plain) => (plain, Vec::new()),
            None => ("sort_less", vec![written(&ends, order.rule(at), false, at)]),
        });
    }
    // (C#'s `Comparer<int>.Create(F)`)
    if word(part, 0) == Some("Comparer")
        && let Some(open) = top(part).into_iter().rfind(|&k| part[k].0 == Token::LParen)
        && word(part, open - 1) == Some("Create")
        && let Some((given, _)) = values(part, open)
        && let [one] = &given[..]
    {
        return sorting(one, named, at, lent);
    }
    if let Some(Lambda { params, body, block: in_braces }) = lambda(part) {
        if params.len() != 2 {
            return None;
        }
        let body = given_lent(&body, &params, lent);
        let order = if !in_braces {
            order(&body, named)
        } else if let Some(order) = chained(&body, named) {
            order
        } else {
            return Some(("sort_less", vec![written(&params, block(&body, named), true, at)]));
        };
        return Some(match sides(&params, &order) {
            Some(plain) => (plain, Vec::new()),
            None => ("sort_less", vec![written(&params, order.rule(at), false, at)]),
        });
    }
    // a function's name (`Integer::compare`, `String::compareTo`: the values themselves)
    let path = !part.is_empty() && part.iter().all(|(t, _)| matches!(t, Token::Identifier(_) | Token::Dot | Token::ColonColon));
    if !path {
        return None;
    }
    if let [(Token::Identifier(class), _), (Token::ColonColon | Token::Dot, _), (Token::Identifier(f), _)] = part
        && (compares(class) && matches!(f.as_str(), "compare" | "compareTo" | "Compare") || class == "Ord" && f == "cmp")
    {
        return Some(("sort", Vec::new()));
    }
    // (`fn by_age(a: &P, b: &P)`: where the values are)
    let place = |which: &str| if matches!(part, [(Token::Identifier(f), _)] if lent.contains(f)) { vec![(Token::Ampersand, at), name(which, at)] } else { vec![name(which, at)] };
    let value = call("", &[place(FIRST), place(SECOND)], at, at).split_off(1);
    let value = [part.to_vec(), value].concat();
    Some(("sort_less", vec![written(&ends, Order::Other { value, named }.rule(at), false, at)]))
}

/// Go's `func(i, j int) bool { return v[i].x < v[j].x }`, a rule on places in `list`, as one on the values there.
fn by_places(part: &[Tok], list: &[Tok], at: Span) -> Option<Vec<Tok>> {
    let Lambda { params, body, block } = lambda(part)?;
    let [i, j] = &params[..] else { return None };
    let (i, j) = (word(i, 0)?.to_string(), word(j, 0)?.to_string());
    let mut out = Vec::new();
    let mut k = 0;
    while k < body.len() {
        let n = list.len();
        let of = |k: usize| if word(&body, k) == Some(&i) { Some(FIRST) } else if word(&body, k) == Some(&j) { Some(SECOND) } else { None };
        if body.len() >= k + n + 3
            && same(&body[k..k + n], list)
            && is(&body, k + n, &Token::LBracket)
            && is(&body, k + n + 2, &Token::RBracket)
            && let Some(which) = of(k + n + 1)
        {
            out.push(name(which, body[k].1));
            k += n + 3;
            continue;
        }
        // (the place itself, for anything else)
        if of(k).is_some() && !(k > 0 && body[k - 1].0 == Token::Dot) {
            return None;
        }
        out.push(body[k].clone());
        k += 1;
    }
    Some(written(&[vec![name(FIRST, at)], vec![name(SECOND, at)]], out, block, at))
}

/// What a program that sorts and compares its own way needs of the library.
#[derive(Default)]
pub struct Needs {
    /// `ranges.sf`: sorts by a rule, `retain`, `dedup`, ...
    pub ranges: bool,
    /// `orders.sf`: what compares two values
    pub compares: bool,
    /// `ordering.sf`: Rust's `Ordering`
    pub ordering: bool,
}

/// The sorts and the orders of `tokens` made Surf's (see above).
pub fn orders(tokens: &mut Vec<Tok>, imports: &Imports) -> Needs {
    let mut needs = Needs::default();
    // Rust's `Ordering`, not the atomics'
    let atomic = |w: Option<&str>| matches!(w, Some("SeqCst" | "Relaxed" | "Acquire" | "Release" | "AcqRel"));
    let own = |what: &str| tokens.windows(2).any(|w| declares(&w[0].0) && word(w, 1) == Some(what));
    let own_type = tokens.windows(2).any(|w| matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "enum" | "struct" | "class" | "type")) && word(w, 1) == Some("Ordering"));
    let named = !own_type && (0..tokens.len()).any(|i| word(tokens, i) == Some("Ordering") && !(is(tokens, i + 1, &Token::ColonColon) && atomic(word(tokens, i + 2))) && !(i > 1 && word(tokens, i - 2) == Some("atomic")));
    let own_names: Vec<&str> = ["cmp", "sort", "Sort", "sort_by", "compareTo", "CompareTo", "retain", "dedup", "truncate", "drain", "OrderBy"].into_iter().filter(|w| own(w)).collect();
    let functions: Vec<Name> = tokens.windows(3).filter(|w| w[2].0 == Token::LParen && matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "fn" | "def" | "func" | "function" | "int"))).filter_map(|w| word(w, 1).map(str::to_string)).map(Name::from).collect();
    let lent: Vec<Name> = (0..tokens.len()).filter(|&i| i > 0 && matches!(word(tokens, i - 1), Some("fn")) && is(tokens, i + 1, &Token::LParen) && is(tokens, i + 3, &Token::Colon) && matches!(tokens.get(i + 4), Some((Token::Ampersand | Token::Star, _)))).filter_map(|i| word(tokens, i).map(str::to_string)).map(Name::from).collect();
    let python = |tokens: &[Tok], i: usize| imports.called(tokens, i).is_some_and(|(module, function, _)| module == "functools" && function == "cmp_to_key");
    let mut i = 0;
    while i < tokens.len() {
        let Some(w) = word(tokens, i).map(str::to_string) else {
            i += 1;
            continue;
        };
        let at = tokens[i].1;
        let member = i > 0 && tokens[i - 1].0 == Token::Dot;
        if member && is(tokens, i + 1, &Token::LParen) && !own_names.contains(&&w[..]) {
            let Some((mut given, close)) = values(tokens, i + 1) else { break };
            // `v.sort(key=cmp_to_key(F), reverse=True)`
            if w == "sort"
                && let Some(key) = given.iter().position(|part| word(part, 0) == Some("key") && is(part, 1, &Token::Assign) && python(part, 2))
            {
                if let Some(rule) = by_python(&mut given, key, at, &lent) {
                    needs.ranges = true;
                    tokens.splice(i..=close, call("sort_less", &[rule], at, tokens[close].1));
                }
                i += 1;
                continue;
            }
            let keyword = given.iter().any(|part| matches!(part.first(), Some((Token::Identifier(_), _))) && is(part, 1, &Token::Assign) && !is(part, 2, &Token::Greater));
            let made: Option<(Name, Vec<Vec<Tok>>, usize)> = match (w.as_str(), given.len()) {
                ("sort_by" | "sort_unstable_by", 1) => sorting(&given[0], named, at, &lent).map(|(m, g)| (m.into(), g, close)),
                ("sort" | "Sort", 1) if !keyword => {
                    // (a function's own `sort(x)` isn't this one: what's given says what it is)
                    let order = lambda(&given[0]).is_some_and(|l| l.params.len() == 2)
                        || comparator(&given[0]).is_some()
                        || word(&given[0], 0) == Some("Comparer")
                        || matches!(&given[0][..], [(Token::Identifier(f), _)] if f == "null" || f == "undefined" || functions.contains(f))
                        || given[0].len() == 3 && given[0][1].0 == Token::ColonColon;
                    order.then(|| sorting(&given[0], false, at, &lent)).flatten().map(|(m, g)| (m.into(), g, close))
                }
                ("Sort" | "sort_unstable", 0) => Some((("sort").into(), Vec::new(), close)),
                ("toSorted", 0) => Some((("sorted_less").into(), vec![super::algorithms::words("|__less_a, __less_b| __less_a < __less_b", at)], close)),
                ("toSorted", 1) => sorting(&given[0], false, at, &lent).map(|(m, g)| copied(m, g, at, close)),
                ("sort_by_key" | "sort_unstable_by_key" | "sort_by_cached_key", 1) => reversed_key(&given[0], at).map(|key| ("sort_by_key_desc".into(), vec![key], close)).or_else(|| (w != "sort_by_key").then(|| ("sort_by_key".into(), given.clone(), close))),
                ("OrderBy" | "OrderByDescending", 1) => ordered_by(tokens, i, at),
                ("sort_less" | "sorted_less" | "sort_down" | "sort_range" | "dedup" | "dedup_by_key" | "retain" | "truncate" | "select_nth_unstable" | "RemoveAll" | "removeIf", _) => {
                    needs.ranges = true;
                    None
                }
                // `v.drain(a..b)`, and what it's collected in
                ("drain", 1) => {
                    let to = given[0].iter().position(|(t, _)| *t == Token::DotDot);
                    to.map(|k| {
                        let (from, to) = (given[0][..k].to_vec(), given[0][k + 1..].to_vec());
                        let zero = vec![(Token::NumberLiteral(("0").into()), at)];
                        let from = if from.is_empty() { zero } else { from };
                        let mut last = close;
                        if is(tokens, close + 1, &Token::Dot) && word(tokens, close + 2) == Some("collect") {
                            last = (close + 3..tokens.len()).find(|&k| tokens[k].0 == Token::RParen).unwrap_or(close);
                        }
                        if to.is_empty() { (Name::from("drain_from"), vec![from], last) } else { (Name::from("drain_range"), vec![from, to], last) }
                    })
                }
                _ => None,
            };
            if let Some((method, given, last)) = made {
                needs.ranges |= !matches!(method.as_str(), "sort" | "sort_by_key");
                let end = tokens[last].1;
                tokens.splice(i..=last, call(&method, &given, at, end));
                i += 1;
                continue;
            }
        }
        // `Collections.sort(v, F)`, `sort.Slice(v, F)`, ...
        let package = !member && matches!(w.as_str(), "Collections" | "Arrays" | "Array" | "sort" | "slices") && is(tokens, i + 1, &Token::Dot) && is(tokens, i + 3, &Token::LParen);
        if package {
            let Some((given, close)) = values(tokens, i + 3) else { break };
            let f = word(tokens, i + 2).unwrap_or_default().to_string();
            let plain_sort = |m: &'static str| Some((m, Vec::new()));
            let mut on = given.first().cloned().unwrap_or_default();
            let made: Option<(&str, Vec<Vec<Tok>>)> = match (w.as_str(), f.as_str(), given.len()) {
                ("Collections" | "Arrays", "sort", 1) | ("Array", "Sort", 1) | ("sort", "Ints" | "Strings" | "Float64s", 1) => plain_sort("sort"),
                ("Collections" | "Arrays", "sort", 2) | ("Array", "Sort", 2) | ("slices", "SortFunc" | "SortStableFunc", 2) => sorting(&given[1], false, at, &lent),
                ("Arrays", "sort", 3) => Some(("sort_range", given[1..].to_vec())),
                ("Collections", "reverse", 1) | ("Array", "Reverse", 1) => plain_sort("reverse"),
                ("Collections", "swap", 3) => Some(("swap", given[1..].to_vec())),
                ("sort", "Slice" | "SliceStable", 2) => by_places(&given[1], &given[0], at).map(|rule| ("sort_less", vec![rule])),
                // `sort.Sort(sort.Reverse(sort.IntSlice(v)))`
                ("sort", "Sort" | "Stable", 1) => {
                    let mut down = false;
                    let mut found = None;
                    while word(&on, 0) == Some("sort") && is(&on, 1, &Token::Dot) && is(&on, 3, &Token::LParen) {
                        let Some((inner, _)) = values(&on, 3).filter(|(inner, _)| inner.len() == 1) else { break };
                        match word(&on, 2) {
                            Some("Reverse") => down = !down,
                            Some("IntSlice" | "StringSlice" | "Float64Slice") => found = Some(()),
                            _ => break,
                        }
                        on = inner[0].clone();
                    }
                    found.and_then(|()| plain_sort(if down { "sort_down" } else { "sort" }))
                }
                _ => None,
            };
            if let Some((name, rest)) = made {
                needs.ranges |= !matches!(name, "sort" | "reverse" | "swap");
                let made = method(tokens, i, close, name, &on, &rest);
                tokens.splice(i..=close, made);
                i += 1;
                continue;
            }
        }
        // `sorted(v, key=cmp_to_key(F))`
        if !member && w == "sorted" && is(tokens, i + 1, &Token::LParen) {
            let Some((mut given, close)) = values(tokens, i + 1) else { break };
            if let Some(key) = given.iter().position(|part| word(part, 0) == Some("key") && is(part, 1, &Token::Assign) && python(part, 2))
                && let Some(rule) = by_python(&mut given, key, at, &lent)
                && let [list] = &given[..]
            {
                needs.ranges = true;
                let made = method(tokens, i, close, "sorted_less", list, &[rule]);
                tokens.splice(i..=close, made);
            }
        }
        i += 1;
    }
    comparisons(tokens, named, &own_names, &mut needs);
    needs
}

/// The rule of `key=cmp_to_key(F)`, `given[key]`, taken out with a `reverse=` there may be.
fn by_python(given: &mut Vec<Vec<Tok>>, key: usize, at: Span, lent: &[Name]) -> Option<Vec<Tok>> {
    let part = given.remove(key);
    let open = part.iter().position(|(t, _)| *t == Token::LParen)?;
    let (order, _) = values(&part, open)?;
    let mut down = false;
    given.retain(|part| {
        let reverse = word(part, 0) == Some("reverse") && is(part, 1, &Token::Assign);
        down |= reverse && matches!(word(part, 2), Some("True" | "true"));
        !reverse
    });
    let (method, mut rule) = sorting(order.first()?, false, at, lent)?;
    let mut rule = rule.pop().unwrap_or_else(|| super::algorithms::words(if method == "sort" { "|__less_a, __less_b| __less_a < __less_b" } else { "|__less_a, __less_b| __less_b < __less_a" }, at));
    if down {
        // (the greatest first: the two values in each other's place)
        let bar = rule.iter().skip(1).position(|(t, _)| *t == Token::Pipe)? + 1;
        let comma = rule[..bar].iter().position(|(t, _)| *t == Token::Comma)?;
        let (a, b) = (rule[1..comma].to_vec(), rule[comma + 1..bar].to_vec());
        let turned = [b, vec![(Token::Comma, at)], a].concat();
        rule.splice(1..bar, turned);
    }
    Some(rule)
}

/// A sort in a copy (JavaScript's `v.toSorted(F)`).
fn copied(method: &str, given: Vec<Vec<Tok>>, at: Span, close: usize) -> (Name, Vec<Vec<Tok>>, usize) {
    let rule = match method {
        "sort" => vec![super::algorithms::words("|__less_a, __less_b| __less_a < __less_b", at)],
        "sort_down" => vec![super::algorithms::words("|__less_a, __less_b| __less_b < __less_a", at)],
        _ => given,
    };
    (("sorted_less").into(), rule, close)
}

/// The key of `|p| Reverse(key)`: the greatest first.
fn reversed_key(part: &[Tok], at: Span) -> Option<Vec<Tok>> {
    let Lambda { params, body, block: false } = lambda(part)? else { return None };
    let open = body.iter().position(|(t, _)| *t == Token::LParen)?;
    let reverse = open > 0 && word(&body, open - 1) == Some("Reverse") && body[..open].iter().all(|(t, _)| matches!(t, Token::Identifier(_) | Token::ColonColon)) && closes(&body, open) == Some(body.len() - 1);
    reverse.then(|| written(&params, plain(&body[open + 1..body.len() - 1]).to_vec(), false, at))
}

/// C#'s `v.OrderBy(p => p.age).ThenByDescending(p => p.name).ToList()`, whose first name is at `i`: a sorted copy.
fn ordered_by(tokens: &[Tok], i: usize, at: Span) -> Option<(Name, Vec<Vec<Tok>>, usize)> {
    let mut all: Option<Order> = None;
    let mut k = i;
    let mut last;
    loop {
        let (given, close) = values(tokens, k + 1)?;
        let [key] = &given[..] else { return None };
        let by = keyed(key)?;
        let by = if word(tokens, k)?.ends_with("Descending") { Order::Turned(Box::new(by)) } else { by };
        all = Some(match all {
            None => by,
            Some(all) => Order::Then(Box::new(all), Box::new(by)),
        });
        last = close;
        if !is(tokens, close + 1, &Token::Dot) || !is(tokens, close + 3, &Token::LParen) {
            break;
        }
        match word(tokens, close + 2) {
            Some("ThenBy" | "ThenByDescending") => k = close + 2,
            Some("ToList" | "ToArray") if is(tokens, close + 4, &Token::RParen) => {
                last = close + 4;
                break;
            }
            _ => break,
        }
    }
    let ends = [vec![name(FIRST, at)], vec![name(SECOND, at)]];
    Some((("sorted_less").into(), vec![written(&ends, all?.rule(at), false, at)], last))
}

/// What compares two values anywhere else, made calls of `orders.sf`'s: `a.cmp(&b)` gives an `Ordering` if the program names
/// any (`named`), and a number as Java's, C#'s and Go's do if it doesn't.
fn comparisons(tokens: &mut Vec<Tok>, named: bool, own: &[&str], needs: &mut Needs) {
    needs.ordering = named;
    let mut i = 0;
    while i + 1 < tokens.len() {
        let Some(w) = word(tokens, i).map(str::to_string) else {
            i += 1;
            continue;
        };
        let at = tokens[i].1;
        let member = i > 0 && tokens[i - 1].0 == Token::Dot;
        if member && is(tokens, i + 1, &Token::LParen) && matches!(w.as_str(), "cmp" | "partial_cmp" | "total_cmp" | "compareTo" | "CompareTo") {
            // (a method of the program's own is what a name alone has: `self.cmp(other)`; not what `self.age` has)
            let theirs = own.contains(&&w[..]) && !(i > 2 && tokens[i - 3].0 == Token::Dot);
            let rust = !matches!(w.as_str(), "compareTo" | "CompareTo");
            if rust && is(tokens, i + 2, &Token::Ampersand) {
                tokens.remove(i + 2);
            }
            // (a string has these, as numbers)
            if !theirs && (named || w != "compareTo") {
                let function = match (w.as_str(), named) {
                    ("partial_cmp", true) => "__sf_order_known",
                    ("cmp" | "total_cmp", true) => "__sf_order",
                    _ => "__sf_compare",
                };
                tokens[i].0 = Token::Identifier(function.into());
                needs.compares |= function == "__sf_compare";
            }
        } else if !member && compares(&w) && is(tokens, i + 1, &Token::Dot) && is(tokens, i + 3, &Token::LParen) && matches!(word(tokens, i + 2), Some("compare" | "Compare")) {
            tokens.splice(i..=i + 2, [name("__sf_compare", at)]);
            needs.compares = true;
        }
        i += 1;
    }
}
