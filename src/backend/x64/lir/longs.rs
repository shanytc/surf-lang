//! Loops of 64-bit whole numbers done a whole vector at a time: 2 with SSE2, 4 with AVX2.
//!
//! SSE2 has no 64-bit comparison and no 64-bit multiplication, so there it's only what's shorter than one number at a time: sums,
//! bits, shifts, products with a number that's a few shifts, and what a number's sign decides (`d < 0 ? -d : d`). AVX2
//! compares them, and a product is put together from three of their halves:
//!
//! ```text
//! a * b  =  lo(a) lo(b)  +  (hi(a) lo(b) + hi(b) lo(a)) << 32         pmuludq three times
//! Σ a b  =  Σ lo(a) lo(b)  +  Σ (hi(a) lo(b) + hi(b) lo(a)) << 32     moved up once, after the rounds
//! ```
use crate::frontend::names::Name;
use super::*;

/// The greatest or the least of 64-bit numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Longest {
    pub greatest: bool,
    /// numbers without a sign, in lanes with their top bit turned round: they're in the same order then as ones with it
    pub unsigned: bool,
}

/// What a statement gives a 64-bit variable, or an element: a number at an address, or what one of the runtime's functions makes.
#[derive(Clone, Copy)]
enum Given<'e> {
    At(&'e Expr),
    Made(&'e str, &'e [Expr]),
}

impl<'e> Given<'e> {
    /// The function that makes it, and what of.
    fn made(self) -> Option<(&'e str, &'e [Expr])> {
        match self {
            Given::Made(name, args) => Some((name, args)),
            Given::At(e) => match uncast(e) {
                Expr::Call { name, args } if out_of(name, args).is_some_and(scratch) => Some((name.strip_prefix("__sf_wide_")?, args)),
                _ => None,
            },
        }
    }
}

/// Where runtime function `name` of 64-bit numbers puts what it makes.
fn out_of<'e>(name: &str, args: &'e [Expr]) -> Option<&'e Expr> {
    let at = match (name.strip_prefix("__sf_wide_")?, args.len()) {
        ("add" | "sub" | "mul" | "and" | "or" | "xor", 3) => 2,
        ("neg" | "not", 2) => 1,
        ("shl", 3) | ("shr", 4) => 2,
        ("set", 3) | ("from_int" | "from_u32", 2) => 0,
        _ => return None,
    };
    Some(&args[at])
}

/// Statement `node` as what it gives a 64-bit number to, and what.
fn given(node: &IRNode) -> Option<(&Expr, Given<'_>)> {
    let (IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args })) = node else { return None };
    if name == COPY {
        return matches!(args.get(2).and_then(CodeGen::constant), Some(8)).then(|| (&args[0], Given::At(&args[1])));
    }
    Some((out_of(name, args)?, Given::Made(name.strip_prefix("__sf_wide_")?, args)))
}

/// The variables `nodes` give 64-bit numbers.
fn given_to<'e>(nodes: &'e [IRNode], to: &mut HashSet<&'e str>) {
    for node in nodes {
        match node {
            IRNode::If { then_branch, else_branch, .. } => {
                given_to(then_branch, to);
                given_to(else_branch.as_deref().unwrap_or_default(), to);
            }
            IRNode::Call { args, .. } | IRNode::Eval(Expr::Call { args, .. }) => to.extend(args.iter().filter_map(wide_variable).map(|name| &**name).filter(|_| given(node).is_none())),
            _ => {}
        }
        to.extend(given(node).and_then(|(out, _)| wide_variable(out)).map(|name| &**name));
    }
}

/// Number `c` as powers of two added and taken away, as few as can be: 10 is 8 + 2, 15 is 16 - 1.
fn powers(c: i64) -> Vec<(u8, bool)> {
    let (mut c, mut n, mut found) = (i128::from(c), 0, Vec::new());
    while c != 0 && n < 64 {
        if c & 1 != 0 {
            let less = c & 3 == 3;
            found.push((n, less));
            c += if less { 1 } else { -1 };
        }
        c >>= 1;
        n += 1;
    }
    found
}

