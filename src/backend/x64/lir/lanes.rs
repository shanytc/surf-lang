//! What a loop done several elements at a time (`Kernel`) works out, and in which vector registers.
//!
//! Each value has a register from where it's worked out to its last use, and takes that of an operand
//! whose last use it is (`pxor xmm1, xmm2`, no copy first): so a loop may have far more values than there
//! are registers, as those that mix a number's bits in many steps do. What's the same in every round, and
//! the counter's lanes, keep theirs all through.
//!
//! ```text
//! for i in 0..624 {
//!     let y = s[i];                      // a variable of the loop's own: the value it was last given
//!     y = y ^ (y >> 11);
//!     if y & 1 { y = y ^ KEY; }          // both ways worked out, and one taken in each lane
//!     to[i] = y;
//! }
//! ```
use crate::frontend::names::Name;
use super::*;
use crate::frontend::Local;

/// How a value's bits are moved: left, right keeping the sign, right with zeros coming in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Way {
    Left,
    Right,
    Bare,
}

/// The vector registers of a kernel's values, and how many those are, `ends` being the values still needed when
/// all are worked out (written, folded). Registers go to values from 0 up.
pub(super) fn registers<S>(values: &[LanesOf<S>], rounds: &[bool], ends: &[usize]) -> (Vec<usize>, usize) {
    let n = values.len();
    let mut last: Vec<usize> = (0..n).collect();
    for (i, value) in values.iter().enumerate() {
        match value {
            LanesOf::Bin(_, a, b) | LanesOf::Plain(_, a, b) | LanesOf::Mask { a, b, .. } | LanesOf::Joined(_, a, b, _) => {
                last[*a] = i;
                last[*b] = i;
            }
            LanesOf::Ones { a, b, one, .. } | LanesOf::Chosen { mask: a, then: b, otherwise: one } => {
                last[*a] = i;
                last[*b] = i;
                last[*one] = i;
            }
            LanesOf::Shift { a, .. } | LanesOf::By(_, a, _) | LanesOf::Order(_, a, _) | LanesOf::Not(a) | LanesOf::Root(a) | LanesOf::Abs(a) | LanesOf::Running(_, a) => last[*a] = i,
            LanesOf::Load(_) | LanesOf::Splat(_) | LanesOf::Number(_) | LanesOf::Counter(..) | LanesOf::Held(_) | LanesOf::Ramp(_) | LanesOf::Lag => {}
        }
    }
    for end in ends {
        last[*end] = n;
    }
    let kept = |i: usize| matches!(values[i], LanesOf::Held(_));
    let stays = |i: usize| !rounds[i] || matches!(values[i], LanesOf::Counter(..)) || kept(i);
    let mut reg = vec![0; n];
    let mut taken: Vec<bool> = Vec::new();
    let lowest = |taken: &mut Vec<bool>| {
        let r = taken.iter().position(|t| !t).unwrap_or(taken.len());
        if r == taken.len() {
            taken.push(true);
        }
        taken[r] = true;
        r
    };
    for i in (0..n).filter(|i| stays(*i) && !kept(*i)) {
        reg[i] = lowest(&mut taken);
    }
    for i in (0..n).filter(|i| !stays(*i)) {
        // (an operand this is the last use of)
        let done = |a: usize| !stays(a) && last[a] == i;
        let given = match &values[i] {
            LanesOf::Bin(op, a, b) => match op {
                _ if done(*a) => Some(*a),
                VBin::Sub | VBin::Div | VBin::AndNot => None,
                _ => Some(*b).filter(|b| done(*b)),
            },
            LanesOf::Plain(word, a, b) => Some(*a).filter(|a| done(*a)).or(Some(*b).filter(|b| either_way(word) && done(*b))),
            // (greater: compared as it stands; less: with the sides swapped)
            LanesOf::Mask { cc: Cc::E | Cc::Ne | Cc::G | Cc::Le, a, .. } => Some(*a).filter(|a| done(*a)),
            LanesOf::Mask { b, .. } => Some(*b).filter(|b| done(*b)),
            LanesOf::Joined(_, a, b, _) => [*a, *b].into_iter().find(|v| done(*v)),
            LanesOf::Chosen { mask, then, otherwise } => [*otherwise, *then, *mask].into_iter().find(|v| done(*v)),
            LanesOf::Shift { a, .. } | LanesOf::By(_, a, _) | LanesOf::Order(_, a, _) | LanesOf::Not(a) | LanesOf::Root(a) | LanesOf::Abs(a) | LanesOf::Running(_, a) => Some(*a).filter(|a| done(*a)),
            _ => None,
        };
        reg[i] = match given {
            Some(a) => reg[a],
            None => lowest(&mut taken),
        };
        let mut over = |v: usize| {
            if done(v) && reg[v] != reg[i] {
                taken[reg[v]] = false;
            }
        };
        match &values[i] {
            LanesOf::Bin(_, a, b) | LanesOf::Plain(_, a, b) | LanesOf::Mask { a, b, .. } | LanesOf::Ones { a, b, .. } | LanesOf::Joined(_, a, b, _) => {
                over(*a);
                over(*b);
            }
            LanesOf::Chosen { mask, then, otherwise } => [mask, then, otherwise].into_iter().for_each(|v| over(*v)),
            LanesOf::Shift { a, .. } | LanesOf::By(_, a, _) | LanesOf::Order(_, a, _) | LanesOf::Not(a) | LanesOf::Root(a) | LanesOf::Abs(a) | LanesOf::Running(_, a) => over(*a),
            _ => {}
        }
        // (one nothing uses)
        if last[i] == i {
            taken[reg[i]] = false;
        }
    }
    // (what the round before left in a variable: in the fold's own)
    for (i, value) in values.iter().enumerate() {
        if let LanesOf::Held(fold) = value {
            reg[i] = taken.len() + fold;
        }
    }
    (reg, taken.len())
}

