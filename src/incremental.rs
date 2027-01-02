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
use std::sync::atomic::{AtomicBool, Ordering};

use crate::fast::{HashMap, HashSet};
use crate::frontend::names::Name;
use crate::practice::{PROGRAMS, of};
use crate::frontend::types::{Ty, Types};
use crate::frontend::{Expr, IRNode, Token, Type};

// ---------------------------------------------------------------- what's known of the whole program

/// What the code of the functions takes for granted of the whole program: names, and what's said of each.
pub type Facts = BTreeMap<String, BTreeMap<String, String>>;

/// Those of a record: read where they are in its file, whose names are in order.
#[derive(Default, Clone)]
pub struct Saved {
    bytes: std::sync::Arc<Vec<u8>>,
    /// where each kind's are: its names' places, and how many
    kinds: HashMap<String, (usize, usize)>,
}

/// What's said of each name of one kind (see `Saved`).
#[derive(Clone, Copy, Default)]
struct Said<'s> {
    bytes: &'s [u8],
    places: usize,
    count: usize,
}

impl Saved {
    /// `facts` as the bytes of a file.
    fn bytes(facts: &Facts) -> Vec<u8> {
        let mut out = Out::default();
        out.number(facts.len() as u64);
        for (kind, said) in facts {
            out.text(kind);
            out.number(said.len() as u64);
            let mut at = out.0.len() + 8 + 8 * said.len();
            let places = said.iter().map(|(name, value)| {
                at += 16 + name.len() + value.len();
                at - 16 - name.len() - value.len()
            });
            let places: Vec<usize> = places.collect();
            out.number(at as u64);
            places.iter().for_each(|at| out.number(*at as u64));
            for (name, value) in said {
                out.text(name);
                out.text(value);
            }
        }
        out.0
    }

    fn read(bytes: Vec<u8>) -> Option<Saved> {
        let mut kinds = HashMap::default();
        let mut from = In(&bytes);
        for _ in 0..from.count()? {
            let (kind, count, end) = (from.text()?, from.count()?, from.number()? as usize);
            kinds.insert(kind, (bytes.len() - from.0.len(), count));
            from.0 = bytes.get(end..)?;
        }
        Some(Saved { bytes: std::sync::Arc::new(bytes), kinds })
    }

    fn of(&self, kind: &str) -> Said<'_> {
        self.kinds.get(kind).map_or(Said::default(), |(places, count)| Said { bytes: &self.bytes, places: *places, count: *count })
    }

    fn get(&self, kind: &str, name: &str) -> Option<&str> {
        self.of(kind).get(name)
    }

    fn has(&self, kind: &str, name: &str) -> bool {
        self.get(kind, name).is_some()
    }
}

impl<'s> Said<'s> {
    fn at(self, i: usize) -> (&'s str, &'s str) {
        let number = |at: usize| self.bytes.get(at..at + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().expect("8 bytes")) as usize);
        let text = |at: usize| (self.bytes.get(at + 8..at + 8 + number(at)).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or_default(), at + 8 + number(at));
        let (name, next) = text(number(self.places + 8 * i));
        (name, text(next).0)
    }
    fn get(self, name: &str) -> Option<&'s str> {
        let (mut from, mut to) = (0, self.count);
        while from < to {
            let middle = (from + to) / 2;
            let (found, value) = self.at(middle);
            match found.cmp(name) {
                std::cmp::Ordering::Equal => return Some(value),
                std::cmp::Ordering::Less => from = middle + 1,
                std::cmp::Ordering::Greater => to = middle,
            }
        }
        None
    }
    fn iter(self) -> impl Iterator<Item = (&'s str, &'s str)> {
        (0..self.count).map(move |i| self.at(i))
    }
}

#[derive(Default)]
struct Given {
    facts: Saved,
    /// the functions whose code changed, as written or by another's put in it early (see `Record::small`)
    changed: HashSet<String>,
    /// those and the ones they're put in place of a call in: made again
    made: HashSet<String>,
    /// what's new of those made: what they call, and whose code is in theirs (see `Record::since`)
    since: Facts,
    /// those only called, without their bodies
    stubs: HashSet<String>,
    /// the functions the program has code of, as assembly names them: the runtime's object's, and of the others
    /// those in the small program
    there: HashSet<String>,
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

/// (of the program at hand: see `practice::of`)
static MODE: [RwLock<Mode>; PROGRAMS] = [const { RwLock::new(Mode::Off) }; PROGRAMS];
/// Whether it's another than `Off`: asked for by every thread again and again, where a lock would go from one to the next.
static ON: [AtomicBool; PROGRAMS] = [const { AtomicBool::new(false) }; PROGRAMS];

/// The program at hand is made with what `mode` says from here on; what it was before.
fn set(mode: Mode) -> Mode {
    let (on, mut now) = (!matches!(mode, Mode::Off), of(&MODE).write().unwrap());
    of(&ON).store(on, Ordering::Release);
    std::mem::replace(&mut *now, mode)
}

fn is_on() -> bool {
    of(&ON).load(Ordering::Acquire)
}

/// Whose code is in whose (or was looked at to make it), as made in each way: the functions' names, and theirs.
type Looks = HashMap<(usize, usize), Vec<(Name, BTreeSet<Name>)>>;
static LOOKS: std::sync::Mutex<Option<Looks>> = std::sync::Mutex::new(None);

/// The functions made in `way`, each with those whose bodies its code comes from too.
pub fn looks(way: (usize, usize), all: Vec<(Name, BTreeSet<Name>)>) {
    if !is_off() {
        LOOKS.lock().unwrap().get_or_insert_default().insert(way, all);
    }
}

/// Whether a program is being made from a record.
pub fn is_given() -> bool {
    is_on() && matches!(&*of(&MODE).read().unwrap(), Mode::Given(..))
}

/// The functions the program has once it's optimized: another's calls may all have its code in their place.
pub fn left(nodes: &[IRNode]) {
    if let Mode::Kept(facts, ..) = &mut *of(&MODE).write().unwrap() {
        facts.insert("left".to_string(), nodes.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some((name.to_string(), String::new())) } else { None }).collect());
    }
}

/// Whether functions of the runtime are being lowered, apart from the program (see `aside`).
static ASIDE: AtomicBool = AtomicBool::new(false);

/// `work` done with nothing kept in the record, nor asked of it: what's found of the runtime's functions on their own is the
/// same in every program.
pub fn aside<T>(work: impl FnOnce() -> T) -> T {
    // (compiled by itself, where several programs may be at once, there's no record)
    let recorded = !is_off();
    if recorded {
        ASIDE.store(true, Ordering::Relaxed);
    }
    let done = work();
    if recorded {
        ASIDE.store(false, Ordering::Relaxed);
    }
    done
}

pub fn is_off() -> bool {
    !is_on() || ASIDE.load(Ordering::Relaxed)
}

