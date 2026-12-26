//! A big program built again after a change: only the functions that changed are made again.
//!
//! A program whose code is assembled in parts (see `toolchain::code_parts`) leaves a record of its build in a
//! folder beside it (`prog.surf-cache`): what it was built with and from, where each function is written, each
//! part's assembly and object, and what the code of its functions took for granted about the others
//! (`settle`). The next build compares the files with those. Where only bodies of functions changed, it
//! compiles a small program of those functions and all that they call, puts their code in the place of the
//! old in the part they're in, assembles that part and links the parts. Anything else (a new function,
//! another signature, a fact about the whole program that no longer holds) is built from the start, as
//! `--clean` does. A program made again has the same code in each function as one built from the start.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use crate::fast::{HashMap, HashSet};
use crate::frontend::types::{Ty, Types};
use crate::frontend::{Expr, IRNode, Token, Type};

// ---------------------------------------------------------------- what's known of the whole program

/// What the code of the functions takes for granted of the whole program: names, and what's said of each.
pub type Facts = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Default)]
struct Given {
    facts: Facts,
    /// the functions whose code changed
    changed: HashSet<String>,
    /// those and the ones they're put in place of a call in: made again
    made: HashSet<String>,
    /// those only called, without their bodies
    stubs: HashSet<String>,
    /// files by their full paths, as the small program has them
    files: HashMap<PathBuf, String>,
}

#[derive(Default)]
enum Mode {
    /// neither kept nor given (a small program, the tests)
    #[default]
    Off,
    /// kept for the next build; and the files read: the name shown, and the full path
    Kept(Facts, Vec<(String, PathBuf)>, Vec<Found>),
    /// as the record says; and whether something in the small program is otherwise
    Given(Box<Given>, bool),
}

static MODE: RwLock<Mode> = RwLock::new(Mode::Off);

fn is_off() -> bool {
    matches!(*MODE.read().unwrap(), Mode::Off)
}

/// Start to keep the facts and files of a build.
pub fn keep() {
    *MODE.write().unwrap() = Mode::Kept(Facts::default(), Vec::new(), Vec::new());
}

/// A file as the parser had it: the name shown, and its functions (see `written`).
pub type Found = (String, Vec<(String, usize, usize, usize)>);

/// What the parser found: where each function is written, and the program's variables.
pub fn parsed<'n>(sources: &crate::diagnostics::Sources, written: &[(String, usize, usize, usize)], globals: impl Iterator<Item = &'n String>) {
    if let Mode::Kept(facts, _, found) = &mut *MODE.write().unwrap() {
        *found = sources.files.iter().map(|f| (f.name.clone(), Vec::new())).collect();
        for (name, at, open, end) in written {
            if let Some(i) = sources.files.iter().position(|f| (f.start..f.end).contains(at)) {
                let start = sources.files[i].start;
                found[i].1.push((name.clone(), at - start, open - start, end - start));
            }
        }
        // (the program's own first)
        found.swap(0, sources.main);
        for (_, functions) in found {
            functions.sort_by(|a, b| (a.1, &a.0).cmp(&(b.1, &b.0)));
            // (a function may be read twice)
            functions.dedup();
        }
        facts.insert("globals".to_string(), globals.filter_map(|g| g.strip_prefix("__sf_g_")).map(|g| (g.to_string(), String::new())).collect());
    }
}

/// What was kept since `keep`.
pub fn kept() -> Option<(Facts, Vec<(String, PathBuf)>, Vec<Found>)> {
    match std::mem::take(&mut *MODE.write().unwrap()) {
        Mode::Kept(facts, files, found) => Some((facts, files, found)),
        _ => None,
    }
}

/// The functions that are made though nothing in the small program calls them.
pub fn roots() -> Vec<String> {
    match &*MODE.read().unwrap() {
        Mode::Given(given, _) => given.made.iter().cloned().collect(),
        _ => Vec::new(),
    }
}

/// A fact about functions, `what`: what's said of each named in `now`. It's kept, or made what the record says:
/// of a function made again it must be the same (others' code was made knowing it); of the others, the small
/// program may not show it all. `more`: the small program may only say what the record does.
fn settle_all(what: &str, now: BTreeMap<String, String>, more: bool) -> BTreeMap<String, String> {
    let mut mode = MODE.write().unwrap();
    match &mut *mode {
        Mode::Off => now,
        Mode::Kept(facts, ..) => {
            facts.insert(what.to_string(), now.clone());
            now
        }
        Mode::Given(given, otherwise) => {
            let none = BTreeMap::new();
            let (known, before) = (given.facts.get("functions").unwrap_or(&none), given.facts.get(what).unwrap_or(&none));
            if more {
                // (a call that reads the result of a function that was made to give none)
                if let Some((name, _)) = now.iter().find(|(name, _)| known.contains_key(*name) && !before.contains_key(*name)) {
                    crate::fast::done(&format!("otherwise: {what} {name}"));
                    *otherwise = true;
                }
            } else if let Some(name) = given.changed.iter().find(|name| now.get(*name) != before.get(*name)) {
                crate::fast::done(&format!("otherwise: {what} {name}"));
                *otherwise = true;
            }
            let mut settled = before.clone();
            settled.extend(now.into_iter().filter(|(name, _)| !known.contains_key(name)));
            settled
        }
    }
}

/// See `settle_all`: names something is said of in the whole program (the functions whose results are read).
pub fn settle_names(what: &str, now: HashSet<String>) -> HashSet<String> {
    if is_off() {
        return now;
    }
    settle_all(what, now.into_iter().map(|name| (name, String::new())).collect(), true).into_keys().collect()
}

/// See `settle_all`: functions for which something holds, by their own code.
pub fn settle_functions(what: &str, now: HashSet<String>) -> HashSet<String> {
    if is_off() {
        return now;
    }
    settle_all(what, now.into_iter().map(|name| (name, String::new())).collect(), false).into_keys().collect()
}

/// See `settle_all`: a number for each parameter of a function, by its own code.
pub fn settle_params(what: &str, now: HashMap<String, Vec<u8>>) -> HashMap<String, Vec<u8>> {
    if is_off() {
        return now;
    }
    let written = now.into_iter().map(|(name, each)| (name, each.iter().map(|n| char::from(b'0' + n)).collect())).collect();
    settle_all(what, written, false).into_iter().map(|(name, each)| (name, each.bytes().map(|n| n - b'0').collect())).collect()
}

/// See `settle_params`.
pub fn settle_flags(what: &str, now: HashMap<String, Vec<bool>>) -> HashMap<String, Vec<bool>> {
    if is_off() {
        return now;
    }
    let numbers = now.into_iter().map(|(name, each)| (name, each.into_iter().map(u8::from).collect())).collect();
    settle_params(what, numbers).into_iter().map(|(name, each)| (name, each.into_iter().map(|n| n != 0).collect())).collect()
}

/// A fact about the whole program as bits, each something that is so somewhere in it: the small program may
/// have no other.
pub fn settle_bits(what: &str, now: u64) -> u64 {
    let mut mode = MODE.write().unwrap();
    match &mut *mode {
        Mode::Off => now,
        Mode::Kept(facts, ..) => {
            facts.entry("program".to_string()).or_default().insert(what.to_string(), now.to_string());
            now
        }
        Mode::Given(given, otherwise) => {
            let before = given.facts.get("program").and_then(|p| p.get(what)).and_then(|n| n.parse().ok()).unwrap_or(0);
            if now & !before != 0 {
                crate::fast::done(&format!("otherwise: {what}"));
                *otherwise = true;
            }
            before
        }
    }
}

pub fn settle_flag(what: &str, now: bool) -> bool {
    settle_bits(what, now.into()) != 0
}

/// Whether function `name` is in a small program without its body.
pub fn is_stub(name: &str) -> bool {
    matches!(&*MODE.read().unwrap(), Mode::Given(given, _) if given.stubs.contains(name))
}

/// What the record says, as `what`, of function `name`, which has no body here.
pub fn of_stub(what: &str, name: &str) -> Option<String> {
    match &*MODE.read().unwrap() {
        Mode::Given(given, _) if given.stubs.contains(name) => Some(given.facts.get(what).and_then(|said| said.get(name)).cloned().unwrap_or_default()),
        _ => None,
    }
}

/// See `of_stub`: a number for each parameter.
pub fn params_of_stub(what: &str, name: &str) -> Option<Vec<u8>> {
    of_stub(what, name).map(|each| each.bytes().map(|n| n - b'0').collect())
}

