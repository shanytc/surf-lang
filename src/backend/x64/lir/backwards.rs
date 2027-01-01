//! Arrays that a loop done a vector at a time goes through from their end (`to[i] = from[n - 1 - i]`).
//!
//! A round's elements are next to each other there too, the last first: read as they are, their lanes turned round. Where most of
//! what the loop reads and writes goes that way (or all of it) it's the rest that's turned: the lanes hold the round's elements the
//! last first then, and a sum of whole numbers or the greatest is the same. Not one of real numbers, which is added up in order.
//!
//! ```text
//! 8 bytes     pshufd 78                       (AVX2: vperm2i128 1 first, for each of these)
//! 4 bytes     pshufd 27
//! 2 bytes     pshufd 78, pshuflw 27, pshufhw 27
//! 1 byte      the same, and each two bytes swapped: x >> 8 | x << 8
//! ```
//!
//! AVX2's `vpermq` and `vpermd` put parts anywhere in 32 bytes in one instruction, but AMD's processors before Zen 4 do that as two
//! steps that take the same unit in turns; `vperm2i128`, which only moves halves, is one, and it and a `vpshufd` go side by side:
//! 120 ints turned round in 17.1 cycles, not 31.2 (`vpermq`, `vpshufd`) or 24.6 (`vpermd`); 120 of 64 bits in 27.4, not 46.6.
use crate::frontend::names::Name;
use super::*;

impl Plan<'_> {
    /// Whether array `n` is gone through from its end.
    pub(super) fn from_end(&self, n: usize) -> bool {
        self.refs[n].stride == -1
    }

    /// `f` with each value folded or looked at after the rounds (not those written).
    fn used_mut(&mut self, f: &mut dyn FnMut(&mut usize)) {
        self.folds.iter_mut().for_each(|(.., of)| f(of));
        self.stops.iter_mut().for_each(&mut *f);
        self.after.iter_mut().filter_map(|a| a.second.as_mut()).for_each(|(_, of, _)| f(of));
    }

    /// Without the values nothing's made of: which of two is the greater, where that's all that was asked for.
    pub(super) fn only_used(&mut self) {
        let n = self.values.len();
        let mut used = vec![false; n];
        self.used_mut(&mut |of| used[*of] = true);
        self.stores.iter().for_each(|(_, of)| used[*of] = true);
        // (each is made of ones before it)
        for i in (0..n).rev() {
            if used[i] {
                self.values[i].of_mut(&mut |of| used[*of] = true);
            }
        }
        if !used.contains(&false) {
            return;
        }
        let mut place = vec![0; n];
        for (i, mut value) in std::mem::take(&mut self.values).into_iter().enumerate().filter(|(i, _)| used[*i]) {
            value.of_mut(&mut |a| *a = place[*a]);
            place[i] = self.values.len();
            self.values.push(value);
        }
        self.used_mut(&mut |of| *of = place[*of]);
        self.stores.iter_mut().for_each(|(_, of)| *of = place[*of]);
        self.temps.clear();
        self.store_at.clear();
    }

    /// The lanes of what's read from such arrays, and of what's written to them, turned round. Nothing if the CPU level hasn't what
    /// that takes.
    pub(super) fn turn_round(&mut self, cpu: Cpu) -> Option<()> {
        if !(0..self.refs.len()).any(|n| self.from_end(n)) {
            return Some(());
        }
        // (how much goes each way: what's read, what's written, the counter, which goes up)
        let read = self.values.iter().filter_map(|v| if let LanesOf::Load(n) = v { Some(*n) } else { None });
        let (back, forth): (Vec<usize>, Vec<usize>) = read.chain(self.stores.iter().map(|(n, _)| *n)).partition(|n| self.from_end(*n));
        let forth = forth.len() + usize::from(self.values.iter().any(|v| matches!(v, LanesOf::Counter(..))));
        let in_order = self.values.iter().any(|v| matches!(v, LanesOf::Running(..) | LanesOf::Held(_))) || self.folds.iter().any(|(_, how, _)| matches!(how, Fold::Row { .. } | Fold::Running));
        let last_first = !in_order && forth < back.len();
        if if last_first { forth == 0 } else { back.is_empty() } {
            return Some(());
        }
        if cpu == Cpu::Avx512 || self.float {
            return None;
        }
        let size = if self.held != 0 { self.held } else { self.size };
        let mut place = Vec::with_capacity(self.values.len());
        for mut value in std::mem::take(&mut self.values) {
            value.of_mut(&mut |a| *a = place[*a]);
            let turned = match value {
                LanesOf::Load(n) => self.from_end(n) != last_first,
                LanesOf::Counter(..) => last_first,
                _ => false,
            };
            self.values.push(value);
            let mut at = self.values.len() - 1;
            if turned {
                at = self.turned(at, size, cpu);
            }
            place.push(at);
        }
        self.used_mut(&mut |of| *of = place[*of]);
        self.temps.clear();
        self.store_at.clear();
        for n in 0..self.stores.len() {
            let (array, of) = self.stores[n];
            let of = place[of];
            // (the same in every lane: as good either way round)
            let same = !lane_rounds(&self.values)[of];
            self.stores[n].1 = if self.from_end(array) != last_first && !same { self.turned(of, size, cpu) } else { of };
        }
        Some(())
    }

    /// Value `of`, its elements of `size` bytes in the other order.
    fn turned(&mut self, of: usize, size: u8, cpu: Cpu) -> usize {
        let order = |plan: &mut Self, word, a, by| lanes::valued(plan, LanesOf::Order(word, a, by));
        // (its halves first: that reads from memory, see `VectorCode::read_in_place`)
        let of = if cpu == Cpu::Sse2 { of } else { lanes::valued(self, LanesOf::Joined("perm2i128", of, of, 1)) };
        match size {
            8 => order(self, "pshufd", of, 78),
            4 => order(self, "pshufd", of, 27),
            _ => {
                let quarters = order(self, "pshufd", of, 78);
                let low = order(self, "pshuflw", quarters, 27);
                let words = order(self, "pshufhw", low, 27);
                if size == 2 {
                    return words;
                }
                let (down, up) = (lanes::valued(self, LanesOf::By("psrlw", words, 8)), lanes::valued(self, LanesOf::By("psllw", words, 8)));
                lanes::valued(self, LanesOf::Plain("por", down, up))
            }
        }
    }
}