/// Start to keep the facts and files of a build.
pub fn keep() {
    set(Mode::Kept(Facts::default(), Vec::new(), Vec::new()));
}

/// A file as the parser had it: the name shown, and its functions (see `written`).
pub type Found = (String, Vec<(String, usize, usize, usize)>);

/// What the parser found: where each function is written, and the program's variables.
pub fn parsed<'n>(sources: &crate::diagnostics::Sources, written: &[(Name, usize, usize, usize)], globals: impl Iterator<Item = &'n Name>) {
    if let Mode::Kept(facts, _, found) = &mut *of(&MODE).write().unwrap() {
        *found = sources.files.iter().map(|f| (f.name.clone(), Vec::new())).collect();
        for (name, at, open, end) in written {
            if let Some(i) = sources.files.iter().position(|f| (f.start..f.end).contains(at)) {
                let start = sources.files[i].start;
                found[i].1.push((name.to_string(), at - start, open - start, end - start));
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
    match set(Mode::Off) {
        Mode::Kept(facts, files, found) => Some((facts, files, found)),
        _ => None,
    }
}

/// The functions that are made though nothing in the small program calls them.
pub fn roots() -> Vec<String> {
    match &*of(&MODE).read().unwrap() {
        Mode::Given(given, _) => given.made.iter().cloned().collect(),
        _ => Vec::new(),
    }
}

/// A fact about functions, `what`: what's said of each named in `now`. It's kept, or made what the record says:
/// of a function made again it must be the same (others' code was made knowing it); of the others, the small
/// program may not show it all. `more`: the small program may only say what the record does.
fn settle_all(what: &str, now: BTreeMap<String, String>, more: bool) -> BTreeMap<String, String> {
    let mut mode = of(&MODE).write().unwrap();
    match &mut *mode {
        Mode::Off => now,
        Mode::Kept(facts, ..) => {
            facts.insert(what.to_string(), now.clone());
            now
        }
        Mode::Given(given, otherwise) => {
            let (known, before) = (given.facts.of("functions"), given.facts.of(what));
            if more {
                // (a call that reads the result of a function that was made to give none)
                if let Some((name, _)) = now.iter().find(|(name, _)| known.get(name).is_some() && given.facts.has("left", name) && before.get(name).is_none()) {
                    crate::fast::done(&format!("otherwise: {what} {name}"));
                    *otherwise = true;
                }
            } else if let Some(name) = given.changed.iter().filter(|name| given.facts.has("left", name)).find(|name| now.get(*name).map(String::as_str) != before.get(name)) {
                crate::fast::done(&format!("otherwise: {what} {name}"));
                if std::env::var_os("SURF_INC").is_some() {
                    eprintln!("{:?} {:?}", now.get(name), before.get(name));
                }
                *otherwise = true;
            }
            // (only what the small program names is asked for)
            let names: BTreeSet<&String> = now.keys().chain(&given.stubs).chain(&given.made).collect();
            let of = |name: &String| if known.get(name).is_some() && given.facts.has("left", name) { before.get(name).map(str::to_string) } else { now.get(name).cloned() };
            names.into_iter().filter_map(|name| Some((name.clone(), of(name)?))).collect()
        }
    }
}

/// See `settle_all`: names something is said of in the whole program (the functions whose results are read).
pub fn settle_names(what: &str, now: HashSet<Name>) -> HashSet<Name> {
    if is_off() {
        return now;
    }
    settle_all(what, now.into_iter().map(|name| (name.to_string(), String::new())).collect(), true).into_keys().map(Name::from).collect()
}

/// See `settle_all`: functions for which something holds, by their own code.
pub fn settle_functions(what: &str, now: HashSet<Name>) -> HashSet<Name> {
    if is_off() {
        return now;
    }
    settle_all(what, now.into_iter().map(|name| (name.to_string(), String::new())).collect(), false).into_keys().map(Name::from).collect()
}

/// See `settle_all`: a number for each parameter of a function, by its own code.
pub fn settle_params(what: &str, now: HashMap<Name, Vec<u8>>) -> HashMap<Name, Vec<u8>> {
    if is_off() {
        return now;
    }
    let written = now.into_iter().map(|(name, each)| (name.to_string(), each.iter().map(|n| char::from(b'0' + n)).collect())).collect();
    settle_all(what, written, false).into_iter().map(|(name, each)| (name.into(), each.bytes().map(|n| n - b'0').collect())).collect()
}

/// See `settle_params`.
pub fn settle_flags(what: &str, now: HashMap<Name, Vec<bool>>) -> HashMap<Name, Vec<bool>> {
    if is_off() {
        return now;
    }
    let numbers = now.into_iter().map(|(name, each)| (name, each.into_iter().map(u8::from).collect())).collect();
    settle_params(what, numbers).into_iter().map(|(name, each)| (name, each.into_iter().map(|n| n != 0).collect())).collect()
}

/// A fact about the whole program as bits, each something that is so somewhere in it: the small program may
/// have no other.
pub fn settle_bits(what: &str, now: u64) -> u64 {
    if is_off() {
        return now;
    }
    let mut mode = of(&MODE).write().unwrap();
    match &mut *mode {
        Mode::Off => now,
        Mode::Kept(facts, ..) => {
            facts.entry("program".to_string()).or_default().insert(what.to_string(), now.to_string());
            now
        }
        Mode::Given(given, otherwise) => {
            let before = given.facts.get("program", what).and_then(|n| n.parse().ok()).unwrap_or(0);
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
    is_on() && matches!(&*of(&MODE).read().unwrap(), Mode::Given(given, _) if given.stubs.contains(name))
}

/// Whether what's made of a function of program `nodes` may hang on all of its callers: nothing is built again from a
/// record of it. (There's none of a small one, see `main::build`: that's settled here.)
pub fn is_alone(nodes: &[crate::frontend::IRNode]) -> bool {
    fn count(nodes: &[crate::frontend::IRNode]) -> usize {
        use crate::frontend::IRNode;
        nodes.iter().map(|n| 1 + match n {
            IRNode::Function { body, .. } => count(body),
            IRNode::If { then_branch, else_branch, .. } => count(then_branch) + else_branch.as_ref().map_or(0, |b| count(b)),
            IRNode::Loop { body, step, .. } => count(body) + count(step),
            _ => 0,
        }).sum()
    }
    let mut mode = of(&MODE).write().unwrap();
    if matches!(&*mode, Mode::Kept(..)) && std::env::var_os("SURF_RECORD").is_none() && count(nodes) < 6000 {
        *mode = Mode::Off;
    }
    matches!(&*mode, Mode::Off)
}

/// Whether a program with the assembly `asm` is kept to be built again from, each function in it as it was made; None
/// for a small program with those made again.
pub fn is_kept_whole(asm: &str) -> Option<bool> {
    match &*of(&MODE).read().unwrap() {
        Mode::Off => Some(false),
        Mode::Kept(..) => Some(crate::toolchain::is_big(crate::toolchain::split_runtime(asm).0) || std::env::var_os("SURF_RECORD").is_some()),
        Mode::Given(..) => None,
    }
}

/// What the record says, as `what`, of function `name`, which has no body here.
pub fn of_stub(what: &str, name: &str) -> Option<String> {
    match &*of(&MODE).read().unwrap() {
        Mode::Given(given, _) if given.stubs.contains(name) => Some(given.facts.get(what, name).unwrap_or_default().to_string()),
        _ => None,
    }
}

/// See `of_stub`: a number for each parameter.
pub fn params_of_stub(what: &str, name: &str) -> Option<Vec<u8>> {
    of_stub(what, name).map(|each| each.bytes().map(|n| n - b'0').collect())
}

/// The functions put in place of their calls: those the record says are, of the functions the whole program has. A
/// changed one that wasn't stays a function, as its callers aren't made again.
pub fn settle_inline<V>(what: &str, mut now: HashMap<Name, V>) -> HashMap<Name, V> {
    match &mut *of(&MODE).write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => facts.entry(what.to_string()).or_default().extend(now.keys().map(|name| (name.to_string(), String::new()))),
        Mode::Given(given, _) => {
            now.retain(|name, _| !given.stubs.contains(name.as_str()) && (!given.facts.has("functions", name) || given.facts.has(what, name)));
        }
    }
    now
}

/// As `settle_inline`, those put in place of their calls in one function, by (that, the function).
pub fn settle_leaves<V>(now: &mut HashMap<(Name, Name), V>) {
    match &mut *of(&MODE).write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => facts.entry("leaves".to_string()).or_default().extend(now.keys().map(|(_, name)| (name.to_string(), String::new()))),
        Mode::Given(given, _) => {
            now.retain(|(_, name), _| !given.stubs.contains(name.as_str()) && given.facts.has("leaves", name));
        }
    }
}

/// Whether the program has the code of function `name`, the runtime's or a library's, and it's in place of no call:
/// a small program needs none of what's in it, and has it as a stub from here on.
pub fn is_saved(name: &str) -> bool {
    if is_off() || name.ends_with(|c: char| c.is_ascii_digit()) || name.contains("__sf_lambda") {
        return false;
    }
    let Mode::Given(given, _) = &mut *of(&MODE).write().unwrap() else { return false };
    if given.made.contains(name) || !crate::frontend::runtime::is_runtime(name) || !given.there.contains(&symbol(name)) || !given.facts.has("functions", name) {
        return false;
    }
    // (math functions are made for two kinds of CPU: see `by_cpu`)
    use crate::frontend::runtime::{ANY, FUSED};
    let placed = |name: &str| INLINE.iter().any(|what| given.facts.has(what, name));
    if placed(name) || placed(&format!("{name}{FUSED}")) || placed(&format!("{name}{ANY}")) {
        return false;
    }
    given.stubs.insert(name.to_string());
    true
}

/// Whether function `name` needs no code here: the program has it, or it has no body.
pub fn has_code(name: &str) -> bool {
    match &*of(&MODE).read().unwrap() {
        Mode::Given(given, _) => given.stubs.contains(name) || (!given.made.contains(name) && !(name.starts_with("__sf_") && (name.ends_with(|c: char| c.is_ascii_digit()) || name.contains("__sf_lambda"))) && given.there.contains(&symbol(name))),
        _ => false,
    }
}

/// What's said of the functions put in place of their calls, by whom.
const INLINE: [&str; 4] = ["ir inline", "empty", "inline", "leaves"];

/// Whether the record says `what` of function `name`, which has no body here.
pub fn stub_is(what: &str, name: &str) -> Option<bool> {
    if is_off() {
        return None;
    }
    match &*of(&MODE).read().unwrap() {
        Mode::Given(given, _) if given.stubs.contains(name) => Some(given.facts.has(what, name)),
        _ => None,
    }
}

/// The program's structs and their fields: a changed method may give its struct another field.
pub fn settle_shapes(now: impl Iterator<Item = (String, String)>) {
    match &mut *of(&MODE).write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => drop(facts.insert("shapes".to_string(), now.collect())),
        Mode::Given(given, otherwise) => {
            for (name, shape) in now {
                if given.facts.get("shapes", &name).is_some_and(|b| b != shape) {
                    crate::fast::done(&format!("otherwise: the fields of {name}"));
                    *otherwise = true;
                }
            }
        }
    }
}

/// What's known of the program's variables, `what`, by their names or symbols (`now` has more: the functions'
/// own): of those the whole program has, what the record says.
pub fn settle_globals<V>(what: &str, mut now: HashMap<Name, V>) -> HashMap<Name, V> {
    let plain = |name: &str| name.split_once("__sf_g_").map(|(_, rest)| rest.to_string());
    match &mut *of(&MODE).write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => {
            let globals = facts.get("globals").cloned().unwrap_or_default();
            facts.insert(what.to_string(), now.keys().filter_map(|name| plain(name)).filter(|name| globals.contains_key(name)).map(|name| (name, String::new())).collect());
        }
        Mode::Given(given, _) => {
            now.retain(|name, _| plain(name).is_none_or(|name| !given.facts.has("globals", &name) || given.facts.has(what, &name)));
        }
    }
    now
}

/// See `settle_globals`.
pub fn settle_global_names(what: &str, now: HashSet<Name>) -> HashSet<Name> {
    if is_off() {
        return now;
    }
    settle_globals(what, now.into_iter().map(|name| (name, ())).collect()).into_keys().collect()
}

/// The program's variables a call of each function may touch (see `x64::lir::globals`).
pub fn settle_touched(now: HashMap<Name, HashSet<Name>>) -> HashMap<Name, HashSet<Name>> {
    if is_off() {
        return now;
    }
    let written = now.into_iter().map(|(name, all)| (name.to_string(), BTreeSet::from_iter(all).iter().map(Name::as_str).collect::<Vec<_>>().join(" "))).collect();
    settle_all("touched", written, false).into_iter().map(|(name, all)| (name.into(), all.split_whitespace().map(Name::from).collect())).collect()
}

/// Those a call of what's not the program's may touch.
pub fn settle_touched_elsewhere(mut now: HashSet<Name>) -> HashSet<Name> {
    match &mut *of(&MODE).write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => drop(facts.insert("elsewhere".to_string(), now.iter().map(|name| (name.to_string(), String::new())).collect())),
        Mode::Given(given, _) => now.extend(given.facts.of("elsewhere").iter().map(|(name, _)| Name::from(name))),
    }
    now
}

