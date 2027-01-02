//! What every caller of a function tells it the same: a parameter that's given one constant everywhere (`step`, of ranges
//! that all go up by 1) is that constant in the function, whose code for anything else goes, and is given by no one.

use crate::frontend::names::Name;
use super::by_value::{is_place, is_wide, written};
use super::ir::Local;
use super::lower::{COPY, FN_ADDRESS};
use super::{Expr, IRNode, Literal, Part, PrintArg, Token, Type};
use crate::fast::{HashMap, HashSet};

type Functions = HashMap<Name, (Vec<(Name, Type)>, Type)>;

/// The functions of Surf's libraries that the steps after this one call themselves, or know what they're given (a test
/// sees to it that these are all).
const KNOWN: &[&str] = &["__sf_bits32", "__sf_fetch", "__sf_list_grow", "__sf_list_ring_grow", "__sf_queue_out_slow", "__sf_queue_none_slow", "strtoll", "strtoull", "atoll", "llabs"];

/// Whether what function `name` takes may change: not the runtime's, whose calls are written down (`runtime.facts`).
fn may(name: &str) -> bool {
    use super::runtime;
    // (a function of C's isn't any of these, by its name's end)
    name.ends_with(super::clib::OWN) || name != "main" && !runtime::is_known(name) && !runtime::ASKED.contains(&name) && name != runtime::CPU_FUSED && !KNOWN.contains(&name)
}

/// `nodes`, a whole program lowered, with what its functions are all told built into them; `functions`, what each function
/// takes, is as it is then.
pub fn build_in(nodes: &mut [IRNode], functions: &mut Functions) {
    // (the variables that hold a 64-bit number told, and that number)
    let mut kept: HashMap<Name, i64> = HashMap::default();
    // (where each function is that may be told something)
    let at: HashMap<Name, u32> = (0u32..).zip(nodes.iter()).filter_map(|(i, n)| match n {
        IRNode::Function { name, params, body, .. } if !params.is_empty() && !body.is_empty() && !crate::ready::stands_in(body) && may(name) => Some((*name, i)),
        _ => None,
    }).collect();
    let mut calls: Vec<Vec<u32>> = Vec::new();
    let mut again: Option<Vec<bool>> = None;
    // (one told a constant may tell the next)
    for _ in 0..6 {
        let (told, touched) = told(nodes, functions, &kept, &at, &mut calls, again.as_deref());
        if told.is_empty() {
            break;
        }
        if crate::ready::making() {
            crate::ready::told(told.keys().copied());
        }
        // (the next time only those that changed, and those they call, may be told anything else than this time)
        let mut next = touched.clone();
        calls.iter().zip(&touched).filter(|(_, touched)| **touched).flat_map(|(calls, _)| calls).for_each(|i| next[*i as usize] = true);
        again = Some(next);
        for (name, constants) in &told {
            for name in [name.clone(), written(name).into()] {
                if let Some((params, _)) = functions.get_mut(&name) {
                    without(params, constants);
                }
            }
        }
        // (only what's told something, and what calls that, has anything to change in it)
        let mut touched: Vec<&mut IRNode> = nodes.iter_mut().zip(touched).filter(|(_, touched)| *touched).map(|(n, _)| n).collect();
        let wide = crate::fast::parts_mut(&mut touched, |part| {
            let mut wide: Vec<(Name, i64)> = Vec::new();
            for node in part {
                let IRNode::Function { name, params, body, .. } = node else { continue };
                if let Some(constants) = told.get(name.as_str()) {
                    let mut values: HashMap<Name, Expr> = HashMap::default();
                    let mut start = Vec::new();
                    for (i, constant) in constants {
                        let (param, ty) = &params[*i];
                        let var = variable(name, param);
                        let value = match constant {
                            Constant::Value(e) => e.clone(),
                            // (a 64-bit number is in memory here: a place of the function's own)
                            Constant::Wide(n, changes) => {
                                let own = format!("{var}.told");
                                let at = Expr::Cast { expr: Part::new(Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(own.as_str().into())) }), ty: ty.clone() };
                                start.push(IRNode::VarDecl(vec![Local { name: own.as_str().into(), ty: Type::Array(Box::new(Type::U8), 8), init: None, data: None }]));
                                let number = |n: i32| Expr::Literal(Literal::Int(n.into()));
                                start.push(IRNode::Eval(match i32::try_from(*n) {
                                    Ok(n) => Expr::Call { name: ("__sf_wide_from_int").into(), args: vec![at.clone(), number(n)] },
                                    Err(_) => Expr::Call { name: ("__sf_wide_set").into(), args: vec![at.clone(), number(*n as i32), number((*n >> 32) as i32)] },
                                }));
                                if !changes {
                                    wide.push((own.into(), *n));
                                }
                                at
                            }
                        };
                        values.insert(var.into(), value);
                    }
                    super::cells::exprs_mut(body, &mut |e| put(e, &values));
                    body.splice(0..0, start);
                    without(params, constants);
                }
                each_call_mut(body, &mut |name, args| {
                    if let Some(constants) = told.get(name) {
                        without(args, constants);
                    }
                });
            }
            wide
        });
        kept.extend(wide.into_iter().flatten());
    }
}

