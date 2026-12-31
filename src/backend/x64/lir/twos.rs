//! Straight code on doubles with roots and divisions in it (the pairs of n-body's bodies, each pair's
//! code written out: see `Lower::roots`) done two at a time where two parts of it do the same to
//! different numbers and neither waits for the other: `x` and `y` of a point next to each other in
//! memory, and the roots and the divisions of two rounds. Each operation is still done, on the same
//! numbers, so every result is the same to the last bit.
//!
//! The code between two instructions that do anything else becomes a graph: what each value is made of,
//! what's read before anything's written, and what each place holds in the end. Operations are paired in
//! it, and the code is written again from it: what the roots and divisions need first, as they take the
//! longest and the processor goes on with others meanwhile, then the rest, a result at a time.
//!
//! With AVX2, two pairs of roots neither of which waits for the other are done at once, with the divisions by them
//! (see `fours`): the processor takes as long for four as for two.

use crate::frontend::names::Name;
use super::*;

/// A value in the graph.
pub(super) type N = usize;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) enum Node {
    /// what a register holds before the code
    In(V),
    /// what's at an address before the code
    Load(Base, i64),
    Number(u64),
    Op(FOp, N, N),
    Sqrt(N),
}

/// The places and registers the code gives values, the divisors it checks, and all its values.
#[derive(Default)]
pub(super) struct Graph2 {
    pub(super) nodes: Vec<Node>,
    known: HashMap<Node, N>,
    /// what each address holds in the end, in the order they're first written
    pub(super) stores: Vec<((Base, i64), N)>,
    /// the registers read after it, and what's in each
    outs: Vec<(V, N)>,
    pub(super) checks: Vec<(N, Name)>,
}

impl Graph2 {
    fn add(&mut self, node: Node) -> N {
        *self.known.entry(node.clone()).or_insert_with(|| {
            self.nodes.push(node);
            self.nodes.len() - 1
        })
    }

    pub(super) fn parts(&self, n: N) -> Vec<N> {
        match self.nodes[n] {
            Node::Op(_, a, b) => vec![a, b],
            Node::Sqrt(a) => vec![a],
            _ => Vec::new(),
        }
    }

    /// The graph of `ins`, `live` read after it, if it's all of the kind this is for.
    /// `from`: the pointers that are another place and a number (see `starts`).
    /// `others`: pairs of pointers to different elements, and the bytes of one (see `others`).
    /// `numbers`: the registers that hold a number written in the program (see `numbers`). `slots`: the bytes of each
    /// place in the frame.
    pub(super) fn of(ins: &[Ins], live: &[V], from: &ByNumber<(Base, i64)>, others: &[(V, V, i64)], numbers: &ByNumber<u64>, slots: &[i64]) -> Option<Graph2> {
        let mut g = Graph2::default();
        let mut held: ByNumber<N> = Default::default();
        let mut memory: HashMap<(Base, i64), N> = HashMap::default();
        let place = |addr: &Addr| {
            if addr.index.is_some() {
                return None;
            }
            let (mut base, mut disp) = (addr.base.clone(), addr.disp);
            while let Base::Reg(v) = &base
                && let Some((start, more)) = from.get(v)
            {
                disp += more;
                base = start.clone();
            }
            fits(disp).then_some((base, disp))
        };
        for ins in ins {
            let read = |g: &mut Graph2, held: &ByNumber<N>, v: V| held.get(&v).copied().unwrap_or_else(|| g.add(numbers.get(&v).map_or(Node::In(v), |bits| Node::Number(*bits))));
            match ins {
                Ins::FLoad { dst, addr, single: false } => {
                    let at = place(addr)?;
                    let n = match memory.get(&at) {
                        Some(n) => *n,
                        None => g.add(Node::Load(at.0, at.1)),
                    };
                    held.insert(*dst, n);
                }
                Ins::FStore { addr, src, single: false } => {
                    let at = place(addr)?;
                    let n = read(&mut g, &held, *src);
                    memory.insert(at.clone(), n);
                    match g.stores.iter_mut().find(|(to, _)| *to == at) {
                        Some((_, value)) => *value = n,
                        None => g.stores.push((at, n)),
                    }
                }
                Ins::FConst { dst, bits } => {
                    let n = g.add(Node::Number(*bits));
                    held.insert(*dst, n);
                }
                Ins::FMov { dst, src } => {
                    let n = read(&mut g, &held, *src);
                    held.insert(*dst, n);
                }
                Ins::FBin { op: op @ (FOp::Add | FOp::Sub | FOp::Mul | FOp::Div), dst, a, b, single: false } => {
                    let (a, b) = (read(&mut g, &held, *a), read(&mut g, &held, *b));
                    let n = g.add(Node::Op(*op, a, b));
                    held.insert(*dst, n);
                }
                Ins::FSqrt { dst, a } => {
                    let a = read(&mut g, &held, *a);
                    let n = g.add(Node::Sqrt(a));
                    held.insert(*dst, n);
                }
                Ins::FZero { src, at } => {
                    let n = read(&mut g, &held, *src);
                    if !g.checks.iter().any(|(m, _)| *m == n) {
                        g.checks.push((n, at.as_str().into()));
                    }
                }
                _ => return None,
            }
        }
        // (places that may be the same one: only those reached the same way are sure not to be)
        let mut places: Vec<(Base, i64)> = g.nodes.iter().filter_map(|n| if let Node::Load(base, at) = n { Some((base.clone(), *at)) } else { None }).collect();
        places.extend(g.stores.iter().map(|(at, _)| at.clone()));
        let inside = |at: i64, bytes: i64| at >= 0 && at + 8 <= bytes;
        let apart = |(a, x): (&Base, i64), (b, y): (&Base, i64)| {
            // (two places in the frame, or two elements)
            matches!((a, b), (Base::Slot(a), Base::Slot(b)) if a != b && inside(x, slots[*a]) && inside(y, slots[*b]))
                || matches!((a, b), (Base::Reg(a), Base::Reg(b)) if others.iter().any(|(i, j, bytes)| ((i, j) == (a, b) || (i, j) == (b, a)) && inside(x, *bytes) && inside(y, *bytes)))
        };
        for ((base, at), _) in &g.stores {
            if places.iter().any(|(other, to)| if other != base { !apart((other, *to), (base, *at)) } else { to != at && (to - at).abs() < 8 }) {
                return None;
            }
        }
        g.outs = live.iter().filter_map(|v| held.get(v).map(|n| (*v, *n))).collect();
        Some(g)
    }
}

/// Which values are worked out two at a time.
struct Paired<'g> {
    g: &'g Graph2,
    pairs: Vec<[N; 2]>,
    /// the pair each is in, and whether it's the second
    of: ByNumber<(usize, usize)>,
    users: Vec<Vec<N>>,
}

