//! Points in space moved in a loop (n-body's bodies, each other's distances with roots and divisions in them: see
//! `twos`), with AVX2: `x`, `y` and `z` in one register of four doubles, worked with at once, and the roots and
//! divisions of four pairs of points at once. Each operation is still done, on the same numbers and in the same order,
//! so every result is the same to the last bit.
//!
//! The points stay in registers, or whole in 32 bytes of the frame, from one round to the next: they're written where
//! the program has them only on the ways out of the loop, and into the parts of it that do anything else than count
//! (every hundredth step's `energy(b)`), and read again on the ways back.
//!
//! The round's code becomes the graph `twos` makes of it; from that this makes one of fours:
//! - what's stored to `x`, `y` and `z` of a point is one four (`Graph4::point`), its last double anything
//! - a number that's the same for all three is there four times (`Graph4::same`)
//! - the numbers worked out in the round that points are multiplied by or divided by are done four at a time
//!   (`Graph4::four`), each from the `x`, `y` and `z` of its own points, the four points turned into a row of `x`s, one
//!   of `y`s and one of `z`s.
//!
//! Anything else in the round, and it's left to `twos`.

use super::twos::{numbers, others, starts, Graph2, Node, N};
use super::*;

/// A value in the graph of fours.
type W = usize;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Four {
    /// `x`, `y` and `z` next to each other in memory, before the round
    Point(Base, i64),
    /// a number the loop doesn't change, four times
    Same(N),
    /// four such numbers
    Fixed([N; 4]),
    Op(FOp, W, W),
    Root(W),
    /// a number worked out in the round, four times: a `Lane` once the four it's in is known
    Spread(N),
    /// one of a four, four times
    Lane(W, usize),
    /// of each half of two fours, the first (or the second) of the one and of the other
    Zip(bool, W, W),
    /// the first halves (or the second) of two fours
    Halves(bool, W, W),
    /// the second half of a four, first
    High(W),
}

/// What `Err` of `allocate` calls a loop this file made: tried again without it, with what `twos` makes of it.
pub(super) const POINTS: B = 1 << (usize::BITS - 2);

/// The bytes of a four's place in the frame.
const FOUR: i64 = 32;

/// How many instructions on a four read from the frame is read again soon.
const SOON: usize = 6;

struct Graph4<'g> {
    g: &'g Graph2,
    /// where the points that are written are
    moved: HashSet<(Base, i64)>,
    /// each value, and whether only its first two doubles are anything
    nodes: Vec<(Four, bool)>,
    known: HashMap<(Four, bool), W>,
    points: HashMap<[N; 3], Option<W>>,
    fours: HashMap<([N; 4], bool), Option<W>>,
    alike: HashMap<(N, N), bool>,
    /// where each number is one of a point's, and one of four worked out at once
    in_point: HashMap<N, (W, usize)>,
    in_four: HashMap<N, (W, usize)>,
    /// the numbers of each four worked out at once
    numbers: HashMap<W, Vec<N>>,
    /// the last of a point's numbers in the order of the program
    rank: HashMap<W, N>,
}