/// What a parameter always is.
#[derive(Clone, Debug)]
enum Constant {
    /// this, wherever it's read
    Value(Expr),
    /// a 64-bit number, and whether the function changes what it was given
    Wide(i64, bool),
}

impl Constant {
    fn is_same(&self, other: &Constant) -> bool {
        match (self, other) {
            (Constant::Value(a), Constant::Value(b)) => a.is_same(b),
            (Constant::Wide(a, _), Constant::Wide(b, _)) => a == b,
            _ => false,
        }
    }
}

/// What parameter `param` of `function` is called in it.
fn variable(function: &str, param: &str) -> String {
    format!("{function}_{param}_var")
}

/// `all` without those at the places in `constants`.
fn without<T>(all: &mut Vec<T>, constants: &[(usize, Constant)]) {
    let mut i = 0;
    all.retain(|_| {
        i += 1;
        !constants.iter().any(|(k, _)| *k == i - 1)
    });
}

/// `e` with each variable of `values` its value.
fn put(e: &mut Expr, values: &HashMap<Name, Expr>) {
    if let Expr::Variable(v) = e
        && let Some(value) = values.get(v.as_str())
    {
        *e = value.clone();
        return;
    }
    super::optimize::children_mut(e).into_iter().for_each(|c| put(c, values));
}

/// Constant `e` as a value of type `ty`, if it's one that can be written where the parameter is read.
fn constant(e: &Expr, ty: &Type) -> Option<Expr> {
    let whole = |t: &Type| matches!(t, Type::Int | Type::Char | Type::I8 | Type::U8 | Type::I16 | Type::U16 | Type::U32 | Type::I64 | Type::U64);
    if !whole(ty) {
        return None;
    }
    let cast = |e: &Expr| Expr::Cast { expr: super::Part::new(e.clone()), ty: ty.clone() };
    match e {
        Expr::Literal(Literal::Int(_)) => Some(if *ty == Type::Int { e.clone() } else { cast(e) }),
        Expr::Literal(Literal::Char(_)) => Some(if *ty == Type::Char { e.clone() } else { cast(e) }),
        Expr::Unary { op: Token::Minus, expr } if matches!(&**expr, Expr::Literal(Literal::Int(_))) => Some(if *ty == Type::Int { e.clone() } else { cast(e) }),
        Expr::Cast { expr, ty: to } if whole(to) && matches!(&**expr, Expr::Literal(Literal::Int(_) | Literal::Char(_))) => Some(if to == ty { e.clone() } else { cast(e) }),
        _ => None,
    }
}

/// `e` without what only says how it's seen.
fn plain(e: &Expr) -> &Expr {
    if let Expr::Cast { expr, .. } = e { plain(expr) } else { e }
}

