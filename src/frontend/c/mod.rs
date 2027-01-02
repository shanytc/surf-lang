//! C, as it is: a `.c` file is read by C's own rules (`7 / 2` is 3, a `char` has one byte, a `float` four), and made the
//! same form a program of Surf's comes to, which the rest of the compiler goes on with.
//!
//! The file and what it includes are made tokens (`lex`, `pp`); its declarations are read first (`decl`), then the
//! bodies of its functions, each by itself (`stmt`, `expr`), on several threads if there are many.

mod bytes;
mod decl;
mod expr;
mod headers;
mod heap;
mod jumps;
mod lex;
mod pp;
mod prints;
mod shared;
mod sorts;
mod stmt;
mod types;
mod value;
mod vectors;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use self::decl::Place;
use self::jumps::St;
use self::lex::{w, Tok, Words, K, P};
use self::pp::Preprocessor;
use self::stmt::Cases;
use self::types::*;
use self::value::Base;
use super::clib;
use super::names::Name;
use super::parser::GLOBAL_PREFIX;
use super::{Data, IRNode, Local, Type};
use crate::backend::target::{Arch, Os, Target as System};
use crate::diagnostics::{CompileError, Diagnostic, Sources, Span};
use crate::fast::{HashMap, HashSet};

/// How many bytes a `wchar_t` has on Windows.
const WCHAR: usize = 2;

/// What's wrong with a program: where, what, and what may help.
#[derive(Debug, Clone)]
pub struct Problem {
    pub at: u32,
    pub message: String,
    pub help: Option<String>,
}

impl Problem {
    pub fn new(at: u32, message: impl Into<String>) -> Problem {
        Problem { at, message: message.into(), help: None }
    }
}

type R<T> = Result<T, Box<Problem>>;

/// What a name stands for.
#[derive(Clone, Copy, Debug)]
enum Sym {
    Var { name: Name, ty: Ty, global: bool },
    /// a struct a function takes: a variable with the address of its copy
    Held { name: Name, ty: Ty },
    Const(i64, Ty),
    Function { ty: Ty },
    Typedef(Ty),
}

/// A function's body: its tokens, to be read once all that's declared in the file is known.
struct Body {
    word: u32,
    ty: Ty,
    params: Vec<u32>,
    start: usize,
    end: usize,
    at: u32,
    pack: i64,
}

/// A variable that's there as long as the program runs.
struct Global {
    name: Name,
    ty: Ty,
    /// what it starts with (None: all 0)
    bytes: Option<Vec<u8>>,
    places: Vec<Place>,
    /// only said to be somewhere
    elsewhere: bool,
    align: i64,
    at: u32,
}

/// What a variable of the file's starts with, where that's long: `{...}`, read once all that's declared in the file is known.
struct Table {
    /// which of the file's
    global: usize,
    ty: Ty,
    start: usize,
    pack: i64,
}

/// What a `break` is out of: a loop, or a `switch` (whose end is a label).
enum Target {
    Loop(u32),
    Switch(u32),
}

/// A function, read.
struct Made {
    node: IRNode,
    name: Name,
    params: Vec<(Name, Type)>,
    gives: Type,
}

/// Reads declarations, statements and expressions: one for the file, and one for each function in it.
struct Reader<'a> {
    words: &'a Words,
    toks: &'a [Tok],
    /// (in the whole file's: see `braces`)
    braces: Vec<u32>,
    i: usize,
    types: Types<'a>,
    /// the file's, for a function's
    file: Option<&'a Reader<'a>>,

    syms: HashMap<u32, (Sym, u32)>,
    tags: HashMap<u32, (Ty, u32)>,
    /// what names stood for before those of the block being read, which ends that
    before: Vec<(bool, u32, Option<(Sym, u32)>, Option<(Ty, u32)>)>,
    blocks: Vec<usize>,

    windows: bool,
    /// the shortest code is asked for
    small: bool,
    wchar: Ty,
    size_type: Ty,
    difference: Ty,
    pack: i64,
    /// the bytes of a vector an attribute just read told of (see `as_vector`)
    vector: Option<i64>,

    // ---- the file's ----
    bodies: Vec<Body>,
    tables: Vec<Table>,
    /// the functions written in the file
    own: HashSet<u32>,
    /// those to be called, never put in place of their calls (`__attribute__((noinline))`), and whether the declaration being read says so
    apart: HashSet<u32>,
    says_apart: bool,
    globals: Vec<Global>,
    global_at: HashMap<Name, usize>,
    /// how many globals without a name of their own there are
    statics: u32,
    /// the texts that are variables, by what's in them
    texts: HashMap<Arc<Vec<u8>>, Name>,
    /// functions of the system's whose address is used, and all it calls
    outside: HashMap<u32, Outside>,
    /// C's functions of doubles called for those of floats (`sinf`)
    doubles: std::collections::BTreeSet<&'static str>,
    /// it prints what's left to functions of Surf's own (see `prints`)
    formatter: u8,
    /// `malloc` and its kin are Surf's own
    heap: bool,
    /// `qsort` is a function made for its comparison, and those there are to be
    sorts: bool,
    copies: bool,
    sorted: std::collections::BTreeSet<(i64, Name)>,
    /// the entries of functions that take `...` whose addresses are taken (see `common::entry`)
    entries: HashSet<Name>,
    /// where what `library.c` has starts
    library: u32,
    in_params: bool,
    param_names: Vec<u32>,

    // ---- a function's ----
    function_word: u32,
    function_name: Name,
    returns: Ty,
    /// the hidden parameters: where the arguments a `...` stands for are, and where the struct it gives goes
    rest: Option<Name>,
    result: Option<Name>,
    vars: Vec<Local>,
    /// the variables whose address is taken somewhere in the function, by their words
    addressed: HashSet<u32>,
    shared: HashSet<Name>,
    fresh: HashSet<Name>,
    named: HashMap<u32, u32>,
    temps: u32,
    out: Vec<St>,
    /// what's to be done once the expression being read has its value (`p++`)
    after: Vec<IRNode>,
    /// where in it what belongs to the part being read starts
    after_from: usize,
    /// a statement is being read, not a part of one; how deep in its parts
    statement: bool,
    depth: u32,
    targets: Vec<Target>,
    switches: Vec<Cases>,
    labels: HashMap<u32, (u32, bool, u32)>,
    twice: Option<(u32, u32)>,
    labelled: bool,
    ids: u32,
}