impl Paired<'_> {
    /// Whether working out `a` or `b` needs the other, with the pairs there are.
    fn waits(&self, a: N, b: N) -> bool {
        let mut seen: NumberSet = NumberSet::default();
        let mut todo: Vec<N> = self.g.parts(a);
        todo.extend(self.g.parts(b));
        while let Some(n) = todo.pop() {
            if n == a || n == b {
                return true;
            }
            if !seen.insert(n) {
                continue;
            }
            todo.extend(self.g.parts(n));
            if let Some((p, _)) = self.of.get(&n) {
                todo.extend(self.pairs[*p]);
            }
        }
        false
    }

    fn alike(&self, a: N, b: N) -> bool {
        match (&self.g.nodes[a], &self.g.nodes[b]) {
            (Node::Op(x, ..), Node::Op(y, ..)) => x == y,
            (Node::Sqrt(_), Node::Sqrt(_)) => true,
            (Node::Load(x, at), Node::Load(y, to)) => x == y && *to == at + 8,
            _ => false,
        }
    }

    fn together(&self, a: N, b: N) -> bool {
        matches!((self.of.get(&a), self.of.get(&b)), (Some((p, 0)), Some((q, 1))) if p == q)
    }

    /// `a` and `b` worked out at once, if they can be; and what they're made of.
    fn pair(&mut self, a: N, b: N) -> bool {
        if self.together(a, b) {
            return true;
        }
        if a == b || self.of.contains_key(&a) || self.of.contains_key(&b) || !self.alike(a, b) || self.waits(a, b) {
            return false;
        }
        let p = self.pairs.len();
        self.pairs.push([a, b]);
        self.of.insert(a, (p, 0));
        self.of.insert(b, (p, 1));
        match (&self.g.nodes[a], &self.g.nodes[b]) {
            (Node::Op(op, a0, a1), Node::Op(_, b0, b1)) => {
                let (a0, a1, b0, b1) = (*a0, *a1, *b0, *b1);
                let fit = |x: N, y: N| usize::from(x == y || self.together(x, y) || self.alike(x, y));
                let turned = matches!(op, FOp::Add | FOp::Mul) && fit(a0, b1) + fit(a1, b0) > fit(a0, b0) + fit(a1, b1);
                // (`turned`: the second's parts are read the other way round, see `parts`)
                let (b0, b1) = if turned { (b1, b0) } else { (b0, b1) };
                self.pair(a0, b0);
                self.pair(a1, b1);
            }
            (Node::Sqrt(x), Node::Sqrt(y)) => {
                let (x, y) = (*x, *y);
                self.pair(x, y);
            }
            _ => {}
        }
        true
    }

    /// What pair `p` is made of, each part the first's and the second's.
    fn parts(&self, p: usize) -> Vec<(N, N)> {
        let [a, b] = self.pairs[p];
        match (&self.g.nodes[a], &self.g.nodes[b]) {
            (Node::Op(op, a0, a1), Node::Op(_, b0, b1)) => {
                let fit = |x: N, y: N| if self.together(x, y) || x == y { 2 } else { usize::from(self.alike(x, y)) };
                if matches!(op, FOp::Add | FOp::Mul) && fit(*a0, *b1) + fit(*a1, *b0) > fit(*a0, *b0) + fit(*a1, *b1) {
                    vec![(*a0, *b1), (*a1, *b0)]
                } else {
                    vec![(*a0, *b0), (*a1, *b1)]
                }
            }
            (Node::Sqrt(a), Node::Sqrt(b)) => vec![(*a, *b)],
            _ => Vec::new(),
        }
    }

    /// What's made of both of a pair the same way, with the other part at hand for both at once.
    fn onwards(&mut self) {
        let mut p = 0;
        while p < self.pairs.len() {
            let [a, b] = self.pairs[p];
            for u in self.users[a].clone() {
                let Node::Op(op, a0, a1) = self.g.nodes[u] else { continue };
                for w in self.users[b].clone() {
                    let Node::Op(op2, b0, b1) = self.g.nodes[w] else { continue };
                    if op != op2 || self.of.contains_key(&u) || self.of.contains_key(&w) || u == w {
                        continue;
                    }
                    let (x, y) = if a0 == a && b0 == b {
                        (a1, b1)
                    } else if a1 == a && b1 == b {
                        (a0, b0)
                    } else {
                        continue;
                    };
                    // (two read from different places take as long to bring together as one operation
                    // saves, but what's made of the products goes together again)
                    let load = |n: N| matches!(self.g.nodes[n], Node::Load(..) | Node::Number(_) | Node::In(_));
                    if self.together(x, y) || x == y || (op == FOp::Mul && load(x) && load(y)) {
                        self.pair(u, w);
                    }
                }
            }
            p += 1;
        }
    }
}

/// A pair of roots, and what's done with them if that's all: each times what it's the root of (`cube`), and what's
/// divided by that or by the root itself (`over`: the pair of quotients, and what they're made from).
#[derive(Clone)]
struct Roots {
    of: (N, N),
    root: usize,
    cube: Option<usize>,
    over: Option<(usize, (N, N))>,
    /// whether the divisors are checked not to be 0
    checked: bool,
}

impl Roots {
    fn pairs(&self) -> impl Iterator<Item = usize> {
        [Some(self.root), self.cube, self.over.map(|(q, _)| q)].into_iter().flatten()
    }

    /// The pair of what the code after it reads.
    fn result(&self) -> usize {
        self.over.map_or(self.root, |(q, _)| q)
    }

    fn needs(&self) -> Vec<N> {
        let over = self.over.map(|(_, n)| n);
        [Some(self.of), over].into_iter().flatten().flat_map(|(a, b)| [a, b]).collect()
    }
}

