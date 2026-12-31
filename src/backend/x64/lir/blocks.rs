//! Loops that read what they wrote a few elements before: `ways[i] += ways[i - coin]`.
//!
//! Several elements at a time, each read would be partly in one of two places written a moment ago, and wait till both are in memory:
//! slower than one element at a time. So the loop is done in blocks as long as that distance. What a block reads is what the block
//! before wrote, as many at a time and from the same places on, which the processor hands over as it is.
//!
//! ```text
//! while i < n && n - i >= coin {
//!     stop = i + coin;
//!     while i + 4 <= stop { ways[i..i + 4] += ways[i - coin..i - coin + 4]; i += 4; }
//!     while i < stop { ways[i] += ways[i - coin]; i += 1; }
//! }
//! ```
//!
//! Where that's a number, and more than a vector's elements but less than two (`c[i] += c[i - 5]`), nothing's read back: the last two
//! vectors written stay in registers, and what's read is the end of one and the start of the other.
use super::*;

/// What a block's end has in its name.
const BLOCK: &str = ".block";

/// How far behind what a loop writes it reads.
pub(super) enum Behind {
    By(i64),
    Told(Expr),
}

impl Behind {
    /// Whether that's known to be no good for rounds of `reach` bytes, of elements of `size`.
    pub fn straddles(&self, size: i64, reach: i64) -> bool {
        matches!(self, Behind::By(n) if size >= 4 && *n > 0 && n * size < straddled(reach) && n * size % reach != 0)
    }
}

/// The fewest elements a block is worth having for, and as many as have no need of one.
fn worth(size: i64) -> (i64, i64) {
    (if size == 4 { 7 } else { 5 }, 192 / size)
}

/// Whether the loop with this condition is a block's.
pub(super) fn is_block(cond: &Option<Expr>) -> bool {
    matches!(cond, Some(Expr::Binary { right, .. }) if matches!(&**right, Expr::Variable(v) if v.contains(BLOCK)))
}

fn made(left: Expr, op: Token, right: Expr) -> Expr {
    Expr::Binary { left: Part::new(left), op, right: Part::new(right) }
}

fn int(n: i64) -> Expr {
    Expr::Literal(Literal::Int(n))
}

/// The last two vectors of 16 bytes a round has written, kept in registers: `Lanes::Lag` is what's `by` elements behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lag {
    /// the array where it's read
    pub from: usize,
    pub by: i64,
    /// the value that's kept: what's written, or what that's the low bits of, where only those are of use
    pub kept: usize,
}

impl Lag {
    /// How many of the older one's elements are read, of `size` bytes: its last.
    pub fn over(&self, size: i64) -> i64 {
        2 * 16 / size - self.by
    }
}

impl VectorCode {
    /// Register `to` = the last `over` lanes of `older`, then the first ones of `newer`.
    pub(super) fn window(&mut self, over: i64, size: i64, to: usize, older: usize, newer: usize) {
        self.line(format!("movaps xmm{to}, xmm{older}"));
        match (size, over) {
            (8, _) => self.line(format!("shufpd xmm{to}, xmm{newer}, 1")),
            (_, 3) => {
                self.line(format!("shufps xmm{to}, xmm{newer}, 15"));
                self.line(format!("shufps xmm{to}, xmm{newer}, 152"));
            }
            (_, 2) => self.line(format!("shufps xmm{to}, xmm{newer}, 78")),
            _ => {
                self.line(format!("movss xmm{to}, xmm{newer}"));
                self.line(format!("shufps xmm{to}, xmm{to}, 57"));
            }
        }
    }
}

/// `plan` with what it reads of what it wrote kept in registers, if that's from one place a number of elements behind: more than a
/// vector of 16 bytes has, and less than two.
pub(super) fn lagged<'e>(mut plan: Plan<'e>, behind: &Behind) -> Option<Plan<'e>> {
    let Behind::By(by) = *behind else { return None };
    let [(written, value)] = plan.stores[..] else { return None };
    let lanes = 16 / plan.apart();
    if plan.held != 0 || plan.lane != 0 || plan.late.iter().any(|(_, stores)| *stores > 0) || !plan.stops.is_empty() || !plan.after.is_empty() || by <= lanes || by >= 2 * lanes {
        return None;
    }
    let from = plan.refs.iter().enumerate().position(|(n, r)| n != written && r.root == plan.refs[written].root)?;
    let mut read = (0..plan.values.len()).filter(|v| matches!(plan.values[*v], LanesOf::Load(n) if n == from));
    let at = read.next().filter(|_| read.next().is_none())?;
    plan.values[at] = LanesOf::Lag;
    // (`(c[i] + c[i - 5]) & 255`: the sum itself is kept, whose low bits are the same, and the next round needn't wait for more)
    let mut of_it = vec![false; plan.values.len()];
    of_it[at] = true;
    let mut kept = value;
    for v in at + 1..plan.values.len() {
        let mut uses = false;
        plan.values[v].clone().of_mut(&mut |a| uses |= of_it[*a]);
        of_it[v] = uses;
    }
    if let LanesOf::Bin(VBin::And, a, b) = plan.values[value]
        && plan.size == 4
        && !plan.real
    {
        let low = |v: usize| {
            let c = match plan.values[v] {
                LanesOf::Number(c) => Some(c),
                LanesOf::Splat(e) => CodeGen::constant(e),
                _ => None,
            };
            c.is_some_and(|c| c > 0 && c & (c + 1) == 0)
        };
        let sum = if low(b) { Some(a) } else { Some(b).filter(|_| low(a)) };
        let by_low_bits = |v: usize| matches!(plan.values[v], LanesOf::Lag | LanesOf::Bin(VBin::Add | VBin::Sub | VBin::Mul | VBin::And | VBin::Or | VBin::Xor, ..) | LanesOf::Shift { way: lanes::Way::Left, .. });
        if let Some(sum) = sum
            && of_it[sum]
            && (0..plan.values.len()).all(|v| !of_it[v] || v == value || by_low_bits(v))
            && plan.folds.iter().all(|(_, _, v)| !of_it[*v] || *v == value)
        {
            kept = sum;
        }
    }
    plan.lag = Some(Lag { from, by, kept });
    let ends: Vec<usize> = plan.stores.iter().map(|(_, v)| *v).chain(plan.folds.iter().map(|f| f.2)).chain([kept]).collect();
    (lanes::registers(&plan.values, &lane_rounds(&plan.values), &ends).1 + plan.folds.len() + 2 <= KERNEL_REGISTERS).then_some(plan)
}