impl Lower<'_, '_> {
    /// Index `i` as an int the loop leaves alone, less the counter, and a number more: `n - 1 - i`, `n - i - 1`.
    pub(super) fn less_counter<'e>(&self, i: &'e Expr, counter: &str, changed: &HashSet<Name>) -> Option<(i64, &'e Expr)> {
        match i {
            Expr::At { expr, .. } => self.less_counter(expr, counter, changed),
            Expr::Binary { left, op: Token::Minus, right } if matches!(&**right, Expr::Variable(v) if v == counter) => (self.invariant(left, changed) && !self.is_ptr(left)).then_some((0, left)),
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => {
                let by = CodeGen::constant(right)?;
                let (plus, from) = self.less_counter(left, counter, changed)?;
                Some((if *op == Token::Plus { plus + by } else { plus - by }, from))
            }
            _ => None,
        }
    }

    /// The rounds from counter `at` up to `top` (not in it) reach none of the same bytes of array `forth` and of `back`, gone through from
    /// its end: else to `skip`. `forth` is where the first's element for counter 0 is, `back` where the other's vector for it would be.
    pub(super) fn far_apart(&mut self, (forth, back): (V, V), (at, top): (V, Op), (lanes, size): (i64, i64), skip: B) {
        let moved = |this: &mut Self, base: V, by: Op, times: i64, plus: i64| {
            let dst = this.v(true);
            match by {
                Op::I(c) => {
                    let far = this.reg(Op::I(c * times + plus), true);
                    this.emit(Ins::Bin { op: BinOp::Add, wide: true, dst, a: base, b: Op::R(far) });
                }
                Op::R(v) => {
                    let part = this.v(true);
                    this.emit(Ins::Bin { op: BinOp::Mul, wide: true, dst: part, a: v, b: Op::I(times) });
                    let sum = this.v(true);
                    this.emit(Ins::Bin { op: BinOp::Add, wide: true, dst: sum, a: base, b: Op::R(part) });
                    this.emit(Ins::Bin { op: BinOp::Add, wide: true, dst, a: sum, b: Op::I(plus) });
                }
            }
            dst
        };
        let (after, fine) = (self.block(), self.block());
        let (end, least) = (moved(self, forth, top, size, 0), moved(self, back, top, -size, lanes * size));
        self.compare_branch(Cc::Le, true, Op::R(end), Op::R(least), fine, after);
        self.start(after);
        let (first, most) = (moved(self, forth, Op::R(at), size, 0), moved(self, back, Op::R(at), -size, lanes * size));
        self.compare_branch(Cc::Le, true, Op::R(most), Op::R(first), fine, skip);
        self.start(fine);
    }
}