/// The pairs of roots done two pairs at a time. `same`: the divisors' checks all say the same.
fn fours(p: &Paired, same: bool) -> Vec<[Roots; 2]> {
    let g = p.g;
    let kept: NumberSet = g.stores.iter().map(|(_, n)| *n).chain(g.outs.iter().map(|(_, n)| *n)).collect();
    // the pair of the only ones that need the pair `q`, one of each
    let only = |q: usize| -> Option<usize> {
        let [a, b] = p.pairs[q];
        let ([u], [w]) = (&p.users[a][..], &p.users[b][..]) else { return None };
        (!kept.contains(&a) && !kept.contains(&b) && p.together(*u, *w)).then(|| p.of[u].0)
    };
    let checks = |q: usize| p.pairs[q].map(|n| g.checks.iter().any(|(m, _)| *m == n));
    let op = |q: usize| if let Node::Op(op, ..) = g.nodes[p.pairs[q][0]] { Some(op) } else { None };
    let chain = |root: usize| -> Option<Roots> {
        let [a, b] = p.pairs[root];
        if !matches!(g.nodes[a], Node::Sqrt(_)) {
            return None;
        }
        let of = p.parts(root)[0];
        let alone = Roots { of, root, cube: None, over: None, checked: false };
        let Some(next) = only(root) else { return Some(alone) };
        let itself = (a, b);
        let parts = p.parts(next);
        let cube = op(next) == Some(FOp::Mul) && (parts[..] == [of, itself] || parts[..] == [itself, of]);
        // (a root that's checked itself is read by that)
        if cube && checks(root) != [false, false] {
            return Some(alone);
        }
        let by = if cube { next } else { root };
        let quotients = if cube { only(next) } else { Some(next) };
        let Some(q) = quotients.filter(|q| op(*q) == Some(FOp::Div)) else { return Some(alone) };
        let [_, divisor] = p.parts(q)[..] else { return Some(alone) };
        let (seen, [x, y]) = (checks(by), p.pairs[by]);
        if divisor != (x, y) || seen[0] != seen[1] || seen[0] && !same {
            return Some(alone);
        }
        let over = p.parts(q)[0];
        Some(Roots { cube: cube.then_some(next), over: Some((q, over)), checked: seen[0], ..alone })
    };
    let mut left: Vec<Roots> = (0..p.pairs.len()).filter_map(chain).collect();
    left.sort_by_key(|r| p.pairs[r.root][0]);
    let mut found: Vec<[Roots; 2]> = Vec::new();
    while !left.is_empty() {
        let first = left.remove(0);
        // whether what the two need is made from either
        let waits = |other: &Roots, found: &[[Roots; 2]]| {
            let theirs: NumberSet = first.pairs().chain(other.pairs()).flat_map(|q| p.pairs[q]).collect();
            let mut todo = first.needs();
            todo.extend(other.needs());
            let mut seen: NumberSet = NumberSet::default();
            while let Some(n) = todo.pop() {
                if theirs.contains(&n) {
                    return true;
                }
                if !seen.insert(n) {
                    continue;
                }
                todo.extend(g.parts(n));
                if let Some((q, _)) = p.of.get(&n) {
                    todo.extend(p.pairs[*q]);
                    if let Some(four) = found.iter().find(|four| four.iter().any(|r| r.pairs().any(|x| x == *q))) {
                        four.iter().for_each(|r| todo.extend(r.needs()));
                    }
                }
            }
            false
        };
        let like = |r: &Roots| (r.cube.is_some(), r.over.is_some(), r.checked) == (first.cube.is_some(), first.over.is_some(), first.checked);
        if let Some(at) = left.iter().position(|r| like(r) && !waits(r, &found)) {
            let second = left.remove(at);
            found.push([first, second]);
        }
    }
    found
}

/// The code being written.
struct Writer<'g, 'p> {
    p: &'p Paired<'g>,
    /// the pairs of roots done two at a time, and which each pair in them is in
    fours: Vec<[Roots; 2]>,
    four_of: ByNumber<usize>,
    /// a pair that isn't 0 where a divisor is, and which divisors it's for
    zeros: Vec<(Vec<N>, V)>,
    out: Vec<Ins>,
    /// the register each value worked out by itself is in, and each pair
    one: ByNumber<V>,
    two: HashMap<(N, N), V>,
    /// how many that need each value aren't written yet
    waiting: Vec<usize>,
    done: NumberSet,
    /// the stores left: a pair of them, or one
    left: Vec<(Vec<N>, (Base, i64))>,
}

impl Writer<'_, '_> {
    fn at(&self, n: N) -> Option<Addr> {
        if let Node::Load(base, disp) = &self.p.g.nodes[n] { Some(Addr::at(base.clone(), *disp)) } else { None }
    }

    /// The register `n` is in, as one double.
    fn one(&mut self, f: &mut Func, n: N) -> V {
        if let Some(v) = self.one.get(&n) {
            return *v;
        }
        if let Some((p, lane)) = self.p.of.get(&n).copied() {
            let [a, b] = self.p.pairs[p];
            let both = self.both(f, a, b);
            if lane == 0 {
                return both;
            }
            let dst = f.fresh_float(false);
            self.out.push(Ins::PairSecond { dst, a: both });
            self.one.insert(n, dst);
            return dst;
        }
        let v = match self.p.g.nodes[n] {
            Node::In(v) => v,
            Node::Load(..) => {
                let (dst, addr) = (f.fresh_float(false), self.at(n).unwrap());
                self.out.push(Ins::FLoad { dst, addr, single: false });
                dst
            }
            Node::Number(bits) => {
                let dst = f.fresh_float(false);
                self.out.push(Ins::FConst { dst, bits });
                dst
            }
            Node::Op(op, a, b) => {
                let (a, b) = self.each(f, a, b, |w, f, n| w.one(f, n));
                let dst = f.fresh_float(false);
                self.out.push(Ins::FBin { op, dst, a, b, single: false });
                dst
            }
            Node::Sqrt(a) => {
                let a = self.one(f, a);
                let dst = f.fresh_float(false);
                self.out.push(Ins::FSqrt { dst, a });
                dst
            }
        };
        self.one.insert(n, v);
        self.finished(f, &[n]);
        v
    }

    /// Two parts, the one that takes more to work out first.
    fn each<T: Copy, R>(&mut self, f: &mut Func, a: T, b: T, get: impl Fn(&mut Self, &mut Func, T) -> R) -> (R, R)
    where
        T: Steps,
    {
        if b.steps(self) > a.steps(self) {
            let b = get(self, f, b);
            (get(self, f, a), b)
        } else {
            let a = get(self, f, a);
            (a, get(self, f, b))
        }
    }

    /// How many values are left to work out for `n` (counted up to 40).
    fn left_for(&self, all: &[N]) -> usize {
        let mut seen: NumberSet = NumberSet::default();
        let mut todo = all.to_vec();
        while let Some(n) = todo.pop() {
            if self.done.contains(&n) || !matches!(self.p.g.nodes[n], Node::Op(..) | Node::Sqrt(_)) || !seen.insert(n) {
                continue;
            }
            if seen.len() > 40 {
                break;
            }
            todo.extend(self.p.g.parts(n));
        }
        seen.len()
    }