impl Graph4<'_> {
    fn add(&mut self, node: Four, half: bool) -> W {
        *self.known.entry((node.clone(), half)).or_insert_with(|| {
            self.nodes.push((node, half));
            self.nodes.len() - 1
        })
    }

    /// The point that's written and has the double at `base` + `at` in it, and which of it that is.
    fn moved_at(&self, base: &Base, at: i64) -> Option<((Base, i64), usize)> {
        (0..3).map(|k| ((base.clone(), at - 8 * k as i64), k)).find(|(place, _)| self.moved.contains(place))
    }

    /// Whether `n` is made of nothing the points have, but by a root or a division.
    fn plain(&self, n: N) -> bool {
        match &self.g.nodes[n] {
            Node::Number(_) | Node::In(_) | Node::Sqrt(_) | Node::Op(FOp::Div, ..) => true,
            Node::Load(base, at) => self.moved_at(base, *at).is_none(),
            Node::Op(_, a, b) => self.plain(*a) && self.plain(*b),
        }
    }

    /// Whether the loop doesn't change `n`, which isn't worked out in it.
    fn stays(&self, n: N) -> bool {
        matches!(self.g.nodes[n], Node::Number(_) | Node::In(_) | Node::Load(..)) && self.plain(n)
    }

    /// `n` four times.
    fn same(&mut self, n: N) -> W {
        if self.stays(n) {
            return self.add(Four::Same(n), false);
        }
        match self.g.nodes[n].clone() {
            Node::Load(base, at) => {
                let ((base, at), k) = self.moved_at(&base, at).expect("it doesn't stay");
                let point = self.add(Four::Point(base, at), false);
                self.add(Four::Lane(point, k), false)
            }
            Node::Op(op, a, b) if op != FOp::Div && self.plain(n) => {
                let (a, b) = (self.same(a), self.same(b));
                self.add(Four::Op(op, a, b), false)
            }
            _ => self.add(Four::Spread(n), false),
        }
    }

    /// The point `all` are `x`, `y` and `z` of, if they're worked out alike.
    fn point(&mut self, all: [N; 3]) -> Option<W> {
        if all[0] == all[1] && all[0] == all[2] {
            return Some(self.same(all[0]));
        }
        if let Some(known) = self.points.get(&all) {
            return *known;
        }
        let made = match all.map(|n| self.g.nodes[n].clone()) {
            // (a place that's written in the program: its last double is anything)
            _ if all.iter().all(|n| self.stays(*n)) && !matches!(all.map(|n| &self.g.nodes[n]), [Node::Load(a, x), Node::Load(b, y), Node::Load(c, z)] if a == b && b == c && *y == x + 8 && *z == x + 16) => {
                Some(self.add(Four::Fixed([all[0], all[1], all[2], all[2]]), false))
            }
            [Node::Load(a, x), Node::Load(b, y), Node::Load(c, z)] if a == b && b == c && y == x + 8 && z == x + 16 => {
                // (one that's written as a whole, or nowhere)
                let whole = self.moved.contains(&(a.clone(), x)) || [x, y, z].iter().all(|at| self.moved_at(&a, *at).is_none());
                whole.then(|| self.add(Four::Point(a, x), false))
            }
            [Node::Op(op, a0, a1), Node::Op(op1, b0, b1), Node::Op(op2, c0, c1)] if op == op1 && op == op2 => {
                let turns: &[(bool, bool)] = if matches!(op, FOp::Add | FOp::Mul) { &[(false, false), (true, false), (false, true), (true, true)] } else { &[(false, false)] };
                turns.iter().find_map(|(b, c)| {
                    let ((b0, b1), (c0, c1)) = (if *b { (b1, b0) } else { (b0, b1) }, if *c { (c1, c0) } else { (c0, c1) });
                    let x = self.point([a0, b0, c0])?;
                    let y = self.point([a1, b1, c1])?;
                    Some(self.add(Four::Op(op, x, y), false))
                })
            }
            [Node::Sqrt(a), Node::Sqrt(b), Node::Sqrt(c)] => self.point([a, b, c]).map(|a| self.add(Four::Root(a), false)),
            _ => None,
        };
        self.points.insert(all, made);
        if let Some(w) = made {
            for (k, n) in all.into_iter().enumerate() {
                self.in_point.entry(n).or_insert((w, k));
            }
            self.rank.entry(w).or_insert(all.into_iter().max().unwrap());
        }
        made
    }

    /// Whether `a` and `b` are worked out the same way from different points.
    fn like(&mut self, a: N, b: N) -> bool {
        if a == b || self.stays(a) && self.stays(b) {
            return true;
        }
        if let Some(known) = self.alike.get(&(a, b)) {
            return *known;
        }
        let is = match (self.in_point.get(&a), self.in_point.get(&b)) {
            (Some((_, k)), Some((_, l))) => k == l,
            _ => match (self.g.nodes[a].clone(), self.g.nodes[b].clone()) {
                (Node::Op(op, a0, a1), Node::Op(other, b0, b1)) if op == other => self.like(a0, b0) && self.like(a1, b1) || matches!(op, FOp::Add | FOp::Mul) && self.like(a0, b1) && self.like(a1, b0),
                (Node::Sqrt(a), Node::Sqrt(b)) => self.like(a, b),
                _ => false,
            },
        };
        self.alike.insert((a, b), is);
        is
    }

    /// `all` worked out at once (each `like` the first), the first two of them with `half`.
    fn four(&mut self, all: [N; 4], half: bool) -> Option<W> {
        let one = all.iter().all(|n| *n == all[0]);
        if one && self.stays(all[0]) {
            return Some(self.same(all[0]));
        }
        if let Some(known) = self.fours.get(&(all, half)) {
            return *known;
        }
        let points: Vec<(W, usize)> = all.iter().filter_map(|n| self.in_point.get(n).copied()).collect();
        let made = if let [(a, k), (b, k1), (c, k2), (d, k3)] = points[..]
            && k == k1
            && k == k2
            && k == k3
        {
            let first = self.add(Four::Zip(k == 1, a, b), false);
            Some(if half {
                if k == 2 { self.add(Four::High(first), true) } else { first }
            } else {
                let second = self.add(Four::Zip(k == 1, c, d), false);
                self.add(Four::Halves(k == 2, first, second), false)
            })
        } else if all.iter().all(|n| self.stays(*n)) {
            Some(self.add(Four::Fixed(all), false))
        } else {
            let made = match self.g.nodes[all[0]].clone() {
                Node::Op(op, a, b) => {
                    let mut parts = [[a; 4], [b; 4]];
                    let mut fit = true;
                    for i in 1..4 {
                        let Node::Op(other, x, y) = self.g.nodes[all[i]] else { return None };
                        let turned = !(self.like(a, x) && self.like(b, y));
                        fit &= other == op && (!turned || matches!(op, FOp::Add | FOp::Mul) && self.like(a, y) && self.like(b, x));
                        (parts[0][i], parts[1][i]) = if turned { (y, x) } else { (x, y) };
                    }
                    if !fit {
                        return None;
                    }
                    let (a, b) = (self.four(parts[0], half)?, self.four(parts[1], half)?);
                    self.add(Four::Op(op, a, b), half)
                }
                Node::Sqrt(_) => {
                    let mut of = [0; 4];
                    for (n, of) in all.iter().zip(&mut of) {
                        let Node::Sqrt(a) = self.g.nodes[*n] else { return None };
                        *of = a;
                    }
                    let a = self.four(of, half)?;
                    self.add(Four::Root(a), half)
                }
                _ => return None,
            };
            let there = if half { &all[..2] } else { &all[..] };
            for (k, n) in there.iter().enumerate() {
                self.in_four.entry(*n).or_insert((made, k));
            }
            self.numbers.entry(made).or_insert(there.to_vec());
            Some(made)
        };
        self.fours.insert((all, half), made);
        made
    }

    fn parts(&self, w: W) -> Vec<W> {
        match self.nodes[w].0 {
            Four::Op(_, a, b) | Four::Zip(_, a, b) | Four::Halves(_, a, b) => vec![a, b],
            Four::Root(a) | Four::Lane(a, _) | Four::High(a) => vec![a],
            _ => Vec::new(),
        }
    }

    /// Whether it's there before the round.
    fn there(&self, w: W) -> bool {
        matches!(self.nodes[w].0, Four::Point(..) | Four::Same(_) | Four::Fixed(_))
    }

    /// The numbers `points` still wait for (`Spread`), each worked out with three others like it; false if one can't be.
    fn spread(&mut self, points: &[W], tops: &mut Vec<W>) -> bool {
        let mut seen: HashSet<W> = HashSet::default();
        let mut todo = points.to_vec();
        let mut left: Vec<(N, W)> = Vec::new();
        while let Some(w) = todo.pop() {
            if seen.insert(w) {
                if let Four::Spread(n) = self.nodes[w].0 {
                    left.push((n, w));
                }
                todo.extend(self.parts(w));
            }
        }
        // how many roots and divisions, one after the other, each is made with; and which of the others
        let mut steps = vec![0usize; self.g.nodes.len()];
        let mut needs: Vec<HashSet<N>> = vec![HashSet::default(); self.g.nodes.len()];
        for n in 0..self.g.nodes.len() {
            for part in self.g.parts(n) {
                steps[n] = steps[n].max(steps[part]);
                let of: Vec<N> = needs[part].iter().copied().chain(left.iter().map(|(m, _)| *m).find(|m| *m == part)).collect();
                needs[n].extend(of);
            }
            steps[n] += usize::from(matches!(self.g.nodes[n], Node::Sqrt(_) | Node::Op(FOp::Div, ..)));
        }
        left.sort_by_key(|(n, _)| (steps[*n], *n));
        while !left.is_empty() {
            let mut four = vec![left.remove(0)];
            // (one that's of a point is there already)
            if let Some((point, k)) = self.in_point.get(&four[0].0).copied() {
                self.nodes[four[0].1].0 = Four::Lane(point, k);
                continue;
            }
            let mut i = 0;
            while i < left.len() && four.len() < 4 {
                let m = left[i].0;
                if steps[m] == steps[four[0].0] && !self.in_point.contains_key(&m) && four.iter().all(|(n, _)| !needs[m].contains(n) && !needs[*n].contains(&m)) && self.like(four[0].0, m) {
                    four.push(left.remove(i));
                } else {
                    i += 1;
                }
            }
            let n = |i: usize| four[i].0;
            let (all, half) = match four.len() {
                1 => ([n(0); 4], true),
                2 => ([n(0), n(1), n(0), n(1)], true),
                3 => ([n(0), n(1), n(2), n(2)], false),
                _ => ([n(0), n(1), n(2), n(3)], false),
            };
            let Some(w) = self.four(all, half) else { return false };
            tops.push(w);
            for (k, (_, spread)) in four.iter().enumerate() {
                self.nodes[*spread].0 = Four::Lane(w, k);
            }
        }
        true
    }

    /// `w` after all it's made of; false if that needs `w`.
    fn ordered(&self, w: W, state: &mut HashMap<W, bool>, order: &mut Vec<W>) -> bool {
        match state.get(&w) {
            Some(done) => return *done,
            None => state.insert(w, false),
        };
        if self.there(w) {
            return true;
        }
        for part in self.parts(w) {
            if !self.there(part) && !self.ordered(part, state, order) {
                return false;
            }
        }
        state.insert(w, true);
        order.push(w);
        true
    }
}

