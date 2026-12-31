//! Loops that count with 64-bit numbers (Rust's and C++'s `usize`, `size_t`), or up to one, made to count with ints.
//!
//! An index is an int once checked, so one made of a 64-bit counter is checked twice in each round: that an int holds
//! it, then that the list has it. Where ints hold all the loop counts with (one test before it, of its limit and of
//! what's added to the counter), a loop that counts with ints does the same rounds, and what's done for those is done
//! for it: its indexes are checked once, before it, and it can be worked out in vector registers. Else the loop as
//! written runs.

use crate::frontend::names::Name;
use super::*;
use crate::frontend::lower::{COPY, ZERO};

/// A loop that counts with ints, in place of one that counts with 64-bit numbers.
pub(super) struct Near {
    /// what's worked out before it
    pub before: Vec<IRNode>,
    /// whether ints hold all it counts with
    pub fits: Vec<Expr>,
    pub node: IRNode,
    /// what the program's own counter is given after it
    pub after: Vec<IRNode>,
}

/// The 64-bit numbers found to be ints before a loop: each one's place, and the int.
type Known = Vec<(Expr, Expr)>;

/// What a loop counts with: a 64-bit variable, or an int.
enum With<'a> {
    Wide(&'a str),
    Int(&'a str),
}

fn uncast(e: &Expr) -> &Expr {
    match e {
        Expr::Cast { expr, ty: Type::Pointer(_) } => uncast(expr),
        e => e,
    }
}

/// The variable whose place `e` is; `handed` are the parameters that are the places of numbers handed over.
fn place<'e>(e: &'e Expr, handed: &HashSet<Name>) -> Option<&'e str> {
    match uncast(e) {
        Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
            Expr::Variable(v) => Some(v),
            _ => None,
        },
        Expr::Variable(v) if handed.contains(v) => Some(v),
        _ => None,
    }
}

/// The arguments of `e`, if it's a call of the runtime's function `op` for 64-bit numbers.
fn wide<'e>(e: &'e Expr, op: &str) -> Option<&'e [Expr]> {
    match uncast(e) {
        Expr::Call { name, args } if name.strip_prefix("__sf_wide_") == Some(op) => Some(args),
        _ => None,
    }
}

/// What a call writes: the argument that's the place of it, if any (`Some(None)`: nothing); `None` for a function not known
/// here, which may do anything.
fn writes<'e>(name: &str, args: &'e [Expr]) -> Option<Option<&'e Expr>> {
    match name {
        COPY | ZERO if args.last().is_some_and(|size| same(size, &int(8))) => Some(args.first()),
        _ => match name.strip_prefix("__sf_wide_")? {
            "set" | "from_int" | "from_pointer" | "from_u32" => Some(args.first()),
            "add" | "sub" | "mul" | "and" | "or" | "xor" | "neg" | "not" | "min" | "max" | "text" | "plain" => Some(args.last()),
            "shl" | "shr" | "div" => Some(args.get(2)),
            "cmp" | "truth" | "float" => Some(None),
            _ => None,
        },
    }
}

/// `f` with each call in `nodes`, those that are statements too.
fn each_call(nodes: &[IRNode], f: &mut dyn FnMut(&str, &[Expr])) {
    fn statements(nodes: &[IRNode], f: &mut dyn FnMut(&str, &[Expr])) {
        for node in nodes {
            match node {
                IRNode::Call { name, args } => f(name, args),
                IRNode::If { then_branch, else_branch, .. } => {
                    statements(then_branch, f);
                    statements(else_branch.as_deref().unwrap_or_default(), f);
                }
                IRNode::Loop { body, step, .. } => {
                    statements(body, f);
                    statements(step, f);
                }
                _ => {}
            }
        }
    }
    statements(nodes, f);
    each_expr(nodes, &mut |e| {
        if let Expr::Call { name, args } = e {
            f(name, args);
        }
    });
}

/// The variables of a function's `body` whose place goes elsewhere than to the calls known here: what they hold can be
/// changed by what doesn't name them.
pub(super) fn shown(body: &[IRNode], handed: &HashSet<Name>) -> HashSet<Name> {
    // (each time one's place is taken, less each time that's for such a call, or to read it)
    let mut taken: HashMap<Name, i64> = HashMap::default();
    let mut found = |v: &str, n: i64| *taken.entry(v.into()).or_default() += n;
    each_expr(body, &mut |e| match e {
        Expr::Unary { op: Token::Ampersand, .. } | Expr::Variable(_) => {
            if let Some(v) = place(e, handed) {
                found(v, 1);
            }
        }
        Expr::Unary { op: Token::Star, expr } => {
            if let Some(v) = place(expr, handed) {
                found(v, -1);
            }
        }
        _ => {}
    });
    each_call(body, &mut |name, args| {
        if writes(name, args).is_some() {
            args.iter().filter_map(|a| place(a, handed)).for_each(|v| found(v, -1));
        }
    });
    fn stores(nodes: &[IRNode], f: &mut dyn FnMut(&Expr)) {
        for node in nodes {
            match node {
                IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, .. } => f(expr),
                IRNode::If { then_branch, else_branch, .. } => {
                    stores(then_branch, f);
                    stores(else_branch.as_deref().unwrap_or_default(), f);
                }
                IRNode::Loop { body, step, .. } => {
                    stores(body, f);
                    stores(step, f);
                }
                _ => {}
            }
        }
    }
    stores(body, &mut |at| {
        if let Some(v) = place(at, handed) {
            found(v, 1);
        }
    });
    taken.into_iter().filter(|(_, n)| *n != 0).map(|(v, _)| v).collect()
}

