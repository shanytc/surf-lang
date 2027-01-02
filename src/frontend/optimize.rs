//! The optimizer of the IR (`-O2`): what can be worked out while compiling is, so the program
//! does less while it runs, and does exactly what it did.
//!
//! - numbers worked out: `24 * 12` is `288`, `'a' + 1` is `'b'`, `!0` is `1` (ints wrap at 32
//!   bits as they do while the program runs; a division by zero is left for the program to stop at),
//!   and what changes nothing left out: `x + 0`, `x * 1`, `x | 0` are `x`
//! - a variable that always holds the number it's declared with (it's never given another value,
//!   nor its address taken) is that number wherever it's read, and its declaration is left out
//! - `let x; x = 5;` is `let x = 5;`, so `x` can be such a variable
//! - an `if` or `?:` whose condition is a number: just the branch taken; a loop whose condition is
//!   0: left out (and one whose condition is another number: endless, with nothing to test)
//! - statements after a `return`, `break` or `continue`: left out (they never run)
//! - an index that's a number in range: not checked (`__sf_index`)
//! - a struct a function returns is written straight into the variable it's for, without a copy
//!   (and without zeroing the variable first)
//! - a call of a function that only returns a small expression is that expression
//! - variables declared but never used: left out
//! - functions `main` never reaches: left out
//!
//! Nothing gets a different type: a number worked out has its expression's type, and code
//! generation goes on using the types of the program as written (so leaving out `x = 2.5;` after a
//! `return` still leaves `x` a float).

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};

use super::lower::{COPY, INDEX, NONNULL, ZERO};
use super::types::{Ty, Types};
use super::within::{CHOSEN, FLOATS, Within};
use super::{Expr, IRNode, Literal, PrintArg, Token, Type};

/// Where the runtime's `__sf_blocks_off` is (see `strings.sf`).
pub(super) const BLOCKS_OFF: &str = "__sf_g___sf_blocks_off";

/// Program `nodes` for another system than Linux: without what Surf's libraries do for that one alone, which is all in
/// `if __sf_linux() != 0 && ..` (see `strings.sf`), nor the functions only called there.
pub fn without_linux(nodes: &mut Vec<IRNode>) {
    fn asks(e: &Expr) -> bool {
        match e {
            Expr::Binary { left, .. } => asks(left),
            Expr::Call { name, args } => name == "__sf_linux" && args.is_empty(),
            _ => false,
        }
    }
    fn settle(body: &mut Vec<IRNode>) {
        body.retain(|n| !matches!(n, IRNode::If { cond, .. } if asks(cond)));
        for n in body {
            match n {
                IRNode::If { then_branch, else_branch, .. } => {
                    settle(then_branch);
                    else_branch.iter_mut().for_each(settle);
                }
                IRNode::Loop { body, step, .. } => {
                    settle(body);
                    settle(step);
                }
                _ => {}
            }
        }
    }
    nodes.retain(|n| !matches!(n, IRNode::Function { name, .. } if super::runtime::OF_LINUX.contains(&name.as_str())));
    crate::fast::parts_mut(nodes, |part| {
        for node in part {
            if let IRNode::Function { body, .. } = node {
                settle(body);
            }
        }
    });
}

/// Program `nodes` with each call of `__sf_speed()` (see `strings.sf`) the number it is: 1 where the
/// code is made for speed, else 0 (for size, `-Os`), so the code the libraries choose for the
/// other is left out (with the functions only it calls).
/// (And each call of `__sf_collections()` 1 where the program makes Python's `collections`, else
/// 0: see `lower::makes_collections`.)
/// (And each call of `__sf_fma()` 1 where the code may multiply and add in one step, `fused`, else 0;
/// of `__sf_shared()` 1 in the shared runtime, whose functions are only ever called, `shared`, else 0.)
/// (And each size of a pointer, `pointer` bytes: what the libraries do for the other processors is left out too.)
/// (And whether small blocks are the system's heap's, `__sf_blocks_off`, 0 in a program that never starts a thread:
/// it has nothing else that sets it.)
/// (And each call of `__sf_linux()` 1 where the program is for Linux, else 0.)
/// (`within`: what's in its functions.)
pub fn speed(nodes: &mut [IRNode], within: &Within, fast: bool, fused: bool, shared: bool, linux: bool, pointer: i64) {
    struct So {
        fast: bool,
        fused: bool,
        shared: bool,
        linux: bool,
        collections: bool,
        threads: bool,
        pointer: i64,
    }
    fn expr(e: &mut Expr, so: &So) {
        if matches!(e, Expr::Sizeof(super::Type::Pointer(_))) {
            *e = Expr::Literal(Literal::Int(so.pointer));
            return;
        }
        if !so.threads && matches!(e, Expr::Variable(v) if v.starts_with(BLOCKS_OFF)) {
            *e = Expr::Literal(Literal::Int(0));
            return;
        }
        // (what's only told to the good code generator, for speed: see `strings.sf`)
        if (!so.fast || so.pointer != 8) && matches!(e, Expr::Call { name, .. } if name == "__sf_soon") {
            *e = Expr::Literal(Literal::Int(0));
            return;
        }
        if let Expr::Call { name, args } = e
            && args.is_empty()
            && matches!(name.as_str(), "__sf_speed" | "__sf_fma" | "__sf_shared" | "__sf_linux" | "__sf_collections" | "__sf_checks")
        {
            // (`__sf_checks()` is 0 already where the program has no checks: see `remove_checks`)
            let on = match name.as_str() {
                "__sf_speed" => so.fast,
                "__sf_fma" => so.fused,
                "__sf_shared" => so.shared,
                "__sf_linux" => so.linux,
                "__sf_collections" => so.collections,
                _ => true,
            };
            *e = Expr::Literal(Literal::Int(i64::from(on)));
            return;
        }
        // (a function called through a value says what it gives as `sizeof` that type: see `lower::CALL`)
        let typed = usize::from(matches!(e, Expr::Call { name, .. } if name == super::lower::CALL || name == super::lower::CALL_CODE));
        for c in children_mut(e).into_iter().skip(typed) {
            expr(c, so);
        }
    }
    // (what's made ahead is for programs that make them too)
    let collections = super::lower::makes_collections(nodes) || crate::ready::making();
    let threads = nodes.iter().any(|n| matches!(n, IRNode::Function { name, .. } if name == "__sf_blocks_shared"));
    let threads = crate::incremental::settle_flag("threads", threads);
    let so = So { fast, fused, shared, linux, collections, threads, pointer };
    within.each(nodes, CHOSEN, |part| {
        for node in part {
            if let IRNode::Function { body, .. } = &mut **node {
                super::cells::exprs_mut(body, &mut |e| expr(e, &so));
            }
        }
    });
}

/// Program `nodes` with each call of `__sf_floats()` (see `runtime.sf`) the number `kinds`: the
/// texts of floats the program makes (see `common::float_kinds`), so the runtime's code for the
/// others is left out (with the functions only it calls).
pub fn floats(nodes: &mut [IRNode], within: &Within, kinds: i64) {
    fn expr(e: &mut Expr, kinds: i64) {
        if let Expr::Call { name, args } = e
            && args.is_empty()
            && name == "__sf_floats"
        {
            *e = Expr::Literal(Literal::Int(kinds));
            return;
        }
        for c in children_mut(e) {
            expr(c, kinds);
        }
    }
    within.each(nodes, FLOATS, |part| {
        for node in part {
            if let IRNode::Function { body, .. } = &mut **node {
                super::cells::exprs_mut(body, &mut |e| expr(e, kinds));
            }
        }
    });
}

/// The functions of `program` that ask which texts of floats it makes, all the runtime's: they differ from program to program
/// (see `floats`).
pub fn told_of_floats(program: &[IRNode], within: &Within) -> crate::fast::HashSet<Name> {
    let asks = |body: &[IRNode]| {
        let found = std::cell::Cell::new(false);
        visit(body, &mut |_| {}, &mut |e| found.set(found.get() || matches!(e, Expr::Call { name, .. } if name == "__sf_floats")));
        found.get()
    };
    program.iter().filter_map(|n| if let IRNode::Function { name, body, .. } = n && within.has(name, FLOATS) && super::runtime::is_runtime(name) && asks(body) { Some(name.clone()) } else { None }).collect()
}

/// `nodes` (a lowered program) optimized; `types` are its types, which code generation goes on
/// using. (`within`: how much there is in each, about.)
pub fn optimize(mut program: Vec<IRNode>, within: &Within, types: &Types) -> Vec<IRNode> {
    let parts = within.parts(&program);
    // each round can make more: a variable replaced by its number makes `x + 1` a number, which
    // can make another variable's value one
    // functions that write a struct they return through their last parameter
    let results: HashSet<Name> = program
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, params, .. } if params.last().is_some_and(|(p, _)| p == "__sf_ret") => Some(name.clone()),
            _ => None,
        })
        .collect();
    // (a function no round changed is as it was after the next one too, unless what that's told of the others is something
    // new that it names)
    let mut facts: Vec<Facts> = program.iter().map(|_| Facts::default()).collect();
    let lambdas = program.iter().any(|n| matches!(n, IRNode::Function { name, .. } if name.starts_with("__sf_lambda")));
    let globals: HashSet<Name> = program.iter().filter_map(|n| if let IRNode::VarDecl(locals) = n { Some(locals.iter().map(|l| l.name)) } else { None }).flatten().collect();
    let mut todo = vec![true; program.len()];
    let (mut inline_was, mut constants_were) = (HashMap::default(), HashMap::default());
    for round in 0..6 {
        let inline = crate::incremental::settle_inline("ir inline", inlinable(&program, types));
        let none = HashMap::default();
        let merged = on_those(&mut program, types, (&todo, &parts), &mut facts, |types, node, facts| {
            let mut o = Optimizer { types, constants: &none, results: &results, inline: &inline, changed: false, places: HashSet::default() };
            if let IRNode::Function { body, .. } = node
                && !crate::ready::stands_in(body)
            {
                o.merge_inits(body);
            }
            *facts = Facts::of(node);
            o.changed
        });
        let constants = crate::incremental::settle_globals("constants", constants(&facts, types));
        if round > 0 {
            // (a variable of a function is its own, but for those a lambda has of the one around it)
            let known = differing(&constants, &constants_were, |a, b| Expr::Literal(a.clone()).is_same(&Expr::Literal(b.clone())));
            let inlined = differing(&inline, &inline_was, |(names, value), (others, other)| names == others && value.is_same(other));
            if known.iter().any(|name| lambdas || globals.contains(name)) {
                todo.fill(true);
            } else if !inlined.is_empty() {
                let others: Vec<usize> = (0..todo.len()).filter(|i| !todo[*i]).collect();
                let calling = crate::fast::parts(&others, |part| {
                    let calls = |i: &&usize| {
                        let mut found = false;
                        visit(std::slice::from_ref(&program[**i]), &mut |_| {}, &mut |e| found |= matches!(e, Expr::Call { name, .. } if inlined.contains(name)));
                        found
                    };
                    part.iter().filter(calls).copied().collect::<Vec<usize>>()
                });
                calling.into_iter().flatten().for_each(|i| todo[i] = true);
            }
        }
        let changed = on_those(&mut program, types, (&todo, &parts), &mut facts, |types, node, _| {
            let mut o = Optimizer { types, constants: &constants, results: &results, inline: &inline, changed: false, places: HashSet::default() };
            if let IRNode::Function { body, .. } = node
                && !crate::ready::stands_in(body)
            {
                o.places = result_places(body);
                *body = o.block(std::mem::take(body));
                let used = used_names(body);
                o.drop_unused(body, &used);
            }
            o.changed
        });
        todo = merged.iter().zip(&changed).map(|(merged, changed)| *merged || *changed).collect();
        crate::fast::done("optimized: a round");
        if !todo.contains(&true) {
            break;
        }
        (inline_was, constants_were) = (inline, constants);
    }
    drop_empty_calls(&mut program);
    drop_unused_functions(&mut program);
    program
}

