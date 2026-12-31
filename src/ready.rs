//! The runtime's functions made ahead. Most of a small program's code is the runtime's, and nearly every function of it
//! comes out the same in every program: so it's made once, as the compiler itself is built (`make`), for each level and kind
//! of processor, and is in the compiler as machine code, as C's library is beside a C compiler. A program that comes to call
//! such a function gets that code from the linker (`Linked`), and the function isn't read, lowered, optimized or made.
//!
//! What the program's own code takes for granted of a function (which of its parameters it uses and keeps, the variables it
//! reads and changes) is found by looking at its body, in many places. The body that stands for one made ahead
//! (`Function::stand_in`) says just that, and those places need know nothing of this. A small one that goes in place of its calls is
//! read as before (`Function::placed`); its code made ahead is for the calls that stay.
//!
//! The same goes for the functions of Surf's libraries, for the types programs use most (`COMMON`): lists, sorts, maps, queues. Those
//! that go in place of their calls are there as they're lowered (`Function::node`, see `saved`), and join a program after it is
//! itself (see `lower::put_ahead`), so that nothing of them is read, copied for a type, or checked again.
//!
//! Not here are the functions that differ from program to program: those that make floats' texts (`optimize::floats`), Surf's
//! math, and all that has to do with threads: a program that starts any is made without this.

mod saved;

use crate::frontend::libraries::place;
use crate::frontend::names::Name;
use crate::practice::{PROGRAMS, of};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::backend::{Cpu, Opt};
use crate::fast::{HashMap, HashSet};
use crate::frontend::{Expr, IRNode, Literal, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;

/// What's kept of one setting's functions: how many, where each is, which are where
/// their names are looked for (see `find`), and they themselves.
struct Table {
    bytes: &'static [u8],
    count: usize,
    pool: &'static [u8],
}

/// Functions as they're lowered (see `saved`), each once for all settings, and where each is.
#[derive(Default)]
struct Pool {
    bytes: Out,
    places: HashMap<Vec<u8>, usize>,
}

impl Pool {
    /// Where `function` is: one more than where it starts, as 0 is none.
    fn place(&mut self, function: &[u8]) -> usize {
        if function.is_empty() {
            return 0;
        }
        if let Some(place) = self.places.get(function) {
            return *place;
        }
        let place = self.bytes.0.len() + 1;
        self.bytes.bytes(function);
        self.places.insert(function.to_vec(), place);
        place
    }
}

static USED: OnceLock<Table> = OnceLock::new();
/// (what's of the program at hand: see `practice::of`)
static STOPPED: [AtomicBool; PROGRAMS] = [const { AtomicBool::new(false) }; PROGRAMS];
static MAKING: AtomicBool = AtomicBool::new(false);
static MADE: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static LINKED: [Mutex<Option<Linked>>; PROGRAMS] = [const { Mutex::new(None) }; PROGRAMS];
static TOLD: Mutex<Vec<Name>> = Mutex::new(Vec::new());
static MISSED: [AtomicBool; PROGRAMS] = [const { AtomicBool::new(false) }; PROGRAMS];
static LIBRARIES: [AtomicBool; PROGRAMS] = [const { AtomicBool::new(false) }; PROGRAMS];
static QUEUES: [AtomicBool; PROGRAMS] = [const { AtomicBool::new(true) }; PROGRAMS];
static VARYING: Mutex<Vec<Name>> = Mutex::new(Vec::new());
static FACTS: Mutex<Option<Facts>> = Mutex::new(None);
static LOWERED: Mutex<Vec<Lowered>> = Mutex::new(Vec::new());
static POOL: Mutex<Option<Pool>> = Mutex::new(None);

/// How a function uses a variable of the runtime's.
pub const READ: u8 = 1;
pub const CHANGED: u8 = 2;
pub const ADDRESSED: u8 = 4;
/// only as a whole 64-bit number (see `lir::whole_globals`)
pub const WHOLE: u8 = 8;

/// What a function never uses among its parameters' ways of being kept (see `lir::unkept_params`).
pub const UNUSED: u8 = 3;

/// What a name in a function's code stands for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// a function of the runtime's
    Function,
    /// a variable of it
    Variable,
    /// a function of C's or the system's
    Outside,
    /// a text or numbers in the data, by what they are
    Literal,
    /// a table's bytes
    Table,
    /// a place in the function's own code
    Inside,
    /// a function of the libraries' that's made ahead too, by its own name
    Library,
}

const KINDS: [Kind; 7] = [Kind::Function, Kind::Variable, Kind::Outside, Kind::Literal, Kind::Table, Kind::Inside, Kind::Library];

/// The copies of the libraries' functions that programs use most, made ahead with the runtime's: what this one has. (What it tells
/// a function is a variable's: a constant would be built into it, see `told`.)
const COMMON: &str = "from collections import deque
#include <algorithm>
#include <numeric>
#include <vector>
#define RANGES(T, v, w, k, x) \\
    std::vector<T> v(k); \\
    T x = v[0]; \\
    std::sort(v.begin(), v.end()); \\
    std::stable_sort(v.begin(), v.end()); \\
    std::vector<T> w(v.begin(), v.end()); \\
    std::nth_element(w.begin(), w.begin() + k, w.end()); \\
    std::partial_sort(v.begin(), v.begin() + k, v.end()); \\
    v.erase(std::unique(v.begin(), v.end()), v.end()); \\
    x += (T)std::next_permutation(v.begin(), v.end()); \\
    std::reverse(v.begin(), v.end()); \\
    x += std::accumulate(v.begin(), v.end(), x) + *std::max_element(v.begin(), v.end()) + *std::min_element(v.begin(), v.end()); \\
    x += (T)std::count(v.begin(), v.end(), x) + (T)std::is_sorted(v.begin(), v.end());

