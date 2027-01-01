//! C's `qsort` where the values' size and the comparison are known: a function made for the two (`include/sort.c`), with the
//! comparison in it. If that compares whole numbers or floats alone, however it's written (`(p > q) - (p < q)`, `x - y`,
//! `if (a->n != b->n) return a->n < b->n ? -1 : 1; ...`), the values need no comparing at all: each has a number that's as great
//! as its place in the order (its key), and they're put in order by its digits.
//!
//! What it compares is found by going through it for every way its pairs of numbers may compare (each less, the same, or
//! greater), and looking which of them decides, and after which.

use super::value::{binary, cast, int, pointer, unary, var};
use crate::frontend::ast::{Expr, Literal, Type};
use crate::frontend::clib;
use crate::frontend::names::Name;
use crate::frontend::token::Token;
use crate::frontend::IRNode;

/// The sort, as C.
const SORT: &str = include_str!("include/sort.c");

/// The largest values that are sorted so, in bytes.
const MOST: i64 = 256;

/// The function that sorts values of `size` bytes by function `by` (one of the program's).
pub fn sorter(size: i64, by: &str) -> Name {
    format!("__surf_sort_{}{}", named(size, by), clib::OWN).into()
}

fn named(size: i64, by: &str) -> String {
    format!("{size}_{}", by.trim_end_matches(clib::OWN))
}

/// The size and the comparison (its name) of a call of `qsort` with `args`, if it's one this is for.
pub fn known(args: &[Expr]) -> Option<(i64, Name)> {
    fn plain(mut e: &Expr) -> &Expr {
        while let Expr::Cast { expr, .. } = e {
            e = expr;
        }
        e
    }
    let [_, _, size, by] = args else { return None };
    let Expr::Literal(Literal::Int(size @ 1..=MOST)) = plain(size) else { return None };
    let Expr::Call { name, args } = plain(by) else { return None };
    let [Expr::Literal(Literal::String(by))] = &args[..] else { return None };
    (name == crate::frontend::lower::FN_ADDRESS && by.ends_with(clib::OWN)).then_some((*size, *by))
}

/// The text of that function, in C, the names in it that are the program's, and functions of its own.
pub fn made(size: i64, by: &str, nodes: &[IRNode]) -> (String, Vec<String>, Vec<IRNode>) {
    let called = by.trim_end_matches(clib::OWN);
    let id = named(size, by);
    let mut text = match size {
        1 => "typedef unsigned char T@;\n".to_string(),
        2 => "typedef unsigned short T@;\n".to_string(),
        4 => "typedef unsigned T@;\n".to_string(),
        8 => "typedef unsigned long long T@;\n".to_string(),
        n if n % 8 == 0 => format!("typedef struct {{ unsigned long long w[{}]; }} T@;\n", n / 8),
        n if n % 4 == 0 => format!("typedef struct {{ unsigned w[{}]; }} T@;\n", n / 4),
        n => format!("typedef struct {{ unsigned char w[{n}]; }} T@;\n"),
    };
    text.push_str(&format!("int {called}(const void *, const void *);\n#define LESS(p, q) ({called}(p, q) < 0)\n"));
    let mut names = vec![called.to_string()];
    let mut functions = Vec::new();
    let rule = nodes.iter().find_map(|n| match n {
        IRNode::Function { name, params, return_type: Type::Int, body } if name == by && params.len() == 2 => order(name, params, body, size),
        _ => None,
    });
    if let Some(parts) = rule {
        text.push_str("#define KEYED\ntypedef unsigned long long Key;\n");
        let (mut key, mut told, mut scan, mut fits) = (String::new(), String::new(), String::new(), Vec::new());
        for (i, p) in parts.iter().enumerate() {
            let part = format!("__surf_part_{i}_{id}");
            let function: Name = format!("{part}{}", clib::OWN).into();
            let value: Name = format!("{function}_p_var").into();
            let own = swapped(&p.of, value);
            functions.push(IRNode::Function { name: function, params: vec![("p".into(), pointer(Type::U8))], return_type: Type::U64, body: vec![IRNode::Return(Some(own))] });
            let (bits, kind) = p.kind;
            let all = if bits == 64 { !0 } else { (1u64 << bits) - 1 };
            let sign = 1u64 << (bits - 1);
            let order = match kind {
                Kind::Whole => "",
                Kind::Signed => "k += SIGN;",
                // (-0 is 0; the greater a number below 0 is, the less its bits are)
                Kind::Float => "if (k == SIGN) k = 0; k ^= k & SIGN ? ~0ull : SIGN;",
            };
            let order = order.replace("SIGN", &format!("{sign}ull"));
            let turned = if p.down { "k = ~k;" } else { "" };
            text.push_str(&format!("Key {part}(const void *);\nstatic inline Key part{i}@(const void *p) {{ Key k = {part}(p); {order} {turned} return k & {all}ull; }}\n"));
            key = if i == 0 { format!("part{i}@(p)") } else { format!("({key}) << {bits} | part{i}@(p)") };
            let within = match kind {
                // (none that isn't a number: one is as good as any other, which no key says)
                Kind::Float => {
                    let most = if bits == 64 { 0x7ff0_0000_0000_0000u64 } else { 0x7f80_0000 };
                    Some(format!("l{i} >= {}ull && h{i} <= {}ull", !(most | sign) & all, most | sign))
                }
                // (a difference says which is less as long as none is of more than 31 bits)
                _ if p.by_difference => Some(format!("h{i} - l{i} < 2147483648ull")),
                _ => None,
            };
            if let Some(within) = within {
                told.push_str(&format!(" Key l{i} = ~0ull, h{i} = 0;"));
                scan.push_str(&format!(" Key k{i} = part{i}@(&a[i]); if (k{i} < l{i}) l{i} = k{i}; if (k{i} > h{i}) h{i} = k{i};"));
                fits.push(within);
            }
            names.push(part);
        }
        text.push_str(&format!("static inline Key key@(const void *p) {{ return {key}; }}\n"));
        let scan = if fits.is_empty() { String::new() } else { format!("for (unsigned long long i = 0; i < n; i++) {{{scan} }}") };
        let fits = if fits.is_empty() { "1".to_string() } else { fits.join(" && ") };
        text.push_str(&format!("static int fits@(const T@ *a, unsigned long long n) {{{told} {scan} return {fits}; }}\n"));
    }
    text.push_str(SORT);
    (text.replace('@', &id), names, functions)
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Whole,
    Signed,
    Float,
}