/// What one of a program's functions (or what else it has) says of the variables it names.
#[derive(Default)]
struct Facts {
    /// those declared here, or given a value, or pointed to
    names: HashSet<Name>,
    /// those declared here once, with a number nothing here changes
    numbers: Vec<(Name, Literal)>,
}

impl Facts {
    fn of(node: &IRNode) -> Facts {
        let mut declared: HashMap<Name, (usize, Option<Literal>)> = HashMap::default();
        let mut written: HashSet<Name> = HashSet::default();
        let mut pointed: HashSet<Name> = HashSet::default();
        visit(
            std::slice::from_ref(node),
            &mut |node| match node {
                IRNode::VarDecl(locals) => {
                    for l in locals {
                        let entry = declared.entry(l.name).or_insert((0, None));
                        entry.0 += 1;
                        entry.1.clone_from(&l.init);
                    }
                }
                IRNode::Assign { name, .. } => {
                    written.insert(*name);
                }
                _ => {}
            },
            &mut |e| match e {
                // `&x`: it can be changed through the pointer
                Expr::Unary { op: Token::Ampersand, expr } => variables_in(expr, &mut pointed),
                // a method or field of it: (it's a struct, but to be sure)
                Expr::Method { receiver: inner, .. } | Expr::Field { base: inner, .. } => variables_in(inner, &mut pointed),
                _ => {}
            },
        );
        written.extend(pointed);
        let numbers = declared.iter().filter(|(name, _)| !written.contains(*name)).filter_map(|(name, (count, init))| if *count == 1 { Some((*name, init.clone()?)) } else { None }).collect();
        written.extend(declared.keys());
        Facts { names: written, numbers }
    }
}

/// The names `now` and `before` say something else of.
fn differing<V>(now: &HashMap<Name, V>, before: &HashMap<Name, V>, same: impl Fn(&V, &V) -> bool) -> HashSet<Name> {
    let as_before = |name: &Name, v: &V| before.get(name).is_some_and(|was| same(was, v));
    let new = now.iter().filter(|(name, v)| !as_before(name, v)).map(|(name, _)| *name);
    new.chain(before.keys().filter(|name| !now.contains_key(*name)).copied()).collect()
}

/// `work` on those of `program` that are `todo`, each with what's said of it, on several threads (see `on_threads`): which of
/// them it said yes of. (`parts`: about how much there is in each.)
fn on_those(program: &mut [IRNode], types: &Types, (todo, parts): (&[bool], &[usize]), facts: &mut [Facts], work: impl Fn(&Types, &mut IRNode, &mut Facts) -> bool + Sync) -> Vec<bool> {
    let mut yes = vec![false; program.len()];
    let those = program.iter_mut().zip(facts).zip(&mut yes).zip(todo.iter().zip(parts)).filter(|(_, (todo, _))| **todo).map(|(one, (_, parts))| (*parts, one));
    let count = todo.iter().filter(|todo| **todo).count();
    let threads = crate::fast::threads(count, crate::fast::few(500));
    if threads < 2 {
        those.for_each(|(_, ((node, facts), yes))| *yes = work(types, node, facts));
        return yes;
    }
    // (types for each that's at work: as many as there can be at once)
    let own: std::sync::Mutex<Vec<Types>> = std::sync::Mutex::new((0..threads).map(|_| types.another()).collect());
    crate::fast::heaviest_first_by(threads, those.collect(), |some| {
        let types = own.lock().unwrap().pop().expect("one for each thread");
        some.iter_mut().for_each(|((node, facts), yes)| **yes = work(&types, node, facts));
        own.lock().unwrap().push(types);
    });
    yes
}

/// `work` on the parts of `program` (see `fast::parts_mut`), each with types of its own that say what `types` do;
/// whether any of them said yes.
pub(super) fn on_threads(program: &mut [IRNode], types: &Types, work: impl Fn(&Types, &mut [IRNode]) -> bool + Sync) -> bool {
    let threads = crate::fast::threads(program.len(), crate::fast::few(500));
    if threads < 2 {
        return work(types, program);
    }
    let own: Vec<std::sync::Mutex<Option<Types>>> = (0..threads).map(|_| std::sync::Mutex::new(Some(types.another()))).collect();
    let each = program.len().div_ceil(threads * 4);
    let parts: Vec<std::sync::Mutex<&mut [IRNode]>> = program.chunks_mut(each).map(std::sync::Mutex::new).collect();
    let next = crate::fast::next();
    let made = crate::fast::abreast(threads, |i| {
        let types = own[i].lock().unwrap().take().expect("one each");
        let mut any = false;
        while let Some(part) = parts.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            any |= work(&types, &mut part.lock().unwrap());
        }
        any
    });
    made.contains(&true)
}

/// The variables of function body `body` given its own result place (`__sf_ret`) and nothing
/// else: the struct it returns, made in the caller's place (see `Lowering::returned_in_place`).
fn result_places(body: &[IRNode]) -> HashSet<Name> {
    let ret = format!("___sf_ret{}", crate::shared::VAR_NAME_EXTENSION);
    let mut given: HashMap<Name, usize> = HashMap::default();
    let mut from_ret: HashSet<Name> = HashSet::default();
    visit(body, &mut |n| {
        if let IRNode::Assign { name, value } = n {
            *given.entry(name.clone()).or_default() += 1;
            if matches!(value, Expr::Variable(v) if v.ends_with(&ret)) {
                from_ret.insert(name.clone());
            }
        }
    }, &mut |_| {});
    from_ret.into_iter().filter(|v| given.get(v) == Some(&1)).collect()
}

/// Calls, as statements and without arguments, of functions that do nothing (their body is
/// empty: the function that sets the globals, when they're all constants) left out.
fn drop_empty_calls(program: &mut [IRNode]) {
    let empty: HashMap<Name, ()> = program
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, params, body, .. } if params.is_empty() && body.is_empty() => Some((name.clone(), ())),
            _ => None,
        })
        .collect();
    let empty: HashSet<Name> = crate::incremental::settle_inline("empty", empty).into_keys().map(Name::from).collect();
    if !empty.is_empty() {
        drop_calls(program, &empty);
    }
}

/// Calls, as statements and without arguments, of the functions named `empty` left out.
fn drop_calls(program: &mut [IRNode], empty: &HashSet<Name>) {
    fn nodes(list: &mut Vec<IRNode>, empty: &HashSet<Name>) {
        list.retain(|n| !matches!(n, IRNode::Call { name, args } if args.is_empty() && empty.contains(name)));
        for node in list {
            match node {
                IRNode::Function { body, .. } => nodes(body, empty),
                IRNode::Loop { body, step, .. } => {
                    nodes(body, empty);
                    nodes(step, empty);
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    nodes(then_branch, empty);
                    if let Some(else_branch) = else_branch {
                        nodes(else_branch, empty);
                    }
                }
                _ => {}
            }
        }
    }
    crate::fast::parts_mut(program, |part| {
        for node in part {
            if let IRNode::Function { body, .. } = node {
                nodes(body, empty);
            }
        }
    });
}

/// `args` where `e` reads the variables `params`.
fn put_in(e: &mut Expr, params: &[Name], args: &[Expr]) {
    if let Expr::Variable(name) = e
        && let Some(i) = params.iter().position(|p| p == name)
    {
        *e = args[i].clone();
        return;
    }
    for inner in children_mut(e) {
        put_in(inner, params, args);
    }
}