/// Something that can't be made again apart, if it's so of the program (`now`).
pub fn settle_whole(what: &str, now: bool) {
    if settle_flag(what, now)
        && let Mode::Given(_, otherwise) = &mut *of(&MODE).write().unwrap()
    {
        crate::fast::done(&format!("otherwise: {what}"));
        *otherwise = true;
    }
}

/// Which of several ways the program was made in: the record's.
pub fn way() -> Option<usize> {
    match &*of(&MODE).read().unwrap() {
        Mode::Given(given, _) => given.facts.get("program", "way").and_then(|n| n.parse().ok()),
        _ => None,
    }
}

/// The program was made in the way numbered `number`, `way`.
pub fn made_in_way(number: usize, way: (usize, usize)) {
    if is_off() {
        return;
    }
    let looks = LOOKS.lock().unwrap().take().and_then(|mut all| all.remove(&way)).unwrap_or_default();
    match &mut *of(&MODE).write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => {
            facts.entry("program".to_string()).or_default().insert("way".to_string(), number.to_string());
            let mut lookers: BTreeMap<String, String> = BTreeMap::new();
            for (name, others) in looks {
                for other in others {
                    let all = lookers.entry(other.to_string()).or_default();
                    all.push_str(&name);
                    all.push(' ');
                }
            }
            facts.insert("lookers".to_string(), lookers);
        }
        Mode::Given(given, _) => drop(given.since.insert("looks".to_string(), looks.into_iter().map(|(name, others)| (name.to_string(), Vec::from_iter(others).join(" "))).collect())),
    }
}