fn main() {
    let u64s: list[u64] = [];
    let ints: list[int] = [];
    let i64s: list[i64] = [];
    let u32s: list[u32] = [];
    let bytes: list[u8] = [];
    let bools: list[bool] = [];
    let floats: list[float] = [];
    let texts: list[string] = [];
    u64s.sort();
    ints.sort();
    i64s.sort();
    u32s.sort();
    floats.sort();
    texts.sort();
    let counts: dict[string, int] = {};
    let numbers: dict[int, int] = {};
    let wide: dict[u64, u64] = {};
    let queue: deque[int] = deque([1, 2]);
    print(counts.len(), numbers.len(), wide.len(), queue.len(), bytes.len(), bools.len());
    let k = ints.len();
    RANGES(int, some_ints, other_ints, k, an_int)
    RANGES(i64, some_i64s, other_i64s, k, an_i64)
    RANGES(double, some_doubles, other_doubles, k, a_double)
}
";

/// What the name ends with of a function of the libraries' that's only for others made ahead to call: one they all tell the same,
/// which is built into it (see `told`), or a small one, which a program has itself, to put in place of its calls.
const FOR_THESE: &str = "_ahead";

/// What's found of functions as they're lowered, by reading them: those that only read what they're a method of, that only
/// work out a value, that take nothing out of a list (see `lending`, `loop_loans`), and those lent parameters, and which.
#[derive(Default)]
pub struct Facts {
    pub readers: HashSet<Name>,
    pub still: HashSet<Name>,
    pub quiet: HashSet<Name>,
    pub lent: HashMap<Name, Vec<bool>>,
}

/// These are so of the functions being made ahead.
pub fn found(facts: Facts) {
    *FACTS.lock().unwrap() = Some(facts);
}

/// Function `name`, being made ahead, comes out another in another program.
pub fn varies(name: &str) {
    if making() {
        VARYING.lock().unwrap().push(name.into());
    }
}

/// Those that do (see `varies`), said once.
pub fn varying() -> Vec<Name> {
    std::mem::take(&mut VARYING.lock().unwrap())
}

const STILL: u8 = 1;
const QUIET: u8 = 2;
const READER: u8 = 4;
/// (of a parameter: it's lent; beside how it's kept)
const LENT: u8 = 16;

/// Functions `names` were told the same by all their callers.
pub fn told(names: impl Iterator<Item = Name>) {
    TOLD.lock().unwrap().extend(names);
}

/// One function made ahead.
#[derive(Clone, Copy)]
pub struct Function {
    pub name: &'static str,
    /// whether its code may go in place of a call in a program: that has its body too
    pub placed: bool,
    /// whether it's handed 64-bit numbers by value (see `by_value`)
    pub by_value: bool,
    /// whether it's one of the libraries', not the runtime's
    pub library: bool,
    /// what `Facts` say of it
    said: u8,
    params: &'static [u8],
    /// the runtime's variables it uses, and those it calls that are made ahead too
    variables: In,
    /// the functions they call that aren't
    calls: In,
    symbols: In,
    /// where its code wants to be: this many bytes past a multiple of `align`
    align: usize,
    past: usize,
    code: &'static [u8],
    /// the addresses in it, as an object has them
    addresses: &'static [u8],
    /// whether a program that calls it has its body, and there's no code of it by its name
    own: bool,
    /// it as it's lowered (see `saved`): one of the libraries', without its body unless it's `own`, or one of the runtime's a
    /// program has the body of; what `by_value::written` is of it, if anything; and those of the libraries' it calls itself
    lowered: &'static [u8],
    wide: &'static [u8],
    needs: In,
}

/// What's to be read of some bytes.
#[derive(Clone, Copy)]
struct In(&'static [u8]);

impl In {
    fn number(&mut self) -> usize {
        let (n, rest) = self.0.split_first_chunk::<4>().expect("a number of a function made ahead");
        self.0 = rest;
        u32::from_le_bytes(*n) as usize
    }
    fn bytes(&mut self) -> &'static [u8] {
        let n = self.number();
        let (bytes, rest) = self.0.split_at(n);
        self.0 = rest;
        bytes
    }
    fn text(&mut self) -> &'static str {
        std::str::from_utf8(self.bytes()).expect("a name of a function made ahead")
    }
}

#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn number(&mut self, n: usize) {
        self.0.extend(u32::try_from(n).expect("a small number").to_le_bytes());
    }
    fn bytes(&mut self, bytes: &[u8]) {
        self.number(bytes.len());
        self.0.extend(bytes);
    }
}