impl Lower<'_, '_> {
    /// How many elements behind the one place `plan` writes it reads the same array, if there's one such distance, and nothing else
    /// it reaches may be where it writes.
    pub(super) fn behind(&self, plan: &Plan) -> Option<Behind> {
        let [(written, _)] = plan.stores[..] else { return None };
        let size = plan.apart();
        if plan.float || size < 4 || !plan.stops.is_empty() || plan.refs[written].stride != 1 || plan.refs[written].len.is_some() {
            return None;
        }
        let to = &plan.refs[written];
        let mut found = None;
        for (n, from) in plan.refs.iter().enumerate().filter(|(n, _)| *n != written) {
            if from.root != to.root {
                if self.may_overlap(plan, written, n) {
                    return None;
                }
                continue;
            }
            if found.is_some() || from.stride != 1 || from.bytes != to.bytes || format!("{:?}", from.pointer) != format!("{:?}", to.pointer) {
                return None;
            }
            let by = to.by - from.by;
            let less = |e: &Expr| match e {
                Expr::Binary { left, op: Token::Minus, right } if CodeGen::constant(left) == Some(0) => (**right).clone(),
                e => made(int(0), Token::Minus, e.clone()),
            };
            let apart = match (to.plus, from.plus) {
                (a, b) if format!("{a:?}") == format!("{b:?}") => None,
                (None, Some(b)) => Some(less(b)),
                (Some(a), None) => Some(a.clone()),
                (Some(a), Some(b)) => Some(made(a.clone(), Token::Minus, b.clone())),
                (None, None) => None,
            };
            found = Some(match apart {
                None => Behind::By(by),
                Some(e) if by == 0 => Behind::Told(e),
                Some(e) => Behind::Told(made(e, if by > 0 { Token::Plus } else { Token::Minus }, int(by.abs()))),
            });
        }
        found
    }

    /// As many whole blocks of the loop as there are, where that's worth it: whether that's made. The rest is left to do.
    pub(super) fn in_blocks(&mut self, behind: &Behind, size: i64, (cond, body, step): (&Option<Expr>, &[IRNode], &[IRNode])) -> bool {
        let Some(Expr::Binary { left, op: op @ (Token::Less | Token::LessEqual), right: limit }) = cond else { return false };
        let [IRNode::Assign { name, value: Expr::Binary { op: Token::Plus, right: by, .. } }] = step else { return false };
        if !matches!(&**left, Expr::Variable(v) if v == name) || CodeGen::constant(by) != Some(1) {
            return false;
        }
        let (least, most) = worth(size);
        let lanes = vector_bytes(self.cg.cpu) / size;
        if let Behind::By(n) = behind
            && (!(least..most).contains(n) || n % lanes == 0)
        {
            return false;
        }
        let i = || Expr::Variable(name.clone());
        let mut variable = |what: &str| {
            let name = format!("{name}{what}{}", self.f.wide.len());
            let register = self.variable(false);
            self.vars.insert(name.as_str().into(), (Place::Reg(register), Ty::Int));
            self.cg.types.made_var(&name, Ty::Int);
            name
        };
        let stop = variable(BLOCK);
        let (long, set) = match behind {
            Behind::By(n) => (int(*n), None),
            Behind::Told(e) => {
                let long = variable(".long");
                (Expr::Variable(long.as_str().into()), Some(IRNode::Assign { name: long.into(), value: e.clone() }))
            }
        };
        let left = made((**limit).clone(), Token::Minus, i());
        let least_left = if *op == Token::Less { long.clone() } else { made(long.clone(), Token::Minus, int(1)) };
        let more = made(made(i(), op.clone(), (**limit).clone()), Token::AndAnd, made(left, Token::GreaterEqual, least_left));
        let block = IRNode::Loop { cond: Some(made(i(), Token::Less, Expr::Variable(stop.as_str().into()))), body: body.to_vec(), step: step.to_vec() };
        let blocks = IRNode::Loop { cond: Some(more), body: vec![IRNode::Assign { name: stop.into(), value: made(i(), Token::Plus, long.clone()) }, block], step: Vec::new() };
        match set {
            None => self.stmt(&blocks),
            Some(set) => {
                self.stmt(&set);
                let near = made(made(long.clone(), Token::GreaterEqual, int(least)), Token::AndAnd, made(long.clone(), Token::Less, int(most)));
                let worth = made(near, Token::AndAnd, made(made(long, Token::Ampersand, int(lanes - 1)), Token::BangEqual, int(0)));
                self.stmt(&IRNode::If { cond: worth, then_branch: vec![blocks], else_branch: None });
            }
        }
        true
    }
}