/// The functions put in place of their calls: those the record says are, of the functions the whole program has. A
/// changed one that wasn't stays a function, as its callers aren't made again.
pub fn settle_inline<V>(what: &str, mut now: HashMap<String, V>) -> HashMap<String, V> {
    match &mut *MODE.write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => facts.entry(what.to_string()).or_default().extend(now.keys().map(|name| (name.clone(), String::new()))),
        Mode::Given(given, _) => {
            let none = BTreeMap::new();
            let (known, before) = (given.facts.get("functions").unwrap_or(&none), given.facts.get(what).unwrap_or(&none));
            now.retain(|name, _| !given.stubs.contains(name) && (!known.contains_key(name) || before.contains_key(name)));
        }
    }
    now
}

/// As `settle_inline`, those put in place of their calls in one function, by (that, the function).
pub fn settle_leaves<V>(now: &mut HashMap<(String, String), V>) {
    match &mut *MODE.write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => facts.entry("leaves".to_string()).or_default().extend(now.keys().map(|(_, name)| (name.clone(), String::new()))),
        Mode::Given(given, _) => {
            let before = given.facts.get("leaves");
            now.retain(|(_, name), _| !given.stubs.contains(name) && before.is_some_and(|b| b.contains_key(name)));
        }
    }
}

/// Whether the record says `what` of function `name`, which has no body here.
pub fn stub_is(what: &str, name: &str) -> Option<bool> {
    match &*MODE.read().unwrap() {
        Mode::Given(given, _) if given.stubs.contains(name) => Some(given.facts.get(what).is_some_and(|said| said.contains_key(name))),
        _ => None,
    }
}

/// The program's structs and their fields: a changed method may give its struct another field.
pub fn settle_shapes(now: impl Iterator<Item = (String, String)>) {
    match &mut *MODE.write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => drop(facts.insert("shapes".to_string(), now.collect())),
        Mode::Given(given, otherwise) => {
            let before = given.facts.get("shapes");
            for (name, shape) in now {
                if before.and_then(|b| b.get(&name)).is_some_and(|b| *b != shape) {
                    crate::fast::done(&format!("otherwise: the fields of {name}"));
                    *otherwise = true;
                }
            }
        }
    }
}

/// What's known of the program's variables, `what`, by their names or symbols (`now` has more: the functions'
/// own): of those the whole program has, what the record says.
pub fn settle_globals<V>(what: &str, mut now: HashMap<String, V>) -> HashMap<String, V> {
    let plain = |name: &str| name.split_once("__sf_g_").map(|(_, rest)| rest.to_string());
    match &mut *MODE.write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => {
            let globals = facts.get("globals").cloned().unwrap_or_default();
            facts.insert(what.to_string(), now.keys().filter_map(|name| plain(name)).filter(|name| globals.contains_key(name)).map(|name| (name, String::new())).collect());
        }
        Mode::Given(given, _) => {
            let none = BTreeMap::new();
            let (globals, before) = (given.facts.get("globals").unwrap_or(&none), given.facts.get(what).unwrap_or(&none));
            now.retain(|name, _| plain(name).is_none_or(|name| !globals.contains_key(&name) || before.contains_key(&name)));
        }
    }
    now
}

/// See `settle_globals`.
pub fn settle_global_names(what: &str, now: HashSet<String>) -> HashSet<String> {
    if is_off() {
        return now;
    }
    settle_globals(what, now.into_iter().map(|name| (name, ())).collect()).into_keys().collect()
}

/// The program's variables a call of each function may touch (see `x64::lir::touched_globals`).
pub fn settle_touched(now: HashMap<String, HashSet<String>>) -> HashMap<String, HashSet<String>> {
    if is_off() {
        return now;
    }
    let written = now.into_iter().map(|(name, all)| (name, BTreeSet::from_iter(all).into_iter().collect::<Vec<_>>().join(" "))).collect();
    settle_all("touched", written, false).into_iter().map(|(name, all)| (name, all.split_whitespace().map(str::to_string).collect())).collect()
}

/// Those a call of what's not the program's may touch.
pub fn settle_touched_elsewhere(mut now: HashSet<String>) -> HashSet<String> {
    match &mut *MODE.write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => drop(facts.insert("elsewhere".to_string(), now.iter().map(|name| (name.clone(), String::new())).collect())),
        Mode::Given(given, _) => now.extend(given.facts.get("elsewhere").into_iter().flat_map(|all| all.keys().cloned())),
    }
    now
}

/// Something that can't be made again apart, if it's so of the program (`now`).
pub fn settle_whole(what: &str, now: bool) {
    if settle_flag(what, now)
        && let Mode::Given(_, otherwise) = &mut *MODE.write().unwrap()
    {
        crate::fast::done(&format!("otherwise: {what}"));
        *otherwise = true;
    }
}

/// Which of several ways the program was made in: the record's.
pub fn way() -> Option<usize> {
    match &*MODE.read().unwrap() {
        Mode::Given(given, _) => given.facts.get("program").and_then(|p| p.get("way")).and_then(|n| n.parse().ok()),
        _ => None,
    }
}

pub fn made_in_way(way: usize) {
    if let Mode::Kept(facts, ..) = &mut *MODE.write().unwrap() {
        facts.entry("program".to_string()).or_default().insert("way".to_string(), way.to_string());
    }
}

/// The program's functions, by name, and which of them call each.
pub fn functions(nodes: &[IRNode]) {
    let Mode::Kept(facts, ..) = &mut *MODE.write().unwrap() else { return };
    let own = |name: &str| !crate::frontend::runtime::is_runtime(name) || crate::frontend::structs::method_parts(name).is_some();
    let names = nodes.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(name) } else { None });
    let mut callers: BTreeMap<String, String> = names.clone().map(|name| (name.clone(), String::new())).collect();
    facts.insert("functions".to_string(), callers.clone());
    callers.retain(|name, _| own(name));
    for node in nodes {
        let IRNode::Function { name, body, .. } = node else { continue };
        let called = std::cell::RefCell::new(HashSet::default());
        crate::frontend::optimize::visit(
            body,
            &mut |n| if let IRNode::Call { name, .. } = n { called.borrow_mut().insert(name.clone()); },
            &mut |e| if let Expr::Call { name, .. } = e { called.borrow_mut().insert(name.clone()); },
        );
        for other in called.into_inner() {
            if let Some(all) = callers.get_mut(&other) {
                all.push_str(name);
                all.push(' ');
            }
        }
    }
    facts.insert("callers".to_string(), callers);
}

/// A file of the program read, shown as `name` in errors.
pub fn file(name: &str, path: &Path) {
    // (a program may be read twice: see `Parser::abridged`)
    if let Mode::Kept(_, files, _) = &mut *MODE.write().unwrap()
        && !files.iter().any(|(_, read)| read == path)
    {
        files.push((name.to_string(), path.to_path_buf()));
    }
}

/// The text of a file: as it is, or as the small program has it.
pub fn read(path: &Path) -> std::io::Result<String> {
    if let Mode::Given(given, _) = &*MODE.read().unwrap()
        && let Some(text) = path.canonicalize().ok().and_then(|path| given.files.get(&path))
    {
        return Ok(text.clone());
    }
    std::fs::read_to_string(path)
}

// ---------------------------------------------------------------- types that aren't written

/// Type `ty` in letters `read_type` reads; None for the few a signature that isn't written seldom has.
fn write_type(ty: &Type) -> Option<String> {
    Some(match ty {
        Type::Infer | Type::Auto | Type::Function(..) | Type::Cell(_) | Type::Trait(_) | Type::Vector(..) => return None,
        Type::Pointer(to) => format!("*{}", write_type(to)?),
        Type::Struct(name) => format!("struct {name}"),
        Type::Enum(name) => format!("enum {name}"),
        Type::Array(of, n) => format!("[{n}]{}", write_type(of)?),
        plain => plain.name(),
    })
}

fn read_type(text: &str) -> Option<Type> {
    if let Some(to) = text.strip_prefix('*') {
        return Some(Type::Pointer(Box::new(read_type(to)?)));
    }
    if let Some((n, of)) = text.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
        return Some(Type::Array(Box::new(read_type(of)?), n.parse().ok()?));
    }
    if let Some(name) = text.strip_prefix("struct ") {
        return Some(Type::Struct(name.to_string()));
    }
    if let Some(name) = text.strip_prefix("enum ") {
        return Some(Type::Enum(name.to_string()));
    }
    use Type::*;
    [Int, Float, F32, String, Char, I8, U8, Bool, I16, U16, U32, I64, U64, I128, U128, Void].into_iter().find(|ty| ty.name() == text)
}