/// The program's functions, by name, and which of them call each.
pub fn functions(nodes: &[IRNode]) {
    if is_off() {
        return;
    }
    let calls = |body: &[IRNode]| {
        let called = std::cell::RefCell::new(HashSet::default());
        crate::frontend::optimize::visit(
            body,
            &mut |n| if let IRNode::Call { name, .. } = n { called.borrow_mut().insert(name.clone()); },
            &mut |e| if let Expr::Call { name, .. } = e { called.borrow_mut().insert(name.clone()); },
        );
        called.into_inner()
    };
    let functions = nodes.iter().filter_map(|n| if let IRNode::Function { name, body, .. } = n { Some((name, body)) } else { None });
    match &mut *of(&MODE).write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => {
            let own = |name: &str| !crate::frontend::runtime::is_runtime(name) || crate::frontend::structs::method_parts(name).is_some();
            let mut callers: BTreeMap<String, String> = functions.clone().map(|(name, _)| (name.to_string(), String::new())).collect();
            facts.insert("functions".to_string(), callers.clone());
            callers.retain(|name, _| own(name));
            let called = crate::fast::parts(nodes, |part| {
                let functions = part.iter().filter_map(|n| if let IRNode::Function { name, body, .. } = n { Some((name, calls(body))) } else { None });
                functions.collect::<Vec<_>>()
            });
            for (name, called) in called.into_iter().flatten() {
                for other in called {
                    if let Some(all) = callers.get_mut(other.as_str()) {
                        all.push_str(name);
                        all.push(' ');
                    }
                }
            }
            facts.insert("callers".to_string(), callers);
        }
        Mode::Given(given, _) => {
            let new = functions.filter(|(name, _)| given.made.contains((*name).as_str())).map(|(name, body)| (name.to_string(), Vec::from_iter(calls(body)).join(" "))).collect();
            given.since.insert("calls".to_string(), new);
        }
    }
}

/// A file of the program read, shown as `name` in errors.
pub fn file(name: &str, path: &Path) {
    // (a program may be read twice: see `Parser::abridged`)
    if let Mode::Kept(_, files, _) = &mut *of(&MODE).write().unwrap()
        && !files.iter().any(|(_, read)| read == path)
    {
        files.push((name.to_string(), path.to_path_buf()));
    }
}

/// The text of a file: as it is, or as the small program has it.
pub fn read(path: &Path) -> std::io::Result<String> {
    if let Mode::Given(given, _) = &*of(&MODE).read().unwrap()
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
        Type::Infer | Type::Auto | Type::Function(..) | Type::Trait(_) | Type::Vector(..) => return None,
        Type::Pointer(to) => format!("*{}", write_type(to)?),
        // (a list, a map, an object: shared)
        Type::Cell(of) => format!("cell {}", write_type(of)?),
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
    if let Some(of) = text.strip_prefix("cell ") {
        return Some(Type::Cell(Box::new(read_type(of)?)));
    }
    if let Some((n, of)) = text.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
        return Some(Type::Array(Box::new(read_type(of)?), n.parse().ok()?));
    }
    if let Some(name) = text.strip_prefix("struct ") {
        return Some(Type::Struct(name.into()));
    }
    if let Some(name) = text.strip_prefix("enum ") {
        return Some(Type::Enum(name.into()));
    }
    use Type::*;
    [Int, Float, F32, String, Char, I8, U8, Bool, I16, U16, U32, I64, U64, I128, U128, Void].into_iter().find(|ty| ty.name() == text)
}