/// The functions of `program` that are put in place of their calls: those that only return a
/// small expression that calls nothing (so its parts can be worked out in any order, wherever
/// the call was), of the type the function returns, and that don't take a parameter's address.
/// The code is no bigger for it (a call and its arguments take about as much), and the function
/// itself goes when all its calls have.
fn inlinable(program: &[IRNode], types: &Types) -> HashMap<Name, (Vec<Name>, Expr)> {
    fn size(e: &Expr) -> usize {
        1 + children(e).into_iter().map(size).sum::<usize>()
    }
    // (an index check isn't a call, nor a null check: they're made in place)
    fn calls(e: &Expr) -> bool {
        match e {
            Expr::Call { name, args } if name == INDEX && args.len() == 3 => calls(&args[0]),
            Expr::Call { name, args } if name == NONNULL && args.len() == 2 => calls(&args[0]),
            Expr::Call { .. } | Expr::Method { .. } | Expr::StructLit { .. } | Expr::ArrayLit { .. } | Expr::Chain { .. } => true,
            _ => children(e).into_iter().any(calls),
        }
    }
    fn address_taken(e: &Expr, names: &[Name]) -> bool {
        match e {
            Expr::Unary { op: Token::Ampersand, expr } => {
                let mut inside = HashSet::default();
                variables_in(expr, &mut inside);
                names.iter().any(|n| inside.contains(n))
            }
            _ => children(e).into_iter().any(|c| address_taken(c, names)),
        }
    }
    // (a comparison, or some put together: 0 or 1, which a function that gives a `bool` may return; only put in place
    // where it's tested, see `Optimizer::tested`)
    fn truth_of(e: &Expr) -> bool {
        match e {
            Expr::Binary { op: Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual | Token::AndAnd | Token::OrOr, .. } => true,
            Expr::Unary { op: Token::Bang, .. } => true,
            _ => false,
        }
    }
    let mut found: HashMap<Name, (Vec<Name>, Expr)> = program
        .iter()
        .filter_map(|n| match n {
            // (a method's name begins as the runtime's do, a lambda's too: one called by its name, see `known`)
            IRNode::Function { name, params, body, .. } if matches!(&body[..], [IRNode::Return(Some(_))]) && name != "main" && (!super::runtime::is_runtime(name) || name.starts_with("__sf_m") && name[6..].starts_with(|c: char| c.is_ascii_digit()) || name.starts_with("__sf_lambda") || name.starts_with("__sf_key")) => {
                let [IRNode::Return(Some(value))] = &body[..] else { return None };
                if params.last().is_some_and(|(p, _)| p == "__sf_ret") {
                    return None;
                }
                let names: Vec<Name> = params.iter().map(|(p, _)| format!("{name}_{p}{}", crate::shared::VAR_NAME_EXTENSION)).map(Name::from).collect();
                let fits = size(value) <= 16
                    && !calls(value)
                    && !address_taken(value, &names)
                    && (types.of(value).resolved() == types.returns(name).resolved() || matches!(types.returns(name).resolved(), Ty::Bool | Ty::U8) && truth_of(value));
                // (`b < a` of parameters `a` and `b`, the greatest first: `a > b`, which reads them in their order)
                let value = match value {
                    Expr::Binary { left, op: op @ (Token::Less | Token::Greater), right }
                        if matches!((&**left, &**right, &names[..]), (Expr::Variable(l), Expr::Variable(r), [a, b]) if l == b && r == a) =>
                    {
                        Expr::Binary { left: right.clone(), op: if *op == Token::Less { Token::Greater } else { Token::Less }, right: left.clone() }
                    }
                    value => value.clone(),
                };
                fits.then(|| (name.clone(), (names, value)))
            }
            _ => None,
        })
        .collect();
    // (one that only passes its parameters on to one of these, as a heap's order does to a struct's own `__lt__`: what
    // that one works out)
    let passed: Vec<(Name, (Vec<Name>, Expr))> = program
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, params, body, .. } if matches!(&body[..], [IRNode::Return(Some(_))]) && name != "main" && (!super::runtime::is_runtime(name) || super::structs::method_parts(name).is_some()) => {
                let [IRNode::Return(Some(Expr::Call { name: to, args }))] = &body[..] else { return None };
                let (given, value) = found.get(to)?;
                let names: Vec<Name> = params.iter().map(|(p, _)| format!("{name}_{p}{}", crate::shared::VAR_NAME_EXTENSION)).map(Name::from).collect();
                let on = args.len() == given.len()
                    && args.iter().zip(given).all(|(arg, param)| matches!(arg, Expr::Variable(v) if names.contains(v)) && types.of(arg).resolved() == types.var(param).resolved())
                    && types.returns(name).resolved() == types.returns(to).resolved();
                on.then(|| {
                    let mut value = value.clone();
                    put_in(&mut value, given, args);
                    (name.clone(), (names, value))
                })
            }
            _ => None,
        })
        .collect();
    found.extend(passed);
    found
}

/// The calls in a program that's just been lowered settled, in one walk through it (it's gone through often enough):
/// those of C's math functions call Surf's own (`exp` is `__sf_exp`, see `runtime::own_math`), unless the program has a
/// function of that name; or another library's, as `from` says. Without `checks`, its run-time checks are left out
/// (see `remove_checks`). Gives the functions called, as they were written, that are `unknown`, each once, in the order
/// they're first called.
pub fn settle_calls(program: &mut [IRNode], target: crate::backend::Target, from: super::runtime::MathFrom, checks: bool, unknown: &(dyn Fn(&str) -> bool + Sync)) -> Vec<Name> {
    let mine: HashSet<Name> = program.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(*name) } else { None }).collect();
    let own = |name: &str| {
        let function = if mine.contains(name) { None } else { super::runtime::math_function(name, target, from) }?;
        // (a program with a `surf_exp` of its own has Surf's `exp` in it)
        Some(if mine.contains(function.as_str()) { super::runtime::own_math(name).unwrap_or_default().into() } else { Name::from(function) })
    };
    struct Walk<'a> {
        own: &'a dyn Fn(&str) -> Option<Name>,
        unknown: &'a dyn Fn(&str) -> bool,
        /// what's called instead of each name asked for so far
        now: HashMap<Name, Option<Name>>,
        checks: bool,
        found: Vec<Name>,
    }
    impl Walk<'_> {
        /// What's called instead of `name`, if that's another (the first time, whether it's unknown).
        fn asked(&mut self, name: &Name) -> Option<Name> {
            *self.now.entry(*name).or_insert_with(|| {
                if (self.unknown)(name) {
                    self.found.push(*name);
                }
                (self.own)(name)
            })
        }

        fn expr(&mut self, e: &mut Expr) {
            let mut now = None;
            if let Expr::Call { name, args } = e {
                now = self.asked(name);
                if !self.checks && asks_for_checks(name, args) {
                    *e = Expr::Literal(Literal::Int(0));
                    return;
                }
            }
            for inner in children_mut(e) {
                self.expr(inner);
            }
            if !self.checks && without_check(e) {
                return;
            }
            if let (Expr::Call { name, .. }, Some(now)) = (e, now) {
                *name = now;
            }
        }

        fn nodes(&mut self, list: &mut Vec<IRNode>) {
            if !self.checks {
                checks_only(list);
            }
            list.iter_mut().for_each(|node| self.node(node));
        }

        fn node(&mut self, node: &mut IRNode) {
            match node {
                IRNode::Function { name, body, .. } => {
                    // (the indexes in Surf's own math are in range, and its pointers its own, for every argument, as
                    // its tests see: checked there, never here)
                    let checks = self.checks;
                    self.checks &= !super::runtime::math(name);
                    self.nodes(body);
                    self.checks = checks;
                }
                IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(None) => {}
                IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => self.expr(value),
                IRNode::Print { args, .. } => {
                    for arg in args {
                        if let PrintArg::Expr(e) = arg {
                            self.expr(e);
                        }
                    }
                }
                IRNode::Loop { cond, body, step } => {
                    if let Some(cond) = cond {
                        self.expr(cond);
                    }
                    self.nodes(body);
                    self.nodes(step);
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    self.expr(cond);
                    self.nodes(then_branch);
                    if let Some(else_branch) = else_branch {
                        self.nodes(else_branch);
                    }
                }
                IRNode::Call { name, args } => {
                    let now = self.asked(name);
                    args.iter_mut().for_each(|a| self.expr(a));
                    if let Some(now) = now {
                        *name = now;
                    }
                }
                IRNode::Store { dst, value } => {
                    self.expr(dst);
                    self.expr(value);
                }
            }
        }
    }
    let parts = crate::fast::parts_mut(program, |part| {
        let mut walk = Walk { own: &own, unknown, now: HashMap::default(), checks, found: Vec::new() };
        part.iter_mut().for_each(|node| walk.node(node));
        walk.found
    });
    let mut found: Vec<Name> = Vec::new();
    for name in parts.into_iter().flatten() {
        if !found.contains(&name) {
            found.push(name);
        }
    }
    found
}

/// Whether a call is the libraries' question if there are checks, `if __sf_checks() != 0 { ... }` (see `strings.sf`).
fn asks_for_checks(name: &str, args: &[Expr]) -> bool {
    name == "__sf_checks" && args.is_empty()
}

/// `e` without the check it's put in, if it's one. Whether it was.
fn without_check(e: &mut Expr) -> bool {
    let inner = match e {
        Expr::Call { name, args } if name == INDEX && args.len() == 3 => args.swap_remove(0),
        Expr::Call { name, args } if name == NONNULL && args.len() == 2 => args.swap_remove(0),
        Expr::At { expr, .. } => std::mem::replace(&mut **expr, Expr::Sizeof(super::Type::Int)),
        _ => return false,
    };
    *e = inner;
    true
}

/// The null checks that are statements of their own left out: nothing is left of them.
fn checks_only(list: &mut Vec<IRNode>) {
    list.retain(|n| !matches!(n, IRNode::Eval(Expr::Call { name, args }) if name == NONNULL && matches!(&args[..], [Expr::Variable(_), _])));
}

/// `program` without its run-time checks (`--no-checks`): an index is used as it is, in range or
/// not, a division isn't tested for a zero divisor, and a pointer is used null or not, as in C.
pub fn remove_checks(program: &mut [IRNode]) {
    fn unchecked(e: &mut Expr) {
        if matches!(e, Expr::Call { name, args } if asks_for_checks(name, args)) {
            *e = Expr::Literal(Literal::Int(0));
            return;
        }
        for inner in children_mut(e) {
            unchecked(inner);
        }
        without_check(e);
    }
    fn nodes(list: &mut [IRNode]) {
        for node in list {
            match node {
                IRNode::Function { body, .. } => {
                    checks_only(body);
                    nodes(body);
                }
                IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) => {}
                IRNode::Assign { value, .. } | IRNode::Eval(value) => unchecked(value),
                IRNode::Print { args, .. } => {
                    for arg in args {
                        if let PrintArg::Expr(e) = arg {
                            unchecked(e);
                        }
                    }
                }
                IRNode::Loop { cond, body, step } => {
                    if let Some(cond) = cond {
                        unchecked(cond);
                    }
                    checks_only(body);
                    checks_only(step);
                    nodes(body);
                    nodes(step);
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    unchecked(cond);
                    checks_only(then_branch);
                    nodes(then_branch);
                    if let Some(else_branch) = else_branch {
                        checks_only(else_branch);
                        nodes(else_branch);
                    }
                }
                IRNode::Call { args, .. } => args.iter_mut().for_each(unchecked),
                IRNode::Return(value) => {
                    if let Some(value) = value {
                        unchecked(value);
                    }
                }
                IRNode::Store { dst, value } => {
                    unchecked(dst);
                    unchecked(value);
                }
            }
        }
    }
    crate::fast::parts_mut(program, |part| nodes(part));
}

/// The functions of `program` that `main` can't reach (through calls, or their names used as
/// values) left out. A program without `main` (a file of functions for others to link with)
/// keeps them all, and so do the runtime's functions, which code generation picks from as it
/// needs them (but not the methods of Surf's libraries' structs, `BigInt`'s say: a call is
/// written for each use of one).
fn drop_unused_functions(program: &mut Vec<IRNode>) {
    // (all of those made ahead are)
    if crate::ready::making() {
        return;
    }
    let again = crate::incremental::roots();
    let from: Vec<&str> = std::iter::once("main").chain(again.iter().map(String::as_str)).chain(in_data(program)).collect();
    let calls = Calls::of(program, &|_, _| {}, &|_| false);
    let Some((reached, _)) = calls.found(&from) else { return };
    let reached = |i: usize| reached[i / 64] >> (i % 64) & 1 != 0;
    // (the small blocks kept for reuse are freed where `main` ends: not by a program that never
    // gets one, see `__sf_block`)
    if !crate::incremental::settle_flag("blocks", calls.at.get("__sf_block").is_some_and(|i| reached(*i))) {
        drop_calls(program, &HashSet::from_iter([Name::from("__sf_blocks_free")]));
    }
    let mut next = 0..;
    program.retain(|n| match n {
        IRNode::Function { name, .. } => {
            let i = next.next().expect("one for each");
            // (one of two with the same name: the other is the one that's known)
            reached(i) || calls.at.get(name).is_some_and(|known| *known != i && reached(*known)) || (super::runtime::is_runtime(name) && !library_method(name))
        }
        _ => true,
    });
}