/// The whole number `e` is as an int: `wide_set`'s of two numbers written in the code.
fn constant(e: &Expr) -> Option<i64> {
    let [_, Expr::Literal(Literal::Int(low)), Expr::Literal(Literal::Int(high))] = wide(e, "set")? else { return None };
    let n = (*high << 32) | (*low & 0xffff_ffff);
    i32::try_from(n).is_ok().then_some(n)
}

/// The int that's the low half of the 64-bit number at `e`.
fn low(e: &Expr) -> Expr {
    load(e.clone(), Type::Int)
}

impl Loops<'_> {
    /// Whether the 64-bit number `e` is worked out from numbers and the function's own variables that the loop doesn't
    /// change (`changed`: its ints; `written`: its 64-bit ones).
    fn steady_wide(&self, e: &Expr, changed: &[Name], written: &[Name]) -> bool {
        if let Some(v) = place(e, &self.handed) {
            return self.own.contains(v) && !self.shown.contains(v) && !written.iter().any(|w| w == v);
        }
        if constant(e).is_some() {
            return true;
        }
        if let Some([_, x]) = wide(e, "from_int").or_else(|| wide(e, "from_u32")) {
            return self.steady(x, changed);
        }
        ["add", "sub", "mul"].iter().any(|op| matches!(wide(e, op), Some([a, b, _]) if self.steady_wide(a, changed, written) && self.steady_wide(b, changed, written)))
    }

    /// The 64-bit number at `e`, the same all through the loop, as an int found before it (see `Near`).
    fn as_int(&mut self, e: &Expr, changed: &[Name], written: &[Name], known: &mut Known, near: &mut Near) -> Option<Expr> {
        if let Some(n) = constant(e) {
            return Some(int(n));
        }
        if let Some([_, x]) = wide(e, "from_int")
            && self.steady(x, changed)
        {
            return Some(x.clone());
        }
        if let Some((_, found)) = known.iter().find(|(k, _)| same(k, e)) {
            return Some(found.clone());
        }
        if !self.steady_wide(e, changed, written) {
            return None;
        }
        let whole = self.whole(e, near);
        known.push((e.clone(), whole.clone()));
        Some(whole)
    }

    /// The low half of the 64-bit number at `e` in an int variable, given before the loop, and the test that it's all of it.
    fn whole(&mut self, e: &Expr, near: &mut Near) -> Expr {
        let n = self.fresh("near", Type::Int);
        self.own.insert(n.as_str().into());
        near.before.push(IRNode::Assign { name: n.as_str().into(), value: low(e) });
        let extended = self.extended(&n);
        near.fits.push(bin(Expr::Call { name: ("__sf_wide_cmp").into(), args: vec![extended, e.clone(), int(1)] }, Token::EqualEqual, int(0)));
        var(&n)
    }

    /// Int variable `n` as a 64-bit number.
    fn extended(&mut self, n: &str) -> Expr {
        let temp = self.fresh("tn", Type::Array(Box::new(Type::U8), 8));
        let place = Expr::Unary { op: Token::Ampersand, expr: Part::new(var(&temp)) };
        Expr::Call { name: ("__sf_wide_from_int").into(), args: vec![place, var(n)] }
    }

    /// `node` as a loop that counts with ints, if it counts up, one test tells whether ints hold what it counts with, and
    /// an int's index says as much as its own.
    pub(super) fn near(&mut self, node: &IRNode) -> Option<Near> {
        let IRNode::Loop { cond: Some(cond), body, step } = node else { return None };
        // (`i < 0 || i as u64 < n`, an int below any `u64` if it's below 0)
        let (below, compared) = match cond {
            Expr::Binary { left, op: Token::OrOr, right } => match &**left {
                Expr::Binary { left: i, op: Token::Less, right: zero } if same(zero, &int(0)) => (Some(&**i), &**right),
                _ => return None,
            },
            cond => (None, cond),
        };
        let Expr::Binary { left, op: op @ (Token::Less | Token::LessEqual | Token::Greater), right } = compared else { return None };
        let [a, b, signed] = wide(left, "cmp")? else { return None };
        if !same(right, &int(0)) || below.is_some_and(|i| !matches!((i, wide(a, "from_int")), (Expr::Variable(i), Some([_, Expr::Variable(v)])) if i == v)) {
            return None;
        }
        let one = std::slice::from_ref(node);
        let mut changed = Vec::new();
        assigned(one, &mut changed);
        let mut written = Vec::new();
        let mut plain = true;
        each_call(one, &mut |name, args| match writes(name, args) {
            Some(Some(to)) => written.extend(place(to, &self.handed).map(Name::from)),
            Some(None) => {}
            None => plain &= !name.starts_with("__sf_wide_"),
        });
        if !plain {
            return None;
        }
        let mut near = Near { before: Vec::new(), fits: Vec::new(), node: IRNode::Return(None), after: Vec::new() };
        let mut known = Known::new();
        if *op == Token::Greater {
            // a range's rounds, counted down beside the int that goes through it: up to its last value
            let rounds = place(a, &self.handed)?;
            if constant(b) != Some(0) || !counts_range(rounds) || mentions(body, rounds) != 0 || self.shown.contains(rounds) {
                return None;
            }
            let [IRNode::Call { name: copy, args: fewer }, IRNode::Assign { name: counter, value: Expr::Binary { left: at, op: Token::Plus, right: by } }] = &step[..] else { return None };
            let by_one = same(by, &int(1)) || matches!(&**by, Expr::Variable(v) if self.ones.contains(v));
            let [from, one, _] = wide(fewer.get(1)?, "sub")? else { return None };
            if copy != COPY || place(&fewer[0], &self.handed) != Some(rounds) || place(from, &self.handed) != Some(rounds) || constant(one) != Some(1) || !same(at, &var(counter)) || !by_one {
                return None;
            }
            let many = self.whole(a, &mut near);
            let last = self.fresh("last", Type::Int);
            self.own.insert(last.as_str().into());
            near.before.push(IRNode::Assign { name: last.as_str().into(), value: bin(var(counter), Token::Plus, bin(many.clone(), Token::Minus, int(1))) });
            // (the last one an int too)
            near.fits.push(bin(many, Token::Greater, int(0)));
            near.fits.push(bin(var(&last), Token::GreaterEqual, var(counter)));
            let step = vec![IRNode::Assign { name: counter.clone(), value: bin(var(counter), Token::Plus, int(1)) }];
            let body = self.with_ints(body, &With::Int(counter), counter, (&changed, &written), &mut known, &mut near);
            near.node = IRNode::Loop { cond: Some(bin(var(counter), Token::LessEqual, var(&last))), body, step };
            return Some(near);
        }
        let limit = self.as_int(b, &changed, &written, &mut known, &mut near)?;
        // (one without a sign is never below 0: what's below as an int isn't it)
        if same(signed, &int(0)) && !matches!(limit, Expr::Literal(_)) {
            near.fits.push(bin(limit.clone(), Token::GreaterEqual, int(0)));
        }
        if let Some([_, Expr::Variable(i)]) = wide(a, "from_int") {
            let both = (&changed[..], &written[..]);
            let body = self.with_ints(body, &With::Int(i), i, both, &mut known, &mut near);
            let step = self.with_ints(step, &With::Int(i), i, both, &mut known, &mut near);
            near.node = IRNode::Loop { cond: Some(bin(var(i), op.clone(), limit)), body, step };
            return Some(near);
        }
        // a counter of 64 bits, added to once, at the end of each round
        let counter = place(a, &self.handed)?;
        if !self.own.contains(counter) || self.shown.contains(counter) || written.iter().filter(|w| *w == counter).count() != 1 {
            return None;
        }
        let marker = |n: &IRNode| matches!(n, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_)));
        let (last, stepped) = match &step[..] {
            [only] => (only, true),
            [] => (body.iter().rev().find(|n| !marker(n))?, false),
            _ => return None,
        };
        let IRNode::Call { name: copy, args } = last else { return None };
        let [from, by, _] = wide(args.get(1)?, "add")? else { return None };
        if copy != COPY || place(&args[0], &self.handed) != Some(counter) || place(from, &self.handed) != Some(counter) {
            return None;
        }
        let by = self.as_int(by, &changed, &written, &mut known, &mut near)?;
        let n = match self.whole(a, &mut near) {
            Expr::Variable(n) => n,
            _ => unreachable!("a variable"),
        };
        let more = IRNode::Assign { name: n.clone(), value: bin(var(&n), Token::Plus, by) };
        let end = if stepped { body.len() } else { body.iter().rposition(|n| !marker(n)).expect("found above") };
        let mut body = self.with_ints(&body[..end], &With::Wide(counter), &n, (&changed, &written), &mut known, &mut near);
        let step = if stepped {
            vec![more]
        } else {
            body.push(more);
            Vec::new()
        };
        near.node = IRNode::Loop { cond: Some(bin(var(&n), op.clone(), limit)), body, step };
        near.after.push(IRNode::Call { name: ("__sf_wide_from_int").into(), args: vec![a.clone(), var(&n)] });
        Some(near)
    }

    /// `nodes`, of a loop that counts `with` what int `n` holds, with that read, and each index made of it an int's.
    fn with_ints(&mut self, nodes: &[IRNode], with: &With, n: &str, both: (&[Name], &[Name]), known: &mut Known, near: &mut Near) -> Vec<IRNode> {
        let mut nodes = nodes.to_vec();
        exprs_mut(&mut nodes, &mut |e| self.with_int(e, with, n, both, known, near));
        nodes
    }

    fn with_int(&mut self, e: &mut Expr, with: &With, n: &str, both: (&[Name], &[Name]), known: &mut Known, near: &mut Near) {
        if let Expr::Call { name, args } = e
            && matches!(&name[..], "__sf_near" | "__sf_near_unsigned")
            && let Expr::Unary { op: Token::Star, expr } = &args[0]
            && let Some(index) = self.index(expr, with, n, both, known, near)
        {
            *e = index;
            return;
        }
        if let With::Wide(counter) = with {
            if let Expr::Unary { op: Token::Star, expr } = e
                && matches!(&**expr, Expr::Cast { ty: Type::Pointer(to), .. } if **to == Type::Int)
                && place(expr, &self.handed) == Some(counter)
            {
                *e = var(n);
                return;
            }
            if matches!(e, Expr::Unary { op: Token::Ampersand, .. } | Expr::Variable(_)) && place(e, &self.handed) == Some(counter) {
                *e = self.extended(n);
                return;
            }
        }
        for c in children_mut(e) {
            self.with_int(c, with, n, both, known, near);
        }
    }

    /// The 64-bit index at `e` as an int, if it's what the loop counts with and what's beside that is the same all
    /// through the loop: `i`, `i + 1`, `row * width + i`.
    fn index(&mut self, e: &Expr, with: &With, n: &str, (changed, written): (&[Name], &[Name]), known: &mut Known, near: &mut Near) -> Option<Expr> {
        let (mut added, mut taken) = (Vec::new(), Vec::new());
        self.beside_wide(e, with, changed, written, &mut added, &mut taken).then_some(())?;
        // (the numbers written in the code all in one; another of either kind, not both)
        let written_ones = |from: &mut Vec<&Expr>| {
            let sum: i64 = from.iter().filter_map(|e| constant(e)).sum();
            from.retain(|e| constant(e).is_none());
            sum
        };
        let more = written_ones(&mut added) - written_ones(&mut taken);
        i32::try_from(more).ok()?;
        match (&added[..], &taken[..]) {
            ([], []) if more == 0 => Some(var(n)),
            ([], []) if more > 0 => Some(bin(var(n), Token::Plus, int(more))),
            ([], []) => Some(bin(var(n), Token::Minus, int(-more))),
            ([one], []) if more >= 0 => {
                let one = self.as_int(one, changed, written, known, near)?;
                Some(bin(var(n), Token::Plus, if more == 0 { one } else { bin(one, Token::Plus, int(more)) }))
            }
            ([], [one]) if more == 0 => {
                let one = self.as_int(one, changed, written, known, near)?;
                Some(bin(var(n), Token::Minus, one))
            }
            _ => None,
        }
    }

    /// Whether the 64-bit number at `e` is what the loop counts with and what's `added` to it and `taken` from it.
    fn beside_wide<'e>(&self, e: &'e Expr, with: &With, changed: &[Name], written: &[Name], added: &mut Vec<&'e Expr>, taken: &mut Vec<&'e Expr>) -> bool {
        let it = match with {
            With::Wide(counter) => place(e, &self.handed) == Some(counter),
            With::Int(i) => matches!(wide(e, "from_int"), Some([_, Expr::Variable(v)]) if v == i),
        };
        if it {
            return true;
        }
        if let Some([a, b, _]) = wide(e, "add") {
            for (a, b) in [(a, b), (b, a)] {
                if self.steady_wide(b, changed, written) && self.beside_wide(a, with, changed, written, added, taken) {
                    added.push(b);
                    return true;
                }
            }
        }
        if let Some([a, b, _]) = wide(e, "sub")
            && self.steady_wide(b, changed, written)
            && self.beside_wide(a, with, changed, written, added, taken)
        {
            taken.push(b);
            return true;
        }
        false
    }
}
