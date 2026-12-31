//! Loops of `f32`s or doubles done a whole vector at a time: 4 `f32`s with SSE2, 8 with AVX2, 16 with AVX-512 (2, 4, 8
//! doubles).
//!
//! Each lane does what the loop does with its element, in the same order, so the numbers are the same to the last bit. A sum
//! of them would be another number in another order: what's added is worked out in all lanes at once, and then added one
//! lane after another (`Fold::Row`), where there's enough to work out. The greatest or least of them can be in lanes too:
//!
//! ```text
//! for i in 0..n { if a[i] > m { m = a[i]; } }      maxps x, m     x where it's greater, else m: as the loop has it,
//!                                                                 for a number that isn't one (NaN) too
//! ```
//! Only which of 0.0 and -0.0 comes first can differ, and a NaN `m` started from: where the greatest is one of those, the loop does it
//! all again (see `Lower::vectorized`).
//!
//! What's divided by is compared with 0 in all lanes at once: a round with one that's 0 isn't done, and the loop itself, one
//! element after another from there on, stops the program where it always did (`Plan::stops`).
use crate::frontend::names::Name;
use super::*;

static NEGATIVE_ZERO: Expr = Expr::Literal(Literal::Float(-0.0));
static ZERO: Expr = Expr::Literal(Literal::Float(0.0));

/// Number `e` as written in the code, if it's a float or a whole number.
fn number(e: &Expr) -> Option<f64> {
    match e {
        Expr::Literal(Literal::Float(x)) => Some(*x),
        Expr::At { expr, .. } => number(expr),
        Expr::Cast { expr, ty: Type::Float } => number(expr),
        Expr::Unary { op: Token::Minus, expr } => number(expr).map(|x| -x),
        Expr::Literal(Literal::Int(_)) => CodeGen::constant(e).map(|c| c as i32 as f64),
        _ => None,
    }
}

/// The bits of number `e` in a lane of `size` bytes, if it's one written in the code.
pub(super) fn lane_bits(e: &Expr, size: u8) -> Option<i64> {
    let bits = number(e)?.to_bits();
    if size == 8 { Some(bits as i64) } else { singles::as_single(bits).map(|b| i64::from(b as i32)) }
}