    /// The register with `a` and `b` in it.
    fn both(&mut self, f: &mut Func, a: N, b: N) -> V {
        if let Some(v) = self.two.get(&(a, b)) {
            return *v;
        }
        let v = if self.p.together(a, b) {
            let p = self.p.of[&a].0;
            if let Some(four) = self.four_of.get(&p) {
                self.four(f, *four);
                return self.two[&(a, b)];
            }
            let parts = self.p.parts(p);
            let v = match (&self.p.g.nodes[a], &parts[..]) {
                (Node::Op(op, ..), [x, y]) => {
                    let op = match op {
                        FOp::Add => "addpd",
                        FOp::Sub => "subpd",
                        FOp::Mul => "mulpd",
                        _ => "divpd",
                    };
                    // (a number twice is read from the program's data, where it's the second operand)
                    let number = |(m, n): (N, N)| if let (Node::Number(p), Node::Number(q)) = (&self.p.g.nodes[m], &self.p.g.nodes[n]) { (p == q).then_some(*p) } else { None };
                    let (x, y) = if matches!(op, "addpd" | "mulpd") && number(*x).is_some() { (*y, *x) } else { (*x, *y) };
                    let (x, y) = match number(y) {
                        Some(bits) => (self.both(f, x.0, x.1), Two::Bits(bits)),
                        None => {
                            let (x, y) = self.each(f, x, y, |w, f, (a, b)| w.both(f, a, b));
                            (x, Two::Reg(y))
                        }
                    };
                    let dst = f.fresh_pair();
                    self.out.push(Ins::Pair { op, dst, a: x, b: y });
                    dst
                }
                (Node::Sqrt(_), [(x, y)]) => {
                    let a = self.both(f, *x, *y);
                    let dst = f.fresh_pair();
                    self.out.push(Ins::PairSqrt { dst, a });
                    dst
                }
                _ => {
                    let (dst, first, second) = (f.fresh_pair(), self.at(a).unwrap(), self.at(b).unwrap());
                    self.out.push(Ins::PairLoad { dst, first, second });
                    dst
                }
            };
            self.two.insert((a, b), v);
            self.finished(f, &[a, b]);
            return v;
        } else if let (Node::Number(x), Node::Number(y)) = (&self.p.g.nodes[a], &self.p.g.nodes[b])
            && x == y
        {
            let dst = f.fresh_pair();
            self.out.push(Ins::PairConst { dst, bits: *x });
            dst
        } else if a != b
            && !self.one.contains_key(&a)
            && !self.p.of.contains_key(&a)
            && !self.p.of.contains_key(&b)
            && let (Some(first), Some(second)) = (self.at(a), self.at(b))
        {
            let dst = f.fresh_pair();
            self.out.push(Ins::PairLoad { dst, first, second });
            dst
        } else {
            // the first or the second of what each is in
            let lane = |w: &mut Self, f: &mut Func, n: N| match w.p.of.get(&n).copied() {
                Some((p, lane)) => {
                    let [a, b] = w.p.pairs[p];
                    (w.both(f, a, b), lane as u8)
                }
                None => (w.one(f, n), 0),
            };
            let (x, first) = lane(self, f, a);
            let (y, second) = lane(self, f, b);
            let dst = f.fresh_pair();
            self.out.push(match (first, second) {
                (0, 0) => Ins::PairOf { dst, first: x, second: y },
                _ => Ins::PairPick { dst, a: x, b: y, pick: first | second << 1 },
            });
            dst
        };
        self.two.insert((a, b), v);
        v
    }

    /// The two pairs of roots `four`, with what's divided by them.
    fn four(&mut self, f: &mut Func, four: usize) {
        let [x, y] = self.fours[four].clone();
        let (a, b) = self.each(f, x.of, y.of, |w, f, (a, b)| w.both(f, a, b));
        let over = x.over.zip(y.over).map(|((_, n), (_, m))| {
            [n, m].map(|(a, b)| match (&self.p.g.nodes[a], &self.p.g.nodes[b]) {
                (Node::Number(p), Node::Number(q)) if p == q => Two::Bits(*p),
                _ => Two::Reg(self.both(f, a, b)),
            })
        });
        let (first, second) = (f.fresh_pair(), f.fresh_pair());
        let zero = x.checked.then(|| f.fresh_pair());
        self.out.push(Ins::FourRoots { first, second, a, b, cubed: x.cube.is_some(), over, zero });
        let mut all = Vec::new();
        for (roots, v) in [(&x, first), (&y, second)] {
            let [a, b] = self.p.pairs[roots.result()];
            self.two.insert((a, b), v);
            all.extend(roots.pairs().flat_map(|q| self.p.pairs[q]));
            if let Some(zero) = zero {
                self.zeros.push((self.p.pairs[roots.cube.unwrap_or(roots.root)].to_vec(), zero));
            }
        }
        self.finished(f, &all);
    }

    /// `all` are worked out: a place no longer read can be written.
    fn finished(&mut self, f: &mut Func, all: &[N]) {
        for n in all {
            if self.done.insert(*n) {
                for part in self.p.g.parts(*n) {
                    self.waiting[part] -= 1;
                }
            }
        }
        self.stored(f);
    }

    /// The stores that can be made now: what's stored is worked out, and what was there read by all that need it.
    fn stored(&mut self, f: &mut Func) {
        let mut i = 0;
        while i < self.left.len() {
            let (values, (base, disp)) = self.left[i].clone();
            let free = (0..values.len()).all(|k| {
                let old = self.p.g.known.get(&Node::Load(base.clone(), disp + 8 * k as i64));
                old.is_none_or(|n| self.waiting[*n] == 0)
            });
            let ready = values.iter().all(|n| self.done.contains(n));
            if !(free && ready) {
                i += 1;
                continue;
            }
            self.left.remove(i);
            let addr = Addr::at(base, disp);
            if let [a, b] = values[..] {
                let src = self.both(f, a, b);
                self.out.push(Ins::PairStore { addr, src });
            } else {
                let src = self.one(f, values[0]);
                self.out.push(Ins::FStore { addr, src, single: false });
            }
        }
    }
}

/// How much is left to work out for a value or two.
trait Steps {
    fn steps(&self, w: &Writer) -> usize;
}

impl Steps for N {
    fn steps(&self, w: &Writer) -> usize {
        w.left_for(&[*self])
    }
}

impl Steps for (N, N) {
    fn steps(&self, w: &Writer) -> usize {
        w.left_for(&[self.0, self.1])
    }
}

/// How many instructions on a pair read from the frame is read again soon.
const SOON: usize = 12;

