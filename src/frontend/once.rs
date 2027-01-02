//! A function that only reads, called with the same in every round of a loop that changes nothing it could read, gives the same
//! in every round: it's called once, before the loop.
//!
//! ```text
//! for (int round = 0; round < 20; round++)
//!     total += worth(orders, n, round & 3) + pieces(orders, n);      // pieces: a sum over all the orders
//! ```
//!
//! Only one that has a loop of its own, so that it's worth it, and only where the first round is sure to call it: then it's called
//! where the loop has a first round (`if (0 < 20) once = pieces(orders, n);`), and what it reads is read by the program as it was
//! written too.

use super::ast::{Expr, Literal, Part, Type};
use super::ir::{IRNode, Local};
use super::lower::{COPY, INDEX, NONNULL, ZERO};
use super::names::Name;
use super::optimize::{children, children_mut, visit};
use super::token::Token;
use super::within::{LOOP, Within};
use crate::fast::{HashMap, HashSet};

pub fn once(program: &mut [IRNode], within: &Within) {
    let readers = readers(program);
    if !readers.values().any(|r| r.loops) {
        return;
    }
    within.each(program, LOOP, |part| {
        for node in part {
            let IRNode::Function { name, body, .. } = &mut **node else { continue };
            let (mut calls, mut loops) = (false, false);
            visit(body, &mut |n| loops |= matches!(n, IRNode::Loop { .. }), &mut |e| calls |= matches!(e, Expr::Call { name, .. } if readers.get(name).is_some_and(|r| r.loops)));
            if calls && loops {
                let named = Named::of(body, &readers);
                let mut made = 0;
                Around { function: *name, readers: &readers, named: &named, made: &mut made }.block(body);
            }
        }
    });
}

/// A function that only reads: what it gives, and whether it has a loop.
struct Reader {
    gives: Gives,
    loops: bool,
}

#[derive(Clone)]
enum Gives {
    Value(Type),
    /// this, written where its last argument says (a 64-bit number, as the program has it here)
    Place(Type, i64),
}

/// The variable a place is, or is in.
fn variable(e: &Expr) -> Option<Name> {
    match e {
        Expr::Variable(v) => Some(*v),
        Expr::At { expr, .. } | Expr::Cast { expr, .. } | Expr::Field { base: expr, .. } => variable(expr),
        _ => None,
    }
}

/// The variable `e` is the address of.
fn address_of(e: &Expr) -> Option<Name> {
    match e {
        Expr::Unary { op: Token::Ampersand, expr } => variable(expr),
        Expr::Cast { expr, .. } | Expr::At { expr, .. } => address_of(expr),
        _ => None,
    }
}

/// Whether `name` is a variable of `function`'s own.
fn own(name: &str, function: &str) -> bool {
    name.strip_prefix(function).is_some_and(|rest| rest.starts_with('_'))
}

/// What the compiler's own function `name` does with the places it's given, if it's one that does nothing else: which of its arguments
/// it writes to (none: it only reads), and which are numbers or texts (bits).
fn helper(name: &str) -> Option<(Option<usize>, u32)> {
    Some(match name {
        COPY => (Some(0), 0b100),
        ZERO => (Some(0), 0b10),
        INDEX => (None, 0b11),
        NONNULL => (None, 0),
        _ => match name.strip_prefix("__sf_wide_")? {
            "set" => (Some(0), 0b110),
            "from_int" | "from_u32" | "from_float" | "from_pointer" => (Some(0), 0b10),
            "add" | "sub" | "mul" | "and" | "or" | "xor" => (Some(2), 0),
            "neg" | "not" | "abs" => (Some(1), 0),
            "shl" | "shr" => (Some(2), 0b1010),
            "min" | "max" => (Some(2), 0b1000),
            "div" => (Some(2), 0b11000),
            "cmp" => (None, 0b100),
            "cmp_mixed" | "truth" => (None, 0),
            "float" => (None, 0b10),
            _ => return None,
        },
    })
}

/// Which of `name`'s arguments is a text for the message it may stop the program with.
fn message(name: &str) -> Option<usize> {
    match name {
        INDEX => Some(2),
        NONNULL => Some(1),
        "__sf_wide_div" => Some(5),
        _ => None,
    }
}

