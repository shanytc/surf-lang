//! 64-bit totals of what some of a loop's elements give, in vector registers:
//!
//! ```c
//! for (int i = 2; i <= n; i++) if (prime[i]) total += i;       // the places of those a condition holds for
//! for (int i = 0; i < n; i++) if (s[i] == '\n') lines += 1;    // how many
//! for (int i = 0; i < n; i++) if (a[i] > k) sum += a[i];       // what they are
//! ```
//!
//! with elements of fewer bits than the total has. What's picked is worked out in lanes of an element's size (see `smalls`), 0 where
//! the condition doesn't hold, and added up as far as 64 bits in each round: bytes by `psadbw`, eight into one, and wider lanes by their
//! halves. A place is the round's own first place, the same for all in it, and how far on from there:
//!
//! ```text
//! Σ i  =  Σ (first + k)  =  first × how many  +  Σ k
//! ```
//!
//! for each eight bytes of a round: two `psadbw`s, of 1s and of 0 to 7 where the condition holds, and one product.

use super::smalls::{Narrow, Small, Where};
use super::*;

/// How far each element is from the first in the same 64 bits: bytes, 16 bits and ints.
static BYTES_ON: Expr = Expr::Literal(Literal::Int(0x0706_0504_0302_0100));
static SHORTS_ON: Expr = Expr::Literal(Literal::Int(0x0003_0002_0001_0000));
static INTS_ON: Expr = Expr::Literal(Literal::Int(0x0000_0001_0000_0000));
static LOWER_HALVES: Expr = Expr::Literal(Literal::Int(0xffff_ffff));

/// What's added to a total: a number known now, the loop's counter, or what's worked out of its elements.
enum Added<'e> {
    Number(i64),
    Place,
    Value(&'e Expr, bool),
}

impl Lower<'_, '_> {
    /// Statement `node` as a 64-bit variable that's kept in a register, and what's added to it.
    fn added_to_long<'e>(&self, node: &'e IRNode, counter: &str) -> Option<(&'e Name, Added<'e>)> {
        let (IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args })) = node else { return None };
        let (to, sum) = match &args[..] {
            [_, _, to] if name == "__sf_wide_add" => (to, &args[..]),
            [to, from, size] if name == COPY && CodeGen::constant(size) == Some(8) => match uncast(from) {
                Expr::Call { name, args } if name == "__sf_wide_add" && args.len() == 3 && scratch(&args[2]) => (to, &args[..]),
                _ => return None,
            },
            _ => return None,
        };
        let total = wide_variable(to)?;
        let added = match (wide_variable(&sum[0]) == Some(total), wide_variable(&sum[1]) == Some(total)) {
            (true, false) => &sum[1],
            (false, true) => &sum[0],
            _ => return None,
        };
        if total == counter || !self.wide_home(to).is_some_and(|home| self.f.wide[home]) {
            return None;
        }
        let Expr::Call { name, args } = uncast(added) else { return None };
        let added = match (name.as_str(), &args[..]) {
            ("__sf_wide_set", [out, low, high]) if scratch(out) && CodeGen::constant(high) == Some(0) => Added::Number(CodeGen::constant(low)?),
            ("__sf_wide_from_int" | "__sf_wide_from_u32", [out, e]) if scratch(out) => {
                let mut bare = e;
                while let Expr::At { expr, .. } = bare {
                    bare = expr;
                }
                match bare {
                    Expr::Variable(v) if v == counter && name == "__sf_wide_from_int" => Added::Place,
                    _ => Added::Value(e, name == "__sf_wide_from_int"),
                }
            }
            _ => return None,
        };
        Some((total, added))
    }

    /// The loop with this condition, body and step as a kernel that adds up what some of its elements give, or what all do where
    /// that's more than the element itself (`totals` has those), if that's all it does.
    pub(super) fn picked_plan<'e>(&self, cond: &'e Option<Expr>, body: &'e [IRNode], step: &'e [IRNode]) -> Option<Plan<'e>> {
        if self.f.small || self.cg.cpu == Cpu::Avx512 {
            return None;
        }
        let (counter, limit, inclusive) = self.counted_up(cond, step)?;
        let last = body.iter().rposition(|n| !marker(n))?;
        let (test, node) = match &body[last] {
            IRNode::If { cond, then_branch, else_branch: None } => {
                let mut then = then_branch.iter().filter(|n| !marker(n));
                (Some(cond), then.next().filter(|_| then.next().is_none())?)
            }
            node => (None, node),
        };
        let (total, added) = self.added_to_long(node, counter)?;
        let held = smalls::held(self.cg.types, body)?;
        let mut changed = HashSet::default();
        assigned_names(body, &mut changed);
        frames_touched(body, &mut changed);
        changed.extend([counter.clone(), *total]);
        if self.is_ptr(limit) || !self.invariant(limit, &changed) {
            return None;
        }
        for lane in [1, 2, 4].into_iter().filter(|lane| *lane >= held) {
            let mut plan = Plan::new(counter, limit, inclusive);
            plan.size = held;
            let mut narrow = Narrow::new(self, plan, &changed, held, lane);
            let Some((value, more)) = narrow.given(&body[..last], test, &added) else { continue };
            let mut plan = narrow.plan;
            plan.folds.push((total.as_str(), Fold::Sum, value));
            plan.after = vec![totals::After { second: None, more }];
            if plan.refs.is_empty() || matches!(added, Added::Place) && plan.refs.iter().any(|r| r.stride != 1) {
                return None;
            }
            plan.held = held;
            plan.turn_round(self.cg.cpu)?;
            plan.only_used();
            if !self.kept_apart(&plan) {
                continue;
            }
            (plan.size, plan.held, plan.lane) = (8, held, lane);
            return Some(plan);
        }
        None
    }
}