/// `ins`, which goes straight on, with no more than `most` doubles or pairs of them in registers at once:
/// those read again last wait in the frame, or are read again from where they were.
fn within(f: &mut Func, ins: Vec<Ins>, most: usize, after: &NumberSet, inside: &NumberSet, before: &[Ins]) -> Vec<Ins> {
    let mut reads: ByNumber<Vec<usize>> = Default::default();
    let mut made: ByNumber<Ins> = Default::default();
    let mut written: Vec<(Addr, usize)> = Vec::new();
    for (i, ins) in ins.iter().enumerate() {
        for v in ins.uses().into_iter().filter(|v| f.float[*v]) {
            reads.entry(v).or_default().push(i);
        }
        for d in ins.defs() {
            made.insert(d, ins.clone());
        }
        match ins {
            Ins::FStore { addr, .. } => written.push((addr.clone(), i)),
            Ins::PairStore { addr, .. } => written.extend([(addr.clone(), i), (Addr { disp: addr.disp + 8, ..addr.clone() }, i)]),
            _ => {}
        }
    }
    // (what `before` read, and a round leaves for the next, is where it was read until written there)
    before.iter().for_each(|ins| made.extend(ins.defs().into_iter().map(|d| (d, ins.clone()))));
    let carried: Vec<V> = before.iter().flat_map(|i| i.defs()).collect();
    // (what comes in stays in its register; so does what's read after, once it's there)
    let through = |v: &V| !inside.contains(v) && !made.get(v).is_some_and(|ins| matches!(ins, Ins::FMov { .. }) && !after.contains(v));
    let end = ins.len();
    let next = |v: V, at: usize| reads.get(&v).and_then(|r| r.iter().copied().find(|i| *i >= at)).unwrap_or(if after.contains(&v) { end } else { usize::MAX });
    // each value's register now (its own, or a new one it was read back into), and where it waits
    let mut now: ByNumber<V> = Default::default();
    let mut waits: ByNumber<Option<usize>> = Default::default();
    let mut held: Vec<V> = carried.clone();
    let mut free: Vec<usize> = Vec::new();
    let mut out = Vec::new();
    for (i, mut one) in ins.into_iter().enumerate() {
        let uses: Vec<V> = one.uses().into_iter().filter(|v| f.float[*v] && made.contains_key(v) && !through(v)).collect();
        let defs: Vec<V> = one.defs().into_iter().filter(|v| !through(v) && !carried.contains(v)).collect();
        // (a pair that waits in the frame and isn't read again soon is read from there by what needs it)
        let mut uses = uses;
        if let Ins::Pair { op, a, b: Two::Reg(b), .. } = &mut one {
            let near = |v: V| next(v, i + 1) < i + 1 + SOON;
            let place = |v: V| if held.contains(&v) || near(v) || !f.pairs.contains_key(&v) { None } else { waits.get(&v).copied().flatten() };
            if place(*b).is_none() && place(*a).is_some() && !matches!(*op, "subpd" | "divpd") {
                std::mem::swap(a, b);
            }
            if a != b
                && let Some(slot) = place(*b)
            {
                let from = *b;
                uses.retain(|v| *v != from);
                if let Ins::Pair { b, .. } = &mut one {
                    *b = Two::At(slot);
                }
            }
        }
        let mut need: Vec<V> = uses.iter().copied().filter(|v| !held.contains(v)).collect();
        need.dedup();
        // (a result goes where its first operand was, if that's read no more)
        let over = match &one {
            Ins::Pair { op, a, b, .. } => next(*a, i + 1) == usize::MAX || (!matches!(*op, "subpd" | "divpd") && matches!(b, Two::Reg(b) if next(*b, i + 1) == usize::MAX)),
            Ins::FBin { op, a, b, .. } => next(*a, i + 1) == usize::MAX || (matches!(op, FOp::Add | FOp::Mul) && next(*b, i + 1) == usize::MAX),
            Ins::PairOf { first: a, .. } | Ins::PairPick { a, .. } | Ins::PairSqrt { a, .. } | Ins::FSqrt { a, .. } | Ins::PairSecond { a, .. } | Ins::FMov { src: a, .. } => next(*a, i + 1) == usize::MAX,
            _ => false,
        };
        let mut room = need.len() + if over { 0 } else { defs.len() };
        // (four roots: where each pair was, if that's read no more)
        if let Ins::FourRoots { a, b, .. } = &one {
            room -= [a, b].into_iter().filter(|v| next(**v, i + 1) == usize::MAX).count();
        }
        while held.len() + room > most {
            let Some(out_of) = held.iter().copied().filter(|v| !uses.contains(v)).max_by_key(|v| (next(*v, i), *v)) else { break };
            held.retain(|v| *v != out_of);
            if waits.contains_key(&out_of) {
                continue;
            }
            // read from its place again, if nothing's written there before
            let again = next(out_of, i);
            let still = |addr: &Addr| !written.iter().any(|(to, at)| to == addr && *at < again);
            let from = match &made[&out_of] {
                Ins::FConst { .. } | Ins::PairConst { .. } => true,
                Ins::FLoad { addr, .. } => still(addr),
                Ins::PairLoad { first, second, .. } => still(first) && still(second),
                _ => false,
            };
            if from {
                waits.insert(out_of, None);
                continue;
            }
            let slot = free.pop().unwrap_or_else(|| {
                f.slots.push(PAIR);
                f.slots.len() - 1
            });
            waits.insert(out_of, Some(slot));
            let src = now.get(&out_of).copied().unwrap_or(out_of);
            out.push(if f.pairs.contains_key(&src) { Ins::PairStore { addr: Addr::slot(slot), src } } else { Ins::FStore { addr: Addr::slot(slot), src, single: false } });
        }
        for v in need {
            let pair = f.pairs.contains_key(&v);
            let dst = if pair { f.fresh_pair() } else { f.fresh_float(false) };
            out.push(match waits[&v] {
                None => {
                    let mut again = made[&v].clone();
                    again.defs_mut().into_iter().for_each(|d| *d = dst);
                    again
                }
                Some(slot) if pair => Ins::PairLoad { dst, first: Addr::slot(slot), second: Addr { disp: 8, ..Addr::slot(slot) } },
                Some(slot) => Ins::FLoad { dst, addr: Addr::slot(slot), single: false },
            });
            now.insert(v, dst);
            held.push(v);
        }
        for u in one.uses_mut() {
            if let Some(v) = now.get(u) {
                *u = *v;
            }
        }
        out.push(one);
        held.extend(defs);
        held.retain(|v| next(*v, i + 1) != usize::MAX);
        let gone: Vec<V> = waits.keys().copied().filter(|v| next(*v, i + 1) == usize::MAX).collect();
        for v in gone {
            if let Some(slot) = waits.remove(&v).flatten() {
                free.push(slot);
            }
        }
    }
    // (what's read after the code is in its own register at the end: see `outs`, copied last)
    out
}

/// Straight code on doubles written two at a time (see the top of this file), but for blocks in `without`
/// (for the shorter code, that of loops alone: it isn't always shorter in twos).
pub(super) fn in_twos(f: &mut Func, without: &NumberSet, paired: &NumberSet, cpu: Cpu) {
    // (first the code with roots in it; then, if some of a loop's is in twos, the function's other loops: what
    // they write is read two at a time, which waits long for two written one at a time)
    if some(f, |ins| matches!(ins, Ins::FSqrt { .. })) && code_in_twos(f, without, paired, true, cpu) {
        code_in_twos(f, without, paired, false, cpu);
    }
}

