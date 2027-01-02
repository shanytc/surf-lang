//! What's known of a value where a test asks whether it's null, or odd: a pointer that something was read or written
//! through, on every way there, isn't null (a null one would have stopped the program); a text asked before whether it's
//! short (its value odd: see `__sf_short` in `strings.sf`) is or isn't still. The library's functions, put in place of
//! their calls, each ask for themselves. As `never_null_again` does for the program's own checks.

use super::*;

/// How far from a pointer a field is that says the pointer isn't null, and how far past a pointer a place still isn't:
/// the first and the last addresses there are belong to no program.
const FIELD: i64 = 4096;

/// What may be known of a value: it's an address something is at,
const ADDRESS: usize = 0;
/// it isn't 0,
const SOME: usize = 1;
/// it's 0,
const ZERO: usize = 2;
/// it's odd,
const ODD: usize = 3;
/// it's even.
const EVEN: usize = 4;
const FACTS: usize = 5;

/// The registers whose tests are asked about and those they're made from, by number.
struct Asked {
    place: ByNumber<usize>,
    words: usize,
}

impl Asked {
    fn is(&self, known: &[u64], v: V, fact: usize) -> bool {
        self.place.get(&v).is_some_and(|k| known[fact * self.words + k / 64] >> (k % 64) & 1 != 0)
    }

    fn set(&self, known: &mut [u64], v: V, fact: usize) {
        if let Some(k) = self.place.get(&v) {
            known[fact * self.words + k / 64] |= 1 << (k % 64);
        }
    }

    fn forget(&self, known: &mut [u64], v: V) {
        if let Some(k) = self.place.get(&v) {
            (0..FACTS).for_each(|fact| known[fact * self.words + k / 64] &= !(1 << (k % 64)));
        }
    }

    /// Whether `v` is 0, if that's known.
    fn zero(&self, known: &[u64], v: V) -> Option<bool> {
        if self.is(known, v, ZERO) {
            return Some(true);
        }
        [ADDRESS, SOME, ODD].iter().any(|fact| self.is(known, v, *fact)).then_some(false)
    }

    /// Whether `v` is odd, if that's known.
    fn odd(&self, known: &[u64], v: V) -> Option<bool> {
        if self.is(known, v, ODD) {
            return Some(true);
        }
        (self.is(known, v, EVEN) || self.is(known, v, ZERO)).then_some(false)
    }

    /// What's known after instruction `ins` of what was before it.
    fn step(&self, f: &Func, reads: &[u32], known: &mut [u64], ins: &Ins) {
        let used = match ins {
            Ins::Null { src, .. } => {
                self.set(known, *src, ADDRESS);
                false
            }
            // (one whose value nothing reads may be gone later)
            Ins::Load { dst, .. } | Ins::FLoad { dst, .. } | Ins::BinMem { dst, .. } => reads[*dst] > 0,
            Ins::Store { .. } | Ins::FStore { .. } | Ins::MemBin { .. } | Ins::Move16 { .. } | Ins::PairStore { .. } => true,
            _ => false,
        };
        if used {
            ins.addrs().for_each(|addr| self.used(known, addr));
        }
        let Some(dst) = ins.defs().iter().copied().find(|d| self.place.contains_key(d)) else { return };
        let mut made = Few::new();
        match ins {
            Ins::Mov { src: Op::I(n), .. } => made.extend([if *n == 0 { ZERO } else { SOME }, if n & 1 == 1 { ODD } else { EVEN }]),
            Ins::Mov { src: Op::R(a), .. } if f.wide[dst] == f.wide[*a] => made.extend((0..FACTS).filter(|fact| self.is(known, *a, *fact))),
            Ins::Lea { addr: Addr { base: Base::Slot(_) | Base::Symbol(_), index: None, .. }, .. } => made.push(ADDRESS),
            _ => {
                if past(ins).is_some_and(|(_, a)| f.wide[dst] && self.is(known, a, ADDRESS)) {
                    made.push(ADDRESS);
                }
                // (the one value it makes)
                if let Some(odd) = low_bit(&|v| self.odd(known, v), ins) {
                    made.push(if odd { ODD } else { EVEN });
                }
            }
        }
        ins.defs().iter().for_each(|d| self.forget(known, *d));
        made.iter().for_each(|fact| self.set(known, dst, *fact));
    }