/// The 64-bit number whose place is `e`, if that's known: made of a constant there, a copy of one, or one of `kept`.
fn wide_constant(e: &Expr, kept: &HashMap<Name, i64>) -> Option<i64> {
    let int = |e: &Expr| match e {
        Expr::Literal(Literal::Int(n)) => i32::try_from(*n).ok(),
        Expr::Unary { op: Token::Minus, expr } => match &**expr {
            Expr::Literal(Literal::Int(n)) => i32::try_from(-n).ok(),
            _ => None,
        },
        _ => None,
    };
    match plain(e) {
        Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
            Expr::Variable(v) => kept.get(v.as_str()).copied(),
            _ => None,
        },
        Expr::Call { name, args } => match (name.as_str(), &args[..]) {
            (COPY, [_, from, Expr::Literal(Literal::Int(8))]) => wide_constant(from, kept),
            ("__sf_wide_from_int", [_, n]) => int(n).map(i64::from),
            ("__sf_wide_from_u32", [_, n]) => int(n).map(|n| i64::from(n as u32)),
            ("__sf_wide_set", [_, low, high]) => int(low).zip(int(high)).map(|(low, high)| i64::from(high) << 32 | i64::from(low as u32)),
            _ => None,
        },
        _ => None,
    }
}

/// Which of the 64-bit numbers function `name` is given the places of it only reads.
fn reads_at(name: &str) -> &'static [usize] {
    match name.strip_prefix("__sf_wide_") {
        Some("add" | "sub" | "mul" | "and" | "or" | "xor" | "cmp" | "cmp_mixed" | "div" | "min" | "max") => &[0, 1],
        Some("truth" | "neg" | "not" | "shl" | "shr" | "float" | "text" | "plain" | "abs" | "pow") => &[0],
        _ if name == COPY => &[1],
        _ => &[],
    }
}

/// The 64-bit variables of `body`, a function's, given one number written in the code before anything reads them, and nothing after
/// that: and that number.
pub fn always(body: &[IRNode]) -> HashMap<Name, i64> {
    fn place(e: &Expr) -> Option<&Name> {
        match plain(e) {
            Expr::Unary { op: Token::Ampersand, expr } => if let Expr::Variable(v) = &**expr { Some(v) } else { None },
            _ => None,
        }
    }
    let none = HashMap::default();
    let given = |n: &IRNode| match n {
        IRNode::Eval(e @ Expr::Call { name, args }) if name.starts_with("__sf_wide_") => Some((place(args.first()?)?.clone(), wide_constant(e, &none)?)),
        IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) if name == COPY && matches!(args.get(2), Some(Expr::Literal(Literal::Int(8)))) => {
            Some((place(&args[0])?.clone(), wide_constant(&args[1], &none)?))
        }
        _ => None,
    };
    let mut found: HashMap<Name, i64> = HashMap::default();
    if !body.iter().any(|n| given(n).is_some()) {
        return found;
    }
    let mut before: HashSet<Name> = HashSet::default();
    for node in body {
        if let Some((name, number)) = given(node)
            && !before.contains(&name)
        {
            found.insert(name, number);
        }
        each_call(std::slice::from_ref(node), &mut |_, args| before.extend(args.iter().filter_map(place).cloned()));
    }
    // (written once: where it's given that)
    let mut written: HashMap<Name, usize> = HashMap::default();
    let mut write = |name: &str, args: &[Expr]| {
        for (_, arg) in args.iter().enumerate().filter(|(i, _)| !reads_at(name).contains(i)) {
            if let Some(count) = place(arg).filter(|v| found.contains_key(*v)) {
                *written.entry(count.clone()).or_default() += 1;
            }
        }
    };
    each_call(body, &mut |name, args| write(name, args));
    found.retain(|v, _| written.get(v) == Some(&1));
    found
}