/// The 32-bit lanes `a` times the number `c`, if that's quicker than a product of any two: one or two powers of two, or,
/// where there are products of 16 bits only (SSE2), one of a number that fits in those: `a * c` is `c` times its lower half,
/// and `c` times its upper one, which only the result's upper half has.
pub(super) fn times<'e>(plan: &mut Plan<'e>, a: usize, c: i64, cpu: Cpu) -> Option<LanesOf<&'e Expr>> {
    let part = |plan: &mut Plan<'e>, by: u8| if by == 0 { a } else { lanes::valued(plan, LanesOf::Shift { way: lanes::Way::Left, a, by }) };
    match powers(c)[..] {
        [(by, false)] if by > 0 && by < 32 => Some(LanesOf::Shift { way: lanes::Way::Left, a, by }),
        [(low, less), (high, false)] if high < 32 => {
            let (low, high) = (part(plan, low), part(plan, high));
            Some(LanesOf::Bin(if less { VBin::Sub } else { VBin::Add }, high, low))
        }
        _ if cpu == Cpu::Sse2 && (1..65536).contains(&c) => {
            let both = lanes::valued(plan, LanesOf::Number(i64::from((c * 65537) as i32)));
            let upper = lanes::valued(plan, LanesOf::Plain("pmulhuw", a, both));
            let upper = lanes::valued(plan, LanesOf::Shift { way: lanes::Way::Left, a: upper, by: 16 });
            let lower = lanes::valued(plan, LanesOf::Plain("pmullw", a, both));
            Some(LanesOf::Bin(VBin::Add, lower, upper))
        }
        _ => None,
    }
}

/// A plan being made: what the loop's own 64-bit variables are (`plan.temps`), and what the loop changes.
struct Longs<'p, 'l, 'c, 'a, 'e> {
    lower: &'l Lower<'c, 'a>,
    plan: &'p mut Plan<'e>,
    changed: &'l HashSet<Name>,
    written: &'l HashSet<&'e str>,
}

/// The lanes where a condition holds: each bit set in those, or (`true`) in the others.
type Where = (usize, bool);

impl<'e> Longs<'_, '_, '_, '_, 'e> {
    fn value(&mut self, value: LanesOf<&'e Expr>) -> usize {
        lanes::valued(self.plan, value)
    }

    fn bin(&mut self, op: VBin, a: usize, b: usize) -> usize {
        self.value(LanesOf::Bin(op, a, b))
    }

    fn number(&self, of: usize) -> Option<i64> {
        if let LanesOf::Number(c) = self.plan.values[of] { Some(c) } else { None }
    }

    /// The 64-bit number at address `e`, in every lane.
    fn at(&mut self, e: &'e Expr) -> Option<usize> {
        let inner = uncast(e);
        match inner {
            Expr::Ternary { cond, then, otherwise } => self.choice(cond, then, otherwise),
            Expr::Call { name, args } if out_of(name, args).is_some_and(scratch) => {
                // (made of what's the same in every round: once before them)
                if matches!(name.as_str(), "__sf_wide_from_int" | "__sf_wide_from_u32") {
                    return self.lower.invariant(&args[1], self.changed).then(|| self.same(inner));
                }
                self.made(name.strip_prefix("__sf_wide_")?, args)
            }
            Expr::Binary { op: Token::Plus, .. } => {
                let array = self.lower.array_of(inner, 8, false, self.plan, self.changed)?;
                self.plan.late.push((array, self.plan.stores.len()));
                Some(self.value(LanesOf::Load(array)))
            }
            _ => {
                let name = wide_variable(inner)?;
                if let Some((_, at)) = self.plan.temps.iter().find(|(t, _)| *t == name.as_str()) {
                    return Some(*at);
                }
                // (what the round's sum comes to)
                if let Some(n) = self.plan.folds.iter().position(|(f, ..)| *f == name.as_str()) {
                    return self.lower.running(self.plan, n);
                }
                let known = self.lower.wide_home(inner).is_some_and(|v| self.lower.f.wide[v]) && !self.written.contains(name.as_str()) && name != self.plan.counter;
                if let Some(number) = self.lower.always.get(name).filter(|_| known) {
                    return Some(self.value(LanesOf::Number(*number)));
                }
                known.then(|| self.same(inner))
            }
        }
    }