/// The code with roots (`roots`), or that of loops without; whether any of a loop with one root is in twos now.
fn code_in_twos(f: &mut Func, without: &NumberSet, paired: &NumberSet, roots: bool, cpu: Cpu) -> bool {
    let mut live_out = liveness(f);
    let mut from = starts(f);
    let mut any = false;
    for b in f.order.clone() {
        let loops = f.blocks[b].weight > 1;
        if without.contains(&b) || paired.contains(&b) || f.cold && !loops {
            continue;
        }
        if loops {
            places_first(&mut f.blocks[b].ins);
        }
        let kind = |ins: &Ins| {
            matches!(
                ins,
                Ins::FLoad { single: false, .. } | Ins::FStore { single: false, .. } | Ins::FConst { .. } | Ins::FMov { .. } | Ins::FBin { op: FOp::Add | FOp::Sub | FOp::Mul | FOp::Div, single: false, .. } | Ins::FSqrt { .. } | Ins::FZero { .. }
            )
        };
        // (from the last run of such code to the first: the places of those before stay)
        let mut end = f.blocks[b].ins.len();
        while end > 0 {
            if !kind(&f.blocks[b].ins[end - 1]) {
                end -= 1;
                continue;
            }
            let start = f.blocks[b].ins[..end].iter().rposition(|i| !kind(i)).map_or(0, |i| i + 1);
            let code = f.blocks[b].ins[start..end].to_vec();
            // (one is enough in a loop: `x` and `y` in twos, `z` alone)
            let least = if loops { 1 } else { 2 };
            let there = code.iter().filter(|i| matches!(i, Ins::FSqrt { .. })).count();
            if if roots { there >= least } else { loops && there == 0 && code.iter().any(|i| matches!(i, Ins::FStore { .. })) } {
                let mut live = live_out[b].clone();
                f.blocks[b].term.each_use(|v| put(&mut live, v));
                for ins in f.blocks[b].ins[end..].iter().rev() {
                    ins.defs().into_iter().for_each(|d| take(&mut live, d));
                    ins.each_use(|u| put(&mut live, u));
                }
                let live: Vec<V> = ones(&live).filter(|v| *v < f.float.len() && f.float[*v]).collect();
                f.pairing = b;
                let others = others(f, b);
                // (a loop of this one block: what a round leaves for the next)
                // (not where a place is worked out in the round: what's read there can't be read before the loop)
                let mut made = vec![false; f.float.len()];
                f.blocks[b].ins.iter().flat_map(Ins::defs).for_each(|v| made[v] = true);
                let made = |v: V| made[v];
                let moves = code.iter().any(|i| matches!(i, Ins::FLoad { addr, .. } | Ins::FStore { addr, .. } if matches!(addr.base, Base::Reg(v) if made(v))));
                let round = !moves && matches!(f.blocks[b].term, Term::Br { yes, no, .. } if yes == b || no == b);
                if let Some((new, before)) = rewritten(f, &code, &live, &from, &others, round, cpu) {
                    f.blocks[b].ins.splice(start..end, new);
                    any |= there == 1;
                    if !before.is_empty() {
                        enter(f, b, before);
                    }
                    // (with the values just made)
                    live_out = liveness(f);
                    from = starts(f);
                }
            }
            end = start;
        }
    }
    any
}

/// The pointers of block `b` that are different elements of an array, `(b[i], b[j], an element's bytes)`: in a
/// loop where `j` starts from more than `i` and only goes up, to a limit, and `i` stays (`for j in i + 1..n`),
/// `j` is never `i`.
pub(super) fn others(f: &Func, b: B) -> Vec<(V, V, i64)> {
    if !f.heads.iter().any(|head| f.order.contains(head)) {
        return Vec::new();
    }
    let counted = counts(f);
    let (_, writes) = &*counted;
    // element `index` of the array at `array`, elements of `bytes` bytes: (index, array, bytes)
    let element = |ins: &[Ins], pointer: V| -> Option<(V, V, i64)> {
        let made = |v: V| if writes[v] == 1 { ins.iter().find(|i| i.writes(v)) } else { None };
        let Ins::Bin { op: BinOp::Add, wide: true, a: array, b: Op::R(offset), .. } = made(pointer)? else { return None };
        let Ins::Bin { op: BinOp::Mul, wide: true, a: index, b: Op::I(bytes), .. } = made(*offset)? else { return None };
        let Ins::Range { src, checked: false, .. } = made(*index)? else { return None };
        (writes[*array] == 1 && *bytes > 0).then_some((*src, *array, *bytes))
    };
    let pointers = |ins: &[Ins]| -> Vec<(V, (V, V, i64))> { ins.iter().filter_map(|i| if let Ins::Bin { op: BinOp::Add, wide: true, dst, .. } = i { element(ins, *dst).map(|e| (*dst, e)) } else { None }).collect() };
    let mut found = Vec::new();
    for &head in &f.heads {
        if !f.order.contains(&head) {
            continue;
        }
        let (body, into) = walks::loop_at(f, head);
        let [before] = into[..] else { continue };
        if !body.contains(&b) {
            continue;
        }
        let (first, rounds) = (&f.blocks[before].ins, &f.blocks[b].ins);
        // (`i` is the same in all of the loop and the block before it)
        let stays = |i: V| body.iter().chain([&before]).all(|x| f.blocks[*x].ins.iter().all(|ins| !ins.writes(i)));
        let above = |j: V, i: V| {
            let starts = first.iter().filter(|ins| ins.writes(j)).count() == 1 && first.iter().any(|ins| matches!(ins, Ins::Bin { op: BinOp::Add, wide: false, dst, a, b: Op::I(1..=1_000_000) } if *dst == j && *a == i));
            let mut steps = body.iter().flat_map(|x| &f.blocks[*x].ins).filter(|ins| ins.writes(j));
            let goes_up = steps.next().is_some_and(|ins| matches!(ins, Ins::Bin { op: BinOp::Add, wide: false, dst, a, b: Op::I(1) } if dst == a)) && steps.next().is_none();
            // (and stops before it could come round to `i` again)
            starts && goes_up && matches!(f.blocks[head].term, Term::Br { cc: Cc::L, wide: false, cmp: Cmp::Regs(v, _), yes, no } if v == j && body.contains(&yes) && !body.contains(&no))
        };
        for (p, (i, array, bytes)) in pointers(first) {
            for (q, (j, other, size)) in pointers(rounds) {
                if array == other && bytes == size && stays(i) && above(j, i) {
                    found.push((p, q, bytes));
                }
            }
        }
    }
    found
}