/// The type of parameter `at` (or of the result) of function `name`, where it isn't written: as it was worked out
/// for the whole program, whose calls and code the small one hasn't.
pub fn signature(name: &str, at: Option<usize>) -> Option<Type> {
    let known = {
        let Mode::Given(given, _) = &*of(&MODE).read().unwrap() else { return None };
        let mut types = given.facts.get("signatures", name)?.split(';');
        let result = types.next()?;
        read_type(match at {
            Some(at) => types.nth(at)?,
            None => result,
        })
    };
    // (one that couldn't be written down: what calls it can't be made again alone)
    if known.is_none()
        && let Mode::Given(_, otherwise) = &mut *of(&MODE).write().unwrap()
    {
        crate::fast::done(&format!("otherwise: the types of {name} aren't known"));
        *otherwise = true;
    }
    known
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
    let kept = matches!(*of(&MODE).read().unwrap(), Mode::Kept(..));
    let mut signatures: BTreeMap<String, String> = BTreeMap::new();
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for node in nodes {
        match node {
            IRNode::Function { name, params, return_type, .. } if own(name) && (return_type.has_holes() || params.iter().any(|(_, ty)| ty.has_holes())) => {
                let each = types.param_types(name).unwrap_or_default().into_iter();
                let all: Vec<String> = std::iter::once(types.returns(name).resolved()).chain(each).map(|ty| write_type(&ty.declared()).unwrap_or("?".to_string())).collect();
                signatures.insert(name.to_string(), all.join(";"));
            }
            IRNode::VarDecl(locals) => {
                for local in locals {
                    seen.insert(local.name.to_string(), name_of(types.var(&local.name)));
                }
            }
            _ => {}
        }
    }
    for ((strukt, field), ty) in types.made_fields() {
        seen.insert(format!(".{strukt}.{field}"), name_of(ty.clone()));
    }
    if !kept {
        let Mode::Given(given, _) = &*of(&MODE).read().unwrap() else { return };
        signatures = given.facts.of("signatures").iter().map(|(name, types)| (name.to_string(), types.to_string())).collect();
    }
    // what a function's code says of them
    let short: HashSet<&str> = signatures.keys().filter_map(|name| crate::frontend::structs::method_parts(name)).map(|(_, method)| method).collect();
    let open: HashSet<String> = signatures.keys().flat_map(|name| types.params_of(name).to_vec()).map(String::from).collect();
    let fields: HashSet<&str> = seen.keys().filter_map(|name| name.strip_prefix('.')).filter_map(|name| name.rsplit_once('.')).map(|(_, field)| field).collect();
    let made = made_again();
    // (each thread with types of its own, which keep what they find as they go)
    let threads = crate::fast::threads(nodes.len(), 300);
    let types: Vec<std::sync::Mutex<Option<Types>>> = (0..threads).map(|_| std::sync::Mutex::new(Some(types.another()))).collect();
    let next = crate::fast::next();
    let looked = crate::fast::abreast(threads, |thread| {
        let types = types[thread].lock().unwrap().take().expect("one each");
        let mut says: Vec<(String, String)> = Vec::new();
        while let Some(node) = nodes.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let IRNode::Function { name, body, .. } = node else { continue };
        if !own(name) || !(kept || made.contains(name.as_str())) {
            continue;
        }
        let said: std::cell::RefCell<BTreeSet<String>> = Default::default();
        let note = |what: String| drop(said.borrow_mut().replace(what));
        let of = |e: &Expr| name_of(types.of(e));
        let all = |args: &[Expr]| args.iter().map(&of).collect::<Vec<_>>().join(",");
        let global = |v: &Name| open.contains(v.as_str()) || seen.contains_key(v.as_str());
        let names = |e: &Expr| {
            let mut found: Vec<String> = Vec::new();
            each(e, &mut |e| match e {
                Expr::Variable(v) if global(v) => found.push(v.to_string()),
                Expr::Field { field, .. } if fields.contains(field.as_str()) => found.push(format!(".{field}")),
                _ => {}
            });
            found.join(" ")
        };
        let called = |name: &Name, args: &[Expr]| {
            if signatures.contains_key(name.as_str()) {
                note(format!("{name}({})", all(args)));
            }
            for a in args {
                if let Expr::Literal(crate::frontend::Literal::String(f)) = a
                    && (signatures.contains_key(f.as_str()) || f.starts_with("__sf_lambda"))
                    && name.starts_with('#')
                {
                    note(format!("{name} {f}"));
                }
            }
        };
        let gives = signatures.get(name.as_str()).is_some();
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
        says.push((name.to_string(), said.into_inner().into_iter().collect::<Vec<_>>().join("\n")));
        }
        says
    });
    let mut says: BTreeMap<String, String> = looked.into_iter().flatten().collect();
    match &mut *of(&MODE).write().unwrap() {
        Mode::Off => {}
        Mode::Kept(facts, ..) => {
            facts.insert("signatures".to_string(), signatures);
            facts.insert("types".to_string(), seen);
            says.retain(|_, said| !said.is_empty());
            facts.insert("said of types".to_string(), says);
        }
        Mode::Given(given, otherwise) => {
            let (before, known) = (given.facts.of("said of types"), given.facts.of("types"));
            let more = given.changed.iter().find(|name| {
                let now = says.get(*name).map_or("", String::as_str);
                now != before.get(name).unwrap_or_default() || (!signatures.is_empty() && now.contains("__sf_lambda"))
            });
            if let Some(name) = more {
                crate::fast::done(&format!("otherwise: what's said of types in {name}"));
                *otherwise = true;
            }
            // (a variable or field all see, of another type than in the whole program)
            if let Some((name, _)) = seen.iter().find(|(name, ty)| known.get(name).is_some_and(|before| before != *ty)) {
                crate::fast::done(&format!("otherwise: the type of {name}"));
                *otherwise = true;
            }
        }
    }
}