    /// `e`, the same in every round.
    fn same(&mut self, e: &'e Expr) -> usize {
        let shown = format!("{e:?}");
        if let Some(found) = self.plan.values.iter().position(|v| matches!(v, LanesOf::Splat(x) if format!("{x:?}") == shown)) {
            return found;
        }
        self.plan.values.push(LanesOf::Splat(e));
        self.plan.values.len() - 1
    }

    fn given(&mut self, given: Given<'e>) -> Option<usize> {
        match given {
            Given::At(e) => self.at(e),
            Given::Made(name, args) => self.made(name, args),
        }
    }

    fn made(&mut self, name: &str, args: &'e [Expr]) -> Option<usize> {
        let op = match name {
            "set" => {
                let (low, high) = (CodeGen::constant(&args[1])?, CodeGen::constant(&args[2])?);
                return Some(self.value(LanesOf::Number(high << 32 | i64::from(low as u32))));
            }
            "not" => {
                let a = self.at(&args[0])?;
                return Some(self.value(LanesOf::Not(a)));
            }
            "neg" => {
                let a = self.at(&args[0])?;
                let zero = self.value(LanesOf::Number(0));
                return Some(self.bin(VBin::Sub, zero, a));
            }
            "shl" | "shr" => {
                let by = (CodeGen::constant(&args[1])? & 63) as u8;
                let a = self.at(&args[0])?;
                if by == 0 {
                    return Some(a);
                }
                if name == "shl" {
                    return Some(self.value(LanesOf::By("psllq", a, by)));
                }
                let moved = self.value(LanesOf::By("psrlq", a, by));
                if CodeGen::constant(&args[3])? == 0 {
                    return Some(moved);
                }
                // (the sign, moved too, spread to the bits above it: x ^ s - s)
                let sign = self.value(LanesOf::Number(i64::MIN.cast_unsigned().wrapping_shr(u32::from(by)).cast_signed()));
                let turned = self.bin(VBin::Xor, moved, sign);
                return Some(self.bin(VBin::Sub, turned, sign));
            }
            "mul" => {
                let (a, b) = (self.at(&args[0])?, self.at(&args[1])?);
                return self.times(a, b);
            }
            "add" => VBin::Add,
            "sub" => VBin::Sub,
            "and" => VBin::And,
            "or" => VBin::Or,
            "xor" => VBin::Xor,
            _ => return None,
        };
        let (a, b) = (self.at(&args[0])?, self.at(&args[1])?);
        Some(self.bin(op, a, b))
    }

    fn times(&mut self, a: usize, b: usize) -> Option<usize> {
        let (a, b) = if self.number(a).is_some() { (b, a) } else { (a, b) };
        let sse2 = self.lower.cg.cpu == Cpu::Sse2;
        if let Some(c) = self.number(b) {
            let mut parts = powers(c);
            if parts.len() <= if sse2 { 3 } else { 2 } {
                // (from one that's added, if any is)
                parts.sort_by_key(|(_, less)| *less);
                let mut sum = None;
                for (n, less) in parts {
                    let part = if n == 0 { a } else { self.value(LanesOf::By("psllq", a, n)) };
                    sum = Some(match (sum, less) {
                        (None, false) => part,
                        (None, true) => {
                            let zero = self.value(LanesOf::Number(0));
                            self.bin(VBin::Sub, zero, part)
                        }
                        (Some(sum), _) => self.bin(if less { VBin::Sub } else { VBin::Add }, sum, part),
                    });
                }
                return Some(sum.unwrap_or_else(|| self.value(LanesOf::Number(0))));
            }
        }
        if sse2 {
            return None;
        }
        let (low, cross) = self.halves(a, b);
        let Some(cross) = cross else { return Some(low) };
        let up = self.value(LanesOf::By("psllq", cross, 32));
        Some(self.bin(VBin::Add, low, up))
    }