impl<'a> Reader<'a> {
    fn new(words: &'a Words, toks: &'a [Tok], system: System) -> Self {
        let windows = system.os == Os::Windows;
        let types = Types::new(!windows);
        let (wchar, size_type, difference) = if windows { (USHORT, ULLONG, LLONG) } else { (INT, ULONG, LONG) };
        Reader::with(words, toks, types, None, windows, (wchar, size_type, difference))
    }

    /// One for the functions of `file`.
    fn within_file(file: &'a Reader<'a>) -> Self {
        Reader::with(file.words, file.toks, Types::inside(&file.types), Some(file), file.windows, (file.wchar, file.size_type, file.difference))
    }

    fn with(words: &'a Words, toks: &'a [Tok], types: Types<'a>, file: Option<&'a Reader<'a>>, windows: bool, (wchar, size_type, difference): (Ty, Ty, Ty)) -> Self {
        Reader {
            words,
            toks,
            braces: Vec::new(),
            i: 0,
            types,
            file,
            syms: HashMap::default(),
            tags: HashMap::default(),
            before: Vec::new(),
            blocks: Vec::new(),
            windows,
            small: file.is_some_and(|f| f.small),
            heap: file.is_some_and(|f| f.heap),
            sorts: file.is_some_and(|f| f.sorts),
            copies: file.is_some_and(|f| f.copies),
            sorted: Default::default(),
            wchar,
            size_type,
            difference,
            pack: 0,
            vector: None,
            bodies: Vec::new(),
            tables: Vec::new(),
            own: HashSet::default(),
            apart: HashSet::default(),
            says_apart: false,
            globals: Vec::new(),
            global_at: HashMap::default(),
            statics: 0,
            texts: HashMap::default(),
            outside: HashMap::default(),
            doubles: Default::default(),
            formatter: 0,
            entries: HashSet::default(),
            library: u32::MAX,
            in_params: false,
            param_names: Vec::new(),
            function_word: 0,
            function_name: Name::default(),
            returns: VOID,
            rest: None,
            result: None,
            vars: Vec::new(),
            addressed: HashSet::default(),
            shared: HashSet::default(),
            fresh: HashSet::default(),
            named: HashMap::default(),
            temps: 0,
            out: Vec::new(),
            after: Vec::new(),
            after_from: 0,
            statement: false,
            depth: 0,
            targets: Vec::new(),
            switches: Vec::new(),
            labels: HashMap::default(),
            twice: None,
            labelled: false,
            ids: 0,
        }
    }

    // ---- tokens ----

    fn tok(&self) -> Tok {
        self.toks[self.i.min(self.toks.len() - 1)]
    }

    fn eat(&mut self, p: P) -> bool {
        let is = self.tok().is(p);
        self.i += usize::from(is);
        is
    }

    fn want(&mut self, p: P) -> R<()> {
        if self.eat(p) {
            return Ok(());
        }
        let sign = lex::sign_text(p as u32);
        let mut problem = self.unexpected(&format!("`{sign}`"));
        // (what's missing at a line's end is missing there, not on the next line)
        if p == P::Semi && self.i > 0 {
            problem.at = self.toks[self.i - 1].at;
        }
        Err(problem)
    }

    fn name(&mut self) -> R<u32> {
        let t = self.tok();
        if t.k == K::Ident && t.v >= w::LAST_KEYWORD {
            self.i += 1;
            return Ok(t.v);
        }
        Err(self.unexpected("a name"))
    }

    fn wrong(&self, at: u32, message: impl Into<String>) -> Box<Problem> {
        Box::new(Problem::new(at, message))
    }

    fn unexpected(&self, wanted: &str) -> Box<Problem> {
        let t = self.tok();
        let found = match t.k {
            K::End => "the end of the file".to_string(),
            _ => format!("`{}`", String::from_utf8_lossy(self.words.spelling(&t))),
        };
        self.wrong(t.at, format!("expected {wanted}, found {found}"))
    }

    fn type_name(&self, ty: Ty) -> String {
        self.types.name(ty, self.words)
    }

    // ---- names ----

    fn level(&self) -> u32 {
        self.blocks.len() as u32
    }

    fn enter(&mut self) {
        self.blocks.push(self.before.len());
    }

    fn leave(&mut self) {
        let start = self.blocks.pop().unwrap_or(0);
        for (tag, word, sym, ty) in self.before.drain(start..).rev() {
            if tag {
                match ty {
                    Some(ty) => self.tags.insert(word, ty),
                    None => self.tags.remove(&word),
                };
            } else {
                match sym {
                    Some(sym) => self.syms.insert(word, sym),
                    None => self.syms.remove(&word),
                };
            }
        }
    }

    fn add(&mut self, word: u32, sym: Sym) {
        let level = self.level();
        let old = self.syms.insert(word, (sym, level));
        if level > 0 {
            self.before.push((false, word, old, None));
        }
    }

    fn find(&self, word: u32) -> Option<Sym> {
        match self.syms.get(&word) {
            Some((sym, _)) => Some(*sym),
            None => self.file.and_then(|f| f.find(word)),
        }
    }

    /// What `word` stands for if that's said in this very block.
    fn symbol_here(&self, word: u32) -> Option<Sym> {
        self.syms.get(&word).filter(|(_, level)| *level == self.level()).map(|(sym, _)| *sym)
    }

    fn add_tag(&mut self, word: u32, ty: Ty) {
        let level = self.level();
        let old = self.tags.insert(word, (ty, level));
        if level > 0 {
            self.before.push((true, word, None, old));
        }
    }

    fn find_tag(&self, word: u32) -> Option<Ty> {
        match self.tags.get(&word) {
            Some((ty, _)) => Some(*ty),
            None => self.file.and_then(|f| f.find_tag(word)),
        }
    }

    fn tag_here(&self, word: u32) -> Option<Ty> {
        self.tags.get(&word).filter(|(_, level)| *level == self.level()).map(|(ty, _)| *ty)
    }

    fn is_own(&self, word: u32) -> bool {
        self.own.contains(&word) || self.file.is_some_and(|f| f.is_own(word))
    }