/// The type of parameter `at` (or of the result) of function `name`, where it isn't written: as it was worked out
/// for the whole program, whose calls and code the small one hasn't.
pub fn signature(name: &str, at: Option<usize>) -> Option<Type> {
    let Mode::Given(given, _) = &*MODE.read().unwrap() else { return None };
    let mut types = given.facts.get("signatures")?.get(name)?.split(';');
    let result = types.next()?;
    read_type(match at {
        Some(at) => types.nth(at)?,
        None => result,
    })
}

/// What's worked out of the types that aren't written: each such function's signature, and what each function says of
/// others' (what it calls them with, and gives the variables and fields that all see). The code of a function made
/// again has to say the same.
pub fn settle_types(nodes: &[IRNode], types: &Types) {
    if is_off() {
        return;
    }
    let name_of = |ty: Ty| format!("{:?}", ty.resolved());
    let own = |name: &str| !crate::frontend::runtime::is_runtime(name) || crate::frontend::structs::method_parts(name).is_some();
    let kept = matches!(*MODE.read().unwrap(), Mode::Kept(..));
    let mut signatures: BTreeMap<String, String> = BTreeMap::new();
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for node in nodes {
        match node {
            IRNode::Function { name, params, return_type, .. } if own(name) && (return_type.has_holes() || params.iter().any(|(_, ty)| ty.has_holes())) => {
                let each = types.param_types(name).unwrap_or_default().into_iter();
                let all: Vec<String> = std::iter::once(types.returns(name).resolved()).chain(each).map(|ty| write_type(&ty.declared()).unwrap_or("?".to_string())).collect();
                signatures.insert(name.clone(), all.join(";"));
            }
            IRNode::VarDecl(locals) => {
                for local in locals {
                    seen.insert(local.name.clone(), name_of(types.var(&local.name)));
                }
            }
            _ => {}
        }
    }
    for ((strukt, field), ty) in types.made_fields() {
        seen.insert(format!(".{strukt}.{field}"), name_of(ty.clone()));
    }
    if !kept {
        let Mode::Given(given, _) = &*MODE.read().unwrap() else { return };
        signatures = given.facts.get("signatures").cloned().unwrap_or_default();
    }
    // what a function's code says of them
    let short: HashSet<&str> = signatures.keys().filter_map(|name| crate::frontend::structs::method_parts(name)).map(|(_, method)| method).collect();
    let open: HashSet<String> = signatures.keys().flat_map(|name| types.params_of(name).to_vec()).collect();
    let fields: HashSet<&str> = seen.keys().filter_map(|name| name.strip_prefix('.')).filter_map(|name| name.rsplit_once('.')).map(|(_, field)| field).collect();
    let made = made_again();
    let mut says: BTreeMap<String, String> = BTreeMap::new();
    for node in nodes {
        let IRNode::Function { name, body, .. } = node else { continue };
        if !own(name) || !(kept || made.contains(name)) {
            continue;
        }
        let said: std::cell::RefCell<BTreeSet<String>> = Default::default();
        let note = |what: String| drop(said.borrow_mut().replace(what));
        let of = |e: &Expr| name_of(types.of(e));
        let all = |args: &[Expr]| args.iter().map(&of).collect::<Vec<_>>().join(",");
        let global = |v: &String| open.contains(v) || seen.contains_key(v);
        let names = |e: &Expr| {
            let mut found: Vec<String> = Vec::new();
            each(e, &mut |e| match e {
                Expr::Variable(v) if global(v) => found.push(v.clone()),
                Expr::Field { field, .. } if fields.contains(field.as_str()) => found.push(format!(".{field}")),
                _ => {}
            });
            found.join(" ")
        };
        let called = |name: &String, args: &[Expr]| {
            if signatures.contains_key(name) {
                note(format!("{name}({})", all(args)));
            }
            for a in args {
                if let Expr::Literal(crate::frontend::Literal::String(f)) = a
                    && (signatures.contains_key(f) || f.starts_with("__sf_lambda"))
                    && name.starts_with('#')
                {
                    note(format!("{name} {f}"));
                }
            }
        };
        let gives = signatures.get(name).is_some();
        crate::frontend::optimize::visit(
            body,
            &mut |n| match n {
                IRNode::Call { name, args } => called(name, args),
                IRNode::Assign { name, value } if global(name) => note(format!("{name} = {}", of(value))),
                IRNode::Store { dst, value } => {
                    let into = names(dst);
                    if !into.is_empty() {
                        note(format!("{into} := {}", of(value)));
                    }
                }
                IRNode::Return(Some(value)) if gives => note(format!("return {}", of(value))),
                _ => {}
            },
            &mut |e| match e {
                Expr::Call { name, args } => called(name, args),
                Expr::Method { receiver, method, args } => {
                    let on = names(receiver);
                    if short.contains(method.as_str()) || !on.is_empty() {
                        note(format!("{on}.{method}({})", all(args)));
                    }
                }
                Expr::Unary { op: Token::Ampersand, expr } => {
                    let of = names(expr);
                    if !of.is_empty() {
                        note(format!("&{of}"));
                    }
                }
                _ => {}
            },
        );
        says.insert(name.clone(), said.into_inner().into_iter().collect::<Vec<_>>().join("\n"));
    }
    match &mut *MODE.write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => {
            facts.insert("signatures".to_string(), signatures);
            facts.insert("types".to_string(), seen);
            says.retain(|_, said| !said.is_empty());
            facts.insert("said of types".to_string(), says);
        }
        Mode::Given(given, otherwise) => {
            let none = BTreeMap::new();
            let (before, known) = (given.facts.get("said of types").unwrap_or(&none), given.facts.get("types").unwrap_or(&none));
            let more = given.changed.iter().find(|name| {
                let now = says.get(*name).map_or("", String::as_str);
                now != before.get(*name).map_or("", String::as_str) || (!signatures.is_empty() && now.contains("__sf_lambda"))
            });
            if let Some(name) = more {
                crate::fast::done(&format!("otherwise: what's said of types in {name}"));
                *otherwise = true;
            }
            // (a variable or field all see, of another type than in the whole program)
            if let Some((name, _)) = seen.iter().find(|(name, ty)| known.get(*name).is_some_and(|before| before != *ty)) {
                crate::fast::done(&format!("otherwise: the type of {name}"));
                *otherwise = true;
            }
        }
    }
}

fn made_again() -> HashSet<String> {
    match &*MODE.read().unwrap() {
        Mode::Given(given, _) => given.changed.clone(),
        _ => HashSet::default(),
    }
}

/// `f` with `e` and each expression in it.
fn each(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    for inner in crate::frontend::optimize::children(e) {
        each(inner, f);
    }
}

// ---------------------------------------------------------------- the record

/// Where a function is written in its file: its item's start (a method's: its name), the `{` of its body
/// (or the `:` before it, where it's told by its indentation), and past its end.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub name: String,
    /// its name as it's written, if it's a method
    pub method: Option<String>,
    pub start: usize,
    pub open: usize,
    pub end: usize,
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: PathBuf,
    pub size: u64,
    pub time: u128,
    pub text: String,
    pub functions: Vec<Written>,
}

pub struct Record {
    /// what the program was built with: the compiler and its options
    pub key: String,
    pub libraries: Vec<String>,
    /// how many times it was made again since it was built from the start
    pub again: usize,
    /// (the first is the program's own)
    pub files: Vec<SourceFile>,
    pub facts: Facts,
    /// the functions each part defines
    pub parts: Vec<Vec<String>>,
    /// what the runtime's object defines
    pub runtime: Vec<String>,
    /// the code of those with a number in their name (see `numbered`), as `alike` has it
    pub code: Vec<(String, u64)>,
    /// the names the program's data has
    pub data: Vec<(String, String)>,
}

/// Numbers and texts one after another: a text after how many bytes it has.
#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn number(&mut self, n: u64) {
        self.0.extend(n.to_le_bytes());
    }
    fn text(&mut self, text: &str) {
        self.number(text.len() as u64);
        self.0.extend(text.as_bytes());
    }
    fn texts(&mut self, texts: &[String]) {
        self.number(texts.len() as u64);
        texts.iter().for_each(|t| self.text(t));
    }
}

struct In<'b>(&'b [u8]);