    /// `a` × `b` as a sum: the product of their lower halves, and what's to be moved up by 32 bits, if there's any.
    fn halves(&mut self, a: usize, b: usize) -> (usize, Option<usize>) {
        let low = self.value(LanesOf::Plain("pmuludq", a, b));
        let high = |this: &mut Self, of: usize| match this.number(of) {
            Some(c) if c as u64 >> 32 == 0 => None,
            Some(c) => Some(this.value(LanesOf::Number((c as u64 >> 32) as i64))),
            None => Some(this.value(LanesOf::By("psrlq", of, 32))),
        };
        let mut cross = high(self, a).map(|up| self.value(LanesOf::Plain("pmuludq", up, b)));
        if a == b {
            return (low, cross.map(|c| self.bin(VBin::Add, c, c)));
        }
        if let Some(up) = high(self, b) {
            let other = self.value(LanesOf::Plain("pmuludq", up, a));
            cross = Some(cross.map_or(other, |c| self.bin(VBin::Add, c, other)));
        }
        (low, cross)
    }

    /// Every bit set where `x` is below 0.
    fn below(&mut self, x: usize) -> usize {
        if self.lower.cg.cpu == Cpu::Sse2 {
            let signs = self.value(LanesOf::By("psrad", x, 31));
            return self.value(LanesOf::Order("pshufd", signs, 245));
        }
        let zero = self.value(LanesOf::Number(0));
        self.value(LanesOf::Plain("pcmpgtq", zero, x))
    }

    /// `x` with its top bit turned round.
    fn turned(&mut self, x: usize) -> usize {
        if let Some(c) = self.number(x) {
            return self.value(LanesOf::Number(c ^ i64::MIN));
        }
        let top = self.value(LanesOf::Number(i64::MIN));
        self.bin(VBin::Xor, x, top)
    }

    /// What `cond` compares, if it's two 64-bit numbers: how, the two, and whether they have a sign.
    fn compared(cond: &'e Expr) -> Option<(Cc, &'e Expr, &'e Expr, bool)> {
        match cond {
            Expr::At { expr, .. } => Self::compared(expr),
            Expr::Cast { expr, ty: Type::Bool | Type::Int } if truth(expr) => Self::compared(expr),
            Expr::Binary { left, op, right } if is_comparison(op) && CodeGen::constant(right) == Some(0) => match &**left {
                Expr::Call { name, args } if name == "__sf_wide_cmp" && args.len() == 3 => Some((Cc::of(op), &args[0], &args[1], CodeGen::constant(&args[2])? != 0)),
                _ => None,
            },
            _ => None,
        }
    }

    fn holds(&mut self, cond: &'e Expr) -> Option<Where> {
        if let Some((cc, a, b, signed)) = Self::compared(cond) {
            let (a, b) = (self.at(a)?, self.at(b)?);
            return self.compare(cc, a, b, signed);
        }
        match cond {
            Expr::At { expr, .. } => self.holds(expr),
            Expr::Cast { expr, ty: Type::Bool | Type::Int } if truth(expr) => self.holds(expr),
            Expr::Binary { left, op: op @ (Token::AndAnd | Token::OrOr), right } => {
                let plain = |this: &mut Self, e| match this.holds(e)? {
                    (of, true) => Some(this.value(LanesOf::Not(of))),
                    (of, false) => Some(of),
                };
                let a = plain(self, left)?;
                let before = (self.plan.values.len(), self.plan.nulls.len());
                let b = plain(self, right)?;
                if !Lower::may_ask(self.plan, before) {
                    return None;
                }
                Some((self.bin(if *op == Token::AndAnd { VBin::And } else { VBin::Or }, a, b), false))
            }
            _ => None,
        }
    }

