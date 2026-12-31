//! Loops that count down (`for (j = room; j >= weight; j--)`), a vector at a time.
//!
//! What finds out whether a loop can be done in vector registers looks at loops that count up. One that counts down is one of
//! those, of rounds: in round `r` the counter is what it was at first less `r`. So it's looked at written that way, its arrays
//! gone through from their end (see `backwards`), and the vector rounds are that loop's. What they leave is done by the loop as the
//! program has it, from where they got to.
//!
//! ```text
//! for (j = room; j >= w; j--) best[j] = max(best[j], best[j - w] + v);
//!
//! top = j;                                                    (nothing of this where j < w)
//! for (r = 0; r < top - w + 1; r++) best[top - r] = max(best[top - r], best[top - w - r] + v);
//! j = top - r;
//! ```
use crate::frontend::names::Name;
use super::*;
use crate::frontend::cells::exprs_mut;
use crate::frontend::optimize::children_mut;

/// A loop that counts down, as one that counts up.
pub(super) struct Upward {
    counter: Name,
    /// what it starts from: a number, or a variable made for it
    top: Expr,
    low: Expr,
    /// whether it goes down to `low` itself
    inclusive: bool,
    pub up: Name,
    pub cond: Option<Expr>,
    pub body: Vec<IRNode>,
    pub step: Vec<IRNode>,
}

/// An int as an int the loop doesn't change, less the counter that goes up (or `climbs`: and that counter), and a number.
struct Form {
    from: Expr,
    climbs: bool,
    by: i64,
}

fn int(n: i64) -> Expr {
    Expr::Literal(Literal::Int(n))
}

fn made(left: Expr, op: Token, right: Expr) -> Expr {
    if let (Expr::Literal(Literal::Int(a)), Expr::Literal(Literal::Int(b))) = (&left, &right) {
        return int(i64::from(if op == Token::Plus { a.wrapping_add(*b) } else { a.wrapping_sub(*b) } as i32));
    }
    Expr::Binary { left: Part::new(left), op, right: Part::new(right) }
}

impl Lower<'_, '_> {
    /// The loop with this condition, body and step as one that counts up, if it counts down by 1 to something that stays the same.
    /// `starts` are the variables known to start from a number.
    pub(super) fn upward(&mut self, cond: &Option<Expr>, body: &[IRNode], step: &[IRNode], starts: &HashMap<Name, i64>) -> Option<Upward> {
        let Some(Expr::Binary { left, op: op @ (Token::Greater | Token::GreaterEqual), right: low }) = cond else { return None };
        let Expr::Variable(counter) = &**left else { return None };
        let [IRNode::Assign { name, value: Expr::Binary { left: from, op: way @ (Token::Plus | Token::Minus), right: by } }] = step else { return None };
        if name != counter || !matches!(&**from, Expr::Variable(v) if v == counter) || CodeGen::constant(by) != Some(if *way == Token::Minus { 1 } else { -1 }) {
            return None;
        }
        if !matches!(self.vars.get(counter), Some((Place::Reg(_), Ty::Int))) || self.fixed.contains_key(counter) || assigns(body, counter) || body.iter().any(|n| matches!(n, IRNode::Loop { .. })) {
            return None;
        }
        let mut changed = HashSet::default();
        assigned_names(body, &mut changed);
        frames_touched(body, &mut changed);
        changed.insert(counter.clone());
        if self.is_ptr(low) || !self.invariant(low, &changed) {
            return None;
        }
        let n = self.f.wide.len();
        let natural = if counter.contains(crate::frontend::list_loops::NATURAL) { crate::frontend::list_loops::NATURAL } else { "" };
        let name = |what: &str| format!("{counter}.{what}{natural}{n}");
        let (up, top) = (name("up"), name("top"));
        for v in [&up, &top] {
            let register = self.variable(false);
            self.vars.insert(v.as_str().into(), (Place::Reg(register), Ty::Int));
            self.cg.types.made_var(v, Ty::Int);
        }
        let inclusive = *op == Token::GreaterEqual;
        let top = starts.get(counter).map_or(Expr::Variable(top.into()), |n| int(*n));
        let mut body = body.to_vec();
        let whole = |e: &Expr| self.invariant(e, &changed) && !self.is_ptr(e) && self.cg.types.of(e).resolved() == Ty::Int;
        exprs_mut(&mut body, &mut |e| written(e, (counter, &up, &top), &whole));
        let rounds = made(made(top.clone(), Token::Minus, (**low).clone()), Token::Plus, int(i64::from(inclusive)));
        let rounds = if inclusive { rounds } else { made(top.clone(), Token::Minus, (**low).clone()) };
        let cond = Some(Expr::Binary { left: Part::new(Expr::Variable(up.as_str().into())), op: Token::Less, right: Part::new(rounds) });
        let step = vec![IRNode::Assign { name: up.as_str().into(), value: Expr::Binary { left: Part::new(Expr::Variable(up.as_str().into())), op: Token::Plus, right: Part::new(int(1)) } }];
        Some(Upward { counter: counter.clone(), top, low: (**low).clone(), inclusive, up: up.into(), cond, body, step })
    }