/// Of `e`, moved right by a number of bits, then `mask`ed, what's moved and by how much: where the mask takes away
/// what a sign would bring in (an unsigned number's `>>` comes as that).
fn moved_bare(e: &Expr, mask: i64) -> Option<(&Expr, u8)> {
    match e {
        Expr::At { expr, .. } | Expr::Cast { expr, ty: Type::Int | Type::U32 } => moved_bare(expr, mask),
        Expr::Binary { left, op: Token::Shr, right } => {
            let by = CodeGen::constant(right)?;
            ((1..32).contains(&by) && mask as u32 >> (32 - by) == 0).then(|| (&**left, by as u8))
        }
        _ => None,
    }
}

/// How many of `e`'s calls are where they're made whatever else holds: not in an arm of a choice.
fn always_called(e: &mut Expr, each: &mut impl FnMut(&mut Expr) -> Option<()>) -> Option<()> {
    match e {
        Expr::Binary { left, op, right } if !matches!(op, Token::AndAnd | Token::OrOr) => {
            always_called(left, each)?;
            always_called(right, each)
        }
        Expr::Cast { expr, .. } | Expr::At { expr, .. } | Expr::Unary { op: Token::Minus | Token::Tilde, expr } => always_called(expr, each),
        Expr::Call { .. } => {
            if let Expr::Call { args, .. } = e {
                for arg in args {
                    always_called(arg, each)?;
                }
            }
            each(e)
        }
        _ => Some(()),
    }
}

/// Whether loop body `nodes` is short, and calls a function in the value of an assignment.
fn asks_for_values(nodes: &[IRNode]) -> bool {
    let calls = |e: &Expr| {
        let mut any = false;
        crate::backend::common::walk_expr(e, &mut |e| any |= matches!(e, Expr::Call { .. }));
        any
    };
    nodes.len() <= 24 && nodes.iter().any(|n| matches!(n, IRNode::Assign { value, .. } | IRNode::Store { value, .. } if calls(value)))
}