/// One of the numbers a comparison goes by: what it is (of the value `VALUE` is the address of), as a `u64`, how many of that's
/// bits it has, and whether the greatest goes first. `by_difference`: one is taken from the other, which may not fit.
struct Part {
    of: Expr,
    kind: (u32, Kind),
    down: bool,
    by_difference: bool,
}

/// The value's address, in `Part::of`.
const VALUE: &str = "value";

/// `e` with the variable `to` for `VALUE`.
fn swapped(e: &Expr, to: Name) -> Expr {
    match e {
        Expr::Variable(_) => var(to),
        Expr::Cast { expr, ty } => cast(swapped(expr, to), ty.clone()),
        Expr::Unary { op, expr } => unary(*op, swapped(expr, to)),
        Expr::Binary { left, op, right } => binary(swapped(left, to), *op, swapped(right, to)),
        e => e.clone(),
    }
}

/// What's known of a value in the comparison, for one way its pairs compare.
#[derive(Clone)]
enum Known {
    /// an address `off` bytes on from `base`, in the first value (0) or the second
    Place { which: usize, base: Expr, off: i64, to: Type },
    /// a number of one of the two values: what it is, and for one read as it is from memory, its bits
    Of { which: usize, e: Expr, ty: Type, bits: Option<Expr> },
    Number(i64),
    /// less than 0 (-1) or greater (1); of an unsigned type, in which nothing is less than 0
    Sign(i64, bool),
}

/// A pair of numbers that's compared.
struct Pair {
    /// (written out: the same in both values)
    text: String,
    of: Expr,
    kind: (u32, Kind),
    by_difference: bool,
}

struct Walk<'a> {
    function: &'a str,
    pairs: Vec<Pair>,
    /// how each of those compares this time
    ways: Vec<i64>,
    vars: Vec<(Name, Known)>,
    /// it reads what an address in the values points to
    beyond: bool,
    size: i64,
}

fn kind(ty: &Type) -> Option<(u32, Kind)> {
    Some(match ty {
        Type::U8 => (8, Kind::Whole),
        Type::I8 => (8, Kind::Signed),
        Type::U16 => (16, Kind::Whole),
        Type::I16 => (16, Kind::Signed),
        Type::U32 => (32, Kind::Whole),
        Type::Int => (32, Kind::Signed),
        Type::U64 => (64, Kind::Whole),
        Type::I64 => (64, Kind::Signed),
        Type::F32 => (32, Kind::Float),
        Type::Float => (64, Kind::Float),
        _ => return None,
    })
}

/// The most pairs, and so at most 81 ways.
const PAIRS: usize = 4;