/// A round's code, its values given registers.
struct Round<'g, 'p> {
    p: &'p Graph4<'g>,
    order: &'p [W],
    /// where each value is read, and where one must be there still
    reads: HashMap<W, Vec<usize>>,
    /// how many registers there are
    most: usize,
    /// where the places in the frame are from
    base: V,
    reg: HashMap<W, V>,
    /// the place of each value that's in the frame
    mem: HashMap<W, usize>,
    places: usize,
    free: Vec<usize>,
    /// the places that are a value's own, whatever is in them
    homes: usize,
    out: Vec<Ins>,
}

/// The address of place `k` of those `base` is for: the first four are before it, so that the first eight take a byte to say.
fn place(base: V, k: usize) -> Addr {
    Addr::at(Base::Reg(base), FOUR * k as i64 - 128)
}

impl Round<'_, '_> {
    fn next(&self, w: W, at: usize) -> usize {
        self.reads.get(&w).and_then(|r| r.iter().copied().find(|i| *i >= at)).unwrap_or(usize::MAX)
    }

    fn put(&mut self, wide: Wide) {
        self.out.push(Ins::Wide(Box::new(wide)));
    }

    /// `w`, which is in a register, in the frame too.
    fn kept(&mut self, w: W) {
        if self.mem.contains_key(&w) {
            return;
        }
        let k = self.free.pop().unwrap_or_else(|| {
            self.places += 1;
            self.places - 1
        });
        self.mem.insert(w, k);
        self.put(Wide::Store { addr: place(self.base, k), src: self.reg[&w] });
    }