impl Lower<'_, '_> {
    /// `nodes`, a loop's body, with each call of a function whose code goes in its place (see `inline`) and that gives
    /// an int worked out from ints, in a few variables of its own, written out before the statement that makes it:
    /// for `vector_plan`, to which those variables, and the parameters, are the loop's own. None if there's none.
    pub(super) fn values_written_out(&self, nodes: &[IRNode]) -> Option<Vec<IRNode>> {
        if !asks_for_values(nodes) {
            return None;
        }
        let int = |ty: &Type| matches!(ty, Type::Int | Type::U32);
        let mut out = Vec::new();
        let mut calls = 0;
        for node in nodes {
            let mut node = node.clone();
            if let IRNode::Assign { value, .. } | IRNode::Store { value, .. } = &mut node {
                always_called(value, &mut |e| {
                    let Expr::Call { name, args } = e else { return Some(()) };
                    let name = callee(self.cg, name).to_string();
                    let Some((IRNode::Function { params, return_type, body, .. }, _)) = self.goes_here(&name).or_else(|| self.cg.put_in_place(&name)) else { return Some(()) };
                    if !int(return_type) || args.len() != params.len() || !params.iter().all(|(_, ty)| int(ty)) || self.inlining.contains(&Name::from(&name)) {
                        return Some(());
                    }
                    let Some((IRNode::Return(Some(given)), steps)) = body.split_last() else { return Some(()) };
                    if !steps.iter().all(|n| marker(n) || matches!(n, IRNode::VarDecl(_) | IRNode::Assign { .. } | IRNode::If { .. })) {
                        return Some(());
                    }
                    self.cg.looked.borrow_mut().insert(name.as_str().into());
                    calls += 1;
                    let result = Name::from(format!("{name}.given{calls}{VAR_NAME_EXTENSION}"));
                    let local = |name: &Name| Local { name: *name, ty: Type::Infer, init: None, data: None };
                    let vars: Vec<Name> = params.iter().map(|(param, _)| format!("{name}_{param}{VAR_NAME_EXTENSION}")).map(Name::from).collect();
                    out.push(IRNode::VarDecl(vars.iter().chain([&result]).map(local).collect()));
                    out.extend(vars.into_iter().zip(std::mem::take(args)).map(|(name, value)| IRNode::Assign { name, value }));
                    out.extend(steps.iter().cloned());
                    out.push(IRNode::Assign { name: result, value: given.clone() });
                    *e = Expr::Variable(result);
                    Some(())
                })?;
            }
            out.push(node);
        }
        (calls > 0).then_some(out)
    }