    /// Something is read or written at `addr`.
    fn used(&self, known: &mut [u64], addr: &Addr) {
        if let Addr { base: Base::Reg(v), index: None, disp } = addr
            && disp.abs() <= FIELD
        {
            self.set(known, *v, ADDRESS);
        }
    }

    /// What the test that block `p` ends with says besides, where it goes on to `b`.
    fn told(&self, f: &Func, known: &mut [u64], p: B, b: B) {
        let Term::Br { cmp, yes, no, .. } = &f.blocks[p].term else { return };
        if let Cmp::Left(addr, ..) | Cmp::Right(_, addr) = cmp {
            self.used(known, addr);
        }
        if yes == no {
            return;
        }
        if let Some((v, fact)) = says(f, p, *yes == b) {
            self.set(known, v, fact);
        }
    }

    /// Where the test that block `b` ends with goes, if what's known decides it.
    fn decided(&self, f: &Func, known: &[u64], b: B) -> Option<B> {
        let Term::Br { yes, no, .. } = &f.blocks[b].term else { return None };
        let (v, fact) = says(f, b, true)?;
        let holds = match fact {
            ZERO => self.zero(known, v)?,
            SOME => !self.zero(known, v)?,
            ODD => self.odd(known, v)?,
            _ => !self.odd(known, v)?,
        };
        Some(if holds { *yes } else { *no })
    }
}

/// What the test that block `b` ends with says of a register where it `held`, or where it didn't.
fn says(f: &Func, b: B, held: bool) -> Option<(V, usize)> {
    let Term::Br { cc, wide, cmp, .. } = &f.blocks[b].term else { return None };
    match (cmp, cc) {
        (Cmp::Regs(v, Op::I(0)), Cc::E | Cc::Ne) if f.wide[*v] == *wide && !f.float[*v] => Some((copied(f, b, *v, false), if (*cc == Cc::E) == held { ZERO } else { SOME })),
        (Cmp::Test(v, 1), Cc::E | Cc::Ne) => Some((copied(f, b, *v, true), if (*cc == Cc::Ne) == held { ODD } else { EVEN })),
        (Cmp::Bit(v, Op::I(0)), Cc::B | Cc::Ae) => Some((copied(f, b, *v, true), if (*cc == Cc::B) == held { ODD } else { EVEN })),
        _ => None,
    }
}

/// The register that `v` is a copy of where block `b` ends, made in it: of a value of 64 bits its lower half too, where only
/// the lowest `bit` matters. (`(s as int) & 1`: each time it's asked of a copy of its own.)
fn copied(f: &Func, b: B, mut v: V, bit: bool) -> V {
    let ins = &f.blocks[b].ins;
    let mut end = ins.len();
    while let Some(at) = ins[..end].iter().rposition(|i| i.writes(v)) {
        let Ins::Mov { src: Op::R(from), .. } = ins[at] else { break };
        if !(bit || f.wide[from] == f.wide[v]) || f.float[from] || ins[at..].iter().any(|i| i.writes(from)) {
            break;
        }
        (v, end) = (from, at);
    }
    v
}

/// Where an instruction makes a register from another as a place a little past what the other points to.
fn past(ins: &Ins) -> Option<(V, V)> {
    match ins {
        Ins::Mov { dst, src: Op::R(a) } | Ins::Bin { op: BinOp::Add, wide: true, dst, a, b: Op::I(0..=FIELD) } | Ins::Lea { dst, addr: Addr { base: Base::Reg(a), index: None, disp: 0..=FIELD } } => Some((*dst, *a)),
        _ => None,
    }
}