impl<'b> In<'b> {
    fn number(&mut self) -> Option<u64> {
        let (n, rest) = self.0.split_first_chunk::<8>()?;
        self.0 = rest;
        Some(u64::from_le_bytes(*n))
    }
    fn count(&mut self) -> Option<usize> {
        // (no more things than bytes left)
        self.number().map(|n| n as usize).filter(|n| *n <= self.0.len())
    }
    fn text(&mut self) -> Option<String> {
        let size = self.count()?;
        let (text, rest) = self.0.split_at(size);
        self.0 = rest;
        String::from_utf8(text.to_vec()).ok()
    }
    fn texts(&mut self) -> Option<Vec<String>> {
        (0..self.count()?).map(|_| self.text()).collect()
    }
}

/// The folder of the record of the program `exe`.
pub fn folder(exe: &Path) -> PathBuf {
    exe.with_extension("surf-cache")
}

/// The file of a part's assembly or object (part 0 is the first; the runtime's: `None`).
pub fn part(folder: &Path, i: Option<usize>, extension: &str) -> PathBuf {
    match i {
        Some(i) => folder.join(format!("part{}.{extension}", i + 1)),
        None => folder.join(format!("runtime.{extension}")),
    }
}

impl Record {
    pub fn write(&self, folder: &Path) -> std::io::Result<()> {
        let mut out = Out::default();
        out.text(&self.key);
        out.texts(&self.libraries);
        out.number(self.again as u64);
        out.number(self.files.len() as u64);
        for f in &self.files {
            out.text(&f.path.to_string_lossy());
            out.number(f.size);
            out.number(f.time as u64);
            out.text(&f.text);
            out.number(f.functions.len() as u64);
            for w in &f.functions {
                out.text(&w.name);
                out.text(w.method.as_deref().unwrap_or_default());
                [w.start, w.open, w.end].iter().for_each(|n| out.number(*n as u64));
            }
        }
        out.number(self.facts.len() as u64);
        for (what, said) in &self.facts {
            out.text(what);
            out.number(said.len() as u64);
            for (name, value) in said {
                out.text(name);
                out.text(value);
            }
        }
        out.number(self.parts.len() as u64);
        self.parts.iter().for_each(|p| out.texts(p));
        out.texts(&self.runtime);
        out.number(self.code.len() as u64);
        for (name, code) in &self.code {
            out.text(name);
            out.number(*code);
        }
        out.number(self.data.len() as u64);
        for (name, has) in &self.data {
            out.text(name);
            out.text(has);
        }
        // (whole or not at all: written beside and then named)
        let (new, path) = (folder.join("record.new"), folder.join("record"));
        std::fs::write(&new, out.0)?;
        std::fs::rename(new, path)
    }

    /// The record in `folder`, if it's there, whole, and of a program built with `key`.
    pub fn read(folder: &Path, key: &str) -> Option<Record> {
        let bytes = std::fs::read(folder.join("record")).ok()?;
        let mut from = In(&bytes);
        if from.text()? != key {
            return None;
        }
        let (libraries, again) = (from.texts()?, from.number()? as usize);
        let files = (0..from.count()?)
            .map(|_| {
                let (path, size, time, text) = (PathBuf::from(from.text()?), from.number()?, u128::from(from.number()?), from.text()?);
                let functions = (0..from.count()?).map(|_| Some(Written { name: from.text()?, method: Some(from.text()?).filter(|m| !m.is_empty()), start: from.number()? as usize, open: from.number()? as usize, end: from.number()? as usize })).collect::<Option<_>>()?;
                Some(SourceFile { path, size, time, text, functions })
            })
            .collect::<Option<_>>()?;
        let facts = (0..from.count()?)
            .map(|_| {
                let what = from.text()?;
                let said = (0..from.count()?).map(|_| Some((from.text()?, from.text()?))).collect::<Option<_>>()?;
                Some((what, said))
            })
            .collect::<Option<_>>()?;
        let parts = (0..from.count()?).map(|_| from.texts()).collect::<Option<_>>()?;
        Some(Record { key: key.to_string(), libraries, again, files, facts, parts, runtime: from.texts()?, code: (0..from.count()?).map(|_| Some((from.text()?, from.number()?))).collect::<Option<_>>()?, data: (0..from.count()?).map(|_| Some((from.text()?, from.text()?))).collect::<Option<_>>()? })
    }
}

/// How big file `path` is and when it was last written.
pub fn state(path: &Path) -> Option<(u64, u128)> {
    let meta = std::fs::metadata(path).ok()?;
    let time = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some((meta.len(), time & u128::from(u64::MAX)))
}

// ---------------------------------------------------------------- what changed

fn in_name(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

/// The names (and words, and numbers) in `text`, wherever they are: in a string or a comment too, which costs a
/// function more in the small program at worst.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_ascii() && !in_name(c as u8)).filter(|w| !w.is_empty() && !w.as_bytes()[0].is_ascii_digit())
}

/// Where the item of the function whose name is at byte `name` of `text` starts, if all of it can be told: its
/// line starts it, and what's before it has ended (no attribute, decorator or `template` belongs to it).
fn item_start(text: &str, name: usize) -> Option<usize> {
    let start = text[..name].rfind('\n').map_or(0, |at| at + 1);
    let before = &text[start..name];
    if before.starts_with(char::is_whitespace) || !before.bytes().all(|c| in_name(c) || matches!(c, b' ' | b'*' | b'<' | b'>' | b',' | b'[' | b']')) {
        return None;
    }
    let mut above = text[..start].lines().rev().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("//"));
    match above.next() {
        None => Some(start),
        // (the end of another item, the lines of another's body, or one that's whole by itself)
        Some(line) => {
            let whole = line.ends_with(['}', ';']) || line.ends_with("*/") || (line.starts_with("#") && !line.starts_with("#[") && !line.ends_with('\\'));
            let indented = text[..start].lines().rev().find(|l| !l.trim().is_empty()).is_some_and(|l| l.starts_with([' ', '\t']));
            (whole || indented || ["import ", "from ", "use "].iter().any(|w| line.starts_with(w))).then_some(start)
        }
    }
}

/// The functions of file `text` that can be told apart from the rest of it, from what the parser found: each's
/// name, and the places (in characters) of its name, its `{` and past its `}`.
pub fn written(text: &str, found: &[(String, usize, usize, usize)]) -> Vec<Written> {
    // (characters to bytes)
    let ascii = text.is_ascii();
    let places: Vec<usize> = if ascii { Vec::new() } else { text.char_indices().map(|(at, _)| at).chain([text.len()]).collect() };
    let byte = |at: usize| if ascii { Some(at) } else { places.get(at).copied() };
    let mut out: Vec<Written> = Vec::new();
    for (i, (name, at, open, end)) in found.iter().enumerate() {
        // (the copies of a template are written in one place)
        if i > 0 && found[i - 1].1 == *at || found.get(i + 1).is_some_and(|next| next.1 == *at) {
            continue;
        }
        let of_struct = crate::frontend::structs::method_parts(name).is_some();
        let (Some(at), Some(open), Some(end)) = (byte(*at), byte(*open), byte(*end)) else { continue };
        // (as it's written there, and not one made of a macro or inside another)
        if end > text.len() || (!of_struct && !text[at..].starts_with(name.as_str())) || !(text[open..].starts_with('{') && text[..end].ends_with('}') || text[open..].starts_with(':')) || out.last().is_some_and(|last| last.end > at) {
            continue;
        }
        // (one told by its indentation: up to the next line that's no further in than it)
        let end = if text[open..].starts_with(':') {
            match lines_end(text, at, open) {
                Some(found) if found >= end => found,
                _ => continue,
            }
        } else {
            end
        };
        if of_struct {
            let word: String = text[at..open].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !word.is_empty() {
                out.push(Written { name: name.clone(), method: Some(word), start: at, open, end });
            }
        } else if let Some(start) = item_start(text, at) {
            out.push(Written { name: name.clone(), method: None, start, open, end });
        }
    }
    out
}

/// Past the last line of the body that starts after the `:` at `open` of the function whose name is at `at`: the
/// lines further in than that one's.
fn lines_end(text: &str, at: usize, open: usize) -> Option<usize> {
    let line = &text[text[..at].rfind('\n').map_or(0, |n| n + 1)..at];
    let indent = |line: &str| line.len() - line.trim_start_matches([' ', '\t']).len();
    let own = indent(line);
    let mut end = None;
    let mut from = open + text[open..].find('\n')? + 1;
    for line in text[from..].split_inclusive('\n') {
        if !line.trim().is_empty() {
            if indent(line) <= own {
                break;
            }
            end = Some(from + line.trim_end().len());
        }
        from += line.len();
    }
    end
}