fn made_again() -> HashSet<String> {
    match &*of(&MODE).read().unwrap() {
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
    /// whether it's another than the record's folder has
    pub changed: bool,
    /// (read when it's asked for: see `Record::compare`)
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
    /// what's known of the program; and the names its data has (`data`), and the code of its functions with a number
    /// in their name (`code`, see `numbered`), as `alike` has it
    pub facts: Saved,
    /// what's other since then: whom the functions made again call (`calls`), and whose code is in theirs (`looks`)
    pub since: Facts,
    /// the functions each part defines
    pub parts: Vec<Vec<String>>,
    /// what the runtime's object defines
    pub runtime: Vec<String>,
    /// where in `whole` the pieces are (see `Whole`), by their kinds: none for one written since, in a file of its own
    places: [Vec<Option<(u64, u64)>>; 3],
}

/// The kinds of pieces: a source as it was built, a part's assembly, its object (the runtime's after the parts').
const SOURCE: usize = 0;
const CODE: usize = 1;
const OBJECT: usize = 2;

/// All the pieces of a program built from the start, one after another in one file: many small ones take longer.
struct Whole {
    file: std::fs::File,
    size: u64,
}

impl Whole {
    fn new(folder: &Path) -> std::io::Result<Whole> {
        Ok(Whole { file: std::fs::File::create(folder.join("whole"))?, size: 0 })
    }

    /// `pieces` added, and where each is.
    fn add<'p>(&mut self, pieces: impl Iterator<Item = &'p [u8]>) -> std::io::Result<Vec<Option<(u64, u64)>>> {
        use std::io::Write;
        let mut places = Vec::new();
        for piece in pieces {
            self.file.write_all(piece)?;
            places.push(Some((self.size, piece.len() as u64)));
            self.size += piece.len() as u64;
        }
        Ok(places)
    }

    /// The piece at `place` of the one in `folder`.
    fn piece(folder: &Path, (at, size): (u64, u64)) -> std::io::Result<Vec<u8>> {
        use std::io::{Read, Seek};
        let mut file = std::fs::File::open(folder.join("whole"))?;
        file.seek(std::io::SeekFrom::Start(at))?;
        let mut bytes = vec![0; size as usize];
        file.read_exact(&mut bytes)?;
        Ok(bytes)
    }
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

/// The file of source `i` as it was built.
fn source(folder: &Path, i: usize) -> PathBuf {
    folder.join(format!("source{}", i + 1))
}

/// All the pieces of one kind, read at once.
struct Pieces {
    /// the part of `whole` they're in, and where that starts
    bytes: Vec<u8>,
    start: u64,
    places: Vec<Option<(u64, u64)>>,
    /// those with files of their own
    own: HashMap<usize, Vec<u8>>,
}

impl Pieces {
    fn get(&self, i: usize) -> Option<&[u8]> {
        match self.places.get(i)? {
            Some((at, size)) => self.bytes.get((at - self.start) as usize..)?.get(..*size as usize),
            None => self.own.get(&i).map(Vec::as_slice),
        }
    }
}

impl Record {
    /// The pieces of kind `kind`.
    fn pieces(&self, folder: &Path, kind: usize) -> Option<Pieces> {
        let places = self.places[kind].clone();
        let there = || places.iter().flatten();
        let start = there().map(|(at, _)| *at).min().unwrap_or(0);
        let end = there().map(|(at, size)| at + size).max().unwrap_or(0);
        let bytes = if end > start { Whole::piece(folder, (start, end - start)).ok()? } else { Vec::new() };
        let own = (0..places.len()).filter(|i| places[*i].is_none()).map(|i| Some((i, std::fs::read(self.own(folder, kind, i)).ok()?))).collect::<Option<_>>()?;
        Some(Pieces { bytes, start, places, own })
    }

    /// Piece `i` of kind `kind`.
    fn piece(&self, folder: &Path, kind: usize, i: usize) -> Option<Vec<u8>> {
        match self.places[kind].get(i)? {
            Some(place) => Whole::piece(folder, *place).ok(),
            None => std::fs::read(self.own(folder, kind, i)).ok(),
        }
    }

    /// The file of a piece written since the program was built from the start.
    fn own(&self, folder: &Path, kind: usize, i: usize) -> PathBuf {
        let part = |extension| part(folder, (i < self.parts.len()).then_some(i), extension);
        match kind {
            SOURCE => source(folder, i),
            CODE => part("asm"),
            _ => part("obj"),
        }
    }

    /// Piece `i` of kind `kind` as it is now.
    fn put_piece(&mut self, folder: &Path, kind: usize, i: usize, bytes: &[u8]) -> std::io::Result<()> {
        self.places[kind][i] = None;
        std::fs::write(self.own(folder, kind, i), bytes)
    }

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
            out.number(f.functions.len() as u64);
            for w in &f.functions {
                out.text(&w.name);
                out.text(w.method.as_deref().unwrap_or_default());
                [w.start, w.open, w.end].iter().for_each(|n| out.number(*n as u64));
            }
        }
        out.number(self.parts.len() as u64);
        self.parts.iter().for_each(|p| out.texts(p));
        out.texts(&self.runtime);
        out.number(self.since.len() as u64);
        for (kind, said) in &self.since {
            out.text(kind);
            out.number(said.len() as u64);
            said.iter().for_each(|(name, value)| (out.text(name), out.text(value)).0);
        }
        for places in &self.places {
            out.number(places.len() as u64);
            for (at, size) in places.iter().map(|place| place.unwrap_or((u64::MAX, 0))) {
                out.number(at);
                out.number(size);
            }
        }
        // (whole or not at all: written beside and then named)
        let (new, path) = (folder.join("record.new"), folder.join("record"));
        std::fs::write(&new, out.0)?;
        std::fs::rename(new, path)
    }

    /// The record in `folder`, if it's there, whole, and of a program built with `key`.
    pub fn read(folder: &Path, key: &str) -> Option<Record> {
        let (bytes, facts) = std::thread::scope(|at_once| {
            let facts = at_once.spawn(|| std::fs::read(folder.join("facts")).ok());
            (std::fs::read(folder.join("record")).ok(), facts.join().ok().flatten())
        });
        let bytes = bytes?;
        let mut from = In(&bytes);
        if from.text()? != key {
            return None;
        }
        let (libraries, again) = (from.texts()?, from.number()? as usize);
        let files = (0..from.count()?)
            .map(|_| {
                let (path, size, time) = (PathBuf::from(from.text()?), from.number()?, u128::from(from.number()?));
                let functions = (0..from.count()?).map(|_| Some(Written { name: from.text()?, method: Some(from.text()?).filter(|m| !m.is_empty()), start: from.number()? as usize, open: from.number()? as usize, end: from.number()? as usize })).collect::<Option<_>>()?;
                Some(SourceFile { path, size, time, changed: false, text: String::new(), functions })
            })
            .collect::<Option<_>>()?;
        let parts = (0..from.count()?).map(|_| from.texts()).collect::<Option<_>>()?;
        let facts = Saved::read(facts?)?;
        let runtime = from.texts()?;
        let since = (0..from.count()?).map(|_| Some((from.text()?, (0..from.count()?).map(|_| Some((from.text()?, from.text()?))).collect::<Option<_>>()?))).collect::<Option<_>>()?;
        let mut places = [Vec::new(), Vec::new(), Vec::new()];
        for kind in &mut places {
            *kind = (0..from.count()?).map(|_| Some((from.number()?, from.number()?)).map(|place| Some(place).filter(|(at, _)| *at != u64::MAX))).collect::<Option<_>>()?;
        }
        Some(Record { key: key.to_string(), libraries, again, files, facts, since, parts, runtime, places })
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
    /// how many functions are written otherwise than before
    pub count: usize,
    /// those, and the ones another's code is put in before the program's is made
    changed: HashSet<String>,
    pub made: HashSet<String>,
    stubs: HashSet<String>,
    /// the functions with their bodies that needn't be made: the program has their code
    coded: Vec<String>,
}