    /// Room for one more register at `at`: what's read last of those not in `but` is only in the frame from here on.
    fn room(&mut self, at: usize, but: &[W]) -> Option<()> {
        while self.reg.len() >= self.most {
            let out = self.reg.keys().copied().filter(|w| !but.contains(w)).max_by_key(|w| (self.next(*w, at), *w))?;
            self.kept(out);
            self.reg.remove(&out);
        }
        Some(())
    }

    /// The register `w` is in, read from the frame if it's only there.
    fn register(&mut self, f: &mut Func, w: W, at: usize, but: &[W]) -> Option<V> {
        if let Some(v) = self.reg.get(&w) {
            return Some(*v);
        }
        self.room(at, but)?;
        let from = place(self.base, *self.mem.get(&w)?);
        let dst = f.fresh_pair();
        self.put(Wide::Load { dst, from });
        self.reg.insert(w, dst);
        Some(dst)
    }

    /// `w` for an instruction that can read it from the frame.
    fn operand(&mut self, f: &mut Func, w: W, at: usize, but: &[W]) -> Option<Wides> {
        if let Some(v) = self.reg.get(&w) {
            return Some(Wides::Reg(*v));
        }
        let k = *self.mem.get(&w)?;
        // (one read again soon is read into a register, but for a number that's the same in every round)
        if !matches!(self.p.nodes[w].0, Four::Same(_) | Four::Fixed(_)) && self.next(w, at + 1) <= at + SOON {
            return self.register(f, w, at, but).map(Wides::Reg);
        }
        Some(Wides::At(place(self.base, k)))
    }

    /// What's read no more from `at` on needs no register and no place.
    fn over(&mut self, at: usize) {
        let dead: Vec<W> = self.reg.keys().chain(self.mem.keys()).copied().filter(|w| self.next(*w, at) == usize::MAX).collect();
        for w in dead {
            self.reg.remove(&w);
            if let Some(k) = self.mem.remove(&w)
                && k >= self.homes
            {
                self.free.push(k);
            }
        }
    }