/// Functions of a program that others which aren't in it call, with the names of those that do, each as often as it does.
pub type Others = HashMap<Name, Vec<&'static str>>;

/// The functions whose address a global starts with (C's tables of functions).
fn in_data(program: &[IRNode]) -> impl Iterator<Item = &str> {
    let globals = program.iter().filter_map(|n| if let IRNode::VarDecl(locals) = n { Some(locals) } else { None }).flatten();
    let places = globals.filter_map(|l| if let Some(super::Data::Addresses(at)) = &l.data { Some(at) } else { None }).flatten();
    places.map(|(name, _)| name.as_str()).filter(|name| name.ends_with(super::clib::OWN))
}

/// The functions of `program` (just lowered) that nothing can come to call left out, the runtime's too: a small
/// program uses few of them, and all that's done from here on is done for each. What the code generators call
/// themselves stays (`runtime::ASKED`), and so does all of Surf's math where any of it is called (its functions
/// for the CPU at hand are chosen among later: see `by_cpu`).
/// Gives the functions left that others left out call (see `Others`): where a
/// function's code goes is chosen by how many places call it in Surf's libraries, not by which of them the
/// program at hand comes to use (see `x64::lir::inlined`). None if one that's left has no body (see
/// `generics::UNWRITTEN`): the program is to be read again, with all of them.
pub fn drop_unreached(program: &mut Vec<IRNode>, target: crate::backend::Target) -> Option<Others> {
    let unwritten = |n: &IRNode| match n {
        IRNode::Function { name, body, .. } => {
            let without = called_without(body).is_some();
            if without {
                crate::fast::done(&format!("not foreseen: {name}"));
            }
            without
        }
        _ => false,
    };
    use super::runtime;
    // (those of the runtime that were never put in it: nothing was foreseen to call them)
    let math = program.iter().find_map(runtime::is_place);
    program.retain(|n| runtime::is_place(n).is_none());
    // (by its place among them: whether it's in the program, or not to be)
    let mut here: Vec<bool> = Vec::new();
    if math.is_some() {
        here = runtime::functions(true).map(|(_, fact)| fact.math && math == Some(false)).collect();
        let linux = if target.os == crate::backend::Os::Linux { &[] } else { runtime::OF_LINUX };
        let written = program.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(name.as_str()) } else { None }).filter(|name| runtime::is_runtime(name));
        written.chain(linux.iter().copied()).filter_map(runtime::place_of).for_each(|place| here[place] = true);
    }
    let not_here = |name: &str| math.is_some() && runtime::place_of(name).is_some_and(|place| !here[place]);
    // (a program built again has the code of the runtime's already: see `incremental`)
    let pointer = target.pointer_size();
    if !crate::incremental::roots().is_empty() {
        for node in program.iter_mut() {
            if let IRNode::Function { name, body, .. } = node
                && crate::incremental::is_saved(name)
            {
                body.clear();
            }
        }
    }
    let also = |name: &str, mention: &mut dyn FnMut(&str)| stands_for(name, target, mention);
    let again = crate::incremental::roots();
    // (a function of floats' texts still without its body: see `prints_floats`)
    let left_out: HashSet<&str> = program.iter().filter_map(|n| if let IRNode::Function { name, body, .. } = n && runtime::is_stub(body) { Some(name.as_str()) } else { None }).collect();
    let asked = runtime::ASKED.iter().copied().filter(|name| !(runtime::OF_FLOATS.contains(name) && (left_out.contains(name) || not_here(name))));
    let from: Vec<&str> = std::iter::once("main").chain(asked_for(asked)).chain(again.iter().map(String::as_str)).chain(strikes_out(program, pointer)).chain(in_data(program)).collect();
    let mut others = Others::default();
    let calls = Calls::of(program, &also, &not_here);
    let Some(mut found) = calls.reached(&from) else { return (!program.iter().any(unwritten)).then_some(others) };
    if found.iter().any(|name| runtime::math(name)) {
        let math = program.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(name.as_str()) } else { None }).filter(|name| runtime::math(name));
        let from: Vec<&str> = from.into_iter().chain(math).collect();
        found = calls.reached(&from).expect("there's a `main`");
    }
    if let Some(name) = found.iter().find(|name| not_here(name)) {
        crate::fast::done(&format!("not foreseen: {name}"));
        return None;
    }
    // (the methods that are left, by name: a body left out says what it calls by that alone)
    let mut methods: HashMap<&str, Vec<&Name>> = HashMap::default();
    for name in &found {
        if let Some((_, method)) = super::structs::method_parts(name) {
            methods.entry(method).or_default().push(name);
        }
    }
    if math.is_some() {
        let mut add = |called: Name, by: &mut dyn Iterator<Item = usize>| {
            let mut by = by.filter(|place| !here[*place]).map(runtime::name_at).peekable();
            if by.peek().is_some() {
                others.entry(called).or_default().extend(by);
            }
        };
        for name in &found {
            if let Some(fact) = runtime::fact(name) {
                add(*name, &mut fact.called_by(pointer));
            }
        }
        for (called, mut by) in runtime::called_outside(pointer) {
            if found.contains(called) || runtime::stand_in(called, target).is_some() || runtime::typed_builtin(called) {
                add(called.into(), &mut by);
            }
        }
    }
    for node in program.iter() {
        let IRNode::Function { name, body, .. } = node else { continue };
        if !found.contains(name)
            && let Some(fact) = runtime::stub(name, body)
        {
            for called in fact.calls(pointer) {
                if found.contains(called) || runtime::stand_in(called, target).is_some() || runtime::typed_builtin(called) {
                    others.entry(called.into()).or_default().push(name.as_str());
                }
            }
            continue;
        }
        if !found.contains(name)
            && let Some(calls) = called_without(body)
        {
            // (one made ahead: those it calls are known)
            if let Some(ready) = crate::ready::left_out(name, body) {
                for called in ready.needs().filter(|called| found.contains(*called)) {
                    others.entry(called.into()).or_default().push(name.as_str());
                }
                continue;
            }
            for call in calls.split_whitespace() {
                let own = call.strip_prefix('.');
                for called in methods.get(own.unwrap_or(call)).into_iter().flatten() {
                    if own.is_none() || super::structs::method_parts(called).map(|p| p.0) == super::structs::method_parts(name).map(|p| p.0) {
                        others.entry(**called).or_default().push(name.as_str());
                    }
                }
            }
            continue;
        }
        if found.contains(name) || !runtime::is_runtime(name) || library_method(name) {
            continue;
        }
        let mut calls: Vec<Name> = Vec::new();
        let add = std::cell::RefCell::new(|called: &Name| calls.push(called.clone()));
        visit(
            body,
            &mut |n| if let IRNode::Call { name, .. } = n { (add.borrow_mut())(name) },
            &mut |e| if let Expr::Call { name, .. } = e { (add.borrow_mut())(name) },
        );
        for called in calls {
            if found.contains(&called) || runtime::stand_in(&called, target).is_some() || runtime::typed_builtin(&called) {
                others.entry(called).or_default().push(name.as_str());
            }
        }
    }
    // (a function nothing calls that says something by being there: see `lower::makes_collections`)
    found.insert(super::lower::COLLECTIONS_MADE.into());
    program.retain(|n| !matches!(n, IRNode::Function { name, .. } if !found.contains(name)));
    // (all of them, for who wants to know: see `fast::done`)
    (program.iter().filter(|n| unwritten(n)).count() == 0).then_some(others)
}

/// What stands for the function's body if `body` is what's written where one is left out: the methods it calls (see
/// `generics::UNWRITTEN`).
pub fn called_without(body: &[IRNode]) -> Option<&str> {
    body.iter().find_map(|s| match s {
        IRNode::Call { name, .. } | IRNode::Eval(Expr::Call { name, .. }) => name.strip_prefix(super::generics::UNWRITTEN),
        _ => None,
    })
}

/// Those of `asked`, what the code generators call themselves, that a program has to have as functions of its own; and
/// what those made ahead call that are (see `ready`).
fn asked_for(asked: impl Iterator<Item = &'static str>) -> Vec<&'static str> {
    let mut all = Vec::new();
    for name in asked {
        match crate::ready::get(name) {
            Some(ready) if !super::runtime::PUT_IN.contains(&name) => all.extend(ready.calls()),
            _ => all.push(name),
        }
    }
    all
}

/// The functions of the runtime that `name`, one of C's in a program for `target`, may be (see `runtime::stand_in`, `abs`).
fn stands_for(name: &str, target: crate::backend::Target, mention: &mut dyn FnMut(&str)) {
    use super::runtime;
    if let Some(other) = runtime::stand_in(name, target) {
        mention(other);
    }
    if runtime::typed_builtin(name) {
        mention(runtime::typed_builtin_for(name, true));
        mention(runtime::typed_builtin_for(name, false));
    }
}

/// What a loop of lowered `program` that strikes out places of a big array may come to call (see `strikes`).
fn strikes_out(program: &[IRNode], pointer: i64) -> Option<&'static str> {
    let may = |n: &IRNode| matches!(n, IRNode::Function { name, body, .. } if !name.starts_with("__sf_") && super::strikes::likely(body));
    (pointer == 8 && crate::fast::any(program, may)).then_some(super::strikes::STRIKES)
}