    /// The name function `word` of the program has from here on: none of the C library's, or of Surf's own.
    fn own_name(&self, word: u32) -> Name {
        if word == w::MAIN { "main".into() } else { format!("{}{}", self.words.text(word), clib::OWN).into() }
    }

    /// The name that calls function `word`.
    fn function_name(&mut self, word: u32, _at: u32) -> R<Name> {
        if self.is_own(word) {
            return Ok(self.own_name(word));
        }
        let name = self.words.text(word);
        if let Some(kin) = self.heaps_own(name) {
            return Ok(kin);
        }
        // (one that may start a thread is called by a function that tells the heap so)
        self.is_outside(word, false);
        Ok(if self.outside.get(&word).is_some_and(|o| o.starts) { self.outside_name(word) } else { name.into() })
    }

    /// The function of Surf's own heap that's `name` in this program, if there is one.
    fn heaps_own(&mut self, name: &str) -> Option<Name> {
        let kin = heap::own_kin(name).filter(|_| self.heap)?;
        self.formatter |= heap::USED;
        Some(format!("{kin}{}", clib::OWN).into())
    }

    /// Whether function `word` is the program's, or Surf's in the place of one of the system's.
    fn is_ours(&self, word: u32) -> bool {
        self.is_own(word) || self.heap && heap::own_kin(self.words.text(word)).is_some()
    }

    /// The name of what's at function `word`'s address.
    fn function_address(&mut self, word: u32) -> Name {
        let name = self.words.text(word);
        let taken = match self.find(word) {
            Some(Sym::Function { ty }) => match self.types.kind(ty) {
                Kind::Function { returns, params, variadic: true, .. } if self.windows => {
                    let first = self.types.in_memory(*returns) && self.types.as_number(*returns).is_none();
                    Some(params.len() + usize::from(first))
                }
                _ => None,
            },
            _ => None,
        };
        // (one that takes `...`: called by address it's given all as C's rules have it, see `common::entry`)
        let entry = |function: Name| Name::from(format!("{ENTRY}{}_{function}", taken.unwrap_or(0)));
        if self.is_own(word) {
            let own = self.own_name(word);
            if taken.is_none() {
                return own;
            }
            self.entries.insert(entry(own));
            return entry(own);
        }
        if self.windows && let Some(kin) = prints::own_kin(name) {
            self.formatter |= prints::WHOLE;
            let kin = Name::from(format!("{kin}{}", clib::OWN));
            if taken.is_none() {
                return kin;
            }
            self.entries.insert(entry(kin));
            return entry(kin);
        }
        if let Some(kin) = self.heaps_own(name) {
            return kin;
        }
        // (one of the system's: a function of ours that calls it, as where it is is known only once the program runs)
        self.is_outside(word, true);
        self.outside_name(word)
    }

    /// Function `word`, declared here, is none of the program's.
    fn is_outside(&mut self, word: u32, address: bool) {
        if let Some(known) = self.outside.get_mut(&word) {
            known.address |= address;
            return;
        }
        let Some(Sym::Function { ty }) = self.find(word) else { return };
        let Kind::Function { returns, params, variadic, .. } = self.types.kind(ty).clone() else { return };
        // (structs as they're handed over: see `Types::as_number`)
        let handed = |ty: Ty| match self.types.as_number(ty) {
            Some(number) => self.types.ir(number),
            None if self.types.in_memory(ty) => value::bytes(),
            None => self.types.ir(ty),
        };
        let mut params: Vec<Type> = params.iter().map(|p| handed(*p)).collect();
        let gives = handed(returns);
        if self.types.in_memory(returns) && self.types.as_number(returns).is_none() {
            params.insert(0, value::bytes());
        }
        let starts = self.heap && heap::may_start_threads(self.words.text(word));
        self.outside.insert(word, Outside { address: address || starts, gives, params, variadic, starts });
    }

    fn outside_name(&self, word: u32) -> Name {
        let name = self.words.text(word);
        // (what it's given after those it names isn't known: gone on to as it is)
        let start = if self.outside.get(&word).is_some_and(|o| o.variadic) { GOES_TO } else { "0at_" };
        format!("{start}{name}{}", clib::OWN).into()
    }

    // ---- variables ----

    /// Everything as it is before a function is read.
    fn begin(&mut self, b: &Body, returns: Ty) {
        (self.function_word, self.returns, self.pack) = (b.word, returns, b.pack);
        self.function_name = self.own_name(b.word);
        (self.rest, self.result, self.twice) = (None, None, None);
        (self.statement, self.labelled, self.in_params) = (false, false, false);
        (self.depth, self.ids, self.temps, self.statics) = (0, 0, 0, 0);
        self.leave_all();
        self.vars.clear();
        self.shared.clear();
        self.fresh.clear();
        self.named.clear();
        self.out.clear();
        self.after.clear();
        self.after_from = 0;
        self.targets.clear();
        self.switches.clear();
        self.labels.clear();
        // (`&x`, `&(x)`)
        self.addressed.clear();
        let mut address = false;
        for t in &self.toks[b.start..b.end] {
            match t.k {
                K::Punct if t.is(P::And) => address = true,
                K::Punct if t.is(P::LParen) => {}
                K::Ident if address => {
                    self.addressed.insert(t.v);
                    address = false;
                }
                _ => address = false,
            }
        }
    }

    fn leave_all(&mut self) {
        while !self.blocks.is_empty() {
            self.leave();
        }
    }

    /// The name of a parameter, by that of the variable it is in the function: a function's parameters are known by theirs
    /// alone (`p` is `f_p_var` in `f`).
    fn param_name(&self, var: &Name) -> Name {
        var[self.function_name.len() + 1..].trim_end_matches("_var").into()
    }

    /// The name variable `word` of this function has from here on: one for each of that name.
    fn local_name(&mut self, word: u32) -> Name {
        let n = self.named.entry(word).or_insert(0);
        *n += 1;
        let text = self.words.text(word);
        let name: Name = if *n == 1 { format!("{}_{text}_var", self.function_name) } else { format!("{}_{text}.{n}_var", self.function_name) }.into();
        if self.addressed.contains(&word) {
            self.shared.insert(name);
        }
        name
    }

    /// A new variable for a value of this function's own.
    fn temp(&mut self, ty: Type) -> Name {
        let name = self.hidden("t");
        self.vars.push(Local { name, ty, init: None, data: None });
        name
    }