    fn compare(&mut self, cc: Cc, a: usize, b: usize, signed: bool) -> Option<Where> {
        let sse2 = self.lower.cg.cpu == Cpu::Sse2;
        if matches!(cc, Cc::E | Cc::Ne) {
            let same = if sse2 {
                let halves = self.value(LanesOf::Plain("pcmpeqd", a, b));
                let others = self.value(LanesOf::Order("pshufd", halves, 177));
                self.bin(VBin::And, halves, others)
            } else {
                self.value(LanesOf::Plain("pcmpeqq", a, b))
            };
            return Some((same, cc == Cc::Ne));
        }
        // (as `more > less`, or that turned round)
        let (more, less, not) = match cc {
            Cc::G => (a, b, false),
            Cc::L => (b, a, false),
            Cc::Le => (a, b, true),
            Cc::Ge => (b, a, true),
            _ => return None,
        };
        if signed && self.number(more) == Some(0) {
            return Some((self.below(less), not));
        }
        if signed && self.number(less) == Some(-1) {
            return Some((self.below(more), !not));
        }
        if sse2 {
            return None;
        }
        let (more, less) = if signed { (more, less) } else { (self.turned(more), self.turned(less)) };
        Some((self.value(LanesOf::Plain("pcmpgtq", more, less)), not))
    }

    fn choice(&mut self, cond: &'e Expr, then: &'e Expr, otherwise: &'e Expr) -> Option<usize> {
        if let Some(x) = self.without_sign(cond, then, otherwise) {
            return x;
        }
        let mask = self.holds(cond)?;
        let (from, nulls) = (self.plan.values.len(), self.plan.nulls.len());
        let (a, b) = (self.at(then)?, self.at(otherwise)?);
        (Lower::harmless(self.plan, from) && self.plan.nulls.len() == nulls).then(|| self.picked(mask, a, b))
    }

    /// `d < 0 ? -d : d`, however it's written: (d ^ s) - s, `s` all ones where it's below 0.
    fn without_sign(&mut self, cond: &'e Expr, then: &'e Expr, otherwise: &'e Expr) -> Option<Option<usize>> {
        let (cc, x, zero, true) = Self::compared(cond)? else { return None };
        let nought = matches!(uncast(zero), Expr::Call { name, args } if name == "__sf_wide_set" && args[1..].iter().all(|a| CodeGen::constant(a) == Some(0)));
        let (minus, plain) = match cc {
            Cc::L | Cc::Le => (then, otherwise),
            Cc::G | Cc::Ge => (otherwise, then),
            _ => return None,
        };
        let shown = |e: &Expr| format!("{:?}", uncast(e));
        let turned = matches!(uncast(minus), Expr::Call { name, args } if name == "__sf_wide_neg" && scratch(&args[1]) && shown(&args[0]) == shown(x));
        if !nought || !turned || shown(plain) != shown(x) {
            return None;
        }
        Some(self.at(x).map(|x| {
            let sign = self.below(x);
            let turned = self.bin(VBin::Xor, x, sign);
            self.bin(VBin::Sub, turned, sign)
        }))
    }

    fn picked(&mut self, (mask, not): Where, then: usize, otherwise: usize) -> usize {
        let (then, otherwise) = if not { (otherwise, then) } else { (then, otherwise) };
        if then == otherwise {
            return then;
        }
        if self.number(otherwise) == Some(0) {
            return self.bin(VBin::And, mask, then);
        }
        let rest = self.bin(VBin::AndNot, mask, otherwise);
        if self.number(then) == Some(0) {
            return rest;
        }
        let most = self.bin(VBin::And, mask, then);
        self.bin(VBin::Or, most, rest)
    }

    /// `if cond { x = ..; }` of variables of the loop's own: what each has then.
    fn branch(&mut self, cond: &'e Expr, then: &'e [IRNode], otherwise: &'e [IRNode]) -> Option<()> {
        let mask = self.holds(cond)?;
        let (from, nulls, before) = (self.plan.values.len(), self.plan.nulls.len(), self.plan.temps.clone());
        let mut ways = Vec::new();
        for branch in [then, otherwise] {
            self.plan.temps.clone_from(&before);
            for node in branch.iter().filter(|n| !marker(n)) {
                let (to, what) = given(node)?;
                let name = wide_variable(to)?;
                let place = self.plan.temps.iter().position(|(t, _)| *t == name.as_str())?;
                self.plan.temps[place].1 = self.given(what)?;
            }
            ways.push(self.plan.temps.clone());
        }
        if !Lower::harmless(self.plan, from) || self.plan.nulls.len() != nulls {
            return None;
        }
        for (n, (_, was)) in before.iter().enumerate() {
            let (a, b) = (ways[0][n].1, ways[1][n].1);
            self.plan.temps[n].1 = if a == *was && b == *was { *was } else { self.picked(mask, a, b) };
        }
        Some(())
    }