/// The functions of the runtime that lowered `program`, where they have no bodies (see `runtime::heads`), comes to call,
/// those they call too; or that the code generators may call themselves. All of them for one without `main`.
pub fn wanted_of_runtime(program: &[IRNode], pointer: i64) -> HashSet<&'static str> {
    use super::runtime;
    use crate::backend::Target;
    let math = program.iter().find_map(runtime::is_place);
    let not_here = |name: &str| math.is_some_and(|math| runtime::fact(name).is_some_and(|fact| math || !fact.math));
    let stubs = || {
        let here = program.iter().filter_map(|n| if let IRNode::Function { name, body, .. } = n && runtime::stub(name, body).is_some() { Some(name.as_str()) } else { None });
        here.chain(math.into_iter().flat_map(runtime::functions).map(|(name, _)| name))
    };
    if crate::ready::making() {
        return runtime::without_threads(pointer);
    }
    if stubs().next().is_none() {
        return HashSet::default();
    }
    let also = |name: &str, mention: &mut dyn FnMut(&str)| {
        // (whatever system it's for, and C's math functions Surf's own)
        [Target::WINDOWS_X64, Target::LINUX_X64].into_iter().for_each(|target| stands_for(name, target, mention));
        if let Some(own) = runtime::own_math(name) {
            mention(own);
        }
    };
    let again = crate::incremental::roots();
    let floats = !again.is_empty() || prints_floats(program);
    let asked = runtime::ASKED.iter().copied().filter(|name| floats || !runtime::OF_FLOATS.contains(name));
    let from: Vec<&str> = std::iter::once("main").chain(asked_for(asked)).chain(again.iter().map(String::as_str)).chain(strikes_out(program, pointer)).chain(in_data(program)).collect();
    let found = reached(program, &from, &also, &not_here);
    // (few of them are: those found are looked up, not each of the runtime's)
    let mut todo: Vec<&'static str> = match &found {
        None => stubs().filter_map(runtime::name_of).collect(),
        Some(found) => {
            let here = program.iter().filter_map(|n| if let IRNode::Function { name, body, .. } = n && runtime::stub(name, body).is_some() && found.contains(name) { runtime::name_of(name) } else { None });
            let mut others: Vec<usize> = found.iter().filter(|name| not_here(name)).filter_map(|name| runtime::place_of(name)).collect();
            others.sort_unstable();
            here.chain(others.into_iter().map(runtime::name_at)).collect()
        }
    };
    let threads = super::threads::starts_threads(program);
    let mut wanted: HashSet<&'static str> = todo.iter().copied().collect();
    let mut math = false;
    while let Some(name) = todo.pop() {
        // (one made ahead: only what it calls that isn't)
        if let Some(ready) = crate::ready::get(name).filter(|ready| !ready.placed) {
            for called in ready.calls() {
                let mut mention = |name: &str| {
                    if let Some(name) = runtime::name_of(name)
                        && wanted.insert(name)
                    {
                        todo.push(name);
                    }
                };
                mention(called);
                also(called, &mut mention);
            }
            continue;
        }
        let fact = runtime::fact(name).expect("one of the runtime's");
        if fact.math && !math {
            // (all of the math's, where any is called: see `drop_unreached`)
            math = true;
            todo.extend(stubs().filter(|name| runtime::fact(name).is_some_and(|f| f.math)).filter_map(runtime::name_of).filter(|name| wanted.insert(name)));
        }
        for called in fact.calls(pointer) {
            let mut mention = |name: &str| {
                if let Some(name) = runtime::name_of(name)
                    && wanted.insert(name)
                {
                    todo.push(name);
                }
            };
            mention(called);
            if threads {
                mention(super::threads::threaded_name(called));
            }
            also(called, &mut mention);
        }
    }
    wanted
}

/// Whether lowered `program` may print a float: it prints a value, and there's a float somewhere in it. (If one is printed
/// after all, the code generator finds the function for it missing, and the program is read again, whole: see
/// `Parser::runtime_abridged`.)
fn prints_floats(program: &[IRNode]) -> bool {
    use super::runtime;
    fn is_float(ty: &super::Type) -> bool {
        match ty {
            super::Type::Float | super::Type::F32 => true,
            super::Type::Pointer(to) => is_float(to),
            _ => false,
        }
    }
    let copies_wide = |name: &str, args: &[Expr]| {
        name == super::lower::COPY && matches!(args, [_, Expr::Cast { ty: super::Type::Pointer(to), .. }, Expr::Literal(Literal::Int(8))] if is_float(to))
    };
    let own = |n: &&IRNode| !matches!(n, IRNode::Function { name, .. } if runtime::written(name));
    // (a big program's few milliseconds aren't these functions')
    if program.iter().filter(own).count() > 500 {
        return true;
    }
    let (values, floats) = (std::cell::Cell::new(false), std::cell::Cell::new(false));
    let float = |ty: &super::Type| if is_float(ty) { floats.set(true) };
    let called = |name: &str| {
        // (`max` and the like give one where they're given one, which is seen itself)
        if super::types::c_double_function(name).is_some() || runtime::fact(name).is_some_and(|f| f.gives_float()) {
            floats.set(true);
        }
    };
    for node in program.iter().filter(own) {
        // (`a / b` of two whole numbers may be a float in the program's own code: Surf's libraries say so where it is)
        let mut theirs = false;
        let (cast, wide) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
        if let IRNode::Function { name, params, return_type, .. } = node {
            params.iter().for_each(|(_, ty)| float(ty));
            float(return_type);
            theirs = super::preprocess::library_code(name);
        }
        visit(
            std::slice::from_ref(node),
            &mut |n| match n {
                IRNode::Print { args, .. } => {
                    for arg in args {
                        match arg {
                            super::PrintArg::Literal(Literal::Float(_)) => (values.set(true), floats.set(true)).0,
                            super::PrintArg::Literal(_) => {}
                            _ => values.set(true),
                        }
                    }
                }
                IRNode::VarDecl(locals) => locals.iter().for_each(|l| float(&l.ty)),
                IRNode::Call { name, args } if copies_wide(name, args) => wide.set(wide.get() + 1),
                IRNode::Call { name, .. } => called(name),
                _ => {}
            },
            &mut |e| match e {
                Expr::Literal(Literal::Float(_)) => floats.set(true),
                Expr::Binary { op: Token::Slash, .. } if !theirs => floats.set(true),
                // (a whole 64-bit number is read, and copied, through a pointer to a float too: see `by_value::number` and
                // `lower`'s `wide_from`)
                Expr::Cast { ty: super::Type::Pointer(to), .. } if is_float(to) => cast.set(cast.get() + 1),
                Expr::Cast { ty: super::Type::Pointer(to), expr } if matches!(&**to, super::Type::Pointer(_)) && matches!(&**expr, Expr::Cast { ty: super::Type::Pointer(to), .. } if is_float(to)) => wide.set(wide.get() + 1),
                Expr::Cast { ty, .. } => float(ty),
                Expr::Call { name, args } if copies_wide(name, args) => wide.set(wide.get() + 1),
                Expr::Call { name, .. } => called(name),
                _ => {}
            },
        );
        if wide.get() < cast.get() {
            floats.set(true);
        }
        if values.get() && floats.get() {
            return true;
        }
    }
    false
}

/// The functions of `program` that those named `from` can reach, themselves among them: through calls, or their
/// names used as values, or others `also` says a name stands for; and those of the runtime they name that `not_here` says
/// aren't in it. None for a program without `main`.
fn reached(program: &[IRNode], from: &[&str], also: &Also, not_here: &(dyn Fn(&str) -> bool + Sync)) -> Option<HashSet<Name>> {
    Calls::of(program, also, not_here).reached(from)
}

/// Calls what it's given with each function that a name also stands for.
type Also<'a> = dyn Fn(&str, &mut dyn FnMut(&str)) + Sync + 'a;

/// Which functions each of a program's names (see `reached`).
struct Calls {
    /// each function, and which one it is
    functions: Vec<Name>,
    at: HashMap<Name, usize>,
    /// how many words the bits of one take, and those of all (a bit for each function it names), one's after the other's
    words: usize,
    bits: Vec<u64>,
    /// those named that aren't here, by who names them
    away: HashMap<usize, Vec<&'static str>>,
}

impl Calls {
    fn of(program: &[IRNode], also: &Also, not_here: &(dyn Fn(&str) -> bool + Sync)) -> Calls {
        let functions: Vec<Name> = program.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(*name) } else { None }).collect();
        let at: HashMap<Name, usize> = functions.iter().enumerate().map(|(i, name)| (*name, i)).collect();
        let words = functions.len().div_ceil(64);
        /// what a name comes to
        enum Is {
            Nothing,
            Function(usize),
            More(Vec<usize>, Vec<&'static str>),
        }
        let found = crate::fast::parts(program, |part| {
            // (each name is looked up once: most are a variable's, named again and again)
            let mut known: HashMap<Name, Is> = HashMap::default();
            let what = |name: &Name| {
                let (mut here, mut away) = (Vec::new(), Vec::new());
                let mut add = |name: &str, found: Option<&usize>| match found {
                    Some(i) => here.push(*i),
                    None if super::runtime::is_runtime(name) && not_here(name) => away.extend(super::runtime::name_of(name)),
                    None => {}
                };
                add(name, at.get(name));
                also(name, &mut |other| add(other, at.get(other)));
                match here[..] {
                    [] if away.is_empty() => Is::Nothing,
                    [i] if away.is_empty() => Is::Function(i),
                    _ => Is::More(here, away),
                }
            };
            let (mut bits, mut all_away) = (Vec::new(), Vec::new());
            for n in part {
                let IRNode::Function { body, .. } = n else { continue };
                let from = bits.len();
                bits.resize(from + words, 0u64);
                let mut elsewhere: Vec<&'static str> = Vec::new();
                names(body, &mut |name| {
                    let mut put = |i: usize| bits[from + i / 64] |= 1 << (i % 64);
                    match known.entry(*name).or_insert_with(|| what(name)) {
                        Is::Nothing => {}
                        Is::Function(i) => put(*i),
                        Is::More(here, away) => {
                            here.iter().for_each(|i| put(*i));
                            elsewhere.extend(away.iter());
                        }
                    }
                });
                all_away.push(elsewhere);
            }
            (bits, all_away)
        });
        let mut calls = Calls { bits: Vec::with_capacity(functions.len() * words), functions, at, words, away: HashMap::default() };
        let mut i = 0;
        for (bits, away) in found {
            calls.bits.extend(bits);
            for away in away {
                if !away.is_empty() {
                    calls.away.insert(i, away);
                }
                i += 1;
            }
        }
        calls
    }

    /// The functions that `from` can reach, themselves among them. None if there's no `main`.
    fn reached(&self, from: &[&str]) -> Option<HashSet<Name>> {
        let (seen, mut reached) = self.found(from)?;
        reached.reserve(self.functions.len());
        reached.extend(self.functions.iter().enumerate().filter(|(i, _)| seen[i / 64] >> (i % 64) & 1 != 0).map(|(_, name)| *name));
        Some(reached)
    }

    /// Those of its functions that `from` come to, a bit for each, and the others.
    fn found(&self, from: &[&str]) -> Option<(Vec<u64>, HashSet<Name>)> {
        self.at.get("main")?;
        let mut others: HashSet<Name> = HashSet::default();
        let mut seen = vec![0u64; self.words];
        let mut todo: Vec<usize> = Vec::new();
        for name in from {
            match self.at.get(*name) {
                Some(i) if seen[i / 64] >> (i % 64) & 1 == 0 => {
                    seen[i / 64] |= 1 << (i % 64);
                    todo.push(*i);
                }
                Some(_) => {}
                None => _ = others.insert((*name).into()),
            }
        }
        while let Some(i) = todo.pop() {
            others.extend(self.away.get(&i).into_iter().flatten().map(|name| Name::from(*name)));
            for (w, seen) in seen.iter_mut().enumerate() {
                let mut new = self.bits[i * self.words + w] & !*seen;
                *seen |= new;
                while new != 0 {
                    todo.push(w * 64 + new.trailing_zeros() as usize);
                    new &= new - 1;
                }
            }
        }
        Some((seen, others))
    }
}