/// The numbers comparison `name` of values of `size` bytes goes by, the first first; `None` if it does anything else, or they
/// have more than 64 bits in all.
fn order(name: &str, params: &[(Name, Type)], body: &[IRNode], size: i64) -> Option<Vec<Part>> {
    let mut first = Vec::new();
    for (which, (p, ty)) in params.iter().enumerate() {
        let Type::Pointer(to) = ty else { return None };
        first.push((format!("{name}_{p}_var").into(), Known::Place { which, base: var(VALUE.into()), off: 0, to: (**to).clone() }));
    }
    let mut walk = Walk { function: name, pairs: Vec::new(), ways: Vec::new(), vars: Vec::new(), beyond: false, size };
    // (pairs are found as they're come to: gone through again until there are no new ones)
    let gives = loop {
        let many = walk.pairs.len();
        let mut gives = Vec::new();
        for way in 0..3usize.pow(many as u32) {
            walk.ways = (0..many).map(|i| (way / 3usize.pow(i as u32) % 3) as i64 - 1).collect();
            walk.vars = first.clone();
            let given = match walk.run(body)?? {
                Known::Number(n) => n.signum(),
                Known::Sign(s, _) => s,
                _ => return None,
            };
            walk.ways.truncate(many);
            gives.push((walk.ways.clone(), given));
        }
        if walk.pairs.len() == many {
            break gives;
        }
    };
    // (what an address in a value points to is only read for a pair that's always compared)
    if walk.pairs.is_empty() || walk.beyond && walk.pairs.len() > 1 {
        return None;
    }
    // which pair decides, then which where that's the same in both, and so on
    let mut left = gives;
    let mut taken: Vec<(usize, bool)> = Vec::new();
    while left.iter().any(|(_, given)| *given != left[0].1) {
        let next = (0..walk.pairs.len()).filter(|i| taken.iter().all(|(t, _)| t != i)).find_map(|i| {
            let says = |down: bool| left.iter().all(|(ways, given)| ways[i] == 0 || *given == if down { -ways[i] } else { ways[i] });
            if says(false) { Some((i, false)) } else { says(true).then_some((i, true)) }
        })?;
        taken.push(next);
        left.retain(|(ways, _)| ways[next.0] == 0);
    }
    let bits: u32 = taken.iter().map(|(i, _)| walk.pairs[*i].kind.0).sum();
    if taken.is_empty() || bits > 64 {
        return None;
    }
    Some(taken.iter().map(|(i, down)| { let p = &walk.pairs[*i]; Part { of: p.of.clone(), kind: p.kind, down: *down, by_difference: p.by_difference } }).collect())
}

/// (`None` for what isn't known; of a function's statements, `Some(None)` where they go on past their end)
type Found = Option<Known>;