impl<'e> Narrow<'_, 'e, '_, '_> {
    /// What each round adds to the total, in lanes of 64 bits, and what was added to each element there (see `totals::After`).
    /// `before`: the statements that give the loop's own variables what's used here.
    fn given(&mut self, before: &'e [IRNode], test: Option<&'e Expr>, added: &Added<'e>) -> Option<(usize, Option<(u32, bool)>)> {
        self.body(before)?;
        if !self.plan.stores.is_empty() || !self.plan.folds.is_empty() {
            return None;
        }
        let there = match test {
            Some(test) => Some(self.holds(test)?),
            None => None,
        };
        let (from, nulls) = (self.plan.values.len(), self.plan.nulls.len());
        let x = match added {
            Added::Number(c @ 1..=255) if there.is_some() => {
                // (a byte of each lane)
                let number = self.number(*c);
                let some = self.only(there?, number)?;
                return Some((self.bytes(&some.parts), None));
            }
            Added::Number(_) => return None,
            Added::Place => return Some((self.places(there?)?, None)),
            Added::Value(e, signed) => {
                let x = self.value(e)?;
                if x.low < 0 && !signed {
                    return None;
                }
                x
            }
        };
        let x = match there {
            Some(there) => {
                if !Lower::harmless(&self.plan, from) || self.plan.nulls.len() != nulls {
                    return None;
                }
                self.only(there, x)?
            }
            None => x,
        };
        self.long_total(&x)
    }

    /// The sum of all bytes of each 64 bits, over these vectors.
    fn bytes(&mut self, parts: &[usize]) -> usize {
        let nought = self.each(0);
        let sums = parts.iter().map(|p| self.op("psadbw", *p, nought)).collect();
        self.joined(sums, "paddq")
    }

    /// The numbers' sum in lanes of 64 bits, and what was added to each.
    fn long_total(&mut self, x: &Small) -> Option<(usize, Option<(u32, bool)>)> {
        let (parts, more) = if self.unsigned(x) {
            (x.parts.clone(), None)
        } else if self.signed(x) {
            (self.turned(x), Some((u32::from(self.lane) * 8 - 1, false)))
        } else {
            return None;
        };
        let all = match self.lane {
            1 => self.bytes(&parts),
            2 => {
                let lower = self.each(255);
                let (low, high): (Vec<usize>, Vec<usize>) = parts.iter().map(|p| (self.op("pand", *p, lower), self.by("psrlw", *p, 8))).unzip();
                let (low, high) = (self.bytes(&low), self.bytes(&high));
                let high = self.by("psllq", high, 8);
                self.op("paddq", low, high)
            }
            _ => {
                let lower = self.put(LanesOf::Splat(&LOWER_HALVES));
                let halves = parts.iter().map(|p| {
                    let (low, high) = (self.op("pand", *p, lower), self.by("psrlq", *p, 32));
                    self.op("paddq", low, high)
                });
                let halves = halves.collect();
                self.joined(halves, "paddq")
            }
        };
        Some((all, more))
    }

    /// The sum of the places where `there` holds, in lanes of 64 bits.
    fn places(&mut self, there: Where) -> Option<usize> {
        if self.held != self.lane {
            return None;
        }
        // (the counter's lanes are ints, and only every other one is read: each of these is the place of the first element of 64 bits)
        let (on, more) = match self.lane {
            1 => (&BYTES_ON, 4),
            2 => (&SHORTS_ON, 2),
            _ => (&INTS_ON, 1),
        };
        let ones = self.number(1);
        let ones = self.only(there.clone(), ones)?;
        let many = self.bytes(&ones.parts);
        let on = Small::made(vec![self.put(LanesOf::Splat(on))], 0, 7);
        let on = self.only(there, on)?;
        let on = self.bytes(&on.parts);
        // (a product of numbers without a sign, where there's no other: the place 2^31 more, and so many times that less)
        let first = self.put(LanesOf::Counter(more, !self.avx));
        let product = if self.avx {
            self.op("pmuldq", many, first)
        } else {
            let all = self.op("pmuludq", many, first);
            let less = self.by("psllq", many, 31);
            self.op("psubq", all, less)
        };
        Some(self.op("paddq", product, on))
    }
}