    /// Before the rounds of `loop_`: its counters set, and on to `skip` if there are none.
    pub(super) fn from_the_top(&mut self, down: &Upward, skip: B) {
        let counter = self.read(&down.counter);
        if let Expr::Variable(top) = &down.top {
            self.assign(top, counter);
        }
        self.assign(&down.up, Op::I(0));
        let least = CodeGen::constant(&down.low).map(|low| low + i64::from(!down.inclusive));
        if CodeGen::constant(&down.top).zip(least).is_some_and(|(top, least)| top >= least) {
            return;
        }
        let low = self.expr(&down.low);
        let (top, next) = (self.reg(counter, false), self.block());
        self.compare_branch(if down.inclusive { Cc::Ge } else { Cc::G }, false, Op::R(top), low, next, skip);
        self.start(next);
    }

    /// After them: the program's own counter where they got to.
    pub(super) fn to_where_they_got(&mut self, down: &Upward) {
        let got = self.expr(&made(down.top.clone(), Token::Minus, Expr::Variable(down.up.clone())));
        self.assign(&down.counter, got);
    }
}

/// `e`, of a loop that counts `counter` down from `top`, with that written as `top - up`; `whole` tells an int that stays the same.
fn written(e: &mut Expr, names: (&str, &str, &Expr), whole: &dyn Fn(&Expr) -> bool) {
    if let Some(Form { from, climbs, by }) = form(e, names, whole) {
        let up = Expr::Variable(names.1.into());
        *e = match (climbs, &from) {
            (true, Expr::Literal(Literal::Int(c))) => made(up, Token::Plus, int(i64::from((c + by) as i32))),
            (true, _) => shifted(made(up, Token::Plus, from), by),
            (false, _) => shifted(made(from, Token::Minus, up), by),
        };
        return;
    }
    children_mut(e).into_iter().for_each(|c| written(c, names, whole));
}

fn shifted(e: Expr, by: i64) -> Expr {
    match by {
        0 => e,
        by if by > 0 => made(e, Token::Plus, int(by)),
        by => made(e, Token::Minus, int(-by)),
    }
}

fn form(e: &Expr, names: (&str, &str, &Expr), whole: &dyn Fn(&Expr) -> bool) -> Option<Form> {
    match e {
        Expr::Variable(v) if v == names.0 => Some(Form { from: names.2.clone(), climbs: false, by: 0 }),
        Expr::At { expr, .. } => form(expr, names, whole),
        Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } => {
            let less = *op == Token::Minus;
            if let Some(Form { from, climbs, by }) = form(left, names, whole) {
                return match CodeGen::constant(right) {
                    Some(c) => Some(by + if less { -c } else { c }).filter(|by| fits(*by)).map(|by| Form { from, climbs, by }),
                    None => whole(right).then(|| Form { from: made(from, op.clone(), (**right).clone()), climbs, by }),
                };
            }
            let Form { from, climbs, by } = form(right, names, whole)?;
            if !whole(left) {
                return None;
            }
            Some(match less {
                true => Form { from: made((**left).clone(), Token::Minus, from), climbs: !climbs, by: -by },
                false => Form { from: made((**left).clone(), Token::Plus, from), climbs, by },
            })
        }
        _ => None,
    }
}