impl Function {
    fn read(bytes: &'static [u8], pool: &'static [u8]) -> Function {
        let mut from = In(bytes);
        let name = from.text();
        let flags = from.number();
        let mut part = || from.bytes();
        let (params, variables, calls, symbols, code, addresses, needs) = (part(), part(), part(), part(), part(), part(), part());
        let mut pooled = || match from.number() {
            0 => &[][..],
            place => In(&pool[place - 1..]).bytes(),
        };
        let (lowered, wide) = (pooled(), pooled());
        Function { name, placed: flags & 1 != 0, by_value: flags & 2 != 0, library: flags >> 31 != 0, own: flags >> 27 & 1 != 0, lowered, wide, needs: In(needs), align: 1 << (flags >> 2 & 7), past: flags >> 5 & 0xffff, said: (flags >> 24 & 7) as u8, params, variables: In(variables), calls: In(calls), symbols: In(symbols), code, addresses }
    }

    pub fn still(&self) -> bool {
        self.said & STILL != 0
    }
    pub fn quiet(&self) -> bool {
        self.said & QUIET != 0
    }
    pub fn reads_self(&self) -> bool {
        self.said & READER != 0
    }
    /// Which of its parameters it's lent, if any.
    pub fn lent(&self) -> Option<Vec<bool>> {
        let lent: Vec<bool> = self.params.iter().map(|how| how & LENT != 0).collect();
        lent.contains(&true).then_some(lent)
    }

    /// It as it's lowered, for a program that calls it: with its body if that's its `own`, else with what stands for it.
    pub fn node(&self) -> IRNode {
        let mut node = saved::read(self.lowered);
        if !self.own
            && let IRNode::Function { params, body, .. } = &mut node
        {
            *body = self.stand_in(params);
        }
        node
    }

    /// What's said of its 64-bit numbers, if it has any (see `by_value::written`).
    pub fn wide(&self) -> Option<(Name, (Vec<(Name, Type)>, Type))> {
        match (!self.wide.is_empty()).then(|| saved::read(self.wide))? {
            IRNode::Function { name, params, return_type, .. } => Some((name, (params, return_type))),
            _ => None,
        }
    }

    /// Whether a program that calls it has its body itself.
    pub fn is_own(&self) -> bool {
        self.own
    }

    /// The functions of the libraries' it calls itself.
    pub fn needs(&self) -> impl Iterator<Item = &'static str> {
        let mut from = self.needs;
        std::iter::from_fn(move || (!from.0.is_empty()).then(|| from.text()))
    }

    /// The functions it comes to call that aren't made ahead.
    pub fn calls(&self) -> impl Iterator<Item = &'static str> {
        self.names().filter(|name| !name.starts_with(TAKEN))
    }

    /// Those, and those whose addresses are taken, after `TAKEN`.
    fn names(&self) -> impl Iterator<Item = &'static str> {
        let mut from = self.calls;
        std::iter::from_fn(move || (!from.0.is_empty()).then(|| from.text()))
    }

    /// The runtime's variables it comes to use.
    pub fn touches(&self) -> impl Iterator<Item = &'static str> {
        let mut from = self.variables;
        std::iter::from_fn(move || (!from.0.is_empty()).then(|| (from.text(), from.number()).0))
    }

    /// The names in its code: what each stands for, what it's called, and where it is if that's in the code.
    pub fn symbols(&self) -> impl Iterator<Item = (Kind, &'static [u8], u32)> {
        let mut from = self.symbols;
        std::iter::from_fn(move || {
            (!from.0.is_empty()).then(|| {
                let kind = KINDS[from.number()];
                let at = from.number() as u32;
                (kind, from.bytes(), at)
            })
        })
    }

    /// The body that stands for its own: it's never run, and says what one who looks at it would find in the function's.
    pub fn stand_in(&self, params: &[(Name, Type)]) -> Vec<IRNode> {
        let mut variables = self.variables;
        let variables = std::iter::from_fn(|| (!variables.0.is_empty()).then(|| (variables.text(), variables.number() as u8)));
        stand_in(self.name, params, self.params, variables, self.names())
    }
}

/// See `Function::stand_in`.
fn stand_in<'n>(name: &str, params: &[(Name, Type)], how: &[u8], variables: impl Iterator<Item = (&'n str, u8)>, calls: impl Iterator<Item = &'n str>) -> Vec<IRNode> {
    let mut body = vec![IRNode::Break(MARK)];
    let read = |v: String| Expr::Variable(v.into());
    let address = |v: &str| Expr::Unary { op: Token::Ampersand, expr: read(v.to_string()).into() };
    for ((p, _), how) in params.iter().zip(how) {
        let p = read(format!("{name}_{p}{VAR_NAME_EXTENSION}"));
        body.push(match how & !LENT {
            0 => IRNode::Eval(Expr::Unary { op: Token::Star, expr: p.into() }),
            1 => IRNode::Return(Some(p)),
            2 => IRNode::Eval(p),
            _ => continue,
        });
    }
    for (v, how) in variables {
        if how & READ != 0 {
            body.push(IRNode::Eval(read(v.to_string())));
        }
        if how & CHANGED != 0 {
            body.push(IRNode::Assign { name: v.into(), value: Expr::Literal(Literal::Int(0)) });
        }
        if how & ADDRESSED != 0 {
            body.push(IRNode::Eval(address(v)));
        }
        if how & WHOLE != 0 {
            body.push(IRNode::Eval(crate::frontend::by_value::number(address(v))));
        }
    }
    body.extend(calls.map(|f| match f.strip_prefix(TAKEN) {
        // (in something else, as it is where it's used: alone it would be a statement's call)
        Some(f) => {
            let address = Expr::Call { name: crate::frontend::lower::FN_ADDRESS.into(), args: vec![Expr::Literal(Literal::String(f.into()))] };
            IRNode::Eval(Expr::Cast { expr: address.into(), ty: Type::Pointer(Box::new(Type::U8)) })
        }
        None => IRNode::Call { name: f.into(), args: Vec::new() },
    }));
    body
}