    /// The instruction for value `w`, the `at`th.
    fn made(&mut self, f: &mut Func, w: W, at: usize) -> Option<()> {
        let (node, half) = self.p.nodes[w].clone();
        let but = self.p.parts(w);
        let is_reg = |s: &Self, w: W| s.reg.contains_key(&w);
        let make: Box<dyn FnOnce(V) -> Wide> = match node {
            Four::Op(op, mut a, mut b) => {
                if matches!(op, FOp::Add | FOp::Mul) && !is_reg(self, a) && is_reg(self, b) {
                    (a, b) = (b, a);
                }
                let x = self.register(f, a, at, &but)?;
                let y = if a == b { Wides::Reg(x) } else { self.operand(f, b, at, &but)? };
                let op = match op {
                    FOp::Add => "vaddpd",
                    FOp::Sub => "vsubpd",
                    FOp::Mul => "vmulpd",
                    FOp::Div => "vdivpd",
                    FOp::Bits => return None,
                };
                Box::new(move |dst| Wide::Op { op, dst, a: x, b: y, half })
            }
            Four::Root(a) => {
                let a = self.operand(f, a, at, &but)?;
                Box::new(move |dst| Wide::Root { dst, a, half })
            }
            Four::Zip(second, a, b) => {
                let x = self.register(f, a, at, &but)?;
                let y = if a == b { Wides::Reg(x) } else { self.operand(f, b, at, &but)? };
                Box::new(move |dst| Wide::Op { op: if second { "vunpckhpd" } else { "vunpcklpd" }, dst, a: x, b: y, half: false })
            }
            Four::Halves(second, a, b) => {
                let x = self.register(f, a, at, &but)?;
                let y = self.register(f, b, at, &but)?;
                Box::new(move |dst| Wide::Halves { dst, a: x, b: y, second })
            }
            Four::High(a) => {
                let a = self.register(f, a, at, &but)?;
                Box::new(move |dst| Wide::High { dst, a })
            }
            Four::Lane(a, k) => match self.mem.get(&a) {
                Some(p) => {
                    let mut from = place(self.base, *p);
                    from.disp += 8 * k as i64;
                    Box::new(move |dst| Wide::Same { dst, from })
                }
                None => {
                    let a = self.register(f, a, at, &but)?;
                    Box::new(move |dst| Wide::Lane { dst, a, lane: k as u8 })
                }
            },
            _ => return None,
        };
        // (its register can be one read here for the last time)
        let last: Vec<W> = but.iter().copied().filter(|p| self.next(*p, at + 1) == usize::MAX).collect();
        let mut held: Vec<(W, V)> = Vec::new();
        for p in last {
            if let Some(v) = self.reg.remove(&p) {
                held.push((p, v));
            }
        }
        self.room(at, &but)?;
        let dst = f.fresh_pair();
        self.put(make(dst));
        self.over(at + 1);
        self.reg.insert(w, dst);
        Some(())
    }
}

/// The loop around block `b` that its points stay in registers in: the blocks that only count, `b` among them; none if
/// a round can't go from `b` to `b` through such blocks. `moved`: the registers its places are from.
fn hot(f: &Func, b: B, code: &std::ops::Range<usize>, bases: &HashSet<V>) -> Option<HashSet<B>> {
    let body = f.heads.iter().filter(|h| f.order.contains(h)).map(|h| walks::loop_at(f, *h).0).filter(|body| body.contains(&b)).min_by_key(|body| body.len())?;
    if body.contains(&f.order[0]) || body.iter().any(|x| f.blocks[*x].ins.iter().any(|ins| ins.defs().iter().any(|d| bases.contains(d)))) {
        return None;
    }
    let counts = |ins: &Ins| {
        matches!(
            ins,
            Ins::Mov { .. } | Ins::Bin { .. } | Ins::Un { .. } | Ins::Count { .. } | Ins::Shift { .. } | Ins::ShiftZeros { .. } | Ins::Turn { .. } | Ins::MulHigh { .. } | Ins::Set { cmp: Cmp::Regs(..) | Cmp::Test(..), .. } | Ins::Cmov { cmp: Cmp::Regs(..) | Cmp::Test(..), .. } | Ins::Ext { .. } | Ins::Narrow { .. } | Ins::DivBy { .. } | Ins::Range { checked: false, .. }
        ) && !ins.defs().iter().any(|v| f.float[*v])
            && !ins.any_use(|v| f.float[v])
    };
    let clean = |x: B| {
        let ins = &f.blocks[x].ins;
        let only = ins.iter().enumerate().all(|(i, ins)| x == b && code.contains(&i) || counts(ins));
        only && matches!(f.blocks[x].term, Term::Jmp(_) | Term::Br { cmp: Cmp::Regs(..) | Cmp::Test(..) | Cmp::Bit(..) | Cmp::Byte(..), .. })
    };
    if !clean(b) {
        return None;
    }
    let inside: HashSet<B> = body.iter().copied().filter(|x| clean(*x)).collect();
    // (from `b` on, and back to it)
    let onwards = |start: B| {
        let mut seen: HashSet<B> = HashSet::default();
        let mut todo: Vec<B> = f.blocks[start].term.targets().into_iter().collect();
        while let Some(x) = todo.pop() {
            if inside.contains(&x) && seen.insert(x) {
                todo.extend(f.blocks[x].term.targets());
            }
        }
        seen
    };
    let after = onwards(b);
    after.contains(&b).then(|| after.iter().copied().filter(|x| *x == b || onwards(*x).contains(&b)).collect())
}