impl Lower<'_, '_> {
    /// The loop with this condition, body and step as a kernel of `f32`s or doubles, if it can be one (see the top of this file).
    pub(super) fn real_plan<'e>(&self, cond: &'e Option<Expr>, body: &'e [IRNode], step: &'e [IRNode]) -> Option<Plan<'e>> {
        if self.f.small {
            return None;
        }
        let (counter, limit, inclusive) = self.counted_up(cond, step)?;
        // (the size of what it reads or writes first)
        let mut size = 0;
        for_exprs(body, &mut |e| {
            crate::backend::common::walk_expr(e, &mut |e| {
                if let Expr::Unary { op: Token::Star, expr } = e
                    && size == 0
                {
                    size = match stored(self.cg.types, expr) {
                        Ty::F32 => 4,
                        Ty::Float => 8,
                        _ => 1,
                    };
                }
            })
        });
        for node in body {
            if let IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, .. } = node
                && size == 0
            {
                size = match stored(self.cg.types, expr) {
                    Ty::F32 => 4,
                    Ty::Float => 8,
                    _ => 1,
                };
            }
        }
        if !matches!(size, 4 | 8) {
            return None;
        }
        let mut changed = HashSet::default();
        assigned_names(body, &mut changed);
        frames_touched(body, &mut changed);
        changed.insert(counter.clone());
        if self.is_ptr(limit) || !self.invariant(limit, &changed) {
            return None;
        }
        let mut plan = Plan::new(counter, limit, inclusive);
        (plan.size, plan.real) = (size, true);
        let real = if size == 4 { Ty::F32 } else { Ty::Float };
        // (the variables of the loop's own: each what it was last given in the round)
        let mut own: HashSet<&'e str> = HashSet::default();
        let mut folded: HashSet<&'e str> = HashSet::default();
        let mut fold = |plan: &mut Plan<'e>, name: &'e Name, of: &Ty, how: Fold, value: usize| {
            let fine = name != counter && matches!(self.vars.get(name), Some((Place::Reg(_), ty)) if ty == of) && folded.insert(name);
            plan.folds.push((name.as_str(), how, value));
            fine.then_some(())
        };
        for node in body.iter().filter(|n| !marker(n)) {
            match node {
                IRNode::VarDecl(locals) if locals.iter().all(|l| l.init.is_none() && l.data.is_none() && self.cg.types.var(&l.name).resolved() == real) => {
                    own.extend(locals.iter().map(|l| l.name.as_str()));
                }
                IRNode::Eval(Expr::Call { name, args }) if name == NONNULL => match &args[..] {
                    [p, Expr::Literal(Literal::String(at))] if self.invariant(p, &changed) => plan.nulls.push((p, at.as_str())),
                    _ => return None,
                },
                IRNode::Assign { name, value } if own.contains(name.as_str()) => {
                    let value = self.real_lanes(value, true, &mut plan, &changed)?;
                    match plan.temps.iter_mut().find(|(t, _)| *t == name.as_str()) {
                        Some((_, was)) => *was = value,
                        None => plan.temps.push((name.as_str(), value)),
                    }
                }
                // `s += a[i] * b[i];`
                IRNode::Assign { name, value } => {
                    let mut sum = value;
                    while let Expr::Cast { expr, ty: Type::F32 } | Expr::At { expr, .. } = sum {
                        sum = expr;
                    }
                    let Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } = sum else { return None };
                    let is_it = |e: &Expr| matches!(e, Expr::Variable(v) if v == name);
                    let added = match () {
                        _ if is_it(left) => right,
                        _ if is_it(right) && *op == Token::Plus => left,
                        _ => return None,
                    };
                    let value = self.real_lanes(added, false, &mut plan, &changed)?;
                    fold(&mut plan, name, &real, Fold::Row { taken: *op == Token::Minus }, value)?;
                }
                IRNode::Store { dst: Expr::Unary { op: Token::Star, expr }, value } if stored(self.cg.types, expr) == real => {
                    let value = self.real_lanes(value, true, &mut plan, &changed)?;
                    let array = self.array_of(expr, size, false, &mut plan, &changed)?;
                    plan.stores.push((array, value));
                }
                IRNode::If { cond, then_branch, else_branch } if then_branch.iter().any(|n| matches!(n, IRNode::Assign { name, .. } if own.contains(name.as_str()))) => {
                    self.real_branch(cond, (then_branch, else_branch.as_deref().unwrap_or_default()), &mut plan, &changed)?;
                }
                IRNode::If { cond, then_branch, else_branch: None } => {
                    let then: Vec<&IRNode> = then_branch.iter().filter(|n| !marker(n)).collect();
                    let [IRNode::Assign { name, value }] = then[..] else { return None };
                    let is_it = |e: &Expr| matches!(e, Expr::Variable(v) if v == name);
                    match (cond, value) {
                        // `if a[i] > k { n += 1; }`: how many
                        (_, Expr::Binary { left, op: Token::Plus, right }) if is_it(left) && CodeGen::constant(right) == Some(1) => {
                            let mask = self.real_mask(cond, &mut plan, &changed)?;
                            fold(&mut plan, name, &Ty::Int, Fold::Count, mask)?;
                        }
                        // `if a[i] > m { m = a[i]; }`: the greatest, or the least
                        (Expr::Binary { left, op, right }, _) => {
                            let shown = format!("{value:?}");
                            let how = match op {
                                Token::Greater if is_it(right) && format!("{left:?}") == shown => Fold::Max,
                                Token::Less if is_it(left) && format!("{right:?}") == shown => Fold::Max,
                                Token::Less if is_it(right) && format!("{left:?}") == shown => Fold::Min,
                                Token::Greater if is_it(left) && format!("{right:?}") == shown => Fold::Min,
                                _ => return None,
                            };
                            let value = self.real_lanes(value, true, &mut plan, &changed)?;
                            fold(&mut plan, name, &real, how, value)?;
                        }
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
        if plan.refs.is_empty() || plan.stores.is_empty() && plan.folds.is_empty() {
            return None;
        }
        // (a sum's lanes are taken out one by one: worth it for what's worked out before, not for numbers just read)
        if plan.folds.iter().any(|(_, how, _)| matches!(how, Fold::Row { .. })) {
            // (a division or a root takes as long as many of the rest)
            let work = plan.values.iter().enumerate().map(|(n, v)| match v {
                _ if plan.stops.contains(&n) => 0,
                LanesOf::Bin(VBin::Div, ..) | LanesOf::Root(_) => 2,
                LanesOf::Bin(..) | LanesOf::Mask { .. } => 1,
                _ => 0,
            });
            let worked_out: i32 = work.sum();
            if worked_out < if vector_bytes(self.cg.cpu) / i64::from(size) >= 4 { 1 } else { 2 } {
                return None;
            }
        }
        // (the greatest is worked out again from the start at times: what stopped the rounds would be left to do first)
        if !plan.stops.is_empty() && plan.folds.iter().any(|(_, how, _)| matches!(how, Fold::Max | Fold::Min)) {
            return None;
        }
        plan.turn_round(self.cg.cpu)?;
        self.kept_apart(&plan).then_some(plan)
    }

    /// `e` in every lane, a number the lanes hold exactly: with `rounded`, one of more digits that's asked for only rounded to
    /// theirs.
    fn real_lanes<'e>(&self, e: &'e Expr, rounded: bool, plan: &mut Plan<'e>, changed: &HashSet<Name>) -> Option<usize> {
        let single = plan.size == 4;
        let real = if single { Ty::F32 } else { Ty::Float };
        // (what has been worked out from what's an `f32` each: rounded once, see `singles`)
        let exact = |rounded: bool| !single || rounded || self.cg.types.of(e).resolved() == Ty::F32;
        let value = match e {
            _ if lane_bits(e, plan.size).is_some() => {
                let bits = lane_bits(e, plan.size);
                if let Some(found) = plan.values.iter().position(|v| matches!(v, LanesOf::Splat(e) if lane_bits(e, plan.size) == bits)) {
                    return Some(found);
                }
                plan.values.push(LanesOf::Splat(e));
                return Some(plan.values.len() - 1);
            }
            Expr::At { expr, .. } if !matches!(&**expr, Expr::Binary { op: Token::Slash | Token::Percent, .. }) => return self.real_lanes(expr, rounded, plan, changed),
            // (a divisor that's 0 stops the program)
            Expr::At { expr, .. } => match &**expr {
                Expr::Binary { op: Token::Slash, right, .. } if number(right).is_some_and(|x| x != 0.0) => return self.real_lanes(expr, rounded, plan, changed),
                Expr::Binary { op: Token::Slash, right, .. } if number(right).is_none() => {
                    let value = self.real_lanes(expr, rounded, plan, changed)?;
                    let LanesOf::Bin(VBin::Div, _, by) = plan.values[value] else { return None };
                    let zero = self.real_lanes(&ZERO, false, plan, changed)?;
                    let stop = lanes::valued(plan, LanesOf::Mask { cc: Cc::E, a: by, b: zero });
                    if !plan.stops.contains(&stop) {
                        plan.stops.push(stop);
                    }
                    return Some(value);
                }
                _ => return None,
            },
            Expr::Cast { expr, ty: Type::F32 } if single => return self.real_lanes(expr, true, plan, changed),
            Expr::Cast { expr, ty: Type::Float } if self.cg.types.of(expr).resolved() == real => return self.real_lanes(expr, false, plan, changed),
            Expr::Variable(v) if plan.temps.iter().any(|(t, _)| t == v) => return plan.temps.iter().find(|(t, _)| t == v).map(|(_, i)| *i),
            Expr::Unary { op: Token::Star, expr } if stored(self.cg.types, expr) == real => {
                let array = self.array_of(expr, plan.size, false, plan, changed)?;
                plan.late.push((array, plan.stores.len()));
                if let Some(found) = plan.values.iter().position(|v| matches!(v, LanesOf::Load(a) if *a == array)) {
                    return Some(found);
                }
                plan.values.push(LanesOf::Load(array));
                return Some(plan.values.len() - 1);
            }
            Expr::Variable(_) if self.cg.types.of(e).resolved() == real && self.invariant(e, changed) => {
                if let Some(found) = plan.values.iter().position(|v| matches!(v, LanesOf::Splat(Expr::Variable(x)) if matches!(e, Expr::Variable(y) if x == y))) {
                    return Some(found);
                }
                plan.values.push(LanesOf::Splat(e));
                return Some(plan.values.len() - 1);
            }
            Expr::Unary { op: Token::Minus, expr } => {
                let a = self.real_lanes(expr, false, plan, changed)?;
                let signs = self.real_lanes(&NEGATIVE_ZERO, false, plan, changed)?;
                LanesOf::Bin(VBin::Xor, a, signs)
            }
            Expr::Binary { left, op, right } if self.cg.types.of(e).resolved().is_float() && exact(rounded) => {
                let op = match op {
                    Token::Plus => VBin::Add,
                    Token::Minus => VBin::Sub,
                    Token::Star => VBin::Mul,
                    Token::Slash => VBin::Div,
                    _ => return None,
                };
                let a = self.real_lanes(left, false, plan, changed)?;
                let b = self.real_lanes(right, false, plan, changed)?;
                LanesOf::Bin(op, a, b)
            }
            Expr::Ternary { cond, then, otherwise } => {
                let mask = self.real_mask(cond, plan, changed)?;
                let (from, nulls, stops) = (plan.values.len(), plan.nulls.len(), plan.stops.len());
                let a = self.real_lanes(then, rounded, plan, changed)?;
                Self::stops_where(plan, stops, mask, true);
                let stops = plan.stops.len();
                let b = self.real_lanes(otherwise, rounded, plan, changed)?;
                Self::stops_where(plan, stops, mask, false);
                return (Self::harmless(plan, from) && plan.nulls.len() == nulls).then(|| Self::real_picked(plan, mask, a, b));
            }
            Expr::Call { name, args } => {
                let [x] = &args[..] else { return None };
                match callee(self.cg, name) {
                    "sqrt" if exact(rounded) => LanesOf::Root(self.real_lanes(x, false, plan, changed)?),
                    "fabs" | "__sf_fabs" => {
                        let a = self.real_lanes(x, false, plan, changed)?;
                        let signs = self.real_lanes(&NEGATIVE_ZERO, false, plan, changed)?;
                        LanesOf::Bin(VBin::AndNot, signs, a)
                    }
                    _ => return None,
                }
            }
            _ => return None,
        };
        Some(lanes::valued(plan, value))
    }

    /// Every bit set in the lanes where `cond` holds, a comparison of what the lanes hold; none in the others.
    fn real_mask<'e>(&self, cond: &'e Expr, plan: &mut Plan<'e>, changed: &HashSet<Name>) -> Option<usize> {
        let value = match cond {
            Expr::At { expr, .. } => return self.real_mask(expr, plan, changed),
            Expr::Cast { expr, ty: Type::Bool | Type::Int } if truth(expr) => return self.real_mask(expr, plan, changed),
            Expr::Binary { left, op: op @ (Token::AndAnd | Token::OrOr), right } => {
                let a = self.real_mask(left, plan, changed)?;
                let (before, stops) = ((plan.values.len(), plan.nulls.len()), plan.stops.len());
                let b = self.real_mask(right, plan, changed)?;
                if !Self::may_ask(plan, before) {
                    return None;
                }
                // (`x != 0.0 && y / x > 2.0`)
                Self::stops_where(plan, stops, a, *op == Token::AndAnd);
                LanesOf::Bin(if *op == Token::AndAnd { VBin::And } else { VBin::Or }, a, b)
            }
            Expr::Binary { left, op, right } if is_comparison(op) => {
                let a = self.real_lanes(left, false, plan, changed)?;
                let b = self.real_lanes(right, false, plan, changed)?;
                LanesOf::Mask { cc: Cc::of(op), a, b }
            }
            _ => return None,
        };
        Some(lanes::valued(plan, value))
    }

    /// What stops the rounds of `plan`, all but the first `from`, only where `mask` is set (or isn't): what's divided
    /// by on one side of a choice.
    fn stops_where(plan: &mut Plan, from: usize, mask: usize, set: bool) {
        for n in from..plan.stops.len() {
            plan.stops[n] = lanes::valued(plan, LanesOf::Bin(if set { VBin::And } else { VBin::AndNot }, mask, plan.stops[n]));
        }
    }

    /// `then` in the lanes where `mask` is set, `otherwise` in the others.
    fn real_picked(plan: &mut Plan, mask: usize, then: usize, otherwise: usize) -> usize {
        if then == otherwise {
            return then;
        }
        // (`maxps p, q` is p > q ? p : q, `minps` p < q ? p : q: the second where they're equal or one is no number)
        if let LanesOf::Mask { cc: cc @ (Cc::G | Cc::L), a, b } = plan.values[mask] {
            let (same, other) = if cc == Cc::G { (VBin::Max, VBin::Min) } else { (VBin::Min, VBin::Max) };
            if (a, b) == (then, otherwise) {
                return lanes::valued(plan, LanesOf::Bin(same, a, b));
            }
            if (a, b) == (otherwise, then) {
                return lanes::valued(plan, LanesOf::Bin(other, b, a));
            }
        }
        // (`x < 0 ? -x : x`: the sign turned round where the mask is)
        let signs = if plan.size == 4 { i64::from(i32::MIN) } else { i64::MIN };
        let turned = |plan: &Plan, v: usize, of: usize| match plan.values[v] {
            LanesOf::Bin(VBin::Xor, a, b) if a == of && matches!(plan.values[b], LanesOf::Splat(e) if lane_bits(e, plan.size) == Some(signs)) => Some(b),
            _ => None,
        };
        if let Some(signs) = turned(plan, then, otherwise) {
            let these = lanes::valued(plan, LanesOf::Bin(VBin::And, mask, signs));
            return lanes::valued(plan, LanesOf::Bin(VBin::Xor, otherwise, these));
        }
        if let Some(signs) = turned(plan, otherwise, then) {
            let these = lanes::valued(plan, LanesOf::Bin(VBin::AndNot, mask, signs));
            return lanes::valued(plan, LanesOf::Bin(VBin::Xor, then, these));
        }
        let zero = |plan: &Plan, v: usize| matches!(plan.values[v], LanesOf::Splat(e) if lane_bits(e, plan.size) == Some(0));
        if zero(plan, otherwise) {
            return lanes::valued(plan, LanesOf::Bin(VBin::And, mask, then));
        }
        let rest = lanes::valued(plan, LanesOf::Bin(VBin::AndNot, mask, otherwise));
        if zero(plan, then) {
            return rest;
        }
        let most = lanes::valued(plan, LanesOf::Bin(VBin::And, mask, then));
        lanes::valued(plan, LanesOf::Bin(VBin::Or, most, rest))
    }

    /// `if cond { x = ..; }` of variables of the loop's own, each given a value before: what each has then.
    fn real_branch<'e>(&self, cond: &'e Expr, (then, otherwise): (&'e [IRNode], &'e [IRNode]), plan: &mut Plan<'e>, changed: &HashSet<Name>) -> Option<()> {
        let mask = self.real_mask(cond, plan, changed)?;
        let (from, nulls, before) = (plan.values.len(), plan.nulls.len(), plan.temps.clone());
        let mut ways = Vec::new();
        for (branch, taken) in [(then, true), (otherwise, false)] {
            let stops = plan.stops.len();
            plan.temps.clone_from(&before);
            for node in branch.iter().filter(|n| !marker(n)) {
                let IRNode::Assign { name, value } = node else { return None };
                let place = plan.temps.iter().position(|(t, _)| *t == name.as_str())?;
                plan.temps[place].1 = self.real_lanes(value, true, plan, changed)?;
            }
            Self::stops_where(plan, stops, mask, taken);
            ways.push(plan.temps.clone());
        }
        if !Self::harmless(plan, from) || plan.nulls.len() != nulls {
            return None;
        }
        for (n, (_, was)) in before.iter().enumerate() {
            let (a, b) = (ways[0][n].1, ways[1][n].1);
            plan.temps[n].1 = if a == *was && b == *was { *was } else { Self::real_picked(plan, mask, a, b) };
        }
        Some(())
    }

    /// After the rounds of `plan`, whose greatest or least are in `made` and which got to `counter`: those given to the loop's own
    /// variables, or nothing, the loop left to do it all, where one is 0 (which 0 it found first isn't known). Unless it
    /// was 0 before, or no number: nothing is greater than itself, so it's what it was, in every lane.
    pub(super) fn greatest_given(&mut self, made: &[(V, V)], (from, to): (V, V), skip: B) {
        let zero = self.fconst(0.0);
        for (was, found) in made {
            let (doubtful, next) = (self.block(), self.block());
            self.end(Term::Br { cc: Cc::E, wide: false, cmp: Cmp::Float(*found, zero), yes: doubtful, no: next });
            self.start(doubtful);
            self.end(Term::Br { cc: Cc::E, wide: false, cmp: Cmp::Float(*was, zero), yes: next, no: skip });
            self.start(next);
        }
        for (v, found) in made {
            self.fmov(*v, *found);
        }
        self.emit(Ins::Mov { dst: to, src: Op::R(from) });
    }
}