/// Where places are worked out (`b[j]`'s address) between the operations on doubles of `ins`, that's done
/// before them, so that they're one run of code: what each reads is the same there.
fn places_first(ins: &mut [Ins]) {
    if !ins.iter().any(|i| matches!(i, Ins::FSqrt { .. })) {
        return;
    }
    for at in 1..ins.len() {
        if !matches!(ins[at], Ins::Mov { .. } | Ins::Lea { .. } | Ins::Bin { .. } | Ins::Ext { .. } | Ins::Range { checked: false, .. }) {
            continue;
        }
        let (defs, uses) = (ins[at].defs(), ins[at].uses());
        let mut to = at;
        while to > 0
            && matches!(ins[to - 1], Ins::FLoad { .. } | Ins::FMov { .. } | Ins::FBin { .. } | Ins::FConst { .. })
            && !ins[to - 1].any_use(|v| defs.contains(&v))
            && !ins[to - 1].defs().iter().any(|v| defs.contains(v) || uses.contains(v))
        {
            to -= 1;
        }
        ins[to..=at].rotate_right(1);
    }
}

/// `ins` done before loop `b`, a block that jumps to itself.
fn enter(f: &mut Func, b: B, ins: Vec<Ins>) {
    let weight = (f.blocks[b].weight / 8).max(1);
    f.blocks.push(Block { ins, term: Term::Jmp(b), weight });
    let before = f.blocks.len() - 1;
    for other in f.order.clone().into_iter().filter(|other| *other != b) {
        match &mut f.blocks[other].term {
            Term::Jmp(to) if *to == b => *to = before,
            Term::Br { yes, no, .. } => {
                for to in [yes, no] {
                    if *to == b {
                        *to = before;
                    }
                }
            }
            _ => {}
        }
    }
    let at = f.order.iter().position(|o| *o == b).expect("the loop is in the function");
    f.order.insert(at, before);
}

/// The registers written once that hold a number: read from the program's data they're in no register's way.
pub(super) fn numbers(f: &Func) -> ByNumber<u64> {
    let counted = counts(f);
    let (_, writes) = &*counted;
    f.order.iter().flat_map(|b| &f.blocks[*b].ins).filter_map(|ins| if let Ins::FConst { dst, bits } = ins { (writes[*dst] == 1).then_some((*dst, *bits)) } else { None }).collect()
}

/// The pointers written once that are a number of bytes from another place: from which, and how many.
pub(super) fn starts(f: &Func) -> ByNumber<(Base, i64)> {
    let counted = counts(f);
    let (_, writes) = &*counted;
    let mut from = ByNumber::default();
    for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
        match ins {
            Ins::Bin { op: BinOp::Add, wide: true, dst, a, b: Op::I(c) } if writes[*dst] == 1 && a != dst && writes[*a] == 1 => {
                from.insert(*dst, (Base::Reg(*a), *c));
            }
            Ins::Lea { dst, addr: Addr { base: base @ Base::Slot(_), index: None, disp } } if writes[*dst] == 1 => {
                from.insert(*dst, (base.clone(), *disp));
            }
            _ => {}
        }
    }
    from
}