    /// `x >> by & mask` of an unsigned number, in every lane: its value's place in the plan (see `Lower::lanes`).
    pub(super) fn bare_lanes<'e>(&self, left: &'e Expr, mask: &'e Expr, plan: &mut Plan<'e>, changed: &HashSet<Name>) -> Option<Option<usize>> {
        let m = CodeGen::constant(mask)?;
        let (x, by) = moved_bare(left, m)?;
        if plan.size == 1 || self.cg.types.of(x).resolved() != Ty::Int {
            return None;
        }
        let Some(a) = self.lanes(x, plan, changed) else { return Some(None) };
        let shifted = valued(plan, LanesOf::Shift { way: Way::Bare, a, by });
        if m as u32 == u32::MAX >> by {
            return Some(Some(shifted));
        }
        let Some(b) = self.lanes(mask, plan, changed) else { return Some(None) };
        Some(Some(valued(plan, LanesOf::Bin(VBin::And, shifted, b))))
    }

    /// `then` in the lanes where `mask` is set, `otherwise` in the others.
    pub(super) fn picked<'e>(&self, plan: &mut Plan<'e>, mask: usize, then: usize, otherwise: usize) -> usize {
        let zero = |plan: &Plan<'e>, v: usize| matches!(plan.values[v], LanesOf::Splat(e) if CodeGen::constant(e) == Some(0));
        if then == otherwise {
            return then;
        }
        // (the greater of the two compared, or the less)
        if let LanesOf::Mask { cc, a, b } = plan.values[mask] {
            let how = match cc {
                Cc::G | Cc::Ge => Some((VBin::Max, VBin::Min)),
                Cc::L | Cc::Le => Some((VBin::Min, VBin::Max)),
                _ => None,
            };
            if let Some((same, other)) = how {
                if (a, b) == (then, otherwise) {
                    return valued(plan, LanesOf::Bin(same, a, b));
                }
                if (a, b) == (otherwise, then) {
                    return valued(plan, LanesOf::Bin(other, a, b));
                }
            }
        }
        // (`x` or `0 - x`, whichever isn't below 0)
        if let LanesOf::Mask { cc, a, b } = plan.values[mask]
            && plan.size == 4
        {
            let less = |plan: &Plan<'e>, v: usize, x: usize| matches!(plan.values[v], LanesOf::Bin(VBin::Sub, n, y) if y == x && zero(plan, n));
            let (x, below) = match cc {
                Cc::L | Cc::Le if zero(plan, b) => (a, true),
                Cc::G | Cc::Ge if zero(plan, b) => (a, false),
                Cc::G | Cc::Ge if zero(plan, a) => (b, true),
                Cc::L | Cc::Le if zero(plan, a) => (b, false),
                _ => (mask, false),
            };
            let (negative, positive) = if below { (then, otherwise) } else { (otherwise, then) };
            if positive == x && less(plan, negative, x) {
                return valued(plan, LanesOf::Abs(x));
            }
        }
        if zero(plan, otherwise) {
            return valued(plan, LanesOf::Bin(VBin::And, mask, then));
        }
        let rest = valued(plan, LanesOf::Bin(VBin::AndNot, mask, otherwise));
        if zero(plan, then) {
            return rest;
        }
        let most = valued(plan, LanesOf::Bin(VBin::And, mask, then));
        valued(plan, LanesOf::Bin(VBin::Or, most, rest))
    }

    /// Whether what a branch works out, the values from `from` on, may be worked out in every lane: it reads nothing
    /// there but arrays read already, or whose length is known (the rounds stop where one would be past its end), or a list's
    /// values in a loop made for indexes that are all in range (see `frontend::list_loops`).
    pub(super) fn harmless(plan: &Plan, from: usize) -> bool {
        fn of_list(e: &Expr) -> bool {
            match e {
                Expr::At { expr, .. } | Expr::Cast { expr, .. } => of_list(expr),
                Expr::Variable(v) => v.contains("_.values"),
                _ => false,
            }
        }
        let natural = plan.counter.contains(crate::frontend::list_loops::NATURAL);
        plan.values[from..].iter().all(|v| match v {
            LanesOf::Load(array) => plan.refs[*array].len.is_some() || natural && of_list(plan.refs[*array].pointer),
            _ => true,
        })
    }

    /// The sums in `body`, a loop's: of variables given nothing else there, and of what's known as soon as they may be read.
    pub(super) fn sums_ahead<'e>(&self, body: &'e [IRNode], counter: &str, changed: &HashSet<Name>) -> Vec<Ahead<'e>> {
        fn given(nodes: &[IRNode], name: &str) -> usize {
            let times = |n: &IRNode| match n {
                IRNode::Assign { name: to, .. } => usize::from(to == name),
                IRNode::If { then_branch, else_branch, .. } => given(then_branch, name) + given(else_branch.as_deref().unwrap_or_default(), name),
                IRNode::Loop { body, step, .. } => given(body, name) + given(step, name),
                _ => 0,
            };
            nodes.iter().map(times).sum()
        }
        let (mut all, mut stores) = (Vec::new(), 0);
        for node in body {
            match node {
                IRNode::Store { .. } => stores += 1,
                IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus, right } } if name != counter && matches!(self.vars.get(name), Some((Place::Reg(_), Ty::Int))) => {
                    let is_it = |e: &Expr| matches!(e, Expr::Variable(v) if v == name);
                    let of = match (is_it(left), is_it(right)) {
                        (true, false) => &**right,
                        (false, true) => &**left,
                        _ => continue,
                    };
                    let mut once = given(body, name) == 1;
                    crate::backend::common::walk_expr(of, &mut |e| {
                        if let Expr::Variable(v) = e {
                            once &= v == counter || !changed.contains(v) || v != name && given(body, v) == 1;
                        }
                    });
                    if once {
                        all.push(Ahead { name, of, stores, passed: false });
                    }
                }
                _ => {}
            }
        }
        all
    }

    /// Variable `v` in every lane of a round that adds to it, if it's one: what it is where the plan has got to, before or after that.
    pub(super) fn sum_so_far<'e>(&self, v: &str, plan: &mut Plan<'e>, changed: &HashSet<Name>) -> Option<Option<usize>> {
        let ahead = plan.ahead.iter().position(|a| a.name == v && !a.passed);
        let fold = match (plan.folds.iter().position(|(name, ..)| *name == v), ahead) {
            (Some(n), _) => n,
            (None, Some(n)) => {
                // (what's added is read after what's written before it, wherever that's worked out)
                let Ahead { name, of, stores, .. } = plan.ahead[n];
                let from = plan.late.len();
                let Some(value) = self.lanes(of, plan, changed) else { return Some(None) };
                plan.late[from..].iter_mut().for_each(|(_, after)| *after = stores.max(*after));
                plan.folds.push((name, Fold::Sum, value));
                plan.folds.len() - 1
            }
            _ => return None,
        };
        let Some(sum) = self.running(plan, fold) else { return Some(None) };
        Some(Some(match plan.values[sum] {
            _ if ahead.is_none() => sum,
            LanesOf::Running(_, added) => valued(plan, LanesOf::Bin(VBin::Sub, sum, added)),
            _ => chains::before_each(plan, fold, sum),
        }))
    }

    /// The `n`th variable `plan` adds to, after each lane's part is added.
    pub(super) fn running(&self, plan: &mut Plan, n: usize) -> Option<usize> {
        let (name, how, value) = plan.folds[n];
        let whole = plan.after.get(n).is_none_or(|a| a.second.is_none() && a.more.is_none());
        let fits = plan.size == 4 || plan.size == 8 && self.cg.cpu == Cpu::Avx2;
        // (not where the numbers with each digit start: a few hundred additions, next to all those moved)
        let few = self.f.digits;
        // (where the rounds may be left halfway, it's what it was till a round is done)
        if !plan.stops.is_empty() {
            let op = match how {
                Fold::Sum => VBin::Add,
                Fold::Max => VBin::Max,
                Fold::Min => VBin::Min,
                Fold::Next => return chains::left(plan, value),
                _ => return None,
            };
            let ints = plan.size == 4 && plan.lane == 0 && plan.held == 0 && !plan.real && !plan.float;
            return (whole && ints && self.cg.cpu == Cpu::Avx2 && !self.f.small && !few).then(|| chains::kept_back(plan, n, op, value));
        }
        match how {
            Fold::Running => Some(value),
            Fold::Sum if whole && fits && !few && !self.f.small && self.cg.cpu != Cpu::Avx512 && plan.lane == 0 && plan.held == 0 && !plan.real && !plan.float => {
                plan.values.push(LanesOf::Running(VBin::Add, value));
                let sum = plan.values.len() - 1;
                plan.folds[n] = (name, Fold::Running, sum);
                Some(sum)
            }
            // (the greatest so far: with what compares eight ints at once)
            Fold::Max | Fold::Min if whole && plan.size == 4 && self.cg.cpu == Cpu::Avx2 && !self.f.small && plan.lane == 0 && plan.held == 0 && !plan.real && !plan.float => {
                plan.values.push(LanesOf::Running(if how == Fold::Max { VBin::Max } else { VBin::Min }, value));
                let most = plan.values.len() - 1;
                plan.folds[n] = (name, Fold::Running, most);
                Some(most)
            }
            _ => None,
        }
    }

    /// The same of the right side of `&&` or `||`, the values from `from` on and the pointers checked from `nulls` on: the program
    /// works it out only where the left one says so, and there may be nothing to read elsewhere (`p[i] != 0 && a[i] == 3`).
    pub(super) fn may_ask(plan: &Plan, (from, nulls): (usize, usize)) -> bool {
        Self::harmless(plan, from) && plan.nulls.len() == nulls
    }

    /// `cond ? then : otherwise` in every lane.
    pub(super) fn choice_lanes<'e>(&self, (cond, then, otherwise): (&'e Expr, &'e Expr, &'e Expr), plan: &mut Plan<'e>, changed: &HashSet<Name>) -> Option<usize> {
        if [then, otherwise].iter().any(|e| self.cg.types.of(e).resolved() != Ty::Int) {
            return None;
        }
        let mask = self.mask(cond, plan, changed)?;
        let (from, nulls) = (plan.values.len(), plan.nulls.len());
        let a = self.lanes(then, plan, changed)?;
        let b = self.lanes(otherwise, plan, changed)?;
        (Self::harmless(plan, from) && plan.nulls.len() == nulls && plan.size != 1).then(|| self.picked(plan, mask, a, b))
    }

    /// `if cond { y = ..; }` of variables of the loop's own (`own`), each given a value before: the value each has then.
    pub(super) fn branch_lanes<'e>(&self, cond: &'e Expr, (then, otherwise): (&'e [IRNode], &'e [IRNode]), own: &HashSet<&'e str>, plan: &mut Plan<'e>, changed: &HashSet<Name>) -> Option<()> {
        let mask = self.mask(cond, plan, changed)?;
        let (from, nulls, before) = (plan.values.len(), plan.nulls.len(), plan.temps.clone());
        let mut ways = Vec::new();
        for branch in [then, otherwise] {
            plan.temps.clone_from(&before);
            for node in branch.iter().filter(|n| !marker(n)) {
                let IRNode::Assign { name, value } = node else { return None };
                let place = plan.temps.iter().position(|(t, _)| *t == name.as_str()).filter(|_| own.contains(name.as_str()))?;
                plan.temps[place].1 = self.lanes(value, plan, changed)?;
            }
            ways.push(plan.temps.clone());
        }
        if !Self::harmless(plan, from) || plan.nulls.len() != nulls || plan.size == 1 {
            return None;
        }
        for (n, (_, was)) in before.iter().enumerate() {
            let (a, b) = (ways[0][n].1, ways[1][n].1);
            plan.temps[n].1 = if a == *was && b == *was { *was } else { self.picked(plan, mask, a, b) };
        }
        Some(())
    }
}

