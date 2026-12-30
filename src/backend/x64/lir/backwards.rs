//! Arrays that a loop done a vector at a time goes through from their end (`to[i] = from[n - 1 - i]`).
//!
//! A round's elements are next to each other there too, the last first: read as they are, their lanes turned round. Where every array
//! of the loop is gone through that way nothing's turned: a sum or the greatest is the same, and what's written goes where
//! what was read was.
//!
//! ```text
//! 8 bytes     pshufd 78                       (AVX2: vpermq 27)
//! 4 bytes     pshufd 27                       (vpshufd 177, vpermq 27)
//! 2 bytes     pshuflw 27, pshufhw 27, pshufd 78
//! 1 byte      the same, and each two bytes swapped: x >> 8 | x << 8
//! ```
use super::*;

impl Plan<'_> {
    /// Whether array `n` is gone through from its end.
    pub(super) fn from_end(&self, n: usize) -> bool {
        self.refs[n].stride == -1
    }

    /// The lanes of what's read from such arrays, and of what's written to them, turned round. Nothing if the CPU level hasn't what
    /// that takes.
    pub(super) fn turn_round(&mut self, cpu: Cpu) -> Option<()> {
        let all = (0..self.refs.len()).filter(|n| self.from_end(*n)).count();
        if all == 0 || all == self.refs.len() && !self.values.iter().any(|v| matches!(v, LanesOf::Counter | LanesOf::Running(_))) {
            return Some(());
        }
        if cpu == Cpu::Avx512 || self.float {
            return None;
        }
        let size = if self.held != 0 { self.held } else { self.size };
        let mut place = Vec::with_capacity(self.values.len());
        for mut value in std::mem::take(&mut self.values) {
            match &mut value {
                LanesOf::Bin(_, a, b) | LanesOf::Plain(_, a, b) | LanesOf::Mask { a, b, .. } => (*a, *b) = (place[*a], place[*b]),
                LanesOf::Ones { a, b, one, .. } => (*a, *b, *one) = (place[*a], place[*b], place[*one]),
                LanesOf::Shift { a, .. } | LanesOf::By(_, a, _) | LanesOf::Order(_, a, _) | LanesOf::Not(a) | LanesOf::Root(a) | LanesOf::Running(a) => *a = place[*a],
                LanesOf::Load(_) | LanesOf::Splat(_) | LanesOf::Counter | LanesOf::Number(_) => {}
            }
            let read = if let LanesOf::Load(n) = value { Some(n) } else { None };
            self.values.push(value);
            let mut at = self.values.len() - 1;
            if read.is_some_and(|n| self.from_end(n)) {
                at = self.turned(at, size, cpu);
            }
            place.push(at);
        }
        for (.., of) in &mut self.folds {
            *of = place[*of];
        }
        for of in &mut self.stops {
            *of = place[*of];
        }
        for (_, of, _) in self.after.iter_mut().filter_map(|a| a.second.as_mut()) {
            *of = place[*of];
        }
        self.temps.clear();
        self.store_at.clear();
        for n in 0..self.stores.len() {
            let (array, of) = self.stores[n];
            let of = place[of];
            // (the same in every lane: as good either way round)
            let same = !lane_rounds(&self.values)[of];
            self.stores[n].1 = if self.from_end(array) && !same { self.turned(of, size, cpu) } else { of };
        }
        Some(())
    }

    /// Value `of`, its elements of `size` bytes in the other order.
    fn turned(&mut self, of: usize, size: u8, cpu: Cpu) -> usize {
        let order = |plan: &mut Self, word, a, by| lanes::valued(plan, LanesOf::Order(word, a, by));
        let quarters = |plan: &mut Self, a| if cpu == Cpu::Sse2 { lanes::valued(plan, LanesOf::Order("pshufd", a, 78)) } else { lanes::valued(plan, LanesOf::Order("permq", a, 27)) };
        match (size, cpu) {
            (8, _) => quarters(self, of),
            (4, Cpu::Sse2) => order(self, "pshufd", of, 27),
            (4, _) => {
                let swapped = order(self, "pshufd", of, 177);
                quarters(self, swapped)
            }
            _ => {
                let low = order(self, "pshuflw", of, 27);
                let both = order(self, "pshufhw", low, 27);
                let words = quarters(self, both);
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
    pub(super) fn less_counter<'e>(&self, i: &'e Expr, counter: &str, changed: &HashSet<String>) -> Option<(i64, &'e Expr)> {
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