/// Loops that move points done with `x`, `y` and `z` at once (see the top of this file), but for those `without`.
pub(super) fn in_threes(f: &mut Func, without: &HashSet<B>, paired: &HashSet<B>) {
    if f.small {
        return;
    }
    for b in f.order.clone() {
        if f.blocks[b].weight <= 1 || without.contains(&(b | POINTS)) || without.contains(&b) || paired.contains(&b) {
            continue;
        }
        let kind = |ins: &Ins| {
            matches!(
                ins,
                Ins::FLoad { single: false, .. } | Ins::FStore { single: false, .. } | Ins::FConst { .. } | Ins::FMov { .. } | Ins::FBin { op: FOp::Add | FOp::Sub | FOp::Mul | FOp::Div, single: false, .. } | Ins::FSqrt { .. } | Ins::FZero { .. }
            )
        };
        let ins = &f.blocks[b].ins;
        if ins.iter().filter(|i| matches!(i, Ins::FSqrt { .. })).count() < 2 {
            continue;
        }
        let (Some(start), Some(end)) = (ins.iter().position(kind), ins.iter().rposition(kind)) else { continue };
        let code = start..end + 1;
        if ins[code.clone()].iter().all(kind) {
            points(f, b, code);
        }
    }
}

/// The run of code `code` of block `b`, if it only moves points.
fn points(f: &mut Func, b: B, code: std::ops::Range<usize>) -> Option<()> {
    let from = starts(f);
    let others = others(f, b);
    let live_out = liveness(f);
    let ins = f.blocks[b].ins[code.clone()].to_vec();
    let made: HashSet<V> = ins.iter().flat_map(|i| i.defs()).collect();
    let mut live = live_out[b].clone();
    f.blocks[b].term.each_use(|v| put(&mut live, v));
    let floats: Vec<V> = ones(&live).filter(|v| *v < f.float.len() && f.float[*v]).collect();
    // (each round starts from what's in memory, and leaves nothing in registers)
    if floats.iter().any(|v| made.contains(v)) {
        return None;
    }
    let g = Graph2::of(&ins, &floats, &from, &others, &numbers(f), &f.slots)?;
    let bases: HashSet<V> = g.nodes.iter().filter_map(|n| if let Node::Load(Base::Reg(v), _) = n { Some(*v) } else { None }).chain(g.stores.iter().filter_map(|((base, _), _)| if let Base::Reg(v) = base { Some(*v) } else { None })).collect();
    let hot = hot(f, b, &code, &bases)?;
    if g.checks.windows(2).any(|w| w[0].1 != w[1].1) {
        return None;
    }

    // the points written
    let mut stores = g.stores.clone();
    stores.sort_by(|((a, x), _), ((b, y), _)| format!("{a:?}").cmp(&format!("{b:?}")).then(x.cmp(y)));
    let mut p = Graph4 {
        g: &g,
        moved: HashSet::default(),
        nodes: Vec::new(),
        known: HashMap::default(),
        points: HashMap::default(),
        fours: HashMap::default(),
        alike: HashMap::default(),
        in_point: HashMap::default(),
        in_four: HashMap::default(),
        numbers: HashMap::default(),
        rank: HashMap::default(),
    };
    if stores.is_empty() || stores.len() % 3 != 0 {
        return None;
    }
    for three in stores.chunks(3) {
        let [((a, x), _), ((b, y), _), ((c, z), _)] = three else { return None };
        if a != b || b != c || *y != x + 8 || *z != x + 16 {
            return None;
        }
        p.moved.insert((a.clone(), *x));
    }
    // each place, what's there before the round and after it
    let mut moved: Vec<((Base, i64), W, W)> = Vec::new();
    for three in stores.chunks(3) {
        let new = p.point([three[0].1, three[1].1, three[2].1])?;
        if !matches!(p.nodes[new].0, Four::Op(..) | Four::Root(_)) {
            return None;
        }
        let (base, at) = three[0].0.clone();
        let old = p.add(Four::Point(base.clone(), at), false);
        moved.push(((base, at), old, new));
    }
    if moved.iter().enumerate().any(|(i, (.., new))| moved[..i].iter().any(|(.., other)| other == new)) {
        return None;
    }
    // what the points are multiplied by, four at a time
    let news: Vec<W> = moved.iter().map(|(.., new)| *new).collect();
    let mut tops: Vec<W> = Vec::new();
    if !p.spread(&news, &mut tops) || tops.is_empty() {
        return None;
    }
    // the divisors looked at for a 0, all of a four's or none
    let mut checks: Vec<W> = Vec::new();
    for (n, _) in &g.checks {
        let w = p.in_four.get(n)?.0;
        if !p.numbers[&w].iter().all(|m| g.checks.iter().any(|(n, _)| n == m)) {
            return None;
        }
        if !checks.contains(&w) {
            checks.push(w);
        }
    }

    // the order: the roots and divisions with all they need, then the points as the program does them
    let mut needed: HashSet<W> = HashSet::default();
    let mut todo: Vec<W> = news.iter().chain(&checks).copied().collect();
    while let Some(w) = todo.pop() {
        if needed.insert(w) {
            todo.extend(p.parts(w));
        }
    }
    let mut order: Vec<W> = Vec::new();
    let mut state: HashMap<W, bool> = HashMap::default();
    let mut rest: Vec<W> = needed.iter().copied().filter(|w| p.rank.contains_key(w)).collect();
    rest.sort_by_key(|w| (p.rank[w], *w));
    for w in tops.iter().filter(|w| needed.contains(w)).chain(&checks).chain(&rest).chain(&news) {
        if !p.ordered(*w, &mut state, &mut order) {
            return None;
        }
    }
    let roots_end = order.iter().rposition(|w| tops.contains(w)).unwrap_or(0);

    let mut reads: HashMap<W, Vec<usize>> = HashMap::default();
    for (i, w) in order.iter().enumerate() {
        for part in p.parts(*w) {
            reads.entry(part).or_default().push(i);
        }
        if checks.contains(w) {
            reads.entry(*w).or_default().push(i);
        }
    }
    let end = order.len();
    // (a point's new place is there until the end)
    for new in &news {
        reads.entry(*new).or_default().push(end);
    }

    // the registers there are, but for those that hold something all through: what's still read elsewhere with this code
    // gone, and what the ways in read
    let gone: Vec<Ins> = f.blocks[b].ins.splice(code.clone(), []).collect();
    let still = liveness(f);
    f.blocks[b].ins.splice(code.start..code.start, gone);
    let mut through: HashSet<V> = hot.iter().flat_map(|x| ones(&still[*x])).filter(|v| *v < f.float.len() && f.float[*v]).collect();
    through.extend(g.nodes.iter().filter_map(|n| if let Node::In(v) = n { Some(*v) } else { None }));
    let most = (float_allocatable(f).count_ones() as usize).checked_sub(through.len()).filter(|n| *n >= 8)?;

    // what's there before the round, in the frame: the points first, then what stays the same
    f.pairing = b | POINTS;
    let base = f.fresh(true, false);
    let mut fixed: Vec<W> = needed.iter().copied().filter(|w| p.there(*w) && !moved.iter().any(|(_, old, _)| old == w)).collect();
    fixed.sort_by_key(|w| (std::cmp::Reverse(reads.get(w).map_or(0, Vec::len)), *w));
    let homes = moved.len() + fixed.len();
    let mut round = Round { p: &p, order: &order, reads, most, base, reg: HashMap::default(), mem: HashMap::default(), places: homes, free: Vec::new(), homes, out: Vec::new() };
    // (the points the roots need stay in registers from one round to the next, as many as leave room to work)
    let mut early: Vec<usize> = (0..moved.len()).filter(|t| round.next(moved[*t].1, 0) < roots_end).collect();
    early.sort_by_key(|t| round.next(moved[*t].1, 0));
    early.truncate(most / 3);
    let held: HashMap<usize, V> = early.iter().map(|t| (*t, f.fresh_pair())).collect();
    for (t, (_, old, _)) in moved.iter().enumerate() {
        match held.get(&t) {
            Some(v) => {
                round.reg.insert(*old, *v);
            }
            None => {
                round.mem.insert(*old, t);
            }
        }
    }
    for (i, w) in fixed.iter().enumerate() {
        round.mem.insert(*w, moved.len() + i);
    }
    let text = g.checks.first().map(|(_, at)| at.clone()).unwrap_or_default();
    let mut waiting: Vec<usize> = Vec::new();
    for i in 0..order.len() {
        let w = round.order[i];
        round.made(f, w, i)?;
        if checks.contains(&w) {
            let src = round.reg[&w];
            round.put(Wide::Zero { src, half: p.nodes[w].1, at: text.to_string() });
        }
        // (one of a four is read from the frame, four times: shorter, and in no register's way)
        if needed.iter().any(|u| matches!(p.nodes[*u].0, Four::Lane(of, _) if of == w)) {
            round.kept(w);
        }
        waiting.extend(moved.iter().enumerate().filter(|(t, (.., new))| *new == w && !held.contains_key(t)).map(|(t, _)| t));
        // a point's new place where its old one was, once that's read no more
        waiting.retain(|t| {
            let (_, old, new) = &moved[*t];
            if round.next(*old, i + 1) != usize::MAX || !round.reg.contains_key(new) {
                return true;
            }
            let src = round.reg[new];
            round.put(Wide::Store { addr: place(base, *t), src });
            if let Some(k) = round.mem.insert(*new, *t)
                && k >= homes
            {
                round.free.push(k);
            }
            false
        });
        round.over(i + 1);
    }
    for t in waiting {
        let src = round.register(f, moved[t].2, end, &news)?;
        round.put(Wide::Store { addr: place(base, t), src });
    }
    let mut last = Vec::new();
    round.reg.retain(|w, _| moved.iter().enumerate().any(|(t, (.., new))| new == w && held.contains_key(&t)));
    for (t, v) in &held {
        last.push((*v, round.register(f, moved[*t].2, end, &news)?));
    }
    last.sort();
    for (dst, src) in last {
        round.put(Wide::Move { dst, src });
    }
    let (out, places) = (std::mem::take(&mut round.out), round.places);

    // the way in: the numbers one at a time first, as those take the older instructions
    f.slots.push(FOUR * places as i64 + FOUR);
    let area = f.slots.len() - 1;
    let wide = |w: Wide| Ins::Wide(Box::new(w));
    let mut into = vec![
        Ins::Lea { dst: base, addr: Addr { disp: 128 + FOUR - 1, ..Addr::slot(area) } },
        Ins::Bin { op: BinOp::And, wide: true, dst: base, a: base, b: super::Op::I(-FOUR) },
    ];
    let mut alone = |f: &mut Func, n: N, to: Addr| {
        let src = match &g.nodes[n] {
            Node::In(v) => *v,
            Node::Number(bits) => {
                let dst = f.fresh_float(false);
                into.push(Ins::FConst { dst, bits: *bits });
                dst
            }
            Node::Load(from, at) => {
                let dst = f.fresh_float(false);
                into.push(Ins::FLoad { dst, addr: Addr::at(from.clone(), *at), single: false });
                dst
            }
            _ => return,
        };
        into.push(Ins::FStore { addr: to, src, single: false });
    };
    let mut then: Vec<Ins> = Vec::new();
    for (i, w) in fixed.iter().enumerate() {
        let to = place(base, moved.len() + i);
        match &p.nodes[*w].0 {
            Four::Same(n) => {
                let from = match &g.nodes[*n] {
                    Node::Load(from, at) => Addr::at(from.clone(), *at),
                    _ => {
                        alone(f, *n, to.clone());
                        to.clone()
                    }
                };
                let dst = f.fresh_pair();
                then.extend([wide(Wide::Same { dst, from }), wide(Wide::Store { addr: to, src: dst })]);
            }
            Four::Fixed(all) => {
                for (k, n) in all.iter().enumerate() {
                    alone(f, *n, Addr { disp: to.disp + 8 * k as i64, ..to.clone() });
                }
            }
            Four::Point(from, at) => {
                let dst = f.fresh_pair();
                then.extend([wide(Wide::Point { dst, from: Addr::at(from.clone(), *at) }), wide(Wide::Store { addr: to, src: dst })]);
            }
            _ => return None,
        }
    }
    let mut back: Vec<Ins> = Vec::new();
    for (t, ((at, disp), ..)) in moved.iter().enumerate() {
        let there = Addr::at(at.clone(), *disp);
        match held.get(&t) {
            Some(v) => {
                then.push(wide(Wide::Point { dst: *v, from: there.clone() }));
                back.push(wide(Wide::StorePoint { addr: there, src: *v }));
            }
            None => {
                let (dst, src) = (f.fresh_pair(), f.fresh_pair());
                then.extend([wide(Wide::Point { dst, from: there.clone() }), wide(Wide::Store { addr: place(base, t), src: dst })]);
                back.extend([wide(Wide::Load { dst: src, from: place(base, t) }), wide(Wide::StorePoint { addr: there, src })]);
            }
        }
    }
    back.push(wide(Wide::Done));
    into.extend(then);
    f.blocks[b].ins.splice(code, out);
    around(f, &hot, into, back);
    Some(())
}