impl Walk<'_> {
    fn run(&mut self, body: &[IRNode]) -> Option<Found> {
        for node in body {
            match node {
                IRNode::VarDecl(vars) => {
                    if vars.iter().any(|v| v.init.is_some() || v.data.is_some()) {
                        return None;
                    }
                }
                IRNode::Assign { name, value } => {
                    if !name.strip_prefix(self.function).is_some_and(|rest| rest.starts_with('_')) {
                        return None;
                    }
                    let value = self.value(value)?;
                    self.vars.retain(|(n, _)| n != name);
                    self.vars.push((*name, value));
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    let cond = self.value(cond)?;
                    let taken = if truth(&cond)? { Some(then_branch) } else { else_branch.as_ref() };
                    if let Some(body) = taken
                        && let Some(given) = self.run(body)?
                    {
                        return Some(Some(given));
                    }
                }
                IRNode::Return(Some(e)) => return Some(Some(self.value(e)?)),
                _ => return None,
            }
        }
        Some(None)
    }

    fn value(&mut self, e: &Expr) -> Found {
        Some(match e {
            Expr::At { expr, .. } => self.value(expr)?,
            Expr::Literal(Literal::Int(n)) => Known::Number(*n),
            Expr::Variable(v) => self.vars.iter().find(|(n, _)| n == v)?.1.clone(),
            Expr::Cast { expr, ty } => match (self.value(expr)?, ty) {
                (Known::Place { which, base, off, .. }, Type::Pointer(to)) => Known::Place { which, base, off, to: (**to).clone() },
                // (a wider type, or the same: of a float none but its own)
                (Known::Of { which, e, ty: from, bits }, to) => {
                    let ((had, was), (has, is)) = (kind(&from)?, kind(to)?);
                    if from == *to {
                        return Some(Known::Of { which, e, ty: from, bits });
                    }
                    if was == Kind::Float || is == Kind::Float {
                        return None;
                    }
                    // (one of fewer bits keeps its order in more of them, but for one below 0 as a number without a sign: that's
                    // another number, and it's gone by as what it becomes)
                    let _ = (had, has);
                    Known::Of { which, e: cast(e, to.clone()), ty: to.clone(), bits: None }
                }
                (Known::Number(n), Type::Int) => Known::Number(n as i32 as i64),
                (Known::Number(n), Type::I64) => Known::Number(n),
                (Known::Sign(s, _), Type::Int) => Known::Sign(s, false),
                _ => return None,
            },
            Expr::Unary { op: Token::Star, expr } => {
                let Known::Place { which, base, off, to } = self.value(expr)? else { return None };
                let place = |to: Type| {
                    let at = if off == 0 { base.clone() } else { binary(base.clone(), Token::Plus, int(off)) };
                    unary(Token::Star, cast(at, pointer(to)))
                };
                if let Type::Pointer(of) = to {
                    self.beyond = true;
                    return Some(Known::Place { which, base: cast(place(pointer(Type::U8)), pointer(Type::U8)), off: 0, to: *of });
                }
                let (bits, is) = kind(&to)?;
                // (what's in the value itself: no more than is there)
                if matches!(base, Expr::Variable(_)) && (off < 0 || off + i64::from(bits / 8) > self.size) {
                    return None;
                }
                let plain = (is == Kind::Float).then(|| place(if bits == 64 { Type::U64 } else { Type::U32 }));
                Known::Of { which, e: place(to.clone()), ty: to, bits: plain }
            }
            Expr::Unary { op: Token::Bang, expr } => {
                let v = self.value(expr)?;
                Known::Number(i64::from(!truth(&v)?))
            }
            Expr::Unary { op: Token::Minus, expr } => match self.value(expr)? {
                Known::Number(n) => Known::Number(n.checked_neg()?),
                Known::Sign(s, false) => Known::Sign(-s, false),
                _ => return None,
            },
            Expr::Ternary { cond, then, otherwise } => {
                let cond = self.value(cond)?;
                self.value(if truth(&cond)? { then } else { otherwise })?
            }
            Expr::Binary { left, op: op @ (Token::AndAnd | Token::OrOr), right } => {
                let left = self.value(left)?;
                let left = truth(&left)?;
                if left == (*op == Token::OrOr) {
                    return Some(Known::Number(i64::from(left)));
                }
                let right = self.value(right)?;
                Known::Number(i64::from(truth(&right)?))
            }
            Expr::Binary { left, op, right } => {
                let (x, y) = (self.value(left)?, self.value(right)?);
                self.of_two(x, *op, y)?
            }
            _ => return None,
        })
    }

    fn of_two(&mut self, x: Known, op: Token, y: Known) -> Found {
        use Known::*;
        let compared = |order: i64| {
            Some(Number(i64::from(match op {
                Token::Less => order < 0,
                Token::LessEqual => order <= 0,
                Token::Greater => order > 0,
                Token::GreaterEqual => order >= 0,
                Token::EqualEqual => order == 0,
                Token::BangEqual => order != 0,
                _ => return None,
            })))
        };
        let equality = matches!(op, Token::EqualEqual | Token::BangEqual);
        match (x, y) {
            (Place { which, base, off, to: to @ (Type::U8 | Type::I8) }, Number(n)) if matches!(op, Token::Plus | Token::Minus) => {
                let off = if op == Token::Plus { off.checked_add(n)? } else { off.checked_sub(n)? };
                Some(Place { which, base, off, to })
            }
            (Of { which, e, ty, bits }, Of { which: other, e: same, ty: as_well, .. }) => {
                if which == other || ty != as_well {
                    return None;
                }
                let text = format!("{e:?}");
                if text != format!("{same:?}") {
                    return None;
                }
                let has = kind(&ty)?;
                let i = match self.pairs.iter().position(|p| p.text == text) {
                    Some(i) => i,
                    None if self.pairs.len() == PAIRS => return None,
                    None => {
                        let of = match has.1 {
                            Kind::Signed => cast(cast(e, Type::I64), Type::U64),
                            Kind::Whole => cast(e, Type::U64),
                            Kind::Float => cast(bits?, Type::U64),
                        };
                        self.pairs.push(Pair { text, of, kind: has, by_difference: false });
                        self.pairs.len() - 1
                    }
                };
                // (a new one is the same in both till it's gone through again)
                let way = self.ways.get(i).copied().unwrap_or(0);
                let way = if which == 0 { way } else { -way };
                if op != Token::Minus {
                    return compared(way);
                }
                if has.1 == Kind::Float {
                    return None;
                }
                self.pairs[i].by_difference |= has.0 >= 32;
                Some(if way == 0 { Number(0) } else { Sign(way, matches!(ty, Type::U32 | Type::U64)) })
            }
            (Number(n), Number(m)) => match op {
                Token::Minus => Some(Number(n.checked_sub(m)?)),
                Token::Plus => Some(Number(n.checked_add(m)?)),
                _ => compared(n.cmp(&m) as i64),
            },
            (Sign(s, unsigned), Number(0)) if equality || !unsigned => compared(s),
            (Number(0), Sign(s, unsigned)) if equality || !unsigned => compared(-s),
            _ => None,
        }
    }
}

/// Whether a condition holds.
fn truth(v: &Known) -> Option<bool> {
    match v {
        Known::Number(n) => Some(*n != 0),
        Known::Sign(..) => Some(true),
        _ => None,
    }
}