/// What the name of a function whose address is taken comes after, among those one calls.
const TAKEN: char = '&';

/// What a body that stands for another starts with: no loop is that deep.
const MARK: usize = usize::MAX;

/// Whether `body` stands for that of a function made ahead (see `Function::stand_in`).
pub fn stands_in(body: &[IRNode]) -> bool {
    matches!(body.first(), Some(IRNode::Break(MARK)))
}

/// Whether node `n` is a function made ahead, without its own body.
pub fn is_ready(n: &IRNode) -> bool {
    matches!(n, IRNode::Function { body, .. } if stands_in(body))
}

/// The functions made ahead for a program at `opt` for `cpu`, of all of them, `bytes`.
fn setting(bytes: &'static [u8], opt: Opt, cpu: Cpu) -> Option<&'static [u8]> {
    let mut from = In(bytes);
    let settings = from.number();
    let which = (0..settings).map(|_| (from.number(), from.number())).fold(None, |found, (setting, which)| if setting == number(opt, cpu) { Some(which) } else { found })?;
    from.bytes();
    (0..=which).map(|_| from.bytes()).last()
}

/// The functions as they're lowered, of all settings (see `Pool`).
fn pool(bytes: &'static [u8]) -> &'static [u8] {
    let mut from = In(bytes);
    let settings = from.number();
    from.0 = &from.0[2 * 4 * settings..];
    from.bytes()
}

fn number(opt: Opt, cpu: Cpu) -> usize {
    opt as usize * 8 + cpu as usize
}

/// The one program this process makes, at `opt` for `cpu`, is to have the functions made ahead that it calls, of `all`.
pub fn start(all: &'static [u8], opt: Opt, cpu: Cpu) {
    if let Some(bytes) = setting(all, opt, cpu) {
        USED.get_or_init(|| Table { bytes: &bytes[4..], count: In(bytes).number(), pool: pool(all) });
    }
}

/// The program is to be made whole after all, whatever's said later.
pub fn stop() {
    of(&STOPPED).store(true, Ordering::Release);
    of(&LINKED).lock().unwrap().take();
}

fn used() -> Option<&'static Table> {
    USED.get().filter(|_| !of(&STOPPED).load(Ordering::Acquire))
}

pub fn is_used() -> bool {
    used().is_some()
}

/// Function `name` of the runtime, if it's to be had made ahead.
pub fn get(name: &str) -> Option<Function> {
    find(used()?, name).filter(|f| !f.library && !f.own)
}

/// Function `name` of the runtime as it's lowered, if that's made ahead: for a program that has its body itself.
pub fn body(name: &str) -> Option<IRNode> {
    find(used()?, name).filter(|f| !f.library && !f.lowered.is_empty()).map(|f| saved::read(f.lowered))
}

/// Whether the program at hand is to have those of the libraries' too.
pub fn with_libraries(so: bool) {
    of(&LIBRARIES).store(so, Ordering::Release);
}

/// Function `name` of the libraries, if it's to be had made ahead. (A program read whole, or one with a function of its own by
/// that name, has it itself: see `generics::expand`, `lower::write_runtime`.)
pub fn library(name: &str) -> Option<Function> {
    if !of(&LIBRARIES).load(Ordering::Acquire) {
        return None;
    }
    find(used()?, name).filter(|f| f.library && (of(&QUEUES).load(Ordering::Acquire) || !of_queues(name)))
}

/// What's to be had is the same for program `other` (see `practice`) as for the one at hand.
pub fn same_for(other: usize) {
    for each in [&STOPPED, &QUEUES] {
        each[other].store(of(each).load(Ordering::Acquire), Ordering::Release);
    }
}

/// The program at hand says how many a queue may hold: its queues' functions aren't those made ahead, which never ask (see
/// `preprocess`).
pub fn without_queues() {
    of(&QUEUES).store(false, Ordering::Release);
}

/// Whether function `name` has to do with queues (`keep` sees to it that all that call one of these are).
fn of_queues(name: &str) -> bool {
    name.contains("deque")
}

/// `library`, if there's the code of it.
pub fn coded(name: &str) -> Option<Function> {
    library(name).filter(|f| !f.own)
}

/// What stands in the program for function `name`, if `body` says it's left out for the one made ahead (see `generics::AHEAD`).
pub fn left_out(name: &str, body: &[IRNode]) -> Option<Function> {
    if crate::frontend::optimize::called_without(body) == Some(crate::frontend::generics::AHEAD) { library(name) } else { None }
}

/// The program at hand was read without functions of the libraries' it can't have made ahead after all: it's to be read again.
pub fn miss() {
    of(&MISSED).store(true, Ordering::Release);
}

/// Whether it was (see `miss`), said once.
pub fn missed() -> bool {
    of(&MISSED).swap(false, Ordering::AcqRel)
}

/// How many places `count` functions are looked for in: twice as many, or more.
fn places(count: usize) -> usize {
    (count * 2).next_power_of_two()
}

fn find(table: &Table, name: &str) -> Option<Function> {
    let places = table.bytes[4 * table.count..].as_chunks::<2>().0;
    let last = self::places(table.count) - 1;
    let mut at = place(name) & last;
    loop {
        let n = usize::from(u16::from_le_bytes(places[at])).checked_sub(1)?;
        let bytes = &table.bytes[In(&table.bytes[4 * n..]).number()..];
        if In(bytes).bytes() == name.as_bytes() {
            return Some(Function::read(bytes, table.pool));
        }
        at = (at + 1) & last;
    }
}

// ---------------------------------------------------------------- those a program has

/// The code of the functions made ahead that a program calls, for the linker: as an object's.
#[derive(Default, Clone)]
pub struct Linked {
    pub code: Vec<u8>,
    pub addresses: Vec<u8>,
    /// each name, whether it's in this code (1) or another object's (0), where, and whether others see it
    pub symbols: Vec<(String, i16, u32, bool)>,
}

impl Linked {
    /// `functions`, with the names `named` gives their literals and tables.
    pub fn new(functions: &[Function], mut named: impl FnMut(Kind, &str) -> String) -> Linked {
        let mut linked = Linked::default();
        let mut numbers: HashMap<String, u32> = HashMap::default();
        // (one whose loops want to start at a multiple of 64 goes where it takes the fewest bytes to get there, those that
        // fit anywhere between)
        let mut left: Vec<&Function> = functions.iter().collect();
        while !left.is_empty() {
            let at = linked.code.len();
            let room = |f: &Function| (f.past + f.align - at % f.align) % f.align;
            let best = (0..left.len()).min_by_key(|i| (room(left[*i]), left[*i].align == 1, *i)).expect("one at least");
            let next = left.remove(best);
            linked.code.resize(at + room(next), 0xcc);
            linked.put(next, &mut numbers, &mut named);
        }
        linked
    }

    fn put(&mut self, f: &Function, numbers: &mut HashMap<String, u32>, named: &mut impl FnMut(Kind, &str) -> String) {
        let start = self.code.len() as u32;
        let own: Vec<u32> = f
            .symbols()
            .map(|(kind, name, at)| {
                let text = std::str::from_utf8(name).expect("a name");
                let name = match kind {
                    Kind::Literal | Kind::Table => named(kind, text),
                    Kind::Inside => {
                        self.symbols.push((String::new(), 1, start + at, false));
                        return self.symbols.len() as u32 - 1;
                    }
                    Kind::Library => symbol_of(text),
                    _ => text.to_string(),
                };
                *numbers.entry(name).or_insert_with_key(|name| {
                    self.symbols.push((name.clone(), 0, 0, true));
                    self.symbols.len() as u32 - 1
                })
            })
            .collect();
        for address in f.addresses.chunks_exact(10) {
            let field = |at: usize| u32::from_le_bytes([address[at], address[at + 1], address[at + 2], address[at + 3]]);
            self.addresses.extend((start + field(0)).to_le_bytes());
            self.addresses.extend(own[field(4) as usize].to_le_bytes());
            self.addresses.extend(&address[8..]);
        }
        self.code.extend(f.code);
        // (the function itself)
        let symbol = symbol_of(f.name);
        match numbers.get(&symbol) {
            Some(n) => (self.symbols[*n as usize].1, self.symbols[*n as usize].2) = (1, start),
            None => {
                numbers.insert(symbol.clone(), self.symbols.len() as u32);
                self.symbols.push((symbol, 1, start, true));
            }
        }
    }
}

/// What the assembly's name of a function starts with (see `Dialect::function_symbol`).
const SYMBOL: &str = "sf_";

fn symbol_of(name: &str) -> String {
    format!("{SYMBOL}{}", crate::backend::dialect::plain_name(name))
}

/// The program made last calls these.
pub fn link(linked: Linked) {
    *of(&LINKED).lock().unwrap() = Some(linked);
}

/// What the code of those of the program made last says of what isn't in it: functions, variables, texts.
pub fn named() -> Vec<String> {
    of(&LINKED).lock().unwrap().iter().flat_map(|l| &l.symbols).filter(|(_, section, ..)| *section == 0).map(|(name, ..)| name.clone()).collect()
}

/// Those of the program made last, if it calls any.
pub fn linked() -> Option<Linked> {
    of(&LINKED).lock().unwrap().clone()
}

// ---------------------------------------------------------------- made

/// Whether the runtime's functions are being made ahead: all of them are made, whatever the program calls.
pub fn making() -> bool {
    MAKING.load(Ordering::Relaxed)
}

/// The levels and processors they're made ahead for. (`-Os` chooses what goes in place of what by the whole program, for the
/// fewest bytes; `-O0` makes everything as it's written; the assembler built in knows no AVX-512.)
pub const SETTINGS: [(Opt, Cpu); 6] = [
    (Opt::O1, Cpu::Any),
    (Opt::O2, Cpu::Any),
    (Opt::O3, Cpu::Any),
    (Opt::O1, Cpu::Avx2),
    (Opt::O2, Cpu::Avx2),
    (Opt::O3, Cpu::Avx2),
];

/// The runtime's functions made for each of `settings`: what `start` takes. (Nothing else may be compiled meanwhile.) Which
/// each setting has comes first, then they themselves: those that are the same for several are there once.
pub fn make(settings: &[(Opt, Cpu)]) -> Vec<u8> {
    use crate::backend::{Backend, Format, Target};
    let mut out = Out::default();
    let mut different: Vec<Vec<u8>> = Vec::new();
    out.number(settings.len());
    for (opt, cpu) in settings {
        MAKING.store(true, Ordering::Relaxed);
        let made = std::panic::catch_unwind(|| crate::compile_whole(COMMON, Backend::MASM32, Target::WINDOWS_X64, Format::Object, *opt, *cpu));
        MAKING.store(false, Ordering::Relaxed);
        TOLD.lock().unwrap().clear();
        varying();
        match made {
            Ok(Ok(_)) => {}
            Ok(Err(wrong)) => panic!("{wrong}"),
            Err(e) => std::panic::resume_unwind(e),
        }
        let made = std::mem::take(&mut *MADE.lock().unwrap());
        out.number(number(*opt, *cpu));
        out.number(different.iter().position(|d| *d == made).unwrap_or(different.len()));
        if !different.contains(&made) {
            different.push(made);
        }
    }
    out.bytes(&POOL.lock().unwrap().take().unwrap_or_default().bytes.0);
    different.iter().for_each(|made| out.bytes(made));
    out.0
}

/// A function as it's lowered (see `Function::lowered`).
struct Lowered {
    name: Name,
    library: bool,
    params: usize,
    whole: Result<Vec<u8>, String>,
    head: Vec<u8>,
    wide: Vec<u8>,
    needs: Vec<Name>,
}

/// `program`, the one being made ahead, is lowered: what's kept of its functions of the libraries'. (What `wide` says of their
/// 64-bit numbers: see `by_value::written`.)
pub fn lowered(program: &[IRNode], wide: &[(Name, (Vec<(Name, Type)>, Type))]) {
    use crate::frontend::{by_value, runtime};
    let functions = program.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(name.as_str()) } else { None });
    let functions: HashSet<&str> = functions.filter(|name| !runtime::written(name)).collect();
    // (the program's own data: a text of it has another name in another program)
    let own = runtime::variables(true);
    let is_own = |v: &str| own.contains(v.strip_prefix("__sf_g_").unwrap_or(v));
    let variables = program.iter().filter_map(|n| if let IRNode::VarDecl(all) = n { Some(all.iter().map(|v| v.name.as_str())) } else { None }).flatten();
    let variables: HashSet<&str> = variables.filter(|v| !is_own(v)).collect();
    let mut all = Vec::new();
    for node in program {
        let IRNode::Function { name, params, return_type, body } = node else { continue };
        if name == "main" || name == crate::frontend::GLOBALS_FUNCTION || !functions.contains(name.as_str()) {
            continue;
        }
        let (mut needs, mut strange) = (std::collections::BTreeSet::new(), None);
        crate::frontend::optimize::names(body, &mut |named| {
            if functions.contains(named.as_str()) && named != name {
                needs.insert(named.to_string());
            }
            // (a lambda's number is another's in another program too)
            if variables.contains(named.as_str()) || named.starts_with("__sf_lambda") {
                strange = Some(named.to_string());
            }
        });
        let head = IRNode::Function { name: name.clone(), params: params.clone(), return_type: return_type.clone(), body: Vec::new() };
        let Ok(head) = saved::write(&head) else { continue };
        let whole = strange.map_or_else(|| saved::write(node), Err);
        let said = by_value::written(name);
        let wide = wide.iter().find(|(name, _)| *name == said).map(|(name, (params, gives))| IRNode::Function { name: name.clone(), params: params.clone(), return_type: gives.clone(), body: Vec::new() });
        let wide = wide.map(|wide| saved::write(&wide).expect("numbers and nothing else")).unwrap_or_default();
        all.push(Lowered { name: name.clone(), library: true, params: params.len(), whole, head, wide, needs: needs.into_iter().map(Name::from).collect() });
    }
    LOWERED.lock().unwrap().extend(all);
}

