//! Small numbers added up into a bigger one (`total += bytes[i]`, `u16`s into an int, ints into an `i64`), in vector
//! registers.
//!
//! Made as wide as the total first, as they are one at a time, each vector read would be two to eight, each added on its
//! own. Here a lane as wide as the total takes in several numbers at once, just as they are in memory, and what
//! that adds up to beside the total is known:
//!
//! ```text
//! 32 bits into 64     a lane is lo + hi × 2^32: the lanes' sum, and the sum of their upper halves by itself (`psrlq`), in
//!                     two registers; then  Σlo + Σhi  =  Σlane - (Σhi << 32) + Σhi,  all of it to the last of 64 bits
//! 16 bits into 32     the same with halves of 16 bits; or, with a sign, `pmaddwd` by ones: each two added
//! 8 bits into any     `psadbw`: each eight added
//! 16 bits into 64     by their bytes: Σ all bytes + 255 × Σ upper bytes
//! 32 × 32 into 64     `pmuldq` (AVX2) or `pmuludq`: the products of each lane's lower halves, and then of their upper ones
//! ```
//!
//! Numbers with a sign have it turned round first (`x ^ 0x80`, which adds 128 to each): then they have none, and 128 times how many
//! there were is taken off at the end.

use crate::frontend::names::Name;
use super::*;

static BYTE_SIGNS: Expr = Expr::Literal(Literal::Int(0x8080_8080_8080_8080u64 as i64));
static SHORT_SIGNS: Expr = Expr::Literal(Literal::Int(0x8000_8000_8000_8000u64 as i64));
static INT_SIGNS: Expr = Expr::Literal(Literal::Int(0x8000_0000_8000_0000u64 as i64));
static UPPER_BYTES: Expr = Expr::Literal(Literal::Int(0xff00_ff00_ff00_ff00u64 as i64));
static TWO_ONES: Expr = Expr::Literal(Literal::Int(0x0001_0001));

/// What's left to do after the rounds that add up small numbers.
#[derive(Clone, Debug, Default)]
pub(super) struct After {
    /// a second sum, taken `times` into the total: how it's made, and of which value
    pub second: Option<(Fold, usize, i64)>,
    /// what was added to each number, by the power of 2 it is, or (`true`) taken from it
    pub more: Option<(u32, bool)>,
}