/// The variables of `body`'s that may be written to through what they hold, an address of a 64-bit number: all but
/// those only given to what reads it.
fn written_through(body: &[IRNode]) -> HashSet<Name> {
    fn look(e: &Expr, all: &mut HashSet<Name>) {
        if let Expr::Variable(v) = plain(e) {
            all.insert(v.clone());
            return;
        }
        let Expr::Call { name, args } = e else {
            super::optimize::children(e).into_iter().for_each(|c| look(c, all));
            return;
        };
        let read = reads_at(name);
        for (i, arg) in args.iter().enumerate() {
            if !(read.contains(&i) && matches!(plain(arg), Expr::Variable(_))) {
                look(arg, all);
            }
        }
    }
    let mut all = HashSet::default();
    statements(body, &mut |n| match n {
        IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => look(value, &mut all),
        IRNode::Store { dst, value } => {
            look(dst, &mut all);
            look(value, &mut all);
        }
        IRNode::Call { name, args } => look(&Expr::Call { name: name.clone(), args: args.clone() }, &mut all),
        IRNode::Print { args, .. } => args.iter().for_each(|a| if let PrintArg::Expr(e) = a { look(e, &mut all) }),
        IRNode::If { cond, .. } | IRNode::Loop { cond: Some(cond), .. } => look(cond, &mut all),
        _ => {}
    });
    all
}