    /// What `s = ..` adds to `s` (or takes from it, or turns round in it), if it's that.
    fn folded(&mut self, name: &str, what: Given<'e>, only: Option<Where>) -> Option<Fold> {
        let (op, args) = what.made()?;
        let is_it = |e: &Expr| wide_variable(e).is_some_and(|v| v == name);
        let other = match args {
            [a, b, _] if is_it(a) && !is_it(b) => b,
            [a, b, _] if is_it(b) && !is_it(a) && op != "sub" => a,
            _ => return None,
        };
        let how = match op {
            "add" => Fold::Sum,
            "sub" => Fold::Count,
            "xor" => Fold::Flip,
            _ => return None,
        };
        let from = self.plan.values.len();
        // (a sum of products: the parts to be moved up are, once, after the rounds)
        if let Expr::Call { name, args } = uncast(other)
            && name == "__sf_wide_mul"
            && scratch(&args[2])
            && how == Fold::Sum
            && only.is_none()
            && self.lower.cg.cpu != Cpu::Sse2
        {
            let (a, b) = (self.at(&args[0])?, self.at(&args[1])?);
            if self.number(a).or(self.number(b)).is_none() {
                let (low, cross) = self.halves(a, b);
                self.fold(low, cross);
                return Some(how);
            }
        }
        let value = self.at(other)?;
        let value = match only {
            Some(mask) => {
                if !Lower::harmless(self.plan, from) {
                    return None;
                }
                let zero = self.value(LanesOf::Number(0));
                self.picked(mask, value, zero)
            }
            None => value,
        };
        self.fold(value, None);
        Some(how)
    }

    /// Notes that `value` is folded, and what's added to that moved up by 32 bits.
    fn fold(&mut self, value: usize, up: Option<usize>) {
        self.plan.after.push(totals::After { second: up.map(|up| (Fold::Sum, up, 1 << 32)), more: None });
        self.plan.folds.push(("", Fold::Sum, value));
    }
}