/// The function `node` is, if it only reads but for what it calls: what of (see `readers`).
fn reader(node: &IRNode) -> Option<(Name, (Reader, Vec<Name>))> {
    let IRNode::Function { name, params, return_type, body } = node else { return None };
    let (gives, place) = match return_type {
        Type::Int | Type::U32 | Type::I64 | Type::U64 | Type::I16 | Type::U16 | Type::I8 | Type::U8 | Type::Bool | Type::Float | Type::F32 => (Gives::Value(return_type.clone()), None),
        Type::Pointer(to) => match (&**to, params.last()) {
            (Type::Array(_, 8), Some((p, _))) if p == "__sf_ret" => (Gives::Place((**to).clone(), 8), Some(Name::from(format!("{name}___sf_ret_var")))),
            _ => return None,
        },
        _ => return None,
    };
    // (what stands for a function made ahead doesn't say whether it writes where it's told to: Surf's list of its own does; and
    // one that reads what other threads write gives something else each time)
    let unknown = crate::ready::stands_in(body) && !super::runtime::fact(name).is_some_and(|f| f.still);
    if name == "main" || helper(name).is_some() || unknown || crate::backend::common::hand_written(name) {
        return None;
    }
    let mut look = Look { function: name, place, calls: Vec::new(), written: HashSet::default() };
    if !look.block(body) {
        return None;
    }
    let mut loops = false;
    visit(body, &mut |n| loops |= matches!(n, IRNode::Loop { .. }), &mut |_| {});
    Some((*name, (Reader { gives, loops }, look.calls)))
}

/// The functions of the program that only read.
fn readers(program: &[IRNode]) -> HashMap<Name, Reader> {
    let found = crate::fast::parts(program, |part| part.iter().filter_map(reader).collect::<Vec<_>>());
    let mut found: HashMap<Name, (Reader, Vec<Name>)> = found.into_iter().flatten().collect();
    // (and so do those they call)
    loop {
        let out: Vec<Name> = found.iter().filter(|(_, (_, calls))| !calls.iter().all(|c| found.contains_key(c))).map(|(name, _)| *name).collect();
        if out.is_empty() {
            break;
        }
        for name in out {
            found.remove(&name);
        }
    }
    found.into_iter().map(|(name, (reader, _))| (name, reader)).collect()
}

/// Goes through what should change nothing but variables of `function`'s own, and show nothing.
struct Look<'a> {
    function: &'a str,
    /// the variable with the address what it gives is written to, if that's allowed
    place: Option<Name>,
    /// what it calls, which has to be the same
    calls: Vec<Name>,
    /// the variables it changes
    written: HashSet<Name>,
}

impl Look<'_> {
    fn block(&mut self, nodes: &[IRNode]) -> bool {
        nodes.iter().all(|n| self.node(n))
    }

    fn node(&mut self, node: &IRNode) -> bool {
        match node {
            IRNode::VarDecl(vars) => vars.iter().all(|v| {
                self.written.insert(v.name);
                own(&v.name, self.function) && v.data.is_none()
            }),
            IRNode::Assign { name, value } => {
                self.written.insert(*name);
                own(name, self.function) && self.value(value)
            }
            IRNode::Loop { cond, body, step } => cond.as_ref().is_none_or(|c| self.value(c)) && self.block(body) && self.block(step),
            IRNode::If { cond, then_branch, else_branch } => self.value(cond) && self.block(then_branch) && else_branch.as_ref().is_none_or(|e| self.block(e)),
            // (what it writes its result to, given back)
            IRNode::Return(Some(e)) if self.place.is_some() => self.place(e),
            IRNode::Return(Some(e)) => self.value(e),
            IRNode::Break(_) | IRNode::Continue(_) => true,
            IRNode::Call { name, args } => self.call(name, args),
            IRNode::Eval(e) => self.place(e),
            _ => false,
        }
    }

    /// A number worked out.
    fn value(&mut self, e: &Expr) -> bool {
        match e {
            Expr::Literal(l) => !matches!(l, Literal::String(_)),
            Expr::Variable(_) | Expr::Sizeof(_) => true,
            Expr::Unary { op: Token::Ampersand, .. } => false,
            Expr::Unary { op: Token::Star, expr } => self.place(expr),
            Expr::Cast { .. } | Expr::At { .. } | Expr::Ternary { .. } | Expr::Binary { .. } | Expr::Unary { .. } => children(e).all(|c| self.value(c)),
            // (not the address of where a helper, or a function, wrote what it gives)
            Expr::Call { name, args } => helper(name).is_none_or(|(to, _)| to.is_none()) && args.last().is_none_or(|a| helper(name).is_some() || address_of(a).is_none()) && self.call(name, args),
            _ => false,
        }
    }

    /// An address, only used to read from there, or to write to by the one that's given it.
    fn place(&mut self, e: &Expr) -> bool {
        match e {
            Expr::Unary { op: Token::Ampersand, expr } => variable(expr).is_some(),
            Expr::Cast { expr, .. } | Expr::At { expr, .. } => self.place(expr),
            Expr::Binary { left, op: Token::Plus | Token::Minus, right } => self.place(left) && self.value(right),
            Expr::Call { name, args } => self.call(name, args),
            e => self.value(e),
        }
    }

    fn call(&mut self, name: &Name, args: &[Expr]) -> bool {
        let Some((to, numbers)) = helper(name) else {
            self.calls.push(*name);
            // (any of them it may write to: it's the last, if one is)
            if let Some(v) = args.last().and_then(address_of) {
                self.written.insert(v);
                if !own(&v, self.function) {
                    return false;
                }
            }
            return args.iter().all(|a| self.place(a));
        };
        args.iter().enumerate().all(|(i, a)| {
            if Some(i) == to {
                match address_of(a) {
                    Some(v) => {
                        self.written.insert(v);
                        own(&v, self.function)
                    }
                    None => self.place.is_some() && matches!(a, Expr::Variable(v) if Some(*v) == self.place),
                }
            } else if message(name) == Some(i) {
                matches!(a, Expr::Literal(_))
            } else if numbers >> i & 1 == 1 {
                self.value(a)
            } else {
                self.place(a)
            }
        })
    }
}