/// What each function is told the same by every call of it: which of its parameters, and what. (`kept`: variables that
/// always hold a 64-bit number.) And of each of `nodes`, whether it's one of those functions, or calls one. `at` has those that
/// may be told something, by their places; `calls`, which of them each of `nodes` calls or takes the address of, is found the
/// first time. Then only those of `again` are looked at, all there is to know of them.
fn told(nodes: &[IRNode], functions: &Functions, kept: &HashMap<Name, i64>, at: &HashMap<Name, u32>, calls: &mut Vec<Vec<u32>>, again: Option<&[bool]>) -> (HashMap<Name, Vec<(usize, Constant)>>, Vec<bool>) {
    // (what's known of each parameter: nothing said yet, one constant, or more than one thing)
    enum Said {
        Nothing,
        One(Constant),
        More,
    }
    impl Said {
        fn and(self, other: Said) -> Said {
            match (self, other) {
                (Said::Nothing, said) | (said, Said::Nothing) => said,
                (Said::One(before), Said::One(one)) if before.is_same(&one) => Said::One(before),
                _ => Said::More,
            }
        }
    }
    /// What's said to a function, and by which (none: its address is kept, and it's called from anywhere; or it's told more than one
    /// thing of each parameter, as most are, which nothing said of it after changes).
    type Heard = Option<(Vec<Said>, Vec<u32>)>;
    let wanted = |i: u32| again.is_none_or(|again| again[i as usize]);
    let params_of = |i: u32| if let IRNode::Function { params, .. } = &nodes[i as usize] { &params[..] } else { &[] };
    // (which are 64-bit numbers, handed over by their place)
    let wide = |name: &str, i: usize, (param, ty): &(Name, Type)| is_place(ty) && functions.get(written(name).as_str()).and_then(|(all, _)| all.get(i)).is_some_and(|(p, t)| p == param && is_wide(t));
    let listen = |place: u32, heard: &mut HashMap<u32, Heard>, called: &mut Vec<u32>| {
        let IRNode::Function { name: caller, body, .. } = &nodes[place as usize] else { return };
        each_call(body, &mut |name, args| {
            if name == FN_ADDRESS {
                if let Some(Expr::Literal(Literal::String(function))) = args.first()
                    && let Some(function) = at.get(function)
                {
                    called.push(*function);
                    if wanted(*function) {
                        heard.insert(*function, None);
                    }
                }
                return;
            }
            let Some(function) = at.get(name) else { return };
            called.push(*function);
            if !wanted(*function) {
                return;
            }
            let params = params_of(*function);
            let Some((said, by)) = heard.entry(*function).or_insert_with(|| Some((params.iter().map(|_| Said::Nothing).collect(), Vec::new()))) else { return };
            if by.last() != Some(&place) {
                by.push(place);
            }
            if args.len() != params.len() {
                heard.insert(*function, None);
                return;
            }
            for (i, ((arg, (param, ty)), said)) in args.iter().zip(params.iter()).zip(said.iter_mut()).enumerate() {
                // (what it was told itself, handed on to itself)
                if caller == name && matches!(arg, Expr::Variable(v) if *v == variable(name, param)) {
                    continue;
                }
                let one = if is_place(ty) {
                    wide_constant(arg, kept).filter(|_| wide(name, i, &params[i])).map(|n| Constant::Wide(n, true))
                } else {
                    constant(arg, ty).map(Constant::Value)
                };
                *said = std::mem::replace(said, Said::More).and(one.map_or(Said::More, Said::One));
            }
            if said.iter().all(|s| matches!(s, Said::More)) {
                heard.insert(*function, None);
            }
        });
    };
    let first = calls.is_empty();
    let places: Vec<u32> = (0..nodes.len() as u32).filter(|i| first || calls[*i as usize].iter().any(|i| wanted(*i))).collect();
    let parts = crate::fast::parts(&places, |part| {
        let mut heard: HashMap<u32, Heard> = HashMap::default();
        let called = part.iter().map(|place| {
            let mut called = Vec::new();
            listen(*place, &mut heard, &mut called);
            called.sort_unstable();
            called.dedup();
            called
        });
        let called: Vec<Vec<u32>> = called.collect();
        (heard, called)
    });
    // (by their places)
    let mut heard: Vec<Option<Heard>> = Vec::new();
    heard.resize_with(nodes.len(), || None);
    for (part, called) in parts {
        if first {
            calls.extend(called);
        }
        for (function, new) in part {
            let all = &mut heard[function as usize];
            *all = Some(match (all.take(), new) {
                (None, new) => new,
                (Some(Some((said, mut by))), Some((more, others))) => {
                    let said: Vec<Said> = said.into_iter().zip(more).map(|(a, b)| a.and(b)).collect();
                    by.extend(others);
                    (!said.iter().all(|s| matches!(s, Said::More))).then_some((said, by))
                }
                _ => None,
            });
        }
    }
    let mut all: HashMap<Name, Vec<(usize, Constant)>> = HashMap::default();
    let mut touched = vec![false; nodes.len()];
    for (i, heard) in heard.into_iter().enumerate() {
        let Some(Some((said, by))) = heard else { continue };
        let mut constants: Vec<(usize, Constant)> = said.into_iter().enumerate().filter_map(|(i, s)| if let Said::One(e) = s { Some((i, e)) } else { None }).collect();
        if constants.is_empty() {
            continue;
        }
        let IRNode::Function { name, params, body, .. } = &nodes[i] else { continue };
        // (one that sets a parameter needs it: looked at only here, as few are told anything)
        let changed = changed(body);
        constants.retain(|(i, _)| !changed.contains(variable(name, &params[*i].0).as_str()));
        if constants.is_empty() {
            continue;
        }
        // (whether it changes the 64-bit numbers it's told)
        if constants.iter().any(|(_, c)| matches!(c, Constant::Wide(..))) {
            let through = written_through(body);
            for (i, constant) in &mut constants {
                if let Constant::Wide(_, changes) = constant {
                    *changes = through.contains(variable(name, &params[*i].0).as_str());
                }
            }
        }
        by.into_iter().chain([i as u32]).for_each(|n| touched[n as usize] = true);
        all.insert(*name, constants);
    }
    (all, touched)
}