impl Lower<'_, '_> {
    /// The loop with this condition, body and step as a kernel of 64-bit whole numbers (see the top of this file).
    pub(super) fn long_plan<'e>(&self, cond: &'e Option<Expr>, body: &'e [IRNode], step: &'e [IRNode]) -> Option<Plan<'e>> {
        if self.f.small || self.cg.cpu == Cpu::Avx512 || body.len() > 40 {
            return None;
        }
        let mut written = HashSet::default();
        given_to(body, &mut written);
        let counts = |n: &IRNode| matches!(n, IRNode::If { cond, .. } if Longs::compared(cond).is_some());
        if written.is_empty() && !body.iter().any(|n| given(n).is_some() || counts(n)) {
            return None;
        }
        let (counter, limit, inclusive) = self.counted_up(cond, step)?;
        let mut changed = HashSet::default();
        assigned_names(body, &mut changed);
        frames_touched(body, &mut changed);
        changed.insert(counter.clone());
        if self.is_ptr(limit) || !self.invariant(limit, &changed) {
            return None;
        }
        let mut plan = Plan::new(counter, limit, inclusive);
        plan.size = 8;
        let mut own: HashSet<&'e str> = HashSet::default();
        let mut folded: HashSet<&'e str> = HashSet::default();
        let mut longs = Longs { lower: self, plan: &mut plan, changed: &changed, written: &written };
        // (a 64-bit variable of the program's, folded once)
        let home = |to: &'e Expr, folded: &mut HashSet<&'e str>| {
            let name = wide_variable(to)?.as_str();
            (self.wide_home(to).is_some_and(|v| self.f.wide[v]) && folded.insert(name)).then_some(name)
        };
        for node in body.iter().filter(|n| !marker(n)) {
            match node {
                IRNode::VarDecl(locals) if locals.iter().all(|l| l.init.is_none() && l.data.is_none() && matches!(&l.ty, Type::Array(of, 8) if **of == Type::U8)) => {
                    own.extend(locals.iter().map(|l| l.name.as_str()));
                }
                IRNode::Eval(Expr::Call { name, args }) if name == NONNULL => match &args[..] {
                    [p, Expr::Literal(Literal::String(at))] if self.invariant(p, &changed) => longs.plan.nulls.push((p, at.as_str())),
                    _ => return None,
                },
                // (a variable of the loop's own starts as 0)
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) if name == "__sf_zero" && args.len() == 2 && CodeGen::constant(&args[1]) == Some(8) => {
                    let name = wide_variable(&args[0]).filter(|v| own.contains(v.as_str()))?;
                    let zero = longs.value(LanesOf::Number(0));
                    longs.put(name, zero);
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    let then: Vec<&IRNode> = then_branch.iter().filter(|n| !marker(n)).collect();
                    let first = then.first()?;
                    if given(first).and_then(|(to, _)| wide_variable(to)).is_some_and(|v| own.contains(v.as_str())) {
                        longs.branch(cond, then_branch, else_branch.as_deref().unwrap_or_default())?;
                        continue;
                    }
                    if then.len() != 1 || else_branch.is_some() {
                        return None;
                    }
                    // `if a[i] > k { n += 1; }`: how many
                    if let IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } } = first {
                        let fine = matches!(&**left, Expr::Variable(v) if v == name) && CodeGen::constant(right) == Some(1) && name != counter && matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int))) && folded.insert(name);
                        let (mask, false) = longs.holds(cond).filter(|_| fine)? else { return None };
                        longs.fold(mask, None);
                        let last = longs.plan.folds.last_mut()?;
                        (last.0, last.1) = (name, Fold::Count);
                        continue;
                    }
                    let (to, what) = given(first)?;
                    let name = home(to, &mut folded)?;
                    // `if a[i] > m { m = a[i]; }`: the greatest, or the least
                    if let (Some((cc, a, b, signed)), Given::At(x)) = (Longs::compared(cond), what) {
                        let is_it = |e: &Expr| wide_variable(e).is_some_and(|v| v == name);
                        let shown = |e: &Expr| format!("{:?}", uncast(e));
                        let greatest = match cc {
                            Cc::G | Cc::Ge if is_it(b) && shown(a) == shown(x) => Some(true),
                            Cc::L | Cc::Le if is_it(a) && shown(b) == shown(x) => Some(true),
                            Cc::L | Cc::Le if is_it(b) && shown(a) == shown(x) => Some(false),
                            Cc::G | Cc::Ge if is_it(a) && shown(b) == shown(x) => Some(false),
                            _ => None,
                        };
                        if let Some(greatest) = greatest {
                            longs.longest(name, x, Longest { greatest, unsigned: !signed })?;
                            continue;
                        }
                    }
                    // `if a[i] > k { s += a[i]; }`
                    let mask = longs.holds(cond)?;
                    let how = longs.folded(name, what, Some(mask))?;
                    let last = longs.plan.folds.last_mut()?;
                    (last.0, last.1) = (name, how);
                }
                _ => {
                    let (to, what) = given(node)?;
                    if let Some(name) = wide_variable(to) {
                        if own.contains(name.as_str()) {
                            let value = longs.given(what)?;
                            longs.put(name, value);
                            continue;
                        }
                        let name = home(to, &mut folded)?;
                        // `m = a[i] > m ? a[i] : m`
                        if let Given::At(e) = what
                            && let Expr::Ternary { cond, then, otherwise } = uncast(e)
                        {
                            let (cc, a, b, signed) = Longs::compared(cond)?;
                            let is_it = |e: &Expr| wide_variable(e).is_some_and(|v| v == name);
                            let shown = |e: &Expr| format!("{:?}", uncast(e));
                            // (the element taken where it's more, or the variable where it's less)
                            let (x, taken) = if is_it(otherwise) { (&**then, true) } else if is_it(then) { (&**otherwise, false) } else { return None };
                            let more = match cc {
                                Cc::G | Cc::Ge if is_it(b) && shown(a) == shown(x) => true,
                                Cc::L | Cc::Le if is_it(a) && shown(b) == shown(x) => true,
                                Cc::L | Cc::Le if is_it(b) && shown(a) == shown(x) => false,
                                Cc::G | Cc::Ge if is_it(a) && shown(b) == shown(x) => false,
                                _ => return None,
                            };
                            longs.longest(name, x, Longest { greatest: more == taken, unsigned: !signed })?;
                            continue;
                        }
                        let how = longs.folded(name, what, None)?;
                        let last = longs.plan.folds.last_mut()?;
                        (last.0, last.1) = (name, how);
                        continue;
                    }
                    let Expr::Binary { op: Token::Plus, .. } = uncast(to) else { return None };
                    let value = longs.given(what)?;
                    let array = self.array_of(uncast(to), 8, false, longs.plan, &changed)?;
                    longs.plan.stores.push((array, value));
                }
            }
        }
        if plan.refs.is_empty() || plan.stores.is_empty() && plan.folds.is_empty() {
            return None;
        }
        plan.turn_round(self.cg.cpu)?;
        plan.only_used();
        self.kept_apart(&plan).then_some(plan)
    }

    /// After the rounds: the greatest or the least (`made`), and how many (`counted`), given to the variables they're for.
    pub(super) fn longest_given(&mut self, made: &[(V, V, Longest)], counted: &[(V, V)]) {
        for (v, to, longest) in made {
            let mut found = *to;
            if longest.unsigned {
                found = self.top_turned(found);
            }
            self.emit(Ins::Mov { dst: *v, src: Op::R(found) });
        }
        for (v, to) in counted {
            self.emit(Ins::Mov { dst: *v, src: Op::R(*to) });
        }
    }

    /// `v` with its top bit turned round.
    pub(super) fn top_turned(&mut self, v: V) -> V {
        let top = self.reg(Op::I(i64::MIN), true);
        let dst = self.v(true);
        self.emit(Ins::Bin { op: BinOp::Xor, wide: true, dst, a: v, b: Op::R(top) });
        dst
    }
}