impl Record {
    /// Compares the files with the record's, which then has them as they are now.
    pub fn compare(&mut self, folder: &Path) -> Next {
        let mut changed: HashSet<String> = HashSet::default();
        let mut globals: Option<HashSet<String>> = None;
        let states = crate::fast::abreast(crate::fast::threads(self.files.len(), 8), |thread| {
            let threads = crate::fast::threads(self.files.len(), 8);
            self.files.iter().enumerate().skip(thread).step_by(threads).map(|(i, f)| (i, state(&f.path))).collect::<Vec<_>>()
        });
        let states: BTreeMap<usize, _> = states.into_iter().flatten().collect();
        for (i, state) in states {
            let Some((size, time)) = state else { return Next::All };
            if (size, time) == (self.files[i].size, self.files[i].time) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&self.files[i].path) else { return Next::All };
            let Some(before) = self.piece(folder, SOURCE, i).and_then(|text| String::from_utf8(text).ok()) else { return Next::All };
            self.files[i].text = before;
            if text != self.files[i].text {
                let Some((functions, others)) = compared(&self.files[i], &text) else {
                    crate::fast::done("otherwise: outside functions");
                    return Next::All;
                };
                let globals = globals.get_or_insert_with(|| self.facts.of("globals").iter().map(|(g, _)| g.to_string()).collect());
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
                self.files[i].changed = true;
            }
            (self.files[i].size, self.files[i].time) = (size, time);
        }
        if changed.is_empty() {
            return Next::Same;
        }
        // (the others are as the record had them)
        let Some(texts) = self.pieces(folder, SOURCE) else { return Next::All };
        for i in (0..self.files.len()).filter(|i| self.files[*i].text.is_empty()).collect::<Vec<_>>() {
            let Some(text) = texts.get(i).and_then(|text| std::str::from_utf8(text).ok()) else { return Next::All };
            self.files[i].text = text.to_string();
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
        let inline: HashSet<&str> = INLINE.iter().flat_map(|what| self.facts.of(what).iter().map(|(name, _)| name)).collect();
        let (count, mut changed) = (changed.len(), changed);
        let mut again: HashSet<String> = changed.clone();
        let mut spread: Vec<String> = changed.iter().cloned().collect();
        // (what the functions made again say of themselves comes after what the record's facts do)
        let since = |kind: &str, of: &str| -> Vec<&str> { self.since.get(kind).into_iter().flatten().filter(|(_, all)| all.split_whitespace().any(|one| one == of)).map(|(name, _)| name.as_str()).collect() };
        while let Some(name) = spread.pop() {
            // (put in place of its calls early: its callers' own code is other, and so are those they're in)
            let early = ["ir inline", "empty"].iter().any(|what| self.facts.has(what, &name));
            let callers = if early { self.facts.get("callers", &name).unwrap_or_default().split_whitespace().chain(since("calls", &name)).collect() } else { Vec::new() };
            let lookers = self.facts.get("lookers", &name).unwrap_or_default().split_whitespace().chain(since("looks", &name));
            for (caller, early) in callers.into_iter().map(|c| (c, true)).chain(lookers.map(|c| (c, false))) {
                // (called where the program's variables get their values, in a lambda, or in a function not told apart)
                if !places.contains_key(caller) {
                    crate::fast::done(&format!("otherwise: {name} is in {caller}"));
                    return None;
                }
                again.insert(caller.to_string());
                if early && changed.insert(caller.to_string()) {
                    spread.push(caller.to_string());
                }
            }
        }
        // (one that had no code, as nothing called it or it's in place of all its calls, is made if it's called now)
        // (and one whose types aren't written and are a list's or another copy's, `List<int>`, says with its body which
        // copies are needed: its code isn't made again)
        let tells = |w: &Written| self.facts.get("signatures", &w.name).is_some_and(|types| types.contains(['<', '?']));
        let whole = |w: &Written| again.contains(&w.name) || inline.contains(w.name.as_str()) || !made.contains(symbol(&w.name).as_str()) || tells(w);
        let mut left: Vec<&str> = Vec::new();
        // (a file's name in a line that names it is no function's)
        let outside = |text: &'_ str| -> Vec<(usize, usize)> {
            let mut out = Vec::new();
            let mut at = 0;
            for line in text.split_inclusive('\n') {
                let names_file = ["import ", "from ", "#include ", "use "].iter().any(|word| line.starts_with(word));
                match line.find('"').and_then(|from| Some((from, from + 1 + line[from + 1..].find('"')?))).filter(|_| names_file) {
                    Some((from, to)) => out.extend([(at, at + from), (at + to, at + line.len())]),
                    None => out.push((at, at + line.len())),
                }
                at += line.len();
            }
            out
        };
        for f in &self.files {
            let mut at = 0;
            for (start, end) in f.functions.iter().map(|w| (w.start, w.end)).chain([(f.text.len(), f.text.len())]) {
                let text = &f.text[at..start];
                left.extend(outside(text).into_iter().map(|(from, to)| &text[from..to]));
                at = end;
            }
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
        let coded = wanted.iter().map(|(i, k)| &self.files[*i].functions[*k]).filter(|w| !again.contains(&w.name)).map(|w| symbol(&w.name)).filter(|s| made.contains(s.as_str())).collect();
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
        Some(Small { main, files, count, changed, made: again, stubs, coded })
    }