/// The variables `body` sets, takes the address of, or prints as they are.
fn changed(body: &[IRNode]) -> HashSet<Name> {
    let mut all = HashSet::default();
    statements(body, &mut |n| match n {
        IRNode::Assign { name, .. } => {
            all.insert(name.clone());
        }
        IRNode::VarDecl(locals) => all.extend(locals.iter().map(|l| l.name.clone())),
        IRNode::Print { args, .. } => all.extend(args.iter().filter_map(|a| if let PrintArg::Variable(v) = a { Some(v.clone()) } else { None })),
        _ => {}
    });
    super::operators::each_expr(body, &mut |e| {
        if let Expr::Unary { op: Token::Ampersand, expr } = e {
            super::operators::each_expr(&[IRNode::Eval((**expr).clone())], &mut |e| {
                if let Expr::Variable(v) = e {
                    all.insert(v.clone());
                }
            });
        }
    });
    all
}

/// `f` of each statement in `nodes`, those in others too.
fn statements<'a>(nodes: &'a [IRNode], f: &mut dyn FnMut(&'a IRNode)) {
    for n in nodes {
        f(n);
        match n {
            IRNode::Function { body, .. } => statements(body, f),
            IRNode::If { then_branch, else_branch, .. } => {
                statements(then_branch, f);
                else_branch.iter().for_each(|b| statements(b, f));
            }
            IRNode::Loop { body, step, .. } => {
                statements(body, f);
                statements(step, f);
            }
            _ => {}
        }
    }
}

/// `f` of each call in `body`: what it calls, and gives that.
fn each_call(body: &[IRNode], f: &mut dyn FnMut(&Name, &[Expr])) {
    statements(body, &mut |n| {
        if let IRNode::Call { name, args } = n {
            f(name, args);
        }
    });
    super::operators::each_expr(body, &mut |e| {
        if let Expr::Call { name, args } = e {
            f(name, args);
        }
    });
}

/// As `each_call`, to change what's given.
fn each_call_mut(body: &mut [IRNode], f: &mut dyn FnMut(&str, &mut Vec<Expr>)) {
    fn expr(e: &mut Expr, f: &mut dyn FnMut(&str, &mut Vec<Expr>)) {
        if let Expr::Call { name, args } = e {
            f(name, args);
        }
        super::optimize::children_mut(e).into_iter().for_each(|c| expr(c, f));
    }
    fn calls(nodes: &mut [IRNode], f: &mut dyn FnMut(&str, &mut Vec<Expr>)) {
        for n in nodes {
            match n {
                IRNode::Call { name, args } => f(name, args),
                IRNode::If { then_branch, else_branch, .. } => {
                    calls(then_branch, f);
                    else_branch.iter_mut().for_each(|b| calls(b, f));
                }
                IRNode::Loop { body, step, .. } => {
                    calls(body, f);
                    calls(step, f);
                }
                _ => {}
            }
        }
    }
    calls(body, f);
    super::cells::exprs_mut(body, &mut |e| expr(e, f));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every function of Surf's libraries that a step after this one names is one that keeps what it takes.
    #[test]
    fn what_later_steps_name_stays() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut texts: Vec<std::path::PathBuf> = ["list_loops", "optimize", "recursion", "by_value", "byte_loops"].iter().map(|f| src.join(format!("frontend/{f}.rs"))).collect();
        let mut folders = vec![src.join("backend")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() { folders.push(path) } else { texts.push(path) }
            }
        }
        let mut defined: HashSet<Name> = HashSet::default();
        let mut folders = vec![src.join("frontend")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "sf") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    defined.extend(text.lines().filter_map(|l| l.strip_prefix("fn ")).map(|l| l.split(['(', '<']).next().unwrap()).map(Name::from));
                }
            }
        }
        let mut missing: Vec<String> = Vec::new();
        for path in texts {
            let text = std::fs::read_to_string(&path).unwrap();
            for name in text.split('"').filter(|n| defined.contains(*n)) {
                if may(name) {
                    missing.push(format!("{name} ({})", path.display()));
                }
            }
        }
        assert!(defined.len() > 500 && missing.is_empty(), "they have to be in `KNOWN`: {missing:#?}");
    }
}