impl Lower<'_, '_> {
    /// The loop with this condition, body and step as a kernel that adds up small numbers, if that's all it does.
    pub(super) fn total_plan<'e>(&self, cond: &'e Option<Expr>, body: &'e [IRNode], step: &'e [IRNode]) -> Option<Plan<'e>> {
        if self.f.small {
            return None;
        }
        let (counter, limit, inclusive) = self.counted_up(cond, step)?;
        let mut body = body.iter().filter(|n| !marker(n));
        let (Some(node), None) = (body.next(), body.next()) else { return None };
        // (what's added to, whether that's 64 bits, what's added, and whether that has a sign)
        let (total, long, added, unsigned) = match node {
            IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } } => {
                let is_it = |e: &Expr| matches!(e, Expr::Variable(v) if v == name);
                let added = if is_it(left) { right } else if is_it(right) { left } else { return None };
                if !matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int))) {
                    return None;
                }
                (name, false, &**added, false)
            }
            IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) => {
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
                let home = self.wide_home(to)?;
                let Expr::Call { name, args } = uncast(added) else { return None };
                if name == "__sf_wide_mul" && self.f.wide[home] && total != counter {
                    return self.products(total, args, (counter, limit, inclusive));
                }
                let [out, added] = &args[..] else { return None };
                if !self.f.wide[home] || !scratch(out) || !matches!(&name[..], "__sf_wide_from_int" | "__sf_wide_from_u32") {
                    return None;
                }
                (total, true, added, name == "__sf_wide_from_u32")
            }
            _ => return None,
        };
        if total == counter {
            return None;
        }
        let mut added = added;
        while let Expr::At { expr, .. } | Expr::Cast { expr, ty: Type::Int | Type::U32 } = added {
            added = expr;
        }
        let Expr::Unary { op: Token::Star, expr: address } = added else { return None };
        // (each number's bytes, and whether it has a sign)
        let (held, signed) = match stored(self.cg.types, address) {
            Ty::U8 | Ty::Bool => (1, false),
            Ty::I8 => (1, true),
            Ty::U16 => (2, false),
            Ty::I16 => (2, true),
            Ty::Int if long => (4, !unsigned),
            _ => return None,
        };
        // (one with a sign, taken as a number without: what's above it isn't zeros)
        if unsigned && signed || !long && held == 1 && !signed {
            return None;
        }
        let mut changed = HashSet::default();
        changed.extend([counter.clone(), total.clone()]);
        if self.is_ptr(limit) || !self.invariant(limit, &changed) {
            return None;
        }
        let mut plan = Plan::new(counter, limit, inclusive);
        self.array_of(address, held, false, &mut plan, &changed)?;
        plan.size = if long { 8 } else { 4 };
        plan.held = held;
        plan.values.push(LanesOf::Load(0));
        let mut value = |v| {
            plan.values.push(v);
            plan.values.len() - 1
        };
        let mut after = After::default();
        // (their signs turned round: not for `pmaddwd`, whose numbers have one)
        let from = if signed && (long || held == 1) {
            after.more = Some((u32::from(held) * 8 - 1, false));
            let signs = value(LanesOf::Splat(match held {
                1 => &BYTE_SIGNS,
                2 => &SHORT_SIGNS,
                _ => &INT_SIGNS,
            }));
            value(LanesOf::Bin(VBin::Xor, 0, signs))
        } else {
            0
        };
        let (how, of) = match (held, long) {
            (1, _) => (Fold::Bytes, from),
            (2, false) if signed => {
                let ones = value(LanesOf::Splat(&TWO_ONES));
                (Fold::Sum, value(LanesOf::Bin(VBin::Pairs, 0, ones)))
            }
            (2, true) => {
                let mask = value(LanesOf::Splat(&UPPER_BYTES));
                let upper = value(LanesOf::Bin(VBin::And, from, mask));
                after.second = Some((Fold::Bytes, upper, 255));
                (Fold::Bytes, from)
            }
            _ => {
                let bits = held * 8;
                let upper = value(LanesOf::Shift { way: lanes::Way::Bare, a: from, by: bits });
                after.second = Some((Fold::Sum, upper, 1 - (1i64 << bits)));
                (Fold::Sum, from)
            }
        };
        plan.folds.push((total.as_str(), how, of));
        plan.after = vec![after];
        Some(plan)
    }

    /// A sum of 32 bits by 32 into 64, `args` those of the product: numbers of arrays, or one the same all through.
    fn products<'e>(&self, total: &'e str, args: &'e [Expr], (counter, limit, inclusive): (&'e Name, &'e Expr, bool)) -> Option<Plan<'e>> {
        let [a, b, out] = args else { return None };
        // (each made 64 bits, and with a sign or without)
        let made = |e: &'e Expr| match uncast(e) {
            whole @ Expr::Call { name, args } if args.len() == 2 && scratch(&args[0]) => match name.as_str() {
                "__sf_wide_from_int" => Some((whole, &args[1], true)),
                "__sf_wide_from_u32" => Some((whole, &args[1], false)),
                _ => None,
            },
            _ => None,
        };
        let ((a, x, signed), (b, y, too)) = (made(a)?, made(b)?);
        if !scratch(out) || signed != too || signed && self.cg.cpu <= Cpu::Sse2 {
            return None;
        }
        let mut changed = HashSet::default();
        changed.extend([counter.clone(), total.into()]);
        if self.is_ptr(limit) || !self.invariant(limit, &changed) {
            return None;
        }
        let mut plan = Plan::new(counter, limit, inclusive);
        // (a side's lanes: as they are, for the products of their lower halves, and with their upper ones there)
        let mut side = |whole: &'e Expr, mut e: &'e Expr| {
            while let Expr::At { expr, .. } | Expr::Cast { expr, ty: Type::Int | Type::U32 } = e {
                e = expr;
            }
            if self.invariant(e, &changed) {
                let same = lanes::valued(&mut plan, LanesOf::Splat(whole));
                return Some((same, same));
            }
            let Expr::Unary { op: Token::Star, expr: address } = e else { return None };
            if stored(self.cg.types, address) != Ty::Int {
                return None;
            }
            let array = self.array_of(address, 4, false, &mut plan, &changed)?;
            let all = lanes::valued(&mut plan, LanesOf::Load(array));
            Some((all, lanes::valued(&mut plan, LanesOf::By("psrlq", all, 32))))
        };
        let ((a, high), (b, other)) = (side(a, x)?, side(b, y)?);
        if plan.refs.is_empty() {
            return None;
        }
        (plan.size, plan.held) = (8, 4);
        let word = if signed { "pmuldq" } else { "pmuludq" };
        let lower = lanes::valued(&mut plan, LanesOf::Plain(word, a, b));
        let upper = lanes::valued(&mut plan, LanesOf::Plain(word, high, other));
        let both = lanes::valued(&mut plan, LanesOf::Bin(VBin::Add, lower, upper));
        plan.folds.push((total, Fold::Sum, both));
        plan.after = vec![After::default()];
        // (one of the two from its end: each number by the one it's to be multiplied with)
        plan.turn_round(self.cg.cpu)?;
        Some(plan)
    }

    /// The second sum's register, 0 before the rounds, as a fold of theirs.
    pub(super) fn second_sum(&mut self, after: &After, long: bool) -> Option<Folded> {
        let (how, value, _) = after.second?;
        let v = self.v(long);
        self.emit(Ins::Mov { dst: v, src: Op::I(0) });
        Some(Folded { how, value, from: v, to: v })
    }

    /// `total` made whole after the rounds, which took the counter from `start` (64 bits) to `counter`: what's left to do of it.
    pub(super) fn made_whole(&mut self, after: &After, long: bool, total: V, second: Option<V>, start: V, counter: V) {
        let bin = |this: &mut Self, op, b| this.emit(Ins::Bin { op, wide: long, dst: total, a: total, b });
        if let (Some(second), Some((.., times))) = (second, after.second) {
            if fits(times) {
                let part = self.v(long);
                self.emit(Ins::Bin { op: BinOp::Mul, wide: long, dst: part, a: second, b: Op::I(times) });
                bin(self, BinOp::Add, Op::R(part));
            } else if times == 1 << 32 {
                let up = self.v(long);
                self.emit(Ins::Shift { left: true, wide: long, dst: up, a: second, count: Op::I(32) });
                bin(self, BinOp::Add, Op::R(up));
            } else {
                // (1 - 2^32: it, less it moved up)
                let up = self.v(long);
                self.emit(Ins::Shift { left: true, wide: long, dst: up, a: second, count: Op::I(32) });
                bin(self, BinOp::Add, Op::R(second));
                bin(self, BinOp::Sub, Op::R(up));
            }
        }
        if let Some((bits, taken)) = after.more {
            let (end, many, all) = (self.v(true), self.v(true), self.v(true));
            self.emit(Ins::Ext { dst: end, src: counter });
            self.emit(Ins::Bin { op: BinOp::Sub, wide: true, dst: many, a: end, b: Op::R(start) });
            self.emit(Ins::Shift { left: true, wide: true, dst: all, a: many, count: Op::I(i64::from(bits)) });
            let all = if long {
                all
            } else {
                let low = self.v(false);
                self.emit(Ins::Mov { dst: low, src: Op::R(all) });
                low
            };
            bin(self, if taken { BinOp::Add } else { BinOp::Sub }, Op::R(all));
        }
    }
}