/// Functions `written` of the runtime's, being made ahead, are lowered: these too are kept, for the programs that have their
/// bodies.
pub fn runtime_lowered<'n>(written: impl Iterator<Item = &'n IRNode>) {
    let kept = written.filter_map(|node| match node {
        IRNode::Function { name, params, .. } => Some(Lowered { name: name.clone(), library: false, params: params.len(), whole: saved::write(node), head: Vec::new(), wide: Vec::new(), needs: Vec::new() }),
        _ => None,
    });
    LOWERED.lock().unwrap().extend(kept);
}

/// What `x64` found of a function, and its code.
pub struct New<'n> {
    pub name: &'n str,
    pub params: &'n [(Name, Type)],
    pub placed: bool,
    pub by_value: bool,
    pub library: bool,
    /// see `lir::unkept_params`, and `UNUSED`
    pub how: Vec<u8>,
    /// the runtime's variables it uses itself, and how
    pub variables: Vec<(Name, u8)>,
    /// the functions it calls, C's too
    pub calls: HashSet<Name>,
    /// those it only takes the addresses of
    pub taken: std::collections::BTreeSet<Name>,
    /// its assembly
    pub code: String,
    pub symbols: Vec<(String, Kind, String)>,
}

/// Keep `functions`, and those of the libraries' as they're lowered but for `varying`; gives the bodies that stand for them, to be compared with their own (see `x64::make_ready`).
pub fn keep(functions: &[New], varying: &[Name], header: &str, footer: &str) -> HashMap<Name, Vec<IRNode>> {
    let ready: HashMap<&str, &New> = functions.iter().map(|f| (f.name, f)).collect();
    let mut names: Vec<&str> = ready.keys().copied().collect();
    names.sort_unstable();
    let mut bodies = HashMap::default();
    let told: HashSet<Name> = TOLD.lock().unwrap().iter().cloned().collect();
    let facts = FACTS.lock().unwrap().take().unwrap_or_default();
    let kept_as = |name: &str| if told.contains(name) || ready[name].library && ready[name].placed { format!("{name}{FOR_THESE}") } else { name.to_string() };
    names.sort_by_key(|name| kept_as(name));
    // (a lambda has a number for its name, which is another's in another program: so has a copy of a function for one. The
    // libraries give functions with names)
    assert!(!names.iter().any(|name| name.contains("__sf_lambda")), "a function made ahead for a lambda");
    let lowered = std::mem::take(&mut *LOWERED.lock().unwrap());
    let mut all: Vec<(String, Vec<u8>)> = Vec::new();
    // (those there's code of by their names, and those a program has the bodies of; not what calls any other: that may be
    // another in another program)
    let varying: HashSet<&Name> = varying.iter().collect();
    let coded = |name: &str| ready.contains_key(name) && kept_as(name) == name;
    let mut there: HashSet<&str> = lowered.iter().filter(|f| coded(&f.name) || f.whole.is_ok() && !varying.contains(&f.name)).map(|f| f.name.as_str()).collect();
    loop {
        let more: Vec<&str> = lowered.iter().filter(|f| there.contains(f.name.as_str()) && !coded(&f.name) && !f.needs.iter().all(|n| there.contains(n.as_str()))).map(|f| f.name.as_str()).collect();
        if more.is_empty() {
            break;
        }
        there.retain(|name| !more.contains(name));
    }
    let says = |name: &str| [(&facts.still, STILL), (&facts.quiet, QUIET), (&facts.readers, READER)].iter().map(|(all, fact)| if all.contains(name) { usize::from(*fact) } else { 0 }).sum::<usize>();
    let mut pool = POOL.lock().unwrap();
    let pool = pool.get_or_insert_with(Default::default);
    let mut more = |out: &mut Out, f: Option<&Lowered>, whole: bool| {
        let mut part = Out::default();
        f.iter().flat_map(|f| &f.needs).for_each(|n| part.bytes(n.as_bytes()));
        out.bytes(&part.0);
        out.number(f.map_or(0, |f| pool.place(if whole { f.whole.as_ref().expect("a function that can be saved") } else { &f.head })));
        out.number(f.map_or(0, |f| pool.place(&f.wide)));
    };
    for f in &lowered {
        assert!(of_queues(&f.name) || !f.needs.iter().any(|n| of_queues(n)), "{} has to do with queues, and isn't seen to", f.name);
    }
    let of_library: HashMap<&str, &Lowered> = lowered.iter().map(|f| (f.name.as_str(), f)).collect();
    for f in lowered.iter().filter(|f| there.contains(f.name.as_str()) && !coded(&f.name)) {
        let mut out = Out::default();
        out.bytes(f.name.as_bytes());
        out.number(says(&f.name) << 24 | 1 << 27 | usize::from(f.library) << 31);
        let lent = facts.lent.get(&f.name);
        out.bytes(&(0..f.params).map(|i| if lent.is_some_and(|lent| lent.get(i) == Some(&true)) { LENT } else { 0 }).collect::<Vec<u8>>());
        (0..5).for_each(|_| out.bytes(&[]));
        more(&mut out, Some(f), true);
        all.push((f.name.to_string(), out.0));
    }
    for name in &names {
        let f = ready[name];
        // (its own, and those of the ones it calls that are made ahead)
        let (mut variables, mut calls) = (std::collections::BTreeMap::<&str, u8>::new(), std::collections::BTreeSet::<String>::new());
        let (mut seen, mut todo) = (HashSet::from_iter([*name]), vec![*name]);
        while let Some(name) = todo.pop() {
            for (v, how) in &ready[name].variables {
                *variables.entry(v).or_default() |= how;
            }
            calls.extend(ready[name].taken.iter().map(|f| format!("{TAKEN}{f}")));
            for called in &ready[name].calls {
                if !ready.contains_key(called.as_str()) {
                    calls.insert(called.to_string());
                } else if seen.insert(called) {
                    todo.push(called);
                }
            }
        }
        bodies.insert(Name::from(name), stand_in(name, f.params, &f.how, variables.iter().map(|(v, how)| (*v, *how)), calls.iter().map(String::as_str)));
        let (align, past, object) = assembled(f, header, footer, &kept_as);
        let said = says(name);
        let mut out = Out::default();
        out.bytes(kept_as(name).as_bytes());
        out.number(usize::from(f.placed) | usize::from(f.by_value) << 1 | (align.trailing_zeros() as usize) << 2 | past << 5 | said << 24 | usize::from(f.library) << 31);
        let lent = facts.lent.get(*name);
        out.bytes(&f.how.iter().enumerate().map(|(i, how)| if lent.is_some_and(|lent| lent.get(i) == Some(&true)) { how | LENT } else { *how }).collect::<Vec<u8>>());
        let mut part = Out::default();
        for (v, how) in &variables {
            part.bytes(v.as_bytes());
            part.number(*how as usize);
        }
        out.bytes(&part.0);
        let mut part = Out::default();
        calls.iter().for_each(|c| part.bytes(c.as_bytes()));
        out.bytes(&part.0);
        out.bytes(&object.symbols.0);
        out.bytes(&object.code);
        out.bytes(&object.addresses.0);
        let its = of_library.get(*name).copied().filter(|its| if its.library { coded(name) } else { f.placed && coded(name) && there.contains(name) && its.whole.is_ok() });
        more(&mut out, its, its.is_some_and(|its| !its.library));
        all.push((kept_as(name), out.0));
    }
    all.sort();
    let mut out = Out::default();
    out.number(all.len());
    // (then where each is, and which is where its name is looked for first: see `find`)
    let mut places = vec![0u16; places(all.len())];
    let mut at = 4 * all.len() + 2 * places.len();
    for (n, (name, f)) in all.iter().enumerate() {
        out.number(at);
        at += f.len();
        let free = (place(name)..).map(|at| at % places.len()).find(|at| places[*at] == 0).expect("twice as many places as names");
        places[free] = u16::try_from(n + 1).expect("few functions");
    }
    places.iter().for_each(|n| out.0.extend(n.to_le_bytes()));
    all.iter().for_each(|(_, f)| out.0.extend(f));
    *MADE.lock().unwrap() = out.0;
    bodies
}