/// `s += of` in a loop's body, after `stores` stores: `s` may be read before it (`starts[i] = s; s += counts[i];`).
pub(super) struct Ahead<'e> {
    name: &'e str,
    of: &'e Expr,
    stores: usize,
    passed: bool,
}

impl Plan<'_> {
    /// Whether one of arrays `a` and `b` is read in a round after the other is written: they can't be the same then.
    pub(super) fn unlike(&self, a: usize, b: usize) -> bool {
        self.late.iter().any(|&(read, before)| (read == a || read == b) && self.stores[..before].iter().any(|&(array, _)| array == a + b - read))
    }

    /// At `name += ..`: whether that's added already, for what read it before.
    pub(super) fn goes_by(&mut self, name: &str) -> bool {
        let Some(ahead) = self.ahead.iter_mut().find(|a| a.name == name && !a.passed) else { return false };
        ahead.passed = true;
        self.folds.iter().any(|(f, ..)| *f == name)
    }
}

/// Whether instruction `word` gives the same whichever of its two values comes first.
pub(super) fn either_way(word: &str) -> bool {
    ["padd", "pand", "por", "pxor", "pmul", "pmadd", "pmax", "pmin", "pcmpeq", "pavg", "psadbw"].iter().any(|w| word.starts_with(w)) && word != "pandn"
}