impl<'e> Longs<'_, '_, '_, '_, 'e> {
    fn put(&mut self, name: &'e str, value: usize) {
        match self.plan.temps.iter_mut().find(|(t, _)| *t == name) {
            Some((_, was)) => *was = value,
            None => self.plan.temps.push((name, value)),
        }
    }

    fn longest(&mut self, name: &'e str, x: &'e Expr, how: Longest) -> Option<()> {
        if self.lower.cg.cpu == Cpu::Sse2 {
            return None;
        }
        let mut value = self.at(x)?;
        if how.unsigned {
            value = self.turned(value);
        }
        self.fold(value, None);
        let last = self.plan.folds.last_mut()?;
        (last.0, last.1) = (name, Fold::Long(how));
        Some(())
    }
}

impl VectorCode {
    /// Register `acc`'s lanes, each `x`'s where that's greater (or less).
    pub(super) fn longer(&mut self, greatest: bool, width: i64, acc: usize, x: usize) {
        let [acc, x, mask] = [acc, x, 15].map(|r| Self::reg(width, r));
        self.line(if greatest { format!("vpcmpgtq {mask}, {x}, {acc}") } else { format!("vpcmpgtq {mask}, {acc}, {x}") });
        self.line(format!("vblendvpd {acc}, {acc}, {x}, {mask}"));
    }

    /// The greatest or least of `acc`'s lanes, into its first.
    pub(super) fn longest_across(&mut self, greatest: bool, acc: usize) {
        self.line(format!("vextracti128 xmm13, ymm{acc}, 1"));
        self.longer(greatest, 16, acc, 13);
        self.line(format!("vpshufd xmm13, xmm{acc}, 78"));
        self.longer(greatest, 16, acc, 13);
    }
}