/// `mention` each name in `body`: the variables, and the functions called or whose addresses are taken.
pub fn names(body: &[IRNode], mention: &mut dyn FnMut(&Name)) {
    let mention = std::cell::RefCell::new(mention);
    visit(
        body,
        &mut |node| {
            if let IRNode::Call { name, .. } = node {
                mention.borrow_mut()(name);
            }
        },
        &mut |e| match e {
            Expr::Call { name, args } if name == super::lower::FN_ADDRESS => {
                if let Some(Expr::Literal(Literal::String(function))) = args.first() {
                    mention.borrow_mut()(function);
                }
            }
            Expr::Call { name, .. } | Expr::Variable(name) => mention.borrow_mut()(name),
            _ => {}
        },
    );
}

/// Whether function `name` is a method of a struct of Surf's libraries (`BigInt`, `List_of_int`).
fn library_method(name: &str) -> bool {
    super::structs::method_parts(name).is_some_and(|(owner, _)| super::preprocess::library_struct(owner.split("_of_").next().unwrap_or(owner)))
}

struct Optimizer<'a> {
    /// the types of the program as written
    types: &'a Types,
    /// variables that always hold one number, and the number
    constants: &'a HashMap<Name, Literal>,
    /// the functions that return a struct, written where their last argument points
    results: &'a HashSet<Name>,
    /// the functions small enough to put in place of their calls (see `inlinable`): their
    /// parameters' variables and the expression they return
    inline: &'a HashMap<Name, (Vec<Name>, Expr)>,
    /// whether this round changed anything
    changed: bool,
    /// the variables of the function being optimized that hold where its caller wants the struct
    /// it returns (see `result_places`)
    places: HashSet<Name>,
}