impl VectorCode {
    /// The first lane of `acc` plus (or less) each lane of `a`, `f32`s or doubles, one after another.
    pub(super) fn in_a_row(&mut self, taken: bool, size: u8, width: i64, acc: usize, a: usize) {
        let word = format!("{}{}", if taken { "sub" } else { "add" }, if size == 4 { "ss" } else { "sd" });
        for quarter in 0..width / 16 {
            // (each 16 bytes in a register's lower part)
            let from = match quarter {
                0 => a,
                1 | 3 => {
                    self.line(format!("vextracti128 xmm13, ymm{}, 1", if quarter == 1 { a } else { 13 }));
                    13
                }
                _ => {
                    self.line(format!("vextracti64x4 ymm13, zmm{a}, 1"));
                    13
                }
            };
            for lane in 0..16 / i64::from(size) {
                // (lane by lane: the order of 4, or of the two halves)
                let order = if size == 4 { lane * 0b0101_0101 } else { 0xEE };
                let one = if lane == 0 { from } else { 15 };
                match self.cpu {
                    Cpu::Any | Cpu::Sse2 => {
                        if lane != 0 {
                            self.line(format!("pshufd xmm15, xmm{from}, {order}"));
                        }
                        self.line(format!("{word} xmm{acc}, xmm{one}"));
                    }
                    _ => {
                        if lane != 0 {
                            self.line(format!("vpshufd xmm15, xmm{from}, {order}"));
                        }
                        self.line(format!("v{word} xmm{acc}, xmm{acc}, xmm{one}"));
                    }
                }
            }
        }
    }
}