/// The place of `value` in the plan, one worked out already if that's the same.
pub(super) fn valued<'e>(plan: &mut Plan<'e>, value: LanesOf<&'e Expr>) -> usize {
    let same = |v: &LanesOf<&'e Expr>| match (v, &value) {
        (LanesOf::Bin(op, a, b), LanesOf::Bin(p, c, d)) => op == p && a == c && b == d,
        (LanesOf::Plain(op, a, b), LanesOf::Plain(p, c, d)) => op == p && a == c && b == d,
        (LanesOf::By(op, a, n), LanesOf::By(p, c, m)) | (LanesOf::Order(op, a, n), LanesOf::Order(p, c, m)) => op == p && a == c && n == m,
        (LanesOf::Number(a), LanesOf::Number(b)) => a == b,
        (LanesOf::Load(a), LanesOf::Load(b)) => a == b,
        (LanesOf::Shift { way, a, by }, LanesOf::Shift { way: w, a: c, by: k }) => way == w && a == c && by == k,
        (LanesOf::Not(a), LanesOf::Not(b)) | (LanesOf::Root(a), LanesOf::Root(b)) | (LanesOf::Abs(a), LanesOf::Abs(b)) => a == b,
        (LanesOf::Mask { cc, a, b }, LanesOf::Mask { cc: k, a: c, b: d }) => cc == k && a == c && b == d,
        (LanesOf::Joined(op, a, b, n), LanesOf::Joined(p, c, d, m)) => op == p && a == c && b == d && n == m,
        (LanesOf::Chosen { mask, then, otherwise }, LanesOf::Chosen { mask: m, then: t, otherwise: o }) => mask == m && then == t && otherwise == o,
        (LanesOf::Ramp(a), LanesOf::Ramp(b)) => a == b,
        (LanesOf::Held(a), LanesOf::Held(b)) => a == b,
        _ => false,
    };
    if let Some(found) = plan.values.iter().position(same) {
        return found;
    }
    plan.values.push(value);
    plan.values.len() - 1
}