struct Assembled {
    code: Vec<u8>,
    addresses: Out,
    symbols: Out,
}

/// The machine code of `f`, and where it's to be: how many bytes past a multiple of how much, so that the loops in it start
/// where they want to with the least between.
fn assembled(f: &New, header: &str, footer: &str, kept_as: &dyn Fn(&str) -> String) -> (usize, usize, Assembled) {
    let align = f.code.lines().filter_map(|l| l.trim().strip_prefix("align ")?.parse::<usize>().ok()).max().unwrap_or(1);
    let object = |past: usize| {
        let mut text = header.to_string();
        for (name, kind, _) in &f.symbols {
            text.push_str(&format!("extrn {name}:{}\n", if matches!(kind, Kind::Function | Kind::Library | Kind::Outside) && !name.starts_with("__imp_") { "proc" } else { "byte" }));
        }
        text.push_str(crate::backend::dialect::MASM_CODE[0]);
        if past > 0 {
            text.push_str(&format!("db {}\n", vec!["204"; past].join(",")));
        }
        text.push_str(&f.code);
        text.push_str(footer);
        crate::assembler::assemble(&text).unwrap_or_else(|e| panic!("{}: {e}", f.name))
    };
    let (_, past, bytes) = (0..align).map(|past| (object(past), past)).map(|(bytes, past)| (crate::linker::code_of(&bytes).0.len() - past, past, bytes)).min_by_key(|(size, past, _)| (*size, *past)).expect("one at least");
    let (code, addresses, names) = crate::linker::code_of(&bytes);
    let mut made = Assembled { code: code[past..].to_vec(), addresses: Out::default(), symbols: Out::default() };
    let mut numbers: HashMap<u32, usize> = HashMap::default();
    for address in addresses.chunks_exact(10) {
        let field = |at: usize| u32::from_le_bytes([address[at], address[at + 1], address[at + 2], address[at + 3]]);
        let next = numbers.len();
        let number = *numbers.entry(field(4)).or_insert(next);
        if number == next {
            let (name, section, value) = &names[field(4) as usize];
            let (kind, text) = match f.symbols.iter().find(|(symbol, ..)| symbol == name) {
                Some((_, kind, text)) => (*kind, text.as_str()),
                None if *section == 1 => (Kind::Inside, ""),
                None => panic!("{}: {name}", f.name),
            };
            made.symbols.number(KINDS.iter().position(|k| *k == kind).expect("a kind"));
            made.symbols.number(if kind == Kind::Inside { *value as usize - past } else { 0 });
            made.symbols.bytes(if kind == Kind::Library { kept_as(text) } else { text.to_string() }.as_bytes());
        }
        made.addresses.number(field(0) as usize - past);
        made.addresses.number(number);
        made.addresses.0.extend(&address[8..]);
    }
    (align, past, made)
}