    /// A new variable for a struct or an array.
    fn area(&mut self, ty: Ty) -> Name {
        let name = self.hidden("s");
        let holds = self.types.ir(ty);
        self.vars.push(Local { name, ty: holds, init: None, data: None });
        self.fresh.insert(name);
        name
    }

    /// The name of a global that has none in the file, or the same as others: that of this function's `static` `word`, or of
    /// a value with no name. (A number first, as no name in the file has.)
    fn hidden_global(&self, word: Option<u32>) -> Name {
        let mut name = format!("{GLOBAL_PREFIX}{}_", self.statics);
        if self.function_word != 0 {
            let function = self.words.text(self.function_word);
            name.push_str(&format!("{}{function}", function.len()));
        } else {
            name.push('0');
        }
        if let Some(word) = word {
            name.push('_');
            name.push_str(self.words.text(word));
        }
        name.into()
    }

    fn is_global(&self, name: &Name) -> bool {
        name.starts_with(GLOBAL_PREFIX)
    }

    /// Whether only this function's own names lead to variable `name`.
    fn is_private(&self, name: &Name) -> bool {
        !self.is_global(name) && !self.shared.contains(name)
    }

    /// Whether `name` holds a struct made just now, for one use.
    fn is_fresh(&self, name: &Name) -> bool {
        self.fresh.contains(name)
    }

    /// The variable that holds `text`.
    fn text_global(&mut self, text: &Arc<Vec<u8>>) -> Name {
        if let Some(name) = self.texts.get(text) {
            return *name;
        }
        // (named by what's in it: two functions with the same share one)
        let hash = text.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
        let name: Name = format!("{GLOBAL_PREFIX}0t{hash:x}_{}", text.len()).into();
        self.texts.insert(text.clone(), name);
        name
    }

    /// `g` as the rest of the compiler has it.
    fn finished(&mut self, g: Global) -> Local {
        let size = self.types.size(g.ty).unwrap_or(0);
        let ty = self.types.ir(g.ty);
        let Some(bytes) = g.bytes.filter(|b| b.iter().any(|b| *b != 0) || !g.places.is_empty()) else {
            return Local { name: g.name, ty, init: None, data: None };
        };
        if g.places.is_empty() {
            return Local { name: g.name, ty, init: None, data: Some(Data::Bytes(bytes)) };
        }
        let mut words: Vec<(Name, i64)> = bytes
            .chunks(8)
            .map(|c| {
                let mut all = [0; 8];
                all[..c.len()].copy_from_slice(c);
                (Name::default(), i64::from_le_bytes(all))
            })
            .collect();
        for p in g.places {
            let name = match p.of {
                Base::Var(name, ..) => name,
                Base::Function(word) => self.function_address(word),
                Base::Text(text) => self.text_global(&text),
                _ => continue,
            };
            words[(p.off / 8) as usize] = (name, p.plus);
        }
        let ty = if size % 8 == 0 { ty } else { Type::Array(Box::new(Type::U8), words.len() * 8) };
        Local { name: g.name, ty, init: None, data: Some(Data::Addresses(words)) }
    }
}

/// A function of the system's that a program uses.
#[derive(Clone)]
struct Outside {
    /// its address is taken
    address: bool,
    gives: Type,
    params: Vec<Type>,
    /// it takes `...`
    variadic: bool,
    /// it may start a thread (see `heap`)
    starts: bool,
}

/// A program of C, as the rest of the compiler goes on with it.
pub struct Program {
    pub nodes: Vec<IRNode>,
    pub functions: Vec<(Name, Vec<(Name, Type)>, Type)>,
    /// the functions of the system's it calls, and what each gives
    pub outside: Vec<(Name, Type)>,
    /// whether it asks for what it was started with (`int main(int argc, char **argv)`)
    pub arguments: bool,
    /// the sizes and comparisons it sorts by (see `sorts`)
    sorts: Vec<(i64, Name)>,
    /// its functions that are called, never put in place of their calls: it says so
    apart: Vec<Name>,
}

/// What a program is read with.
pub struct Options<'o> {
    pub defines: &'o [(String, String)],
    pub target: System,
    /// the shortest code is asked for
    pub small: bool,
    /// where headers are looked for, besides next to the file and among Surf's own
    pub folders: &'o [PathBuf],
    /// `malloc` and its kin are Surf's (`include/heap.c`), not the system's
    pub heap: bool,
    /// `qsort` by a comparison that's known is a function made for it
    pub sorts: bool,
    /// `memcpy` and `memcmp` of a number of bytes that isn't known are Surf's (`include/copies.c`)
    pub copies: bool,
    /// functions that are the program's, though they aren't in this file
    pub own: &'o [String],
}

/// What a file has in reading errors: its files, and what's wrong in them.
fn told(pp: &Preprocessor, problems: Vec<Problem>) -> CompileError {
    let mut sources = Sources::default();
    let mut told = Vec::new();
    let mut starts: HashMap<usize, usize> = HashMap::default();
    let mut end = 0;
    for p in &problems {
        let f = pp.known.file_at(p.at);
        let file = &pp.known.files[f];
        let start = *starts.entry(f).or_insert_with(|| {
            let text = String::from_utf8_lossy(file.text);
            sources.add(&file.name, &text);
            let start = end;
            end += text.chars().count() + 1;
            start
        });
        let at = (p.at.saturating_sub(file.base) as usize).min(file.text.len());
        let chars = |bytes: &[u8]| String::from_utf8_lossy(bytes).chars().count();
        let rest = &file.text[at..];
        let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_' || *b >= 0x80;
        let len = match rest.first() {
            Some(b) if word(b) => rest.iter().position(|b| !word(b)).unwrap_or(rest.len()),
            Some(b'"') => rest[1..].iter().position(|b| matches!(b, b'"' | b'\n')).map_or(1, |n| n + 2),
            _ => 1,
        };
        let from = start + chars(&file.text[..at]);
        let mut d = Diagnostic::error(&p.message).label(Span::new(from, from + chars(&rest[..len.min(rest.len())]).max(1)), "");
        if let Some(help) = &p.help {
            d = d.help(help);
        }
        told.push(d);
    }
    CompileError::in_sources(sources, told)
}