/// Whether `line` is one for the preprocessor (and no comment of Python's).
fn directive(line: &str) -> bool {
    let word = line.trim_start().strip_prefix('#').map(str::trim_start);
    word.is_some_and(|w| ["define", "undef", "if", "el", "end", "include", "pragma", "line", "error", "import"].iter().any(|d| w.starts_with(d)))
}

/// Past the `}` that ends the block that `text` starts with (at its `{`).
fn block_end(text: &str) -> Option<usize> {
    let (mut depth, mut chars) = (0usize, 0usize);
    for (open, end) in crate::frontend::preprocess::braces(text)? {
        if open {
            depth += 1;
        } else {
            depth = depth.checked_sub(1)?;
        }
        if depth == 0 {
            chars = end;
            break;
        }
    }
    if chars == 0 {
        return None;
    }
    Some(if text.is_ascii() { chars } else { text.char_indices().nth(chars).map_or(text.len(), |(at, _)| at) })
}

/// Where the functions of `old` are in `text`, and which have another body: None if anything else changed.
fn compared(old: &SourceFile, text: &str) -> Option<(Vec<Written>, Vec<usize>)> {
    let (mut at, mut from) = (0, 0);
    let (mut functions, mut changed) = (Vec::with_capacity(old.functions.len()), Vec::new());
    for (i, f) in old.functions.iter().enumerate() {
        // what's before its body is the same
        let same = &old.text[from..f.open];
        if !text.get(at..)?.starts_with(same) {
            return None;
        }
        let (start, open) = (at + f.start - from, at + same.len());
        let body = &old.text[f.open..f.end];
        let lines = body.starts_with(':');
        let whole = |end: usize| if lines { lines_end(text, start, open) == Some(end) } else { true };
        let end = if text[open..].starts_with(body) && whole(open + body.len()) {
            open + body.len()
        } else {
            let end = if lines { lines_end(text, start, open)? } else { open + block_end(&text[open..])? };
            // (a line for the preprocessor may change what's after it)
            if text[open..end].lines().chain(body.lines()).any(directive) {
                return None;
            }
            changed.push(i);
            end
        };
        functions.push(Written { name: f.name.clone(), method: f.method.clone(), start, open, end });
        (at, from) = (end, f.end);
    }
    (text.get(at..)? == &old.text[from..]).then_some((functions, changed))
}

/// How a function uses the program's variables: each time one is named, with what's around it.
fn uses<'t>(text: &'t str, globals: &HashSet<&str>) -> Vec<(&'t str, String)> {
    let mut out = Vec::new();
    for name in words(text).filter(|w| globals.contains(w)) {
        let at = name.as_ptr() as usize - text.as_ptr() as usize;
        let before: String = text[..at].chars().rev().filter(|c| !c.is_whitespace()).take(2).collect();
        let after: String = text[at + name.len()..].chars().filter(|c| !c.is_whitespace()).take(2).collect();
        out.push((name, before + " " + &after));
    }
    out
}

/// What's to be done for a program that was built before.
pub enum Next {
    /// nothing in it changed
    Same,
    /// `Small`: these functions are to be made again
    Again(Small),
    /// all of it is to be made
    All,
}

/// The program that makes the changed functions.
pub struct Small {
    pub main: String,
    files: HashMap<PathBuf, String>,
    pub changed: HashSet<String>,
    pub made: HashSet<String>,
    stubs: HashSet<String>,
}

impl Record {
    /// Compares the files with the record's, which then has them as they are now.
    pub fn compare(&mut self) -> Next {
        let mut changed: HashSet<String> = HashSet::default();
        let mut globals: Option<HashSet<String>> = None;
        for i in 0..self.files.len() {
            let Some((size, time)) = state(&self.files[i].path) else { return Next::All };
            if (size, time) == (self.files[i].size, self.files[i].time) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&self.files[i].path) else { return Next::All };
            if text != self.files[i].text {
                let Some((functions, others)) = compared(&self.files[i], &text) else {
                    crate::fast::done("otherwise: outside functions");
                    return Next::All;
                };
                let globals = globals.get_or_insert_with(|| self.facts.get("globals").map(|g| g.keys().cloned().collect()).unwrap_or_default());
                let globals: HashSet<&str> = globals.iter().map(String::as_str).collect();
                let old = &self.files[i];
                for k in others {
                    // (what's known of the program's variables is so while they're used in the same way)
                    if uses(&old.text[old.functions[k].open..old.functions[k].end], &globals) != uses(&text[functions[k].open..functions[k].end], &globals) {
                        crate::fast::done("otherwise: a variable of the program");
                        return Next::All;
                    }
                    changed.insert(functions[k].name.clone());
                }
                self.files[i].functions = functions;
                self.files[i].text = text;
            }
            (self.files[i].size, self.files[i].time) = (size, time);
        }
        if changed.is_empty() {
            return Next::Same;
        }
        self.small(changed).map_or(Next::All, Next::Again)
    }

    /// The program of the functions `changed` and what they call: the others left out, their lines empty, so
    /// that the places in it are the same.
    pub fn small(&self, changed: HashSet<String>) -> Option<Small> {
        // (by their names, and by the words they're called with)
        let mut places: HashMap<&str, (usize, usize)> = HashMap::default();
        let mut called: HashMap<&str, Vec<(usize, usize)>> = HashMap::default();
        for (i, f) in self.files.iter().enumerate() {
            for (k, w) in f.functions.iter().enumerate() {
                if places.insert(&w.name, (i, k)).is_some() {
                    return None;
                }
                called.entry(w.method.as_deref().unwrap_or(&w.name)).or_default().push((i, k));
            }
        }
        let mut wanted: HashSet<(usize, usize)> = HashSet::default();
        let made: HashSet<&str> = self.parts.iter().flatten().chain(&self.runtime).map(String::as_str).collect();
        // where one that's put in place of its calls changed, so did the functions that call it
        let inline: HashSet<&str> = ["ir inline", "empty", "inline", "leaves"].iter().filter_map(|what| self.facts.get(*what)).flat_map(|said| said.keys().map(String::as_str)).collect();
        let mut again: HashSet<String> = changed.clone();
        let mut spread: Vec<String> = changed.iter().filter(|name| inline.contains(name.as_str())).cloned().collect();
        let callers = self.facts.get("callers");
        while let Some(name) = spread.pop() {
            for caller in callers.and_then(|c| c.get(&name)).into_iter().flat_map(|all| all.split_whitespace()) {
                // (called where the program's variables get their values, in a lambda, or in a function not told apart)
                if !places.contains_key(caller) {
                    crate::fast::done(&format!("otherwise: {name} is in {caller}"));
                    return None;
                }
                if again.insert(caller.to_string()) && inline.contains(caller) {
                    spread.push(caller.to_string());
                }
            }
        }
        // (one that had no code, as nothing called it or it's in place of all its calls, is made if it's called now)
        let whole = |w: &Written| again.contains(&w.name) || inline.contains(w.name.as_str()) || !made.contains(symbol(&w.name).as_str());
        let mut left: Vec<&str> = Vec::new();
        for f in &self.files {
            let mut at = 0;
            for w in &f.functions {
                left.push(&f.text[at..w.start]);
                at = w.end;
            }
            left.push(&f.text[at..]);
        }
        // (a struct's methods are all there, those that may be called without a word of it too)
        for (i, f) in self.files.iter().enumerate() {
            for (k, w) in f.functions.iter().enumerate().filter(|(_, w)| w.method.is_some()) {
                wanted.insert((i, k));
                left.push(&f.text[w.start..if whole(w) { w.end } else { w.open }]);
            }
        }
        left.extend(again.iter().map(String::as_str));
        while let Some(text) = left.pop() {
            for word in words(text) {
                for (i, k) in called.get(word).into_iter().flatten() {
                    if wanted.insert((*i, *k)) {
                        let w = &self.files[*i].functions[*k];
                        left.push(&self.files[*i].text[w.start..if whole(w) { w.end } else { w.open }]);
                    }
                }
            }
        }
        // (most of the program: no less work than all of it)
        let bodies = wanted.iter().filter(|(i, k)| whole(&self.files[*i].functions[*k])).count();
        if bodies > 20 && bodies > places.len() / 2 {
            crate::fast::done("otherwise: half of the program");
            return None;
        }
        let stubs = wanted.iter().map(|(i, k)| &self.files[*i].functions[*k]).filter(|w| !whole(w)).map(|w| w.name.clone()).collect();
        let mut files = HashMap::default();
        let mut main = String::new();
        for (i, f) in self.files.iter().enumerate() {
            let mut text = String::new();
            let mut at = 0;
            for (k, w) in f.functions.iter().enumerate() {
                let called = wanted.contains(&(i, k));
                if called && whole(w) {
                    continue;
                }
                // (what a function called needs to be is its signature)
                let from = if called { w.open } else { w.start };
                text.push_str(&f.text[at..from]);
                let lines = f.text[w.open..].starts_with(':');
                text.push_str(if !called { "" } else if lines { ": pass" } else { "{" });
                text.extend(f.text[from..w.end].bytes().filter(|c| *c == b'\n').map(char::from));
                text.push_str(if called && !lines { "}" } else { "" });
                at = w.end;
            }
            text.push_str(&f.text[at..]);
            if i == 0 {
                if places.get("main").is_some_and(|place| !wanted.contains(place)) {
                    text.push_str("\nfn main() {}\n");
                }
                main = text;
            } else {
                files.insert(f.path.clone(), text);
            }
        }
        if let Some(folder) = std::env::var_os("SURF_INC") {
            let _ = std::fs::write(Path::new(&folder).join("small.sf"), &main);
            files.iter().for_each(|(path, text)| drop(std::fs::write(Path::new(&folder).join(path.file_name().unwrap_or_default()), text)));
        }
        Some(Small { main, files, changed, made: again, stubs })
    }

    /// Compile the program `small` with `compile`, which gives its assembly and libraries. None if it can't be, or
    /// says something else of the whole program than the record.
    pub fn compile(&self, small: Small, compile: impl FnOnce(&str) -> Option<(String, Vec<String>)>) -> Option<(String, Vec<String>)> {
        *MODE.write().unwrap() = Mode::Given(Box::new(Given { facts: self.facts.clone(), changed: small.changed, made: small.made, stubs: small.stubs, files: small.files }), false);
        let made = compile(&small.main);
        match std::mem::take(&mut *MODE.write().unwrap()) {
            Mode::Given(_, false) => made,
            _ => None,
        }
    }
}