fn rewritten(f: &mut Func, code: &[Ins], live: &[V], from: &ByNumber<(Base, i64)>, others: &[(V, V, i64)], round: bool, cpu: Cpu) -> Option<(Vec<Ins>, Vec<Ins>)> {
    let numbers = numbers(f);
    let g = Graph2::of(code, live, from, others, &numbers, &f.slots)?;
    let mut users = vec![Vec::new(); g.nodes.len()];
    for n in 0..g.nodes.len() {
        let mut parts = g.parts(n);
        parts.dedup();
        for part in parts {
            users[part].push(n);
        }
    }
    // (only what's needed in the end)
    let mut needed: NumberSet = NumberSet::default();
    let mut todo: Vec<N> = g.stores.iter().map(|(_, n)| *n).chain(g.outs.iter().map(|(_, n)| *n)).chain(g.checks.iter().map(|(n, _)| *n)).collect();
    while let Some(n) = todo.pop() {
        if needed.insert(n) {
            todo.extend(g.parts(n));
        }
    }
    users.iter_mut().for_each(|u| u.retain(|n| needed.contains(n)));
    let mut p = Paired { g: &g, pairs: Vec::new(), of: ByNumber::default(), users };
    // what's stored side by side (`x` and `y`), the lowest first
    let mut places = g.stores.clone();
    places.sort_by(|((a, x), _), ((b, y), _)| format!("{a:?}").cmp(&format!("{b:?}")).then(x.cmp(y)));
    let mut stores: Vec<(Vec<N>, (Base, i64))> = Vec::new();
    let mut i = 0;
    while i < places.len() {
        let ((base, at), n) = &places[i];
        if let Some(((other, to), m)) = places.get(i + 1)
            && other == base
            && *to == at + 8
            && matches!(g.nodes[*n], Node::Op(..) | Node::Sqrt(_))
            && p.pair(*n, *m)
        {
            stores.push((vec![*n, *m], (base.clone(), *at)));
            i += 2;
            continue;
        }
        stores.push((vec![*n], (base.clone(), *at)));
        i += 1;
    }
    // the divisions, then the roots left: each with the next that doesn't wait for it
    let slow = |n: &N| matches!(g.nodes[*n], Node::Op(FOp::Div, ..) | Node::Sqrt(_)) && needed.contains(n);
    let divisions: Vec<N> = (0..g.nodes.len()).filter(slow).collect();
    for (i, n) in divisions.iter().enumerate() {
        for m in &divisions[i + 1..] {
            if p.of.contains_key(n) {
                break;
            }
            p.pair(*n, *m);
        }
    }
    // (with one root there's no other to pair it with: two pairs of what's around it then)
    let roots = needed.iter().filter(|n| matches!(g.nodes[**n], Node::Sqrt(_))).count();
    if !p.pairs.iter().any(|[a, _]| slow(a)) && (roots > 1 || p.pairs.len() < 2) {
        return None;
    }
    p.onwards();
    // the checks of divisors: all at once in the end where they'd all say the same
    let same = g.checks.windows(2).all(|w| w[0].1 == w[1].1);
    let mut waiting = vec![0; g.nodes.len()];
    for n in &needed {
        for part in g.parts(*n) {
            waiting[part] += 1;
        }
    }
    let fours = if cpu >= Cpu::Avx2 { fours(&p, same) } else { Vec::new() };
    let four_of = fours.iter().enumerate().flat_map(|(i, four)| four.iter().flat_map(Roots::pairs).map(move |q| (q, i))).collect();
    let mut w = Writer { p: &p, fours, four_of, zeros: Vec::new(), out: Vec::new(), one: ByNumber::default(), two: HashMap::default(), waiting, done: NumberSet::default(), left: stores };
    // (what comes in or is read from memory is there)
    w.done.extend((0..g.nodes.len()).filter(|n| !matches!(g.nodes[*n], Node::Op(..) | Node::Sqrt(_))));
    // in a loop, what a root or a division needs of the round before stays in a register: written to
    // memory too, but not read back from there, which takes as long as three additions
    let mut carried: Vec<(V, Vec<N>, Ins)> = Vec::new();
    if round {
        let mut early: NumberSet = NumberSet::default();
        let mut todo = divisions.clone();
        while let Some(n) = todo.pop() {
            if early.insert(n) {
                todo.extend(g.parts(n));
            }
        }
        for (values, (base, disp)) in &w.left {
            let old: Vec<Option<N>> = (0..values.len()).map(|k| g.known.get(&Node::Load(base.clone(), disp + 8 * k as i64)).copied()).collect();
            if old.iter().any(|n| n.is_none_or(|n| !early.contains(&n))) || values.iter().any(|n| !matches!(g.nodes[*n], Node::Op(..) | Node::Sqrt(_))) {
                continue;
            }
            let first = Addr::at(base.clone(), *disp);
            match old[..] {
                [Some(a), Some(b)] if p.together(a, b) => {
                    let dst = f.fresh_pair();
                    w.two.insert((a, b), dst);
                    carried.push((dst, values.clone(), Ins::PairLoad { dst, second: Addr { disp: disp + 8, ..first.clone() }, first }));
                }
                [Some(n)] if !p.of.contains_key(&n) => {
                    let dst = f.fresh_float(false);
                    w.one.insert(n, dst);
                    carried.push((dst, values.clone(), Ins::FLoad { dst, addr: first, single: false }));
                }
                _ => {}
            }
        }
    }
    let mut zeros: Option<V> = None;
    let mut checked: NumberSet = NumberSet::default();
    let or = |f: &mut Func, out: &mut Vec<Ins>, zeros: Option<V>, is: V| match zeros {
        None => is,
        Some(before) => {
            let dst = f.fresh_pair();
            out.push(Ins::Pair { op: "orpd", dst, a: is, b: Two::Reg(before) });
            dst
        }
    };
    for n in divisions {
        match p.of.get(&n) {
            _ if w.done.contains(&n) => {}
            Some((at, _)) if w.four_of.contains_key(at) => w.four(f, w.four_of[at]),
            Some((at, 0)) => {
                let [a, b] = p.pairs[*at];
                w.both(f, a, b);
            }
            Some(_) => {}
            None => {
                w.one(f, n);
            }
        }
        if !same {
            continue;
        }
        // (four at a time: theirs are looked at with them)
        let mut last = None;
        for (divisors, is) in std::mem::take(&mut w.zeros) {
            checked.extend(divisors);
            if last != Some(is) {
                zeros = Some(or(f, &mut w.out, zeros, is));
            }
            last = Some(is);
        }
        for (at, _) in &g.checks {
            let Some((q, 0)) = p.of.get(at) else { continue };
            let [a, b] = p.pairs[*q];
            if !w.done.contains(&a) || checked.contains(&a) || !g.checks.iter().any(|(m, _)| *m == b) {
                continue;
            }
            checked.extend([a, b]);
            let src = w.both(f, a, b);
            let is = f.fresh_pair();
            w.out.push(Ins::Pair { op: "cmpeqpd", dst: is, a: src, b: Two::Bits(0) });
            zeros = Some(or(f, &mut w.out, zeros, is));
        }
    }
    for (n, at) in &g.checks {
        if !checked.contains(n) {
            let src = w.one(f, *n);
            w.out.push(Ins::FZero { src, at: at.to_string() });
        }
    }
    if let Some(src) = zeros {
        w.out.push(Ins::PairZero { src, at: g.checks[0].1.to_string() });
    }
    // then what's stored: first what takes a step or two more, then what waits for the earliest of the
    // roots and divisions, one double before two
    let mut last_slow: Vec<usize> = vec![0; g.nodes.len()];
    // (what a value is made of comes before it)
    for n in 0..g.nodes.len() {
        let of = g.parts(n).into_iter().map(|part| last_slow[part]).max().unwrap_or(0);
        last_slow[n] = if slow(&n) { of.max(p.of.get(&n).map_or(n, |(q, _)| p.pairs[*q][0]) + 1) } else { of };
    }
    loop {
        w.stored(f);
        let Some(next) = (0..w.left.len()).filter(|i| !w.left[*i].0.iter().all(|n| w.done.contains(n))).min_by_key(|i| {
            let (values, _) = &w.left[*i];
            let left = w.left_for(values);
            let last = values.iter().map(|n| last_slow[*n]).max();
            (if left <= 3 { None } else { Some(last) }, values.len(), *i)
        }) else { break };
        let values = w.left[next].0.clone();
        if let [a, b] = values[..] {
            w.both(f, a, b);
        } else {
            w.one(f, values[0]);
        }
    }
    let outs: Vec<(V, V)> = g.outs.iter().map(|(v, n)| (*v, w.one(f, *n))).collect();
    w.stored(f);
    if !w.left.is_empty() {
        return None;
    }
    let next: Vec<(V, V)> = carried.iter().map(|(r, values, _)| (*r, if let [a, b] = values[..] { w.both(f, a, b) } else { w.one(f, values[0]) })).collect();
    let mut out = std::mem::take(&mut w.out);
    // (a register read after the code is given its value last; one that also holds what another gets, or
    // what came in, goes by a copy)
    out.extend(next.iter().map(|(r, src)| Ins::FMov { dst: *r, src: *src }));
    let inside: NumberSet = out.iter().flat_map(|i| i.defs()).collect();
    let mut last = Vec::new();
    for (v, from) in &outs {
        if v != from {
            let copy = f.fresh_float(false);
            last.push((copy, *from, *v));
        }
    }
    out.extend(last.iter().map(|(copy, from, _)| Ins::FMov { dst: *copy, src: *from }));
    out.extend(last.iter().map(|(copy, _, v)| Ins::FMov { dst: *v, src: *copy }));
    // the registers there are, but for those that hold something all through
    let mut through: NumberSet = live.iter().copied().filter(|v| !inside.contains(v)).collect();
    through.extend(out.iter().flat_map(|i| i.uses()).filter(|v| f.float[*v] && !inside.contains(v)));
    // (nor for a number only this code read, which is in the program's data now)
    let counted = counts(f);
    let (all, _) = &*counted;
    let mut here: ByNumber<u32> = Default::default();
    code.iter().for_each(|ins| ins.each_use(|v| *here.entry(v).or_default() += 1));
    through.retain(|v| !(numbers.contains_key(v) && here.get(v) == Some(&all[*v])));
    let registers = float_allocatable(f).count_ones() as usize;
    let most = registers.checked_sub(through.len()).filter(|n| *n >= 6)?;
    let after: NumberSet = live.iter().copied().collect();
    let before: Vec<Ins> = carried.into_iter().map(|(.., ins)| ins).collect();
    Some((within(f, out, most, &after, &inside, &before), before))
}