impl Optimizer<'_> {
    /// `nodes`, a block, optimized.
    fn block(&mut self, nodes: Vec<IRNode>) -> Vec<IRNode> {
        let mut out = Vec::with_capacity(nodes.len());
        let total = nodes.len();
        for (i, node) in nodes.into_iter().enumerate() {
            self.stmt(node, &mut out);
            // what follows a `return`, `break` or `continue` never runs
            if matches!(out.last(), Some(IRNode::Return(_) | IRNode::Break(_) | IRNode::Continue(_))) {
                if i + 1 < total {
                    self.changed = true;
                }
                break;
            }
        }
        self.direct_results(&mut out);
        out
    }

    /// A struct a function returns, written straight into the variable it's for:
    ///
    /// - `copy(&x, f(..., &temporary), n)` is `f(..., &x)`: the function writes its result where
    ///   its last argument points, and that can be `x` itself (a local the other arguments don't
    ///   mention)
    /// - `zero(&x, n)` right before all of `x` is written (by such a call, or a copy of `n` bytes)
    ///   is left out
    fn direct_results(&mut self, block: &mut Vec<IRNode>) {
        fn call(node: &IRNode) -> Option<(&str, &[Expr])> {
            match node {
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) => Some((name.as_str(), &args[..])),
                _ => None,
            }
        }
        // `&x` (maybe seen as another pointer type): `x`, a local
        fn local(e: &Expr) -> Option<&str> {
            match e {
                Expr::Cast { expr, .. } => local(expr),
                Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                    Expr::Variable(name) if !name.starts_with(super::parser::GLOBAL_PREFIX) => Some(name.as_str()),
                    _ => None,
                },
                _ => None,
            }
        }
        fn mentions(e: &Expr, name: &str) -> bool {
            let mut names = HashSet::default();
            variables_in(e, &mut names);
            names.contains(name)
        }
        // the function's own result place (`__sf_ret`, or a variable holding it): where its
        // caller wants the struct it returns
        let places = self.places.clone();
        let result_place = |e: &Expr| -> Option<Name> {
            match e {
                Expr::Variable(name) if name.ends_with(&format!("___sf_ret{}", crate::shared::VAR_NAME_EXTENSION)) || places.contains(name) => Some(name.clone()),
                _ => None,
            }
        };
        for node in block.iter_mut() {
            // (also `return copy(...)`, the function's result copied to its place as it returns)
            let (copied, returned) = match &*node {
                IRNode::Return(Some(Expr::Call { name, args })) if name == COPY => (Some(&args[..]), true),
                _ => (call(node).filter(|(name, _)| *name == COPY).map(|(_, args)| args), false),
            };
            let Some([to, from, Expr::Literal(Literal::Int(_))]) = copied else { continue };
            let Some(x) = local(to).map(str::to_string).or_else(|| result_place(to).map(String::from)) else { continue };
            let x = x.as_str();
            let mut source = from;
            while let Expr::Cast { expr, .. } = source {
                source = expr;
            }
            let Expr::Call { name, args } = source else { continue };
            let temporary = |e: &Expr| local(e).is_some_and(|t| t.contains("_.t"));
            // a function that writes its result where its last argument points; or the one that
            // makes a struct from its fields where its first one does (see `Lowering::literal`)
            let direct = match args.split_last() {
                Some((last, others)) if self.results.contains(name) && temporary(last) && !others.iter().any(|a| mentions(a, x)) => {
                    let mut args = others.to_vec();
                    args.push(to.clone());
                    Some(args)
                }
                _ => match args.split_first() {
                    Some((first, others)) if name.strip_prefix("__sf_l").is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit())) && temporary(first) && !others.iter().any(|a| mentions(a, x)) => {
                        let mut args = vec![to.clone()];
                        args.extend(others.iter().cloned());
                        Some(args)
                    }
                    _ => None,
                },
            };
            if let Some(args) = direct {
                let made = Expr::Call { name: name.clone(), args };
                *node = if returned { IRNode::Return(Some(made)) } else { IRNode::Eval(made) };
                self.changed = true;
            }
        }
        let mut i = 0;
        while i + 1 < block.len() {
            let place = |e: &Expr| local(e).map(str::to_string).or_else(|| result_place(e).map(String::from));
            let needless = match (call(&block[i]), call(&block[i + 1])) {
                (Some((ZERO, [zeroed, Expr::Literal(Literal::Int(n))])), Some((name, args))) => place(zeroed).is_some_and(|x| match (name, args) {
                    (COPY, [to, from, Expr::Literal(Literal::Int(copied))]) => place(to).as_deref() == Some(x.as_str()) && copied == n && !mentions(from, &x),
                    (name, [others @ .., last]) => self.results.contains(name) && place(last).as_deref() == Some(x.as_str()) && !others.iter().any(|a| mentions(a, &x)),
                    _ => false,
                }),
                _ => false,
            };
            if needless {
                block.remove(i);
                self.changed = true;
            } else {
                i += 1;
            }
        }
    }

    /// Statement `node` optimized, added to `out` (an `if` decided while compiling adds the
    /// statements of the branch taken; a statement that does nothing adds none).
    fn stmt(&mut self, node: IRNode, out: &mut Vec<IRNode>) {
        match node {
            IRNode::If { mut cond, then_branch, else_branch } => {
                self.expr(&mut cond);
                self.tested(&mut cond);
                match truth(&cond) {
                    Some(true) => {
                        self.changed = true;
                        out.extend(self.block(then_branch));
                    }
                    Some(false) => {
                        self.changed = true;
                        if let Some(else_branch) = else_branch {
                            out.extend(self.block(else_branch));
                        }
                    }
                    None => {
                        let then_branch = self.block(then_branch);
                        let else_branch = else_branch.map(|b| self.block(b));
                        // (an `if` that does nothing either way, whose condition only reads: none)
                        if then_branch.is_empty() && else_branch.as_ref().is_none_or(|b| b.is_empty()) && only_reads(&cond) {
                            self.changed = true;
                            return;
                        }
                        out.push(IRNode::If { cond, then_branch, else_branch });
                    }
                }
            }
            IRNode::Loop { mut cond, body, step } => {
                if let Some(cond) = &mut cond {
                    self.expr(cond);
                    self.tested(cond);
                }
                match cond.as_ref().and_then(truth) {
                    // never runs
                    Some(false) => self.changed = true,
                    held => {
                        if held == Some(true) {
                            // `while 1`: nothing to test
                            self.changed = true;
                            cond = None;
                        }
                        let body = self.block(body);
                        let step = self.block(step);
                        out.push(IRNode::Loop { cond, body, step });
                    }
                }
            }
            IRNode::Function { name, params, return_type, body } => {
                let body = self.block(body);
                out.push(IRNode::Function { name, params, return_type, body });
            }
            IRNode::Assign { name, mut value } => {
                self.expr(&mut value);
                out.push(IRNode::Assign { name, value });
            }
            IRNode::Print { args, newline } => {
                let args = args
                    .into_iter()
                    .map(|arg| match arg {
                        PrintArg::Variable(name) if self.constants.contains_key(&name) => {
                            self.changed = true;
                            PrintArg::Literal(self.constants[&name].clone())
                        }
                        PrintArg::Expr(mut e) => {
                            self.expr(&mut e);
                            PrintArg::Expr(e)
                        }
                        other => other,
                    })
                    .collect();
                out.push(IRNode::Print { args, newline });
            }
            IRNode::Call { name, mut args } => {
                args.iter_mut().for_each(|a| self.expr(a));
                out.push(IRNode::Call { name, args });
            }
            IRNode::Return(mut value) => {
                if let Some(value) = &mut value {
                    self.expr(value);
                }
                out.push(IRNode::Return(value));
            }
            IRNode::Eval(mut e) => {
                self.expr(&mut e);
                // a number on its own does nothing
                if matches!(e, Expr::Literal(_)) {
                    self.changed = true;
                } else {
                    out.push(IRNode::Eval(e));
                }
            }
            IRNode::Store { mut dst, mut value } => {
                self.expr(&mut dst);
                self.expr(&mut value);
                out.push(IRNode::Store { dst, value });
            }
            IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) => out.push(node),
        }
    }

    /// `e` optimized in place: the parts inside first, then `e` itself.
    fn expr(&mut self, e: &mut Expr) {
        if let Expr::Variable(name) = e
            && let Some(value) = self.constants.get(name)
        {
            *e = Expr::Literal(value.clone());
            self.changed = true;
            return;
        }
        for inner in children_mut(e) {
            self.expr(inner);
        }
        match e {
            Expr::Ternary { cond, .. } => self.tested(cond),
            Expr::Binary { left, op: Token::AndAnd | Token::OrOr, right } => {
                self.tested(left);
                self.tested(right);
            }
            // (and a bool made a number: 1 or 0 already)
            Expr::Unary { op: Token::Bang, expr } | Expr::Cast { expr, ty: Type::Int } => self.tested(expr),
            _ => {}
        }
        if let Some(inlined) = self.inlined(e).filter(|inlined| self.types.of(inlined).resolved() == self.types.of(e).resolved()) {
            *e = inlined;
            self.changed = true;
            // (what's put in may be worked out further: `sign(5)` is `1`)
            for inner in children_mut(e) {
                self.expr(inner);
            }
        }
        if let Some(folded) = self.fold(e) {
            *e = folded;
            self.changed = true;
        }
    }

    /// `e`, which is only tested: the call of a small function that gives a `bool` put in place, whose expression
    /// gives an int's 0 or 1.
    fn tested(&mut self, e: &mut Expr) {
        if let Some(inlined) = self.inlined(e) {
            *e = inlined;
            self.changed = true;
            for inner in children_mut(e) {
                self.expr(inner);
            }
        }
    }

    /// The call `e` of a small function (see `inlinable`) as that function's expression, with the
    /// arguments in its parameters' places, if that's the same thing: each argument has its
    /// parameter's type and can be worked out anywhere (it calls nothing and can't fail), and is
    /// either used once or costs nothing to repeat (a number, a variable, an address).
    fn inlined(&self, e: &Expr) -> Option<Expr> {
        let Expr::Call { name, args } = e else { return None };
        let (params, body) = self.inline.get(name)?;
        if params.len() != args.len() {
            return None;
        }
        fn free(e: &Expr) -> bool {
            match e {
                Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => true,
                Expr::Binary { op: Token::Slash | Token::IntDiv | Token::Percent, .. } => false,
                Expr::Binary { left, right, .. } => free(left) && free(right),
                Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => free(expr),
                Expr::Ternary { cond, then, otherwise } => free(cond) && free(then) && free(otherwise),
                _ => false,
            }
        }
        let simple = |e: &Expr| match e {
            Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => true,
            Expr::Unary { op: Token::Ampersand, expr } => matches!(**expr, Expr::Variable(_)),
            _ => false,
        };
        fn uses(e: &Expr, name: &str) -> usize {
            usize::from(matches!(e, Expr::Variable(v) if v == name)) + children(e).into_iter().map(|c| uses(c, name)).sum::<usize>()
        }
        // (a comparison of its two values, `a < b`: they may be read from memory, in the same order as before; and so may
        // the one value of a lambda, nothing being done before that)
        let in_order = matches!((body, &params[..]), (Expr::Binary { left, op: Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual, right }, [a, b])
            if matches!((&**left, &**right), (Expr::Variable(l), Expr::Variable(r)) if l == a && r == b))
            || name.starts_with("__sf_lambda") && params.len() == 2;
        let read = |e: &Expr| match e {
            Expr::Unary { op: Token::Star, expr } => in_order && free(expr),
            Expr::At { expr, .. } => in_order && matches!(&**expr, Expr::Unary { op: Token::Star, expr } if free(expr)),
            _ => false,
        };
        let fits = args.iter().zip(params).all(|(arg, param)| {
            (free(arg) || read(arg)) && self.types.of(arg).resolved() == self.types.var(param).resolved() && (simple(arg) || uses(body, param) <= 1)
        });
        if !fits {
            return None;
        }
        let mut inlined = body.clone();
        put_in(&mut inlined, params, args);
        Some(inlined)
    }

    /// `e`, whose parts are already worked out, worked out too if it can be (with its type).
    fn fold(&self, e: &Expr) -> Option<Expr> {
        let value = match e {
            Expr::Binary { left, op, right } if number(left).is_some() && number(right).is_some() => {
                binary(number(left)?, op, number(right)?)?
            }
            // `x + 0`, `x * 1`, `0 | x`, ...: `x` (with its type)
            Expr::Binary { left, op, right } => {
                let kept = match (op, number(left), number(right)) {
                    (Token::Plus | Token::Minus | Token::Pipe | Token::Caret | Token::Shl | Token::Shr, _, Some(0)) | (Token::Star, _, Some(1)) => left,
                    (Token::Plus | Token::Pipe | Token::Caret, Some(0), _) | (Token::Star, Some(1), _) => right,
                    _ => return None,
                };
                return (self.types.of(kept) == self.types.of(e)).then(|| (**kept).clone());
            }
            // `!(a == b)`: `a != b` (but `!(a < b)` of floats, which holds where one is a NaN)
            Expr::Unary { op: Token::Bang, expr } if number(expr).is_none() => {
                let Expr::Binary { left, op, right } = &**expr else { return None };
                let op = match op {
                    Token::EqualEqual => Token::BangEqual,
                    Token::BangEqual => Token::EqualEqual,
                    Token::Less => Token::GreaterEqual,
                    Token::GreaterEqual => Token::Less,
                    Token::Greater => Token::LessEqual,
                    Token::LessEqual => Token::Greater,
                    _ => return None,
                };
                let other = Expr::Binary { left: left.clone(), op, right: right.clone() };
                let float = |side: &Expr| matches!(self.types.of(side).resolved(), Ty::Float | Ty::F32);
                return (!float(left) && !float(right) && self.types.of(&other).resolved() == self.types.of(e).resolved()).then_some(other);
            }
            Expr::Unary { op, expr } => {
                let a = number(expr)?;
                match op {
                    Token::Minus => a.wrapping_neg(),
                    Token::Tilde => !a,
                    Token::Bang => i32::from(a == 0),
                    _ => return None,
                }
            }
            // (where a division is written matters only if it divides by zero)
            Expr::At { expr, .. } if matches!(**expr, Expr::Literal(_)) => return Some((**expr).clone()),
            Expr::Ternary { cond, then, otherwise } => {
                let chosen = if truth(cond)? { then } else { otherwise };
                return (self.types.of(chosen) == self.types.of(e)).then(|| (**chosen).clone());
            }
            // (a whole number written in the code made a float, `0 as R` in a generic function's
            // copy for floats: that float)
            Expr::Cast { expr, ty: super::Type::Float } if self.types.of(e) == Ty::Float => {
                return Some(Expr::Literal(Literal::Float(f64::from(number(expr)?))));
            }
            // an index known to be in range
            Expr::Call { name, args } if name == INDEX && args.len() == 3 => {
                let (i, n) = (number(&args[0])?, number(&args[1])?);
                if !(0..n).contains(&i) {
                    return None;
                }
                i
            }
            _ => return None,
        };
        let literal = match self.types.of(e) {
            Ty::Int => Literal::Int(i64::from(value)),
            Ty::Char => Literal::Char(u32::try_from(value).ok()?),
            _ => return None,
        };
        Some(Expr::Literal(literal))
    }

    /// `let x; x = 5;` (the declaration, then a number given to it) made `let x = 5;`, in `nodes`
    /// and the blocks inside.
    fn merge_inits(&mut self, nodes: &mut Vec<IRNode>) {
        let mut i = 0;
        while i < nodes.len() {
            match &mut nodes[i] {
                IRNode::If { then_branch, else_branch, .. } => {
                    self.merge_inits(then_branch);
                    if let Some(else_branch) = else_branch {
                        self.merge_inits(else_branch);
                    }
                }
                IRNode::Loop { body, step, .. } => {
                    self.merge_inits(body);
                    self.merge_inits(step);
                }
                _ => {}
            }
            while i + 1 < nodes.len() {
                let (IRNode::VarDecl(locals), IRNode::Assign { name, value: Expr::Literal(value) }) = (&nodes[i], &nodes[i + 1]) else { break };
                let Some(at) = locals.iter().position(|l| l.name == *name && l.init.is_none()) else { break };
                if !fits(&self.types.var(name), value) {
                    break;
                }
                let value = value.clone();
                if let IRNode::VarDecl(locals) = &mut nodes[i] {
                    locals[at].init = Some(value);
                }
                nodes.remove(i + 1);
                self.changed = true;
            }
            i += 1;
        }
    }

    /// The declarations in `nodes` (and the blocks inside) of variables not in `used` left out.
    fn drop_unused(&mut self, nodes: &mut Vec<IRNode>, used: &HashSet<Name>) {
        nodes.retain_mut(|node| match node {
            IRNode::VarDecl(locals) => {
                let before = locals.len();
                locals.retain(|l| used.contains(&l.name));
                if locals.len() != before {
                    self.changed = true;
                }
                !locals.is_empty()
            }
            IRNode::If { then_branch, else_branch, .. } => {
                self.drop_unused(then_branch, used);
                if let Some(else_branch) = else_branch {
                    self.drop_unused(else_branch, used);
                }
                true
            }
            IRNode::Loop { body, step, .. } => {
                self.drop_unused(body, used);
                self.drop_unused(step, used);
                true
            }
            _ => true,
        });
    }
}

/// Whether number `value` can stand for a variable of type `ty` (it has that type).
fn fits(ty: &Ty, value: &Literal) -> bool {
    matches!((ty, value), (Ty::Int, Literal::Int(_)) | (Ty::Char, Literal::Char(_)))
}

/// The value of `e` if it's a number (an int or a character), as the program holds it.
fn number(e: &Expr) -> Option<i32> {
    use super::Type;
    match e {
        Expr::Literal(Literal::Int(i)) => Some(*i as i32),
        Expr::Literal(Literal::Char(c)) => i32::try_from(*c).ok(),
        // (the size of a type of number, the same on every target: `sizeof(T) == 16` in a
        // library's generic function is worked out for each copy, see `matrix.sf`)
        Expr::Sizeof(ty) => match ty {
            Type::I8 | Type::U8 | Type::Bool => Some(1),
            Type::I16 | Type::U16 => Some(2),
            Type::Int | Type::U32 | Type::F32 | Type::Char => Some(4),
            Type::Float | Type::I64 | Type::U64 => Some(8),
            Type::I128 | Type::U128 => Some(16),
            _ => None,
        },
        _ => None,
    }
}

/// Whether condition `cond` holds, if it's a number.
/// Whether working `e` out only reads (variables, memory) and works out numbers: no call, and no
/// division (which may stop the program).
fn only_reads(e: &Expr) -> bool {
    match e {
        Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => true,
        Expr::Binary { op: Token::Slash | Token::IntDiv | Token::Percent, .. } => false,
        Expr::Binary { left, right, .. } => only_reads(left) && only_reads(right),
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => only_reads(expr),
        _ => false,
    }
}

fn truth(cond: &Expr) -> Option<bool> {
    number(cond).map(|n| n != 0)
}