// ---------------------------------------------------------------- the new code in the old's place

/// The words of assembly, with where each starts.
fn symbols(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '@' | '?' | '.'))).filter(|w| w.len() > 1 && !w.as_bytes()[0].is_ascii_digit())
}

/// Assembly taken apart: its functions, its data and what it says of others' names.
#[derive(Default)]
struct Taken<'t> {
    functions: HashMap<&'t str, &'t str>,
    data: HashMap<&'t str, String>,
    elsewhere: HashMap<&'t str, &'t str>,
}

impl<'t> Taken<'t> {
    fn data(text: &'t str) -> HashMap<&'t str, String> {
        let top = text.find("\nsurf_text segment").map_or(text, |cut| &text[..cut + 1]);
        Taken::top(top).unwrap_or_default().data
    }

    fn top(top: &'t str) -> Option<Taken<'t>> {
        let mut out = Taken::default();
        let mut align = "";
        let mut last: Option<&str> = None;
        for line in top.lines() {
            if let Some((name, kind)) = line.strip_prefix("extrn ").and_then(|l| l.split_once(':')) {
                out.elsewhere.insert(name, kind);
            } else if line.starts_with("align ") {
                align = line;
                last = None;
            } else if line.starts_with(".data") {
                (align, last) = ("", None);
            } else if let Some((name, rest)) = line.split_once(' ').filter(|(name, rest)| !name.is_empty() && matches!(rest.get(..3), Some("db " | "dw " | "dd " | "dq "))) {
                out.data.insert(name, format!("{align}\n{name} {rest}\n"));
                (align, last) = ("", Some(name));
            } else if let Some(name) = last
                && line.starts_with(' ')
            {
                // (a list that goes on)
                out.data.get_mut(name)?.push_str(&format!("{line}\n"));
            }
        }
        Some(out)
    }

    fn of(text: &'t str) -> Option<Taken<'t>> {
        let (top, code) = text.split_once("\nsurf_text segment")?;
        let mut out = Taken::top(top)?;
        let mut from: Option<(&str, usize)> = None;
        let mut at = 0;
        for line in code.split_inclusive('\n') {
            let end = at + line.len();
            if !line.starts_with(' ') {
                let line = line.trim_end();
                if let Some(name) = line.strip_suffix(" proc") {
                    from = Some((name, at));
                } else if line.ends_with(" endp")
                    && let Some((name, start)) = from.take()
                {
                    out.functions.insert(name, &code[start..end]);
                }
            }
            at = end;
        }
        Some(out)
    }
}

/// Whether function `name` may be one the compiler makes and numbers (`sf___sf_l5Point_1`, a lambda), whose number
/// is another function's in another program.
fn numbered(name: &str) -> bool {
    name.starts_with("sf___sf_") && name.bytes().any(|c| c.is_ascii_digit())
}

/// The code of a function, the same for two that do the same: its labels numbered as they come, and what's in the
/// texts it names (as `has` tells) rather than their names.
fn alike(text: &str, has: &dyn Fn(&str) -> Option<String>) -> u64 {
    use std::hash::{Hash, Hasher};
    let labels = std::cell::RefCell::new(HashMap::default());
    let same = renamed(text, &|name| {
        if name.starts_with("label_") || name.starts_with(TRAP) {
            let mut labels = labels.borrow_mut();
            let next = labels.len();
            return Some(format!("label{}", labels.entry(name.to_string()).or_insert(next)));
        }
        if name.starts_with("lit") { has(name) } else { None }
    });
    let mut hash = std::hash::DefaultHasher::new();
    same.trim().hash(&mut hash);
    hash.finish()
}

/// `text` with each of its names that `named` has another for.
fn renamed(text: &str, named: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 16);
    let mut at = 0;
    for name in symbols(text) {
        let start = name.as_ptr() as usize - text.as_ptr() as usize;
        if let Some(other) = named(name) {
            out.push_str(&text[at..start]);
            out.push_str(&other);
            at = start + name.len();
        }
    }
    out.push_str(&text[at..]);
    out
}

impl Record {
    /// Puts the code of the functions `changed` (as assembly names them), made in the small program `asm`, in the
    /// place of the old in the parts of `folder`: which parts are other than before, with their text. None if it
    /// needs something the program doesn't have and that can't be added.
    pub fn put(&mut self, folder: &Path, asm: &str, changed: &[String], stubs: &[String]) -> Option<Vec<(usize, String)>> {
        let (own, runtime) = crate::toolchain::split_runtime(asm);
        let (mut own, mut runtime) = (Taken::of(own)?, runtime.and_then(Taken::of).unwrap_or_default());
        // (those without their bodies have no code of their own)
        for name in stubs {
            own.functions.remove(name.as_str());
            runtime.functions.remove(name.as_str());
        }
        let owner: HashMap<&str, usize> = self.parts.iter().chain([&self.runtime]).enumerate().flat_map(|(i, names)| names.iter().map(move |name| (name.as_str(), i))).collect();
        let known: HashSet<&str> = owner.keys().copied().collect();
        // (data is the program's if it has the same bytes; a number of the compiler's own, as in `lit5`, may be another's)
        let data: HashMap<&str, &str> = self.data.iter().map(|(name, has)| (name.as_str(), has.as_str())).collect();
        let same: HashMap<&str, &str> = self.data.iter().filter(|(name, _)| name.starts_with("lit")).map(|(name, has)| (has.as_str(), name.as_str())).collect();
        let none = BTreeMap::new();
        let globals = self.facts.get("globals").unwrap_or(&none);
        let has = |name: &str| own.data.get(name).map(|text| contents(text));
        let code_of: HashMap<&str, u64> = self.code.iter().map(|(name, code)| (name.as_str(), *code)).collect();
        // the name the program has data `name` by, if it has it
        let shared = |name: &str| -> Option<String> {
            let global = name.strip_prefix("sf___sf_g_").is_some_and(|g| globals.contains_key(g));
            if global && data.contains_key(name) {
                return Some(name.to_string());
            }
            let has = has(name)?;
            if data.get(name) == Some(&has.as_str()) {
                return Some(name.to_string());
            }
            same.get(has.as_str()).filter(|_| name.starts_with("lit")).map(|other| other.to_string())
        };
        let mut parts: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
        for name in changed {
            // (one the program never calls has no code)
            let Some(part) = owner.get(name.as_str()) else { continue };
            parts.entry(*part).or_default().push(name);
        }
        // the numbered functions that are the program's too: the same code, and so in all they call and name
        let code_here = |name: &str| own.functions.get(name).or_else(|| runtime.functions.get(name)).copied();
        let mut same_code: HashSet<&str> = own.functions.iter().chain(&runtime.functions).filter(|(name, _)| numbered(name) && !changed.iter().any(|c| c == *name)).filter(|(name, text)| code_of.get(*name) == Some(&alike(text, &has))).map(|(name, _)| *name).collect();
        loop {
            let other: Vec<&str> = same_code
                .iter()
                .copied()
                .filter(|name| {
                    let text = code_here(name).unwrap_or_default();
                    symbols(text).any(|s| if own.data.contains_key(s) { shared(s).is_none() } else { numbered(s) && code_here(s).is_some() && !changed.iter().any(|c| c == s) && !same_code.contains(s) })
                })
                .collect();
            if other.is_empty() {
                break;
            }
            same_code.retain(|name| !other.contains(name));
        }
        self.again += 1;
        let again = self.again;
        // (the runtime's after them)
        let count = self.parts.len();
        let read = |i: usize| std::fs::read_to_string(part(folder, (i < count).then_some(i), "asm")).ok();
        let mut texts: BTreeMap<usize, String> = BTreeMap::new();
        // the places where a check failed stops the program: a row for each in the first part's table
        let traps: HashMap<&str, &str> = own.data.get(TRAPS).map(|t| rows(t).collect()).unwrap_or_default();
        let (mut gone, mut come) = (HashSet::default(), Vec::new());
        for (i, names) in parts {
            let mut text = read(i)?;
            for name in names {
                // what goes with it: what has a number of the small program's, and what the program hasn't had
                let mut code = String::new();
                let mut data = String::new();
                let mut imports: BTreeSet<(String, String)> = BTreeSet::new();
                let mut left = vec![name];
                let mut done: HashSet<&str> = HashSet::from_iter([name]);
                let apart = |other: &str| {
                    if other == name {
                        false
                    } else if own.data.contains_key(other) {
                        shared(other).is_none()
                    } else if !known.contains(other) {
                        true
                    } else if changed.iter().any(|c| c == other) || !numbered(other) {
                        false
                    } else {
                        code_here(other).is_some() && !same_code.contains(other)
                    }
                };
                let new_name = |other: &str| -> Option<String> {
                    if other.starts_with("label_") || other.starts_with(TRAP) {
                        return Some(format!("{other}_{again}_{name}"));
                    }
                    let here = own.functions.contains_key(other) || runtime.functions.contains_key(other) || own.data.contains_key(other);
                    if own.data.contains_key(other)
                        && let Some(theirs) = shared(other)
                    {
                        return (theirs != other).then_some(theirs);
                    }
                    (here && apart(other)).then(|| format!("{other}_{again}_{name}"))
                };
                while let Some(next) = left.pop() {
                    let written = match own.functions.get(next).or_else(|| runtime.functions.get(next)) {
                        Some(text) => {
                            code.push_str(&renamed(text, &new_name));
                            code.push('\n');
                            *text
                        }
                        None => {
                            let written = own.data.get(next)?;
                            // (one of the program's variables not known: something's amiss)
                            if next.strip_prefix("sf___sf_g_").is_some_and(|g| globals.contains_key(g)) {
                                return None;
                            }
                            data.push_str(&renamed(written, &new_name));
                            written
                        }
                    };
                    let trapped: Vec<&str> = written.lines().filter_map(|line| line.strip_suffix("::")).filter(|label| label.starts_with(TRAP)).collect();
                    for label in &trapped {
                        let row = traps.get(label)?;
                        come.push((i, renamed(label, &new_name), renamed(row, &new_name)));
                    }
                    let trap_names = trapped.iter().flat_map(|label| symbols(traps[label]));
                    for other in symbols(written).chain(trap_names).filter(|other| !other.starts_with("label_") && !other.starts_with(TRAP)) {
                        let here = own.functions.contains_key(other) || runtime.functions.contains_key(other) || own.data.contains_key(other);
                        if here && apart(other) {
                            if done.insert(other) {
                                left.push(other);
                            }
                        } else if here {
                            match shared(other) {
                                Some(theirs) => imports.insert((theirs, "byte".to_string())),
                                None => imports.insert((other.to_string(), "proc".to_string())),
                            };
                        } else if let Some(kind) = own.elsewhere.get(other).or_else(|| runtime.elsewhere.get(other)) {
                            imports.insert((other.to_string(), kind.to_string()));
                        } else if known.contains(other) {
                            // (one that's here without its code)
                            imports.insert((other.to_string(), "proc".to_string()));
                        }
                    }
                }
                text = replaced(&text, name, &code, &data, &imports, &mut gone)?;
            }
            texts.insert(i, text);
        }
        if !gone.is_empty() || !come.is_empty() {
            if let std::collections::btree_map::Entry::Vacant(first) = texts.entry(0) {
                first.insert(read(0)?);
            }
            for (i, text) in &mut texts {
                *text = with_traps(text, *i, &gone, &come)?;
            }
        }
        Some(texts.into_iter().collect())
    }
}

/// The table of the places a failed check stops the program at (see `CodeGen::traps_table`), and what those places'
/// names start with.
const TRAPS: &str = "sf___sf_traps";
const TRAP: &str = "__sf_trap_";

/// The rows of that table: each's place, and the row.
fn rows(table: &str) -> impl Iterator<Item = (&str, &str)> {
    table.lines().filter_map(|line| line.split_once("dq ")).filter_map(|(_, row)| Some((row.split_once(',')?.0, row)))
}

/// Part `i`'s `text` with the trap places `gone` no longer in its table and declarations, and `come` (the part each's
/// in, its name and its row) in them.
fn with_traps(text: &str, i: usize, gone: &HashSet<String>, come: &[(usize, String, String)]) -> Option<String> {
    let cut = text.find("\nsurf_text segment")? + 1;
    let mut new = String::with_capacity(text.len() + come.len() * 128);
    let declared = |new: &mut String| {
        for (at, label, _) in come {
            if *at == i {
                new.push_str(&format!("public {label}\n"));
            } else if i == 0 {
                new.push_str(&format!("extrn {label}:proc\n"));
            }
        }
    };
    let mut table = false;
    let mut head = true;
    for line in text[..cut].split_inclusive('\n') {
        let plain = line.trim_end();
        let name = plain.strip_prefix("public ").or_else(|| plain.strip_prefix("extrn ")).map(|l| l.trim_end_matches(":proc"));
        if name.is_some_and(|name| gone.contains(name)) {
            continue;
        }
        if let Some(rest) = plain.strip_prefix(TRAPS).and_then(|rest| rest.strip_prefix(" dq ")) {
            // (the new rows first)
            table = true;
            new.push_str(TRAPS);
            new.push(' ');
            come.iter().for_each(|(_, _, row)| new.push_str(&format!("dq {row}\n    ")));
            if rest.split_once(',').is_some_and(|(label, _)| gone.contains(label)) {
                new.push('\n');
            } else {
                new.push_str(&format!("dq {rest}\n"));
            }
            continue;
        }
        if table {
            if let Some((_, row)) = line.split_once("dq ") {
                if row.split_once(',').is_some_and(|(label, _)| gone.contains(label)) {
                    continue;
                }
            } else if !plain.is_empty() {
                table = false;
            }
        }
        new.push_str(line);
        if head && plain.is_empty() {
            declared(&mut new);
            head = false;
        }
    }
    new.push_str(&text[cut..]);
    Some(new)
}

/// A part's `text` with `code` in the place of function `name`'s (and of what went with that), `data` in the place
/// of its data, and `imports` declared that aren't yet; `gone` gets the trap places that were in the old code.
fn replaced(text: &str, name: &str, code: &str, data: &str, imports: &BTreeSet<(String, String)>, gone: &mut HashSet<String>) -> Option<String> {
    const SECTION: &str = "\nsurf_text segment";
    let cut = text.find(SECTION)?;
    let (mut top, body) = (text[..cut + 1].to_string(), &text[cut + 1..]);
    // (its data: between two lines that say so)
    let (from, to) = (format!("; data of {name}\n"), format!("; end of data of {name}\n"));
    if let Some(start) = top.find(&from) {
        let end = top[start..].find(&to)? + start + to.len();
        top.replace_range(start..end, "");
    }
    if !data.is_empty() {
        top.push_str(&format!("{from}.data\n{data}{to}"));
    }
    let first = format!("\n{name} proc\n");
    let start = body.find(&first)? + 1;
    let after = format!("; end of {name}\n");
    let last = format!("\n{name} endp\n");
    let mut end = start + body[start..].find(&last)? + last.len();
    let rest = body[end..].trim_start_matches('\n');
    if let Some(more) = rest.strip_prefix(&format!("; with {name}\n")) {
        let skipped = body.len() - more.len();
        end = skipped + more.find(&after)? + after.len();
    }
    gone.extend(body[start..end].lines().filter_map(|line| line.strip_suffix("::")).filter(|label| label.starts_with(TRAP)).map(str::to_string));
    // (its own code comes first)
    let own_end = code.find(&last)? + last.len();
    let (own, with) = code.split_at(own_end);
    let mut new = String::with_capacity(text.len() + code.len());
    let declared: HashSet<&str> = top.lines().filter_map(|l| l.strip_prefix("extrn ").and_then(|l| l.split_once(':')).map(|(n, _)| n)).collect();
    let has = |other: &str| body.contains(&format!("\n{other} proc\n")) || top.contains(&format!("\n{other} d"));
    let more: Vec<String> = imports.iter().filter(|(other, _)| !declared.contains(other.as_str()) && !has(other)).map(|(other, kind)| format!("extrn {other}:{kind}\n")).collect();
    let at = top.find("\n\n")? + 2;
    new.push_str(&top[..at]);
    more.iter().for_each(|line| new.push_str(line));
    new.push_str(&top[at..]);
    new.push_str(&body[..start]);
    new.push_str(own);
    if !with.trim().is_empty() {
        new.push_str(&format!("; with {name}\n{}\n{after}", with.trim_matches('\n')));
    }
    new.push_str(&body[end..]);
    Some(new)
}

/// What data `text` is, without its name: how it's aligned and its bytes.
fn contents(text: &str) -> String {
    let (align, rest) = text.split_once('\n').unwrap_or(("", text));
    format!("{align} {}", rest.split_once(' ').map_or(rest, |(_, has)| has))
}

/// The names of the functions part `text` defines, and its data (see `contents`).
pub fn defined(text: &str) -> (Vec<String>, Vec<(String, String)>) {
    let mut functions = Vec::new();
    let data = Taken::data(text).into_iter().map(|(name, has)| (name.to_string(), contents(&has))).collect();
    for line in text.lines() {
        if line.starts_with(' ') {
            continue;
        }
        if let Some(name) = line.strip_suffix(" proc") {
            functions.push(name.to_string());
        }
    }
    (functions, data)
}

// ---------------------------------------------------------------- building

/// Keep the record of a program just built from `main`, with `key`: `texts` are its parts' assembly and
/// `objects` their objects (which go to the record's folder), then the runtime's. Whether there is one now.
pub fn record(exe: &Path, main: &Path, key: &str, libraries: &[String], texts: &[String], runtime: &str, objects: &[PathBuf]) -> Option<()> {
    let (facts, read, found) = kept()?;
    let folder = folder(exe);
    std::fs::create_dir_all(&folder).ok()?;
    let _ = std::fs::remove_file(folder.join("record"));
    let (first, others) = found.split_first()?;
    let mut files = Vec::with_capacity(found.len());
    let mut add = |path: PathBuf, functions: &[(String, usize, usize, usize)]| {
        let (size, time) = state(&path)?;
        let text = std::fs::read_to_string(&path).ok()?;
        let mut functions = written(&text, functions);
        // (but those whose types weren't written and can't be told)
        functions.retain(|w| facts.get("signatures").and_then(|s| s.get(&w.name)).is_none_or(|types| !types.contains('?')));
        files.push(SourceFile { path, size, time, text, functions });
        Some(())
    };
    add(main.canonicalize().ok()?, &first.1)?;
    for (name, path) in read {
        // (the files Surf's own libraries are have no paths; one read twice under a name can't be told)
        let mut same = others.iter().filter(|(shown, _)| *shown == name);
        let (_, functions) = same.next()?;
        if same.next().is_some() {
            return None;
        }
        add(path, functions)?;
    }
    let count = texts.len();
    let made = crate::fast::abreast(count + 1, |i| {
        let which = (i < count).then_some(i);
        let text = which.map_or(runtime, |i| &texts[i]);
        std::fs::write(part(&folder, which, "asm"), text).ok()?;
        std::fs::copy(objects.get(i)?, part(&folder, which, "obj")).ok()?;
        Some(defined(text))
    });
    let mut parts = Vec::with_capacity(count);
    let mut data = Vec::new();
    for names in made {
        let (functions, more) = names?;
        parts.push(functions);
        data.extend(more);
    }
    let names: HashMap<&str, &str> = data.iter().map(|(name, has)| (name.as_str(), has.as_str())).collect();
    let code = crate::fast::abreast(count + 1, |i| {
        let taken = Taken::of(texts.get(i).map_or(runtime, String::as_str)).unwrap_or_default();
        taken.functions.iter().filter(|(name, _)| numbered(name)).map(|(name, text)| (name.to_string(), alike(text, &|lit| names.get(lit).map(|has| has.to_string())))).collect::<Vec<_>>()
    });
    let code = code.into_iter().flatten().collect();
    let runtime = parts.pop()?;
    let record = Record { key: key.to_string(), libraries: libraries.to_vec(), again: 0, files, facts, parts, runtime, code, data };
    record.write(&folder).ok()?;
    built(&folder, exe)
}

/// Note the program `exe` as the one the record in `folder` is of.
fn built(folder: &Path, exe: &Path) -> Option<()> {
    let (size, time) = state(exe)?;
    std::fs::write(folder.join("program"), format!("{size} {time}")).ok()
}

/// Make the program `exe` again after a change, if it has a record with `key` and the change is one that can be:
/// `compile` compiles the small program. How many functions were made again; None if it's all to be built.
pub fn again(exe: &Path, key: &str, compile: impl FnOnce(&str) -> Option<(String, Vec<String>)>, link: impl FnOnce(&[PathBuf], &[String]) -> Option<()>) -> Option<usize> {
    let folder = folder(exe);
    let mut record = Record::read(&folder, key)?;
    crate::fast::done("again: record read");
    let next = record.compare();
    crate::fast::done("again: files compared");
    let mut count = 0;
    let mut texts = Vec::new();
    match next {
        Next::All => return None,
        Next::Same => {
            let program = std::fs::read_to_string(folder.join("program")).unwrap_or_default();
            if state(exe).is_some_and(|(size, time)| program == format!("{size} {time}")) {
                return Some(0);
            }
        }
        Next::Again(small) => {
            count = small.changed.len();
            let changed: Vec<String> = small.made.iter().map(|name| symbol(name)).collect();
            let stubs: Vec<String> = small.stubs.iter().map(|name| symbol(name)).collect();
            let (asm, libraries) = record.compile(small, compile)?;
            crate::fast::done("again: compiled");
            texts = record.put(&folder, &asm, &changed, &stubs)?;
            for library in libraries {
                if !record.libraries.contains(&library) {
                    record.libraries.push(library);
                }
            }
            crate::fast::done("again: code put in place");
        }
    }
    // (from here on the record is of neither the old nor the new until it's written)
    let made = crate::fast::abreast(texts.len(), |i| crate::assembler::assemble(&texts[i].1).ok());
    let made: Vec<Vec<u8>> = made.into_iter().collect::<Option<_>>()?;
    crate::fast::done("again: assembled");
    let _ = std::fs::remove_file(folder.join("record"));
    for ((i, text), object) in texts.iter().zip(&made) {
        let which = (*i < record.parts.len()).then_some(*i);
        std::fs::write(part(&folder, which, "asm"), text).ok()?;
        std::fs::write(part(&folder, which, "obj"), object).ok()?;
        let names = defined(text).0;
        match which {
            Some(i) => record.parts[i] = names,
            None => record.runtime = names,
        }
    }
    let objects: Vec<PathBuf> = (0..record.parts.len()).map(Some).chain([None]).map(|i| part(&folder, i, "obj")).collect();
    crate::fast::done("again: parts written");
    link(&objects, &record.libraries)?;
    crate::fast::done("again: linked");
    record.write(&folder).ok()?;
    built(&folder, exe)?;
    crate::fast::done("again: record written");
    Some(count)
}

/// The name of function `name` in 64-bit MASM assembly.
fn symbol(name: &str) -> String {
    crate::backend::dialect::Dialect::new(crate::backend::Backend::MASM32.syntax(), crate::Target::WINDOWS_X64, crate::Format::Object).function_symbol(name)
}