/// `into` done on each way into the blocks `hot`, `back` on each way out.
fn around(f: &mut Func, hot: &HashSet<B>, into: Vec<Ins>, back: Vec<Ins>) {
    let mut between: HashMap<(bool, B), B> = HashMap::default();
    for x in f.order.clone() {
        let inside = hot.contains(&x);
        for to in f.blocks[x].term.targets() {
            if hot.contains(&to) == inside {
                continue;
            }
            let new = *between.entry((inside, to)).or_insert_with(|| {
                let weight = if inside { f.blocks[to].weight } else { f.blocks[x].weight };
                f.blocks.push(Block { ins: if inside { back.clone() } else { into.clone() }, term: Term::Jmp(to), weight });
                let new = f.blocks.len() - 1;
                // (in after where it's from, out before where it goes to, in no other block's way)
                let of = |f: &Func, b: B| f.order.iter().position(|o| *o == b).expect("it's in the function");
                let at = if !inside {
                    of(f, x) + 1
                } else {
                    let at = of(f, to);
                    let falls = at > 0 && f.order[at - 1] != x && f.blocks[f.order[at - 1]].term.targets().contains(&to);
                    if falls { f.order.len() } else { at }
                };
                f.order.insert(at, new);
                new
            });
            match &mut f.blocks[x].term {
                Term::Jmp(t) => *t = new,
                Term::Br { yes, no, .. } => {
                    for t in [yes, no] {
                        if *t == to {
                            *t = new;
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