/// The names every program finds defined.
fn defined(o: &Options) -> String {
    let mut text = String::from("#define __SURF__ 1\n#define __STDC__ 1\n#define __STDC_VERSION__ 201112L\n#define __STDC_HOSTED__ 1\n#define __SIZEOF_INT128__ 16\ntypedef __int128 __int128_t;\ntypedef unsigned __int128 __uint128_t;\n#define __ATOMIC_RELAXED 0\n#define __ATOMIC_CONSUME 1\n#define __ATOMIC_ACQUIRE 2\n#define __ATOMIC_RELEASE 3\n#define __ATOMIC_ACQ_REL 4\n#define __ATOMIC_SEQ_CST 5\n#define __STDC_NO_COMPLEX__ 1\n#define __STDC_NO_THREADS__ 1\n#define __STDC_NO_VLA__ 1\n");
    let more: &[&str] = match o.target.os {
        Os::Windows => &["_WIN32", "_WIN64", "WIN32", "WIN64", "__WIN32__"],
        Os::Linux => &["__linux__", "__linux", "linux", "__unix__", "__unix", "unix", "__gnu_linux__", "__ELF__", "__LP64__", "_LP64"],
        Os::MacOs => &["__APPLE__", "__MACH__", "__LP64__", "_LP64"],
    };
    let cpu: &[&str] = match o.target.arch {
        Arch::X64 => &["__x86_64__", "__x86_64", "__amd64__", "__amd64", "__SSE2__"],
        _ => &["__i386__", "__i386", "i386"],
    };
    for name in more.iter().chain(cpu) {
        text.push_str(&format!("#define {name} 1\n"));
    }
    for (name, value) in o.defines {
        text.push_str(&format!("#define {name} {value}\n"));
    }
    text
}

/// How many errors are told.
const MOST_PROBLEMS: usize = 20;

/// Reads the program `text`, file `name`.
pub fn read(name: &str, path: &Path, text: &str, o: &Options) -> Result<Program, CompileError> {
    let (mut program, formatter) = read_file(name, path, text, o)?;
    // (sorts by a comparison that's known: see `sorts`)
    for (size, by) in std::mem::take(&mut program.sorts) {
        let (text, own, functions) = sorts::made(size, &by, &program.nodes);
        for f in functions {
            let IRNode::Function { name, params, return_type, .. } = &f else { continue };
            program.functions.push((*name, params.clone(), return_type.clone()));
            program.nodes.push(f);
        }
        let options = Options { defines: &[], folders: &[], heap: false, sorts: false, copies: false, own: &own, ..*o };
        program.add(read_file("Surf's sort.c", Path::new("sort.c"), &text, &options)?.0);
    }
    // (a program that starts threads and never asks for memory has nothing to share)
    let heap = if formatter & heap::USED != 0 { heap::HEAP } else { heap::NONE };
    for (which, name, text) in [
        (prints::WHOLE, "printf.c", prints::FORMATTER),
        (prints::IN_PIECES, "pieces.c", prints::PIECES),
        (heap::USED | heap::SHARED, "heap.c", heap),
        (bytes::USED, "copies.c", bytes::COPIES),
    ] {
        if formatter & which != 0 {
            let (own, _) = read_file(&format!("Surf's {name}"), Path::new(name), text, &Options { defines: &[], folders: &[], heap: false, sorts: false, copies: false, ..*o })?;
            program.add(own);
        }
    }
    crate::fast::done("C: with what's Surf's own");
    program.leave_unreached();
    crate::fast::done("C: what's reached found");
    Ok(program)
}

fn read_file(name: &str, path: &Path, text: &str, o: &Options) -> Result<(Program, u8), CompileError> {
    let mut pp = Preprocessor::new(o.folders);
    pp.text("<defined>", None, Box::leak(defined(o).into_boxed_str()).as_bytes());
    pp.text(name, Some(path.to_path_buf()), Box::leak(text.to_string().into_boxed_str()).as_bytes());
    if pp.words.names_built_in() {
        pp.text("<builtins.c>", None, headers::BUILT_IN.as_bytes());
    }
    let library = pp.after("<library.c>", headers::LIBRARY);
    crate::fast::done("C: the files read");
    if !pp.problems.is_empty() {
        let mut problems = std::mem::take(&mut pp.problems);
        problems.truncate(MOST_PROBLEMS);
        return Err(told(&pp, problems));
    }
    let end = pp.out.last().map_or(0, |t| t.at);
    pp.out.push(Tok { at: end, v: 0, k: K::End, flags: 0 });
    let made = program(&pp, library, o).map_err(|mut problems| {
        problems.sort_by_key(|p| p.at);
        problems.truncate(MOST_PROBLEMS);
        told(&pp, problems)
    });
    let words: Vec<Arc<Vec<Tok>>> = pp.known.files.drain(..).map(|f| f.toks).collect();
    crate::fast::given_back((words, std::mem::take(&mut pp.out)));
    crate::fast::left(pp);
    made
}

/// `bodies` without those of Surf's own headers that nothing in the program names.
fn named_bodies(pp: &Preprocessor, bodies: Vec<Body>) -> Vec<Body> {
    let ours: Vec<bool> = bodies.iter().map(|b| pp.known.files[pp.known.file_at(b.at)].name.starts_with('<')).collect();
    if !ours.contains(&true) {
        return bodies;
    }
    // (each word's function among them, one more than its place)
    let mut function = vec![0; pp.words.len()];
    for (i, b) in bodies.iter().enumerate().filter(|(i, _)| ours[*i]) {
        function[b.word as usize] = i + 1;
    }
    let mut named = vec![false; bodies.len()];
    let mut todo = Vec::new();
    let mut from = 0;
    let look = |toks: &[Tok], todo: &mut Vec<usize>, named: &mut Vec<bool>| {
        for t in toks.iter().filter(|t| t.k == K::Ident) {
            let i = function[t.v as usize];
            // (not where it's written)
            if i > 0 && !named[i - 1] && bodies[i - 1].at != t.at {
                named[i - 1] = true;
                todo.push(i - 1);
            }
        }
    };
    // (the program itself first, by several threads)
    let mut rest: Vec<&[Tok]> = Vec::new();
    for (i, b) in bodies.iter().enumerate() {
        if ours[i] {
            rest.push(&pp.out[from..b.start]);
            from = b.end;
        }
    }
    rest.push(&pp.out[from..]);
    for part in rest {
        let found = crate::fast::parts_of(part, 1 << 14, |some| {
            let (mut todo, mut named) = (Vec::new(), vec![false; bodies.len()]);
            look(some, &mut todo, &mut named);
            todo
        });
        todo.extend(found.into_iter().flatten().filter(|i| !std::mem::replace(&mut named[*i], true)));
    }
    while let Some(i) = todo.pop() {
        look(&pp.out[bodies[i].start..bodies[i].end], &mut todo, &mut named);
    }
    bodies.into_iter().enumerate().filter(|(i, _)| !ours[*i] || named[*i]).map(|(_, b)| b).collect()
}