/// `a op b` worked out as the program does: ints wrap, a shift counts modulo 32, a division
/// rounds toward zero (dividing by -1 wraps, by 0 isn't worked out), comparisons give 1 or 0.
fn binary(a: i32, op: &Token, b: i32) -> Option<i32> {
    Some(match op {
        Token::Plus => a.wrapping_add(b),
        Token::Minus => a.wrapping_sub(b),
        Token::Star => a.wrapping_mul(b),
        Token::IntDiv if b != 0 => a.wrapping_div(b),
        Token::Percent if b != 0 => a.wrapping_rem(b),
        Token::Shl => a.wrapping_shl(b as u32),
        Token::Shr => a.wrapping_shr(b as u32),
        Token::Ampersand => a & b,
        Token::Pipe => a | b,
        Token::Caret => a ^ b,
        Token::Less => i32::from(a < b),
        Token::LessEqual => i32::from(a <= b),
        Token::Greater => i32::from(a > b),
        Token::GreaterEqual => i32::from(a >= b),
        Token::EqualEqual => i32::from(a == b),
        Token::BangEqual => i32::from(a != b),
        Token::AndAnd => i32::from(a != 0 && b != 0),
        Token::OrOr => i32::from(a != 0 || b != 0),
        _ => return None,
    })
}

/// The variables of `program` that always hold the number they're declared with: declared once,
/// with a number of their type, and never given another value or their address taken.
fn constants(facts: &[Facts], types: &Types) -> HashMap<Name, Literal> {
    // (each with where it's declared; none if that's in more than one place)
    let mut found: HashMap<Name, (usize, Option<Literal>)> = HashMap::default();
    for (i, one) in facts.iter().enumerate() {
        for (name, value) in &one.numbers {
            found.entry(*name).and_modify(|(_, value)| *value = None).or_insert_with(|| (i, Some(value.clone())));
        }
    }
    // (a variable can be more than one function's: a lambda has those it uses of the function around it
    // under their names)
    let places: Vec<(usize, &Facts)> = facts.iter().enumerate().collect();
    let elsewhere = crate::fast::parts(&places, |part| {
        let others = |(i, one): &(usize, &Facts)| one.names.iter().filter(|name| found.get(*name).is_some_and(|(at, _)| at != i)).copied().collect::<Vec<Name>>();
        part.iter().flat_map(others).collect::<Vec<Name>>()
    });
    for name in elsewhere.into_iter().flatten() {
        found.remove(&name);
    }
    found
        .into_iter()
        .filter_map(|(name, (_, value))| {
            let value = match value? {
                Literal::Int(i) => Literal::Int(i64::from(i as i32)),
                other => other,
            };
            fits(&types.var(&name), &value).then_some((name, value))
        })
        .collect()
}

/// Every variable `e` mentions, added to `names`.
fn variables_in(e: &Expr, names: &mut HashSet<Name>) {
    if let Expr::Variable(name) = e {
        names.insert(name.clone());
    }
    for inner in children(e) {
        variables_in(inner, names);
    }
}

/// The variables `nodes` uses (reads, assigns or takes the address of): all but declarations.
fn used_names(nodes: &[IRNode]) -> HashSet<Name> {
    let mut used = HashSet::default();
    let mut in_exprs = HashSet::default();
    visit(
        nodes,
        &mut |node| match node {
            IRNode::Assign { name, .. } => {
                used.insert(name.clone());
            }
            IRNode::Print { args, .. } => {
                for arg in args {
                    if let PrintArg::Variable(name) = arg {
                        used.insert(name.clone());
                    }
                }
            }
            _ => {}
        },
        &mut |e| {
            if let Expr::Variable(name) = e {
                in_exprs.insert(name.clone());
            }
        },
    );
    used.extend(in_exprs);
    used
}

/// Calls `on_node` with every statement of `nodes` (and those inside them), and `on_expr` with
/// every expression in them (and those inside each).
pub(crate) fn visit(nodes: &[IRNode], on_node: &mut dyn FnMut(&IRNode), on_expr: &mut dyn FnMut(&Expr)) {
    // (the last of those inside one is gone on with here)
    fn expr(mut e: &Expr, on_expr: &mut dyn FnMut(&Expr)) {
        loop {
            on_expr(e);
            e = match e {
                Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => return,
                Expr::Unary { expr, .. } | Expr::At { expr, .. } | Expr::Cast { expr, .. } | Expr::Field { base: expr, .. } | Expr::Bounds { index: expr, .. } => expr,
                Expr::Binary { left, right, .. } => {
                    expr(left, on_expr);
                    right
                }
                Expr::Call { args, .. } => {
                    let Some((last, args)) = args.split_last() else { return };
                    args.iter().for_each(|a| expr(a, on_expr));
                    last
                }
                e => return children(e).for_each(|inner| expr(inner, on_expr)),
            };
        }
    }
    for node in nodes {
        on_node(node);
        match node {
            IRNode::Function { body, .. } => visit(body, on_node, on_expr),
            IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) => {}
            IRNode::Assign { value, .. } | IRNode::Eval(value) => expr(value, on_expr),
            IRNode::Print { args, .. } => {
                for arg in args {
                    if let PrintArg::Expr(e) = arg {
                        expr(e, on_expr);
                    }
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    expr(cond, on_expr);
                }
                visit(body, on_node, on_expr);
                visit(step, on_node, on_expr);
            }
            IRNode::If { cond, then_branch, else_branch } => {
                expr(cond, on_expr);
                visit(then_branch, on_node, on_expr);
                if let Some(else_branch) = else_branch {
                    visit(else_branch, on_node, on_expr);
                }
            }
            IRNode::Call { args, .. } => args.iter().for_each(|a| expr(a, on_expr)),
            IRNode::Return(value) => {
                if let Some(value) = value {
                    expr(value, on_expr);
                }
            }
            IRNode::Store { dst, value } => {
                expr(dst, on_expr);
                expr(value, on_expr);
            }
        }
    }
}

/// The expressions directly inside one (see `children`), one after the other. (Every step of the compiler goes through every
/// expression this way: nothing's put together for it.)
#[derive(Clone)]
pub enum Children<'a> {
    None,
    One(&'a Expr),
    Two(&'a Expr, &'a Expr),
    Three(&'a Expr, &'a Expr, &'a Expr),
    List(std::slice::Iter<'a, Expr>),
    /// one before the list
    Before(&'a Expr, std::slice::Iter<'a, Expr>),
    Named(std::slice::Iter<'a, (Option<Name>, Expr)>),
}

impl<'a> Iterator for Children<'a> {
    type Item = &'a Expr;
    #[inline]
    fn next(&mut self) -> Option<&'a Expr> {
        let (first, rest) = match self {
            Children::None => return None,
            Children::List(list) => return list.next(),
            Children::Named(list) => return list.next().map(|(_, e)| e),
            Children::One(a) => (*a, Children::None),
            Children::Two(a, b) => (*a, Children::One(b)),
            Children::Three(a, b, c) => (*a, Children::Two(b, c)),
            Children::Before(a, list) => (*a, Children::List(list.clone())),
        };
        *self = rest;
        Some(first)
    }
}

/// The expressions directly inside `e`.
#[inline]
pub fn children(e: &Expr) -> Children<'_> {
    match e {
        Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => Children::None,
        Expr::Binary { left, right, .. } => Children::Two(left, right),
        Expr::Unary { expr, .. } | Expr::At { expr, .. } | Expr::Cast { expr, .. } | Expr::Field { base: expr, .. } | Expr::Bounds { index: expr, .. } => Children::One(expr),
        Expr::Call { args, .. } => Children::List(args.iter()),
        Expr::Method { receiver, args, .. } => Children::Before(receiver, args.iter()),
        Expr::StructLit { fields, .. } => Children::Named(fields.iter()),
        Expr::ArrayLit { elems, .. } => Children::List(elems.iter()),
        Expr::Ternary { cond, then, otherwise } => Children::Three(cond, then, otherwise),
        Expr::Chain { operands, .. } => Children::List(operands.iter()),
        Expr::Bind { value, body, .. } => Children::Two(value, body),
        Expr::Variant { args, .. } => Children::Named(args.iter()),
    }
}

/// Those directly inside one to change (see `children_mut`), one after the other.
pub enum ChildrenMut<'a> {
    None,
    One(&'a mut Expr),
    Two(&'a mut Expr, &'a mut Expr),
    Three(&'a mut Expr, &'a mut Expr, &'a mut Expr),
    List(std::slice::IterMut<'a, Expr>),
    /// one before the list
    Before(&'a mut Expr, std::slice::IterMut<'a, Expr>),
    Named(std::slice::IterMut<'a, (Option<Name>, Expr)>),
}

impl<'a> Iterator for ChildrenMut<'a> {
    type Item = &'a mut Expr;
    #[inline]
    fn next(&mut self) -> Option<&'a mut Expr> {
        match self {
            ChildrenMut::None => return None,
            ChildrenMut::List(list) => return list.next(),
            ChildrenMut::Named(list) => return list.next().map(|(_, e)| e),
            _ => {}
        }
        let (first, rest) = match std::mem::replace(self, ChildrenMut::None) {
            ChildrenMut::One(a) => (a, ChildrenMut::None),
            ChildrenMut::Two(a, b) => (a, ChildrenMut::One(b)),
            ChildrenMut::Three(a, b, c) => (a, ChildrenMut::Two(b, c)),
            ChildrenMut::Before(a, list) => (a, ChildrenMut::List(list)),
            ChildrenMut::None | ChildrenMut::List(_) | ChildrenMut::Named(_) => return None,
        };
        *self = rest;
        Some(first)
    }
}

/// The expressions directly inside `e`, to change.
#[inline]
pub fn children_mut(e: &mut Expr) -> ChildrenMut<'_> {
    match e {
        Expr::Literal(_) | Expr::Variable(_) | Expr::Sizeof(_) => ChildrenMut::None,
        Expr::Binary { left, right, .. } => ChildrenMut::Two(left, right),
        Expr::Unary { expr, .. } | Expr::At { expr, .. } | Expr::Cast { expr, .. } | Expr::Field { base: expr, .. } | Expr::Bounds { index: expr, .. } => ChildrenMut::One(expr),
        Expr::Call { args, .. } => ChildrenMut::List(args.iter_mut()),
        Expr::Method { receiver, args, .. } => ChildrenMut::Before(receiver, args.iter_mut()),
        Expr::StructLit { fields, .. } => ChildrenMut::Named(fields.iter_mut()),
        Expr::ArrayLit { elems, .. } => ChildrenMut::List(elems.iter_mut()),
        Expr::Ternary { cond, then, otherwise } => ChildrenMut::Three(cond, then, otherwise),
        Expr::Chain { operands, .. } => ChildrenMut::List(operands.iter_mut()),
        Expr::Bind { value, body, .. } => ChildrenMut::Two(value, body),
        Expr::Variant { args, .. } => ChildrenMut::Named(args.iter_mut()),
    }
}