/// How a function's variables are named in it.
struct Named {
    /// those whose address may be kept, or given away
    addressed: HashSet<Name>,
    /// how often each is named, other than where it's declared
    times: HashMap<Name, u32>,
}

impl Named {
    fn of(body: &[IRNode], readers: &HashMap<Name, Reader>) -> Named {
        // how many times the address of each is taken, less those where it's only read from or written to
        let mut taken: HashMap<Name, i64> = HashMap::default();
        let mut times: HashMap<Name, u32> = HashMap::default();
        let taken_ref = std::cell::RefCell::new(&mut taken);
        let given = |name: &Name, args: &[Expr]| {
            let helper = helper(name);
            if helper.is_none() && !readers.contains_key(name) {
                return;
            }
            for (i, a) in args.iter().enumerate() {
                if let Some(v) = address_of(a)
                    && helper.is_none_or(|(_, numbers)| numbers >> i & 1 == 0)
                {
                    *taken_ref.borrow_mut().entry(v).or_default() -= 1;
                }
            }
        };
        visit(body, &mut |n| if let IRNode::Call { name, args } = n { given(name, args) }, &mut |e| match e {
            Expr::Variable(v) => *times.entry(*v).or_default() += 1,
            Expr::Call { name, args } => given(name, args),
            Expr::Unary { op: Token::Ampersand, expr } => match variable(expr) {
                Some(v) => *taken_ref.borrow_mut().entry(v).or_default() += 1,
                // (`&*(&v + 4)`: whatever's in it)
                None => each(expr, &mut |e| if let Some(v) = address_of(e) { *taken_ref.borrow_mut().entry(v).or_default() += 1 << 32 }),
            },
            // (a field, or a place in an array)
            Expr::Unary { op: Token::Star, expr } => {
                let mut at = &**expr;
                while let Expr::Cast { expr, .. } | Expr::At { expr, .. } | Expr::Binary { left: expr, op: Token::Plus | Token::Minus, .. } = at {
                    at = expr;
                }
                if let Some(v) = address_of(at) {
                    *taken_ref.borrow_mut().entry(v).or_default() -= 1;
                }
            }
            _ => {}
        });
        Named { addressed: taken.into_iter().filter(|(_, n)| *n > 0).map(|(v, _)| v).collect(), times }
    }
}

struct Around<'a> {
    function: Name,
    readers: &'a HashMap<Name, Reader>,
    named: &'a Named,
    made: &'a mut u32,
}