    /// Compile the program `small` with `compile`, which gives its assembly and libraries. None if it can't be, or
    /// says something else of the whole program than the record.
    pub fn compile(&mut self, small: Small, compile: impl FnOnce(&str) -> Option<(String, Vec<String>)>) -> Option<(String, Vec<String>, Vec<String>)> {
        set(Mode::Given(Box::new(Given { facts: self.facts.clone(), changed: small.changed, made: small.made, since: Facts::new(), stubs: small.stubs, there: self.runtime.iter().cloned().chain(small.coded).collect(), files: small.files }), false));
        let made = compile(&small.main);
        match set(Mode::Off) {
            Mode::Given(given, false) => {
                for (kind, said) in given.since {
                    self.since.entry(kind).or_default().extend(said);
                }
                made.map(|(asm, libraries)| (asm, libraries, given.stubs.iter().map(|name| symbol(name)).collect()))
            }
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
            } else if line.starts_with(".data") || line == ".const" {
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
        let data: HashMap<&str, &str> = self.facts.of("data").iter().collect();
        let same: HashMap<&str, &str> = self.facts.of("data").iter().filter(|(name, _)| name.starts_with("lit")).map(|(name, has)| (has, name)).collect();
        let globals = self.facts.of("globals");
        let has = |name: &str| own.data.get(name).map(|text| contents(text));
        let code_of = self.facts.of("code");
        // the name the program has data `name` by, if it has it
        let shared = |name: &str| -> Option<String> {
            let global = name.strip_prefix("sf___sf_g_").is_some_and(|g| globals.get(g).is_some());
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
        let mut same_code: HashSet<&str> = own.functions.iter().chain(&runtime.functions).filter(|(name, _)| numbered(name) && !changed.iter().any(|c| c == *name)).filter(|(name, text)| code_of.get(name) == Some(alike(text, &has).to_string().as_str())).map(|(name, _)| *name).collect();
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
        let read = |i: usize| self.piece(folder, CODE, i).and_then(|text| String::from_utf8(text).ok());
        let mut texts: BTreeMap<usize, String> = BTreeMap::new();
        // the places where a check failed stops the program: a row for each in the first part's table
        let traps: HashMap<&str, &str> = own.data.get(TRAPS).map(|t| rows(t).collect()).unwrap_or_default();
        let (mut gone, mut come) = (HashSet::default(), Vec::new());
        // (the functions whose code goes with another's, as the program had none of it: called by none before)
        let mut copied: Vec<(&str, &str)> = Vec::new();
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
                            if next.strip_prefix("sf___sf_g_").is_some_and(|g| globals.get(g).is_some()) {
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
                                if !own.data.contains_key(other) {
                                    copied.push((name, other));
                                }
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
        if !copied.is_empty() {
            let names: HashMap<String, String> = self.files.iter().flat_map(|f| &f.functions).map(|w| (symbol(&w.name), w.name.clone())).collect();
            let looks = self.since.entry("looks".to_string()).or_default();
            for (name, other) in copied {
                let Some(name) = names.get(name) else { continue };
                let there = match names.get(other) {
                    Some(own) => own.clone() + " " + looks.get(own).map_or("", String::as_str),
                    // (one the compiler makes: `__sf_l5Point_1`)
                    None => looks.iter().find(|(own, _)| symbol(own) == other).map(|(_, all)| all.clone()).unwrap_or_default(),
                };
                let all = looks.entry(name.clone()).or_default();
                all.push(' ');
                all.push_str(&there);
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

/// The record of the program `exe` being built from `main`, with `key`: `texts` are its parts' assembly, then
/// `runtime` its runtime's. It's kept once `Record::keep` has their objects.
pub fn record(exe: &Path, main: &Path, key: &str, libraries: &[String], texts: &[String], runtime: &str) -> Option<Begun> {
    let (mut facts, read, found) = kept()?;
    let folder = folder(exe);
    std::fs::create_dir_all(&folder).ok()?;
    let _ = std::fs::remove_file(folder.join("record"));
    let (first, others) = found.split_first()?;
    let mut wanted = vec![(main.canonicalize().ok()?, &first.1)];
    for (name, path) in read {
        // (the files Surf's own libraries are have no paths; one read twice under a name can't be told)
        let mut same = others.iter().filter(|(shown, _)| *shown == name);
        let (_, functions) = same.next()?;
        if same.next().is_some() {
            return None;
        }
        wanted.push((path, functions));
    }
    let files = crate::fast::parts_of(&wanted, 4, |part| {
        let files = part.iter().map(|(path, functions)| {
            let (size, time) = state(path)?;
            let text = std::fs::read_to_string(path).ok()?;
            let mut functions = written(&text, functions);
            // (but those whose types weren't written and can't be told)
            functions.retain(|w| facts.get("signatures").and_then(|s| s.get(&w.name)).is_none_or(|types| !types.contains('?')));
            Some(SourceFile { path: path.clone(), size, time, changed: false, text, functions })
        });
        files.collect::<Option<Vec<_>>>()
    });
    let files: Vec<SourceFile> = files.into_iter().collect::<Option<Vec<_>>>()?.into_iter().flatten().collect();
    let count = texts.len();
    let all = || texts.iter().map(String::as_str).chain([runtime]);
    let mut whole = Whole::new(&folder).ok()?;
    let places = [whole.add(files.iter().map(|f| f.text.as_bytes())).ok()?, whole.add(all().map(str::as_bytes)).ok()?, Vec::new()];
    let made = crate::fast::abreast(count + 1, |i| {
        let text = texts.get(i).map_or(runtime, String::as_str);
        defined(text)
    });
    let mut parts = Vec::with_capacity(count);
    let mut data = Vec::new();
    for (functions, more) in made {
        parts.push(functions);
        data.extend(more);
    }
    let names: HashMap<&str, &str> = data.iter().map(|(name, has)| (name.as_str(), has.as_str())).collect();
    let code = crate::fast::abreast(count + 1, |i| {
        let taken = Taken::of(texts.get(i).map_or(runtime, String::as_str)).unwrap_or_default();
        taken.functions.iter().filter(|(name, _)| numbered(name)).map(|(name, text)| (name.to_string(), alike(text, &|lit| names.get(lit).map(|has| has.to_string())).to_string())).collect::<Vec<_>>()
    });
    let code = code.into_iter().flatten().collect();
    drop(names);
    facts.insert("code".to_string(), code);
    facts.insert("data".to_string(), data.into_iter().collect());
    let runtime = parts.pop()?;
    std::fs::write(folder.join("facts"), Saved::bytes(&facts)).ok()?;
    let record = Record { key: key.to_string(), libraries: libraries.to_vec(), again: 0, files, facts: Saved::default(), since: Facts::new(), parts, runtime, places };
    Some(Begun { record, whole })
}

/// A record that lacks the program's objects still.
pub struct Begun {
    record: Record,
    whole: Whole,
}

/// Keep `record` in the folder of the program `exe`, with the parts' `objects`, then the runtime's; `built` once the
/// program is.
pub fn keep_record(exe: &Path, begun: Begun, objects: &[Vec<u8>]) -> Option<()> {
    let Begun { mut record, mut whole } = begun;
    if objects.len() != record.parts.len() + 1 {
        return None;
    }
    record.places[OBJECT] = whole.add(objects.iter().map(Vec::as_slice)).ok()?;
    let kept = record.write(&folder(exe)).ok();
    std::mem::forget(record);
    kept
}

/// Whether the record of the program `exe`, just built, is right: if not `kept`, there's none.
pub fn recorded(exe: &Path, kept: bool) {
    let folder = folder(exe);
    if !kept || built(&folder, exe).is_none() {
        let _ = std::fs::remove_file(folder.join("record"));
    }
}

/// Note the program `exe` as the one the record in `folder` is of.
fn built(folder: &Path, exe: &Path) -> Option<()> {
    let (size, time) = state(exe)?;
    std::fs::write(folder.join("program"), format!("{size} {time}")).ok()
}

/// Make the program `exe` again after a change, if it has a record with `key` and the change is one that can be:
/// `compile` compiles the small program. How many functions were made again; None if it's all to be built.
pub fn again<'k>(exe: &Path, key: impl FnOnce() -> &'k str, compile: impl FnOnce(&str) -> Option<(String, Vec<String>)>, link: impl FnOnce(&[&[u8]], &[String]) -> Option<()>) -> Option<usize> {
    let folder = folder(exe);
    if !folder.is_dir() {
        return None;
    }
    let mut record = Record::read(&folder, key())?;
    crate::fast::done("again: record read");
    let next = record.compare(&folder);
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
            count = small.count;
            let changed: Vec<String> = small.made.iter().map(|name| symbol(name)).collect();
            let (asm, libraries, stubs) = record.compile(small, compile)?;
            if let Some(folder) = std::env::var_os("SURF_INC") {
                let _ = std::fs::write(Path::new(&folder).join("small.asm"), &asm);
            }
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
        record.put_piece(&folder, CODE, *i, text.as_bytes()).ok()?;
        record.put_piece(&folder, OBJECT, *i, object).ok()?;
        let names = defined(text).0;
        match which {
            Some(i) => record.parts[i] = names,
            None => record.runtime = names,
        }
    }
    for i in (0..record.files.len()).filter(|i| record.files[*i].changed).collect::<Vec<_>>() {
        let text = std::mem::take(&mut record.files[i].text);
        record.put_piece(&folder, SOURCE, i, text.as_bytes()).ok()?;
    }
    let pieces = record.pieces(&folder, OBJECT)?;
    let objects: Vec<&[u8]> = (0..=record.parts.len()).map(|i| pieces.get(i)).collect::<Option<_>>()?;
    crate::fast::done("again: parts written");
    let written = std::thread::scope(|at_once| {
        let written = at_once.spawn(|| record.write(&folder));
        let linked = link(&objects, &record.libraries);
        let written = written.join().is_ok_and(|w| w.is_ok());
        (linked.is_some() && written).then_some(())
    });
    crate::fast::done("again: linked, record written");
    // (nothing is taken apart: the compiler ends here)
    std::mem::forget((record, texts, made, pieces));
    if written.is_none() {
        let _ = std::fs::remove_file(folder.join("record"));
    }
    written?;
    built(&folder, exe)?;
    Some(count)
}

/// The name of function `name` in 64-bit MASM assembly.
fn symbol(name: &str) -> String {
    crate::backend::dialect::Dialect::new(crate::backend::Backend::MASM32.syntax(), crate::Target::WINDOWS_X64, crate::Format::Object).function_symbol(name)
}