/// Where the `{` and `}` among `toks` are: a function's body is gone over by them alone.
fn braces(toks: &[Tok]) -> Vec<u32> {
    let pieces = crate::fast::threads(toks.len(), 1 << 15);
    let each = toks.len().div_ceil(pieces);
    let found = crate::fast::abreast(pieces, |k| {
        let first = (k * each).min(toks.len());
        let some = toks[first..(first + each).min(toks.len())].iter().enumerate();
        some.filter(|(_, t)| t.is(P::LBrace) || t.is(P::RBrace)).map(|(i, _)| (first + i) as u32).collect::<Vec<u32>>()
    });
    found.concat()
}

/// The program the tokens of `pp` are, and whether it needs `prints`' functions.
fn program(pp: &Preprocessor, library: u32, o: &Options) -> Result<(Program, u8), Vec<Problem>> {
    let mut problems: Vec<Problem> = Vec::new();
    let mut file = Reader::new(&pp.words, &pp.out, o.target);
    (file.small, file.heap, file.sorts, file.copies) = (o.small, o.heap && file.windows, o.sorts && file.windows, o.copies && file.windows);
    if !o.own.is_empty() {
        file.own.extend(pp.out.iter().filter(|t| t.k == K::Ident && o.own.iter().any(|name| name == pp.words.text(t.v))).map(|t| t.v));
    }
    file.library = library;
    file.braces = braces(&pp.out);
    while file.tok().k != K::End && problems.len() < MOST_PROBLEMS {
        let start = file.i;
        if let Err(p) = file.declaration() {
            problems.push(*p);
            file.leave_all();
            (file.in_params, file.depth, file.function_word) = (false, 0, 0);
            file.after.clear();
            file.after_from = 0;
            file.out.clear();
            file.over_declaration(start);
        }
    }
    // (what's put out by the file's own expressions belongs nowhere)
    file.out.clear();
    crate::fast::done("C: declarations read");
    if !problems.is_empty() {
        return Err(problems);
    }
    let bodies = named_bodies(pp, std::mem::take(&mut file.bodies));
    let tables = std::mem::take(&mut file.tables);
    let file = file;
    // (the long tables first, a few at a time)
    let next_table = crate::fast::next();
    // (each thread has the next ones: a big function takes as long as many small ones, and those are begun first)
    let next = crate::fast::next();
    let tokens: usize = bodies.iter().map(|b| b.end - b.start).sum();
    let mut order: Vec<usize> = (0..bodies.len()).collect();
    order.sort_by_key(|i| {
        let long = bodies[*i].end - bodies[*i].start;
        std::cmp::Reverse(if long > tokens / 64 { long } else { 0 })
    });
    if tokens > 100_000 {
        crate::fast::weighed(bodies.len(), tokens);
    }
    let read = crate::fast::abreast(crate::fast::threads(tokens, 4000).min(bodies.len().max(1)), |_| {
        let mut r = Reader::within_file(&file);
        let (mut made, mut wrong) = (Vec::new(), Vec::new());
        let mut values = Vec::new();
        while let first = next_table.fetch_add(4, std::sync::atomic::Ordering::Relaxed)
            && first < tables.len()
        {
            for (i, table) in tables.iter().enumerate().skip(first).take(4) {
                values.push((i, r.table(table).ok()));
            }
        }
        r.out.clear();
        loop {
            let Some(&i) = order.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
            let b = &bodies[i];
            match r.body(b) {
                Ok(f) => made.push((i, f)),
                Err(p) => wrong.push(*p),
            }
            // (its statics)
        }
        let globals = std::mem::take(&mut r.globals);
        let mut found = Vec::new();
        for g in globals {
            if g.elsewhere && file.global_at.contains_key(&g.name) {
                continue;
            }
            let (at, elsewhere) = (g.at, g.elsewhere);
            found.push((r.finished(g), elsewhere, at));
        }
        (made, values, wrong, found, std::mem::take(&mut r.texts), std::mem::take(&mut r.outside), std::mem::take(&mut r.doubles), r.formatter, std::mem::take(&mut r.entries), std::mem::take(&mut r.sorted))
    });
    crate::fast::done("C: functions read");
    let mut file = file;
    let mut made: Vec<Option<Made>> = bodies.iter().map(|_| None).collect();
    let mut globals: Vec<(Local, bool, u32)> = Vec::new();
    let mut again: Vec<usize> = Vec::new();
    for (functions, values, wrong, found, texts, outside, doubles, formatter, entries, sorted) in read {
        file.sorted.extend(sorted);
        file.formatter |= formatter;
        file.entries.extend(entries);
        file.doubles.extend(doubles);
        functions.into_iter().for_each(|(i, f)| made[i] = Some(f));
        for (i, value) in values {
            let global = &mut file.globals[tables[i].global];
            match value {
                Some((bytes, places)) => (global.bytes, global.places) = (Some(bytes), places),
                None => again.push(i),
            }
        }
        problems.extend(wrong);
        globals.extend(found);
        file.texts.extend(texts);
        for (word, one) in outside {
            file.outside.entry(word).or_insert_with(|| one.clone()).address |= one.address;
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    // (one that has others' values in it, or something wrong)
    again.sort_unstable();
    file.tables = tables.into_iter().enumerate().filter(|(i, _)| again.binary_search(i).is_ok()).map(|(_, table)| table).collect();
    while let Some(table) = file.tables.first() {
        let name = file.globals[table.global].name;
        file.table_of(name).map_err(|p| vec![*p])?;
    }
    for g in std::mem::take(&mut file.globals) {
        let (at, elsewhere) = (g.at, g.elsewhere);
        if elsewhere {
            continue;
        }
        if file.types.size(g.ty).is_none() {
            // (`int a[];`, never given its size: it has one)
            let known = match *file.types.kind(g.ty) {
                Kind::Array(of, None) if file.types.size(of).is_some() => Some(file.types.array(of, Some(1))),
                _ => None,
            };
            let Some(ty) = known else {
                problems.push(Problem::new(at, format!("how big this is isn't known: it's a `{}`", file.type_name(g.ty))));
                continue;
            };
            globals.push((file.finished(Global { ty, ..g }), false, at));
            continue;
        }
        globals.push((file.finished(g), false, at));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    // (in the order they're written: what's built doesn't depend on the threads)
    globals.sort_by_key(|(l, _, at)| (*at, l.name.as_str()));
    let mut vars: Vec<Local> = globals.into_iter().map(|(l, ..)| l).collect();
    let mut texts: Vec<(Arc<Vec<u8>>, Name)> = std::mem::take(&mut file.texts).into_iter().collect();
    texts.sort_by_key(|(_, name)| name.as_str());
    for (text, name) in texts {
        vars.push(Local { name, ty: Type::Array(Box::new(Type::U8), text.len()), init: None, data: Some(Data::Bytes(text.to_vec())) });
    }
    let mut nodes = Vec::new();
    if !vars.is_empty() {
        nodes.push(IRNode::VarDecl(vars));
    }
    let mut functions = Vec::new();
    let mut arguments = false;
    for (f, b) in made.into_iter().flatten().zip(&bodies) {
        arguments |= b.word == w::MAIN && !b.params.is_empty();
        functions.push((f.name, f.params, f.gives));
        nodes.push(f.node);
    }
    let mut outside: Vec<(u32, Outside)> = std::mem::take(&mut file.outside).into_iter().collect();
    outside.sort_unstable_by_key(|(word, _)| *word);
    let mut called: Vec<(Name, Type)> = file.doubles.iter().map(|name| (Name::from(*name), Type::Float)).collect();
    let mut entries: Vec<Name> = std::mem::take(&mut file.entries).into_iter().collect();
    entries.sort_unstable();
    for name in entries {
        // (its code is written by hand; the function it goes on to is one whose address is taken)
        let function = Name::from(entry(&name).expect("an entry's name").1);
        let body = vec![IRNode::Return(Some(super::Expr::Call { name: super::lower::FN_ADDRESS.into(), args: vec![super::Expr::Literal(super::Literal::String(function))] }))];
        functions.push((name, Vec::new(), value::bytes()));
        nodes.push(IRNode::Function { name, params: Vec::new(), return_type: value::bytes(), body });
    }
    for (word, Outside { address, gives, params, variadic, starts }) in outside {
        // (one of Surf's runtime)
        if super::runtime::is_runtime(file.words.text(word)) {
            continue;
        }
        let name: Name = file.words.text(word).into();
        called.push((name, gives.clone()));
        if address {
            // (a function of the program's that does nothing but call it)
            let own: Name = if variadic { format!("{GOES_TO}{name}{}", clib::OWN).into() } else { file.outside_name(word) };
            let params: Vec<(Name, Type)> = params.iter().enumerate().map(|(i, p)| (Name::from(format!("p{i}")), p.clone())).collect();
            let args = params.iter().map(|(p, _)| value::var(format!("{own}_{p}_var").into())).collect();
            let mut body = if gives == Type::Void {
                vec![IRNode::Call { name, args }]
            } else {
                let call = super::Expr::Call { name, args };
                let wide = matches!(gives, Type::I64 | Type::U64);
                vec![IRNode::Return(Some(if wide { value::cast(call, gives.clone()) } else { call }))]
            };
            if starts {
                file.formatter |= heap::SHARED;
                body.insert(0, IRNode::Call { name: format!("{}{}", heap::SHARE, clib::OWN).into(), args: Vec::new() });
            }
            functions.push((own, params.clone(), gives.clone()));
            nodes.push(IRNode::Function { name: own, params, return_type: gives, body });
        }
    }
    crate::fast::done("C: put together");
    let apart = std::mem::take(&mut file.apart).into_iter().map(|word| file.own_name(word)).collect();
    Ok((Program { nodes, functions, outside: called, arguments, sorts: std::mem::take(&mut file.sorted).into_iter().collect(), apart }, file.formatter))
}

/// What the name of the entry of a function that takes `...` starts with, for calls by its address: then how many
/// arguments it names, `_`, and its name.
const ENTRY: &str = "0any";
/// What the name of what goes on to a function of the system's starts with.
const GOES_TO: &str = "0to_";

/// How many arguments the function has that entry `name` is of, and its name.
pub fn entry(name: &str) -> Option<(usize, &str)> {
    let (count, function) = name.strip_prefix(ENTRY)?.split_once('_')?;
    Some((count.parse().ok()?, function))
}

/// The system's function `name` goes on to.
pub fn goes_to(name: &str) -> Option<&str> {
    name.strip_prefix(GOES_TO)?.strip_suffix(clib::OWN)
}

pub use headers::library;

/// Whether file `path` is a program of C.
pub fn is_c(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("c"))
}

impl Program {
    /// Puts the functions and variables of `other` with this one's.
    fn add(&mut self, other: Program) {
        let mut named: HashSet<Name> = self.nodes.iter().filter_map(|n| if let IRNode::VarDecl(vars) = n { Some(vars.iter().map(|v| v.name)) } else { None }).flatten().collect();
        // (and so is a function of C's library that both call: `include/library.c`'s `div`)
        let there: HashSet<Name> = self.nodes.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(*name) } else { None }).collect();
        for mut n in other.nodes {
            // (the same text in both is one)
            if let IRNode::VarDecl(vars) = &mut n {
                vars.retain(|v| named.insert(v.name));
            }
            if !matches!(&n, IRNode::Function { name, .. } if there.contains(name)) {
                self.nodes.push(n);
            }
        }
        self.functions.extend(other.functions.into_iter().filter(|(name, ..)| !there.contains(name)));
        self.apart.extend(other.apart);
        for (name, gives) in other.outside {
            if !self.outside.iter().any(|(n, _)| *n == name) {
                self.outside.push((name, gives));
            }
        }
    }

    /// Leaves out the functions and variables that nothing `main` comes to names, and has `main` name the functions
    /// whose addresses the variables left start with: that's where the steps from here on look for them.
    fn leave_unreached(&mut self) {
        // (each has a number: a function's its place, a variable's one after those, in `variables`)
        let mut numbers: HashMap<Name, usize> = HashMap::default();
        let mut variables: Vec<&Local> = Vec::new();
        numbers.reserve(self.nodes.len());
        for (i, n) in self.nodes.iter().enumerate() {
            match n {
                IRNode::Function { name, .. } => _ = numbers.insert(*name, i),
                IRNode::VarDecl(vars) => variables.extend(vars),
                _ => {}
            }
        }
        let first = self.nodes.len();
        numbers.reserve(variables.len());
        for (i, v) in variables.iter().enumerate() {
            let number = numbers.entry(v.name).or_insert(first + i);
            if *number >= first {
                *number = first + i;
            }
        }
        let Some(main) = numbers.get("main").copied().filter(|i| *i < first) else { return };
        // (and what it says something of that isn't here, after those)
        let mut count = first + variables.len();
        for name in self.functions.iter().map(|(name, ..)| *name).chain(self.outside.iter().map(|(name, _)| *name)) {
            numbers.entry(name).or_insert_with(|| {
                count += 1;
                count - 1
            });
        }
        // (what each function names, once each, in the order it does)
        let named = |n: &IRNode, seen: &mut HashSet<Name>| {
            let mut all: Vec<u32> = Vec::new();
            if let IRNode::Function { body, .. } = n {
                seen.clear();
                super::optimize::names(body, &mut |name| {
                    if seen.insert(*name) {
                        all.extend(numbers.get(name).map(|number| *number as u32));
                    }
                });
            }
            all
        };
        let named = crate::fast::parts(&self.nodes, |part| {
            let mut seen = HashSet::default();
            part.iter().map(|n| named(n, &mut seen)).collect::<Vec<Vec<u32>>>()
        });
        let named: Vec<&Vec<u32>> = named.iter().flatten().collect();
        let mut reached = vec![false; count];
        let (mut in_data, mut there): (Vec<Name>, HashSet<Name>) = Default::default();
        let mut todo: Vec<usize> = vec![main];
        reached[main] = true;
        while let Some(i) = todo.pop() {
            if i < first {
                todo.extend(named[i].iter().map(|n| *n as usize).filter(|n| !std::mem::replace(&mut reached[*n], true)));
            } else if let Some(Local { data: Some(Data::Addresses(at)), .. }) = variables.get(i - first) {
                for (name, _) in at {
                    let Some(n) = numbers.get(name).copied() else { continue };
                    if n < first && there.insert(*name) {
                        in_data.push(*name);
                    }
                    if !std::mem::replace(&mut reached[n], true) {
                        todo.push(n);
                    }
                }
            }
        }
        let is_reached = |name: &Name| numbers.get(name).is_some_and(|n| reached[*n]);
        for n in &mut self.nodes {
            match n {
                IRNode::VarDecl(vars) => vars.retain(|v| is_reached(&v.name)),
                IRNode::Function { name, body, .. } if name == "main" => {
                    let named = in_data.iter().map(|f| IRNode::Eval(super::Expr::Call { name: super::lower::FN_ADDRESS.into(), args: vec![super::Expr::Literal(super::Literal::String(*f))] }));
                    body.splice(0..0, named);
                }
                _ => {}
            }
        }
        self.nodes.retain(|n| !matches!(n, IRNode::Function { name, .. } if !is_reached(name)));
        self.functions.retain(|(name, ..)| is_reached(name));
        self.outside.retain(|(name, _)| is_reached(name));
    }

    /// Whether it's too big for what's made ahead of Surf's runtime (see `lower::is_big`).
    pub fn is_big(&self) -> bool {
        super::lower::is_big(&self.nodes)
    }

    /// The program of Surf's that brings what this one needs of Surf's runtime with it (see `join`).
    pub fn start(&self) -> String {
        let mut text = String::from(if self.arguments { "int main(int argc, char **argv) { return argc; }\n//" } else { "int main() { return 0; }\n//" });
        // (math is among it if the program names any)
        for (name, _) in &self.outside {
            text.push(' ');
            text.push_str(name);
        }
        text
    }

    /// Puts this program in place of the one `start` gives, which `nodes`, `functions` and `defs` are.
    pub fn join(self, nodes: &mut Vec<IRNode>, functions: &mut super::lower::Functions, defs: &mut super::structs::Defs) {
        nodes.retain(|n| !matches!(n, IRNode::Function { name, .. } if name == "main"));
        nodes.extend(self.nodes);
        functions.remove("main");
        for (name, params, gives) in self.functions {
            functions.insert(name, (params, gives));
        }
        (defs.c, defs.raw_bytes, defs.c_heap) = (true, true, true);
        // (a 64-bit number comes back whole, as an address does)
        let whole = |t: Type| if matches!(t, Type::I64 | Type::U64) { value::bytes() } else { t };
        clib::declare(self.outside.into_iter().map(|(name, gives)| (name, whole(gives))).collect(), self.apart.into_iter().collect());
    }
}

impl Reader<'_> {
    /// Past the declaration that starts at `start`, which has something wrong in it.
    fn over_declaration(&mut self, start: usize) {
        self.i = start;
        let mut depth = 0;
        loop {
            let t = self.tok();
            if t.k == K::End {
                return;
            }
            self.i += 1;
            if t.is(P::LBrace) || t.is(P::LParen) {
                depth += 1;
            } else if t.is(P::RBrace) || t.is(P::RParen) {
                depth -= 1;
                // (a function's end; a struct's has its `;` after it)
                if depth <= 0 && t.is(P::RBrace) && !self.tok().is(P::Semi) && self.tok().k != K::Ident {
                    return;
                }
                if depth <= 0 && t.is(P::RBrace) && self.tok().k == K::Ident && self.toks[self.i.min(self.toks.len() - 1)].flags & lex::LINE != 0 {
                    return;
                }
            } else if t.is(P::Semi) && depth <= 0 {
                return;
            }
        }
    }
}