/// A test whether a value is null, or odd, goes one way where that's known, and so does one that compares a register with
/// itself; and a block with nothing in it but such a test is gone past on each way to it that decides it. Whether any did.
pub(super) fn known(f: &mut Func) -> bool {
    let mut changed = false;
    let mut asked = Asked { place: Default::default(), words: 0 };
    for b in f.order.clone() {
        let Term::Br { cc, wide, cmp, yes, no } = &f.blocks[b].term else { continue };
        if let Cmp::Regs(a, Op::R(other)) = cmp
            && a == other
            && !matches!(cc, Cc::P | Cc::Np)
            && !f.float[*a]
        {
            f.blocks[b].term = Term::Jmp(if cc.holds(*wide, 0, 0) { *yes } else { *no });
            changed = true;
        } else if let Some((v, _)) = says(f, b, true) {
            let next = asked.place.len();
            asked.place.entry(v).or_insert(next);
        }
    }
    if asked.place.is_empty() {
        return changed;
    }
    loop {
        let before = asked.place.len();
        for ins in f.order.iter().flat_map(|b| &f.blocks[*b].ins) {
            if let Some((dst, from)) = past(ins)
                && asked.place.contains_key(&dst)
            {
                let next = asked.place.len();
                asked.place.entry(from).or_insert(next);
            }
        }
        if before == asked.place.len() {
            break;
        }
    }
    asked.words = asked.place.len().div_ceil(64);
    let counted = counts(f);
    let (reads, _) = &*counted;
    let into = leads::ways_to(f);
    // (the instructions that say something of those asked about, or write one: each block's after the other's)
    let mut matter: Vec<u32> = Vec::new();
    let mut matter_at = vec![(0, 0); f.blocks.len()];
    let asked_about = |v: V| asked.place.contains_key(&v);
    for &b in &f.order {
        let first = matter.len();
        for (i, ins) in f.blocks[b].ins.iter().enumerate() {
            let named = |addr: &Addr| matches!(addr.base, Base::Reg(v) if asked_about(v));
            if ins.writes_any(asked_about) || matches!(ins, Ins::Null { src, .. } if asked_about(*src)) || ins.addrs().any(named) {
                matter.push(i as u32);
            }
        }
        matter_at[b] = (first, matter.len());
    }
    // (what's known where each one ends, one's after the other's; none of one not come to yet)
    let words = asked.words * FACTS;
    let mut after = vec![0u64; words * f.blocks.len()];
    let mut come_to = vec![false; f.blocks.len()];
    // (those to look at: what's known where one starts may have changed)
    let mut look = vec![true; f.blocks.len()];
    let (mut way, mut known) = (vec![0u64; words], vec![0u64; words]);
    loop {
        let mut more = false;
        for &b in &f.order {
            if !std::mem::take(&mut look[b]) {
                continue;
            }
            known.fill(if b == f.order[0] { 0 } else { u64::MAX });
            for &p in &into[b] {
                // (one not come to yet says nothing against anything)
                if !come_to[p] {
                    continue;
                }
                way.copy_from_slice(&after[p * words..][..words]);
                asked.told(f, &mut way, p, b);
                known.iter_mut().zip(&way).for_each(|(k, o)| *k &= o);
            }
            for i in &matter[matter_at[b].0..matter_at[b].1] {
                asked.step(f, &reads, &mut known, &f.blocks[b].ins[*i as usize]);
            }
            let at_end = &mut after[b * words..][..words];
            if !std::mem::replace(&mut come_to[b], true) || *at_end != known[..] {
                at_end.copy_from_slice(&known);
                f.blocks[b].term.each_target(|to| look[to] = true);
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    let mut goes: Vec<(B, Term)> = Vec::new();
    for &b in &f.order {
        if !come_to[b] {
            continue;
        }
        let known = &after[b * words..][..words];
        if let Some(to) = asked.decided(f, known, b) {
            goes.push((b, Term::Jmp(to)));
            continue;
        }
        let past = |to: B| {
            if !f.blocks[to].ins.is_empty() || f.heads.contains(&to) || to == b {
                return None;
            }
            let mut way = known.to_vec();
            asked.told(f, &mut way, b, to);
            asked.decided(f, &way, to).filter(|next| *next != to)
        };
        match f.blocks[b].term.clone() {
            Term::Jmp(to) => goes.extend(past(to).map(|next| (b, Term::Jmp(next)))),
            Term::Br { cc, wide, cmp, yes, no } => {
                let (y, n) = (past(yes), past(no));
                if y.is_some() || n.is_some() {
                    goes.push((b, Term::Br { cc, wide, cmp, yes: y.unwrap_or(yes), no: n.unwrap_or(no) }));
                }
            }
            _ => {}
        }
    }
    changed |= !goes.is_empty();
    for (b, term) in goes {
        f.blocks[b].term = term;
    }
    changed
}