impl Around<'_> {
    fn block(&mut self, nodes: &mut Vec<IRNode>) {
        let mut i = 0;
        while i < nodes.len() {
            if let IRNode::Loop { .. } = &nodes[i] {
                let before = self.before(&mut nodes[i]);
                let many = before.len();
                nodes.splice(i..i, before);
                i += many;
            }
            match &mut nodes[i] {
                IRNode::Loop { body, .. } => self.block(body),
                IRNode::If { then_branch, else_branch, .. } => {
                    self.block(then_branch);
                    if let Some(e) = else_branch {
                        self.block(e);
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    /// What's to be done before loop `node`, which then uses what that gives.
    fn before(&mut self, node: &mut IRNode) -> Vec<IRNode> {
        let mut look = Look { function: &self.function, place: None, calls: Vec::new(), written: HashSet::default() };
        if !look.node(node) || look.calls.is_empty() || !look.calls.iter().all(|c| self.readers.contains_key(c)) {
            return Vec::new();
        }
        let changed = look.written;
        // (one it could read through an address)
        if changed.iter().any(|v| self.named.addressed.contains(v)) {
            return Vec::new();
        }
        let IRNode::Loop { cond, body, .. } = node else { return Vec::new() };
        // the calls its first test makes, and those its first round is sure to
        let mut out = Vec::new();
        if let Some(cond) = cond {
            self.find(cond, &changed, &mut out);
            if self.calls_any(cond) {
                return out;
            }
        }
        let mut first = Vec::new();
        for node in body.iter_mut() {
            match node {
                IRNode::VarDecl(_) => {}
                IRNode::Assign { value, .. } | IRNode::Eval(value) => self.find(value, &changed, &mut first),
                IRNode::Call { args, .. } => args.iter_mut().for_each(|a| self.find(a, &changed, &mut first)),
                IRNode::If { cond, .. } => {
                    self.find(cond, &changed, &mut first);
                    break;
                }
                IRNode::Return(Some(e)) => {
                    self.find(e, &changed, &mut first);
                    break;
                }
                _ => break,
            }
        }
        if first.is_empty() {
            return out;
        }
        let (vars, calls): (Vec<IRNode>, Vec<IRNode>) = first.into_iter().partition(|n| matches!(n, IRNode::VarDecl(_)));
        out.extend(vars);
        match cond {
            Some(cond) => out.push(IRNode::If { cond: cond.clone(), then_branch: calls, else_branch: None }),
            None => out.extend(calls),
        }
        out
    }

    /// The calls in `e` that are made whenever it's worked out, with the same in every round, each a variable from here on: what
    /// declares it and gives it its value is added to `out`.
    fn find(&mut self, e: &mut Expr, changed: &HashSet<Name>, out: &mut Vec<IRNode>) {
        if let Expr::Call { name, args } = e
            && let Some(reader) = self.readers.get(name)
            && reader.loops
        {
            let given = match &reader.gives {
                Gives::Value(_) => &args[..],
                Gives::Place(..) => &args[..args.len() - 1],
            };
            let mut same = !given.iter().any(|a| self.calls_any(a));
            for arg in given {
                each(arg, &mut |e| same &= !matches!(e, Expr::Variable(v) if changed.contains(v)));
            }
            // (where it's written: named here alone, so what's there is used by what has the call in it)
            if matches!(reader.gives, Gives::Place(..)) {
                same &= args.last().and_then(address_of).is_some_and(|v| self.named.times.get(&v) == Some(&1));
            }
            if same {
                let var: Name = format!("{}_.once{}_var", self.function, self.made).into();
                *self.made += 1;
                let (ty, uses) = match &reader.gives {
                    Gives::Value(ty) => (ty, Expr::Variable(var)),
                    Gives::Place(ty, _) => (ty, Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(var)) }),
                };
                out.push(IRNode::VarDecl(vec![Local { name: var, ty: ty.clone(), init: None, data: None }]));
                let bytes = if let Gives::Place(_, bytes) = reader.gives { Some(bytes) } else { None };
                let call = std::mem::replace(e, uses.clone());
                out.push(match bytes {
                    None => IRNode::Assign { name: var, value: call },
                    Some(bytes) => IRNode::Call {
                        name: COPY.into(),
                        args: vec![uses, Expr::Cast { expr: Part::new(call), ty: Type::Pointer(Box::new(Type::Float)) }, Expr::Literal(Literal::Int(bytes))],
                    },
                });
                return;
            }
        }
        match e {
            // (the other side may not be worked out)
            Expr::Binary { left, op: Token::AndAnd | Token::OrOr, .. } => self.find(left, changed, out),
            Expr::Ternary { cond, .. } => self.find(cond, changed, out),
            e => children_mut(e).into_iter().for_each(|c| self.find(c, changed, out)),
        }
    }

    /// Whether `e` calls any function of the program's.
    fn calls_any(&self, e: &Expr) -> bool {
        let mut any = false;
        each(e, &mut |e| any |= matches!(e, Expr::Call { name, .. } if helper(name).is_none()));
        any
    }
}

fn each(e: &Expr, on: &mut dyn FnMut(&Expr)) {
    on(e);
    children(e).into_iter().for_each(|c| each(c, on));
}
