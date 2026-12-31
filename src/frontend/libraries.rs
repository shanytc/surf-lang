//! Surf's own libraries (`lists.sf`, `maps.sf`, ...) as a program that uses one reads it: only the functions it can come to,
//! by the names in it, those in the functions they stand for, and so on. Where each function is, and which others the
//! names in it may stand for, is worked out as the compiler is built (see `src/build.rs`).
//!
//! What a program can come to that no name in it says (`counts[w] += 1` is a map's `__added_at__`) is in `meant`. If
//! something is asked for that wasn't read after all, that's remembered (see `Reading::asked`), and the program is read
//! again with everything in it.

pub mod lexed;

use std::sync::atomic::{AtomicBool, Ordering};

use super::token::Token;
use crate::diagnostics::Span;

/// A function in one of the libraries of `FILES`.
pub struct Function {
    /// which file, by its place in `FILES`
    file: u8,
    name: &'static str,
    /// the struct it's a method of ("": none)
    owner: &'static str,
    /// that struct's place in `NAMED`, if it's one of those (else `NONE`)
    of: u8,
    /// where it is in the file, in characters
    from: u32,
    to: u32,
    /// the functions the names in it may stand for, by their places in `FUNCTIONS`
    calls: &'static [u16],
    /// the structs of `NAMED` it names
    names: &'static [u8],
    /// the methods it calls, if it's one (see `Reading::said`)
    says: &'static str,
}

const NONE: u8 = u8::MAX;

/// Names and what each has, found by the name (see `place`).
pub struct Table<T: 'static, const NAMES: usize, const PLACES: usize> {
    pub(super) all: [(&'static str, T); NAMES],
    /// for each place, which of `all` is there, counted from 1 (0: none, and a name whose place is before it isn't in it)
    pub(super) places: [u16; PLACES],
}

impl<T, const NAMES: usize, const PLACES: usize> Table<T, NAMES, PLACES> {
    pub fn get(&self, name: &str) -> Option<&T> {
        self.find(name).map(|n| &self.all[n].1)
    }

    /// Which of `all` is `name`'s.
    pub fn find(&self, name: &str) -> Option<usize> {
        let mut at = place(name) & (PLACES - 1);
        while self.places[at] != 0 {
            let n = usize::from(self.places[at]) - 1;
            if self.all[n].0 == name {
                return Some(n);
            }
            at = (at + 1) & (PLACES - 1);
        }
        None
    }

    /// All there are, in the table's order.
    pub fn all(&self) -> &[(&'static str, T)] {
        &self.all
    }
}

include!("libraries/places.rs");
include!(concat!(env!("OUT_DIR"), "/libraries.rs"));
include!(concat!(env!("OUT_DIR"), "/tables.rs"));

/// Whether struct `name` is one of Surf's libraries' (`BigInt`, `List`, `Matrix`, ...).
pub fn strukt(name: &str) -> bool {
    STRUCTS.get(name).is_some()
}

/// Whether function `name` (an IR name; a generic's copy, `list_map<int,int>`, by its own) is one
/// of Surf's libraries' (`lists.sf`, `bignum.sf`, ...), not a method. Their code goes in the runtime's object,
/// as C's library's code is outside a C program's (see `x64::generate`); a method's already is,
/// by its name (see `runtime::is_runtime`).
pub fn function(name: &str) -> bool {
    OWN.get(name.split('<').next().unwrap_or(name)).is_some()
}

/// Whether function `name` is one of those of Surf's libraries whose code goes with the program's (`random.sf`, ...).
pub fn beside(name: &str) -> bool {
    BESIDE.get(name.split('<').next().unwrap_or(name)).is_some()
}

/// The functions of library `file` that are read as they're needed: from which character of its text to which, and the name.
pub fn functions_in(file: &str) -> impl Iterator<Item = (usize, usize, &'static str)> {
    let n = FILES.iter().position(|f| *f == file);
    FUNCTIONS.iter().filter(move |f| Some(usize::from(f.file)) == n).map(|f| (f.from as usize, f.to as usize, f.name))
}

/// Whether library `file` is one whose functions are read as they're needed.
pub fn read_in_part(file: &str) -> bool {
    FILES.contains(&file)
}

/// What a program reads of the libraries.
#[derive(Debug)]
pub struct Reading {
    /// the files it has, by their places in `FILES`, one bit each
    files: u32,
    /// the functions read
    read: Vec<bool>,
    /// whether one that wasn't was asked for
    asked: AtomicBool,
}

impl Default for Reading {
    fn default() -> Self {
        Reading { files: 0, read: vec![false; FUNCTIONS.len()], asked: AtomicBool::new(false) }
    }
}

impl Reading {
    /// Files the program has, or is about to: their functions may call one another's.
    pub fn expect(&mut self, files: &[&str]) {
        for (n, _) in FILES.iter().enumerate().filter(|(_, file)| files.contains(file)) {
            self.files |= 1 << n;
        }
    }

    /// The parts of `file` a program is to read whose own tokens are `tokens`: from which character to which.
    pub fn parts<'t>(&mut self, file: &str, len: usize, tokens: impl Iterator<Item = &'t (Token, Span)>) -> Vec<(usize, usize)> {
        self.expect(&[file]);
        let mut wanted = Wanted { files: self.files, found: vec![false; FUNCTIONS.len()], todo: Vec::new(), named: [false; NAMED.len()], waiting: Vec::new() };
        meant(tokens, &mut |name| wanted.name(name));
        wanted.follow();
        let n = FILES.iter().position(|f| *f == file).expect("a library read in part");
        let mut parts = Vec::new();
        let mut from = 0;
        for (i, f) in FUNCTIONS.iter().enumerate().filter(|(_, f)| usize::from(f.file) == n) {
            self.read[i] = wanted.found[i];
            if !wanted.found[i] {
                parts.push((from, f.from as usize));
                from = f.to as usize;
            }
        }
        parts.push((from, len));
        parts
    }

    /// Whether some of what the program has wasn't read.
    pub fn in_part(&self) -> bool {
        FUNCTIONS.iter().zip(&self.read).any(|(f, read)| !read && self.files >> f.file & 1 == 1)
    }

    /// Whether what a program has asked for, a method `name` of struct `owner` (or a function of that name, of none), is one
    /// that wasn't read: if so, that's remembered.
    pub fn is_unread(&self, owner: &str, name: &str) -> bool {
        let owner = owner.split('<').next().unwrap_or(owner);
        let unread = CALLED.get(name).is_some_and(|all| {
            all.iter().any(|i| {
                let f = &FUNCTIONS[usize::from(*i)];
                f.name == name && f.owner == owner && self.files >> f.file & 1 == 1 && !self.read[usize::from(*i)]
            })
        });
        if unread && !self.asked.swap(true, Ordering::Relaxed) {
            crate::fast::done(&format!("not read: {owner} {name}"));
        }
        unread
    }

    /// Whether one of the methods of struct `owner` that weren't read is `such`.
    pub fn has_unread(&self, owner: &str, such: impl Fn(&str) -> bool) -> bool {
        let owner = owner.split('<').next().unwrap_or(owner);
        FUNCTIONS.iter().zip(&self.read).any(|(f, read)| !read && f.owner == owner && self.files >> f.file & 1 == 1 && such(f.name))
    }

    /// What the methods of struct `owner` that weren't read call, as `generics::UNWRITTEN` has it.
    pub fn said(&self, owner: &str) -> String {
        FUNCTIONS.iter().zip(&self.read).filter(|(f, read)| !**read && f.owner == owner && self.files >> f.file & 1 == 1).map(|(f, _)| f.says).collect()
    }

    /// Whether something was asked for that wasn't read: the program is to be read again, with everything.
    pub fn asked(&self) -> bool {
        self.asked.load(Ordering::Relaxed)
    }
}

/// The functions a program can come to, as they're found.
struct Wanted {
    files: u32,
    found: Vec<bool>,
    todo: Vec<u16>,
    /// the structs of `NAMED` named so far, and the functions of the others that would be wanted
    named: [bool; NAMED.len()],
    waiting: Vec<u16>,
}

impl Wanted {
    fn name(&mut self, name: &str) {
        if let Some(all) = CALLED.get(name) {
            self.todo.extend(*all);
        }
        if let Some(n) = NAMED.iter().position(|(s, _)| *s == name) {
            self.strukt(n);
        }
    }

    fn strukt(&mut self, n: usize) {
        if !std::mem::replace(&mut self.named[n], true) {
            self.todo.append(&mut self.waiting);
            NAMED[n].1.iter().for_each(|other| self.strukt(usize::from(*other)));
        }
    }

    fn follow(&mut self) {
        while let Some(i) = self.todo.pop() {
            let f = &FUNCTIONS[usize::from(i)];
            if self.found[usize::from(i)] || self.files >> f.file & 1 == 0 {
                continue;
            }
            if f.of != NONE && !self.named[usize::from(f.of)] {
                self.waiting.push(i);
                continue;
            }
            self.found[usize::from(i)] = true;
            self.todo.extend(f.calls);
            f.names.iter().for_each(|n| self.strukt(usize::from(*n)));
        }
    }
}

/// What a list, a set or a map has to be a map's key or a set's value.
const KEYS: &[&str] = &["__kept__", "__key_eq__", "__key_hash__"];

/// `name` for each name in `tokens`, a program's, and for what else it can come to by them: what the compiler itself calls
/// for something written another way.
fn meant<'t>(tokens: impl Iterator<Item = &'t (Token, Span)>, name: &mut impl FnMut(&str)) {
    // (every list's, and a list of texts', a map's and a set's)
    let mut all = |names: &[&str]| names.iter().for_each(|n| name(n));
    all(&["new", "drop", "from", "len", "push", "append", "add", "add_built", "from_list", "value_at", "__room__", "__next__sf", "__made__", "__setitem__"]);
    let (mut put, mut changed, mut got, mut asked) = (false, false, false, false);
    // the three tokens before, the last of them last, and how many `:` there are since the last `[`
    let mut before: [Option<&Token>; 3] = [None; 3];
    let mut colons = 0;
    // (how many of `(` and `[` are open)
    let mut round = 0;
    // (what each operator is of two sets, two maps or two lists; said once)
    let mut operators: [bool; 11] = [false; 11];
    let mut operator = |n: usize| !std::mem::replace(&mut operators[n], true);
    for (token, _) in tokens {
        let indexed = before[2] == Some(&Token::RBracket);
        round += match token {
            Token::LParen | Token::LBracket => 1,
            Token::RParen | Token::RBracket => -1,
            _ => 0,
        };
        match token {
            Token::Identifier(word) => {
                all(&[word]);
                all(match word.as_str() {
                    "in" if !matches!(before[1], Some(Token::Identifier(w)) if w == "for") => &["array_contains", "__contains__", "contains", "__key_eq__"],
                    // (one inside something else, Python's `[x for x in xs if x > 1]`: what the parts of that are)
                    "for" if round > 0 || matches!(before[2], Some(Token::Identifier(_) | Token::RParen | Token::RBracket | Token::StringLiteral(_) | Token::NumberLiteral(_))) => {
                        &["filter", "map", "__ends__", "__hole__", "key_at", "entry_at", "__value_at__", "keys"]
                    }
                    "for" | "foreach" | "forEach" | "each" | "iter" => &["__ends__", "__hole__", "key_at", "entry_at", "__value_at__", "keys"],
                    "split" | "split_whitespace" | "fields" | "Fields" | "Split" | "lines" | "splitlines" => {
                        &["list_split", "list_split_whitespace", "list_lines", "text_word", "text_word_next", "text_word_stop", "text_word_taken", "text_word_end", "text_between", "text_part_end", "text_part_after", "text_size"]
                    }
                    "list" => &["list_chars", "to_list"],
                    "extend" | "deque" | "HashSet" | "Queue" | "Stack" => &["to_list"],
                    "last" | "back" | "top" | "Peek" => &["__sf_list_last"],
                    "count" | "Count" => &["count_of", "__key_eq__"],
                    "contains" | "includes" | "index" | "indexOf" | "remove" => &["__key_eq__"],
                    "Counter" | "counter" => &["list_counter", "text_counter", "map_counter_add", "map_counter_sub"],
                    // (see `Types::method_named` and `Types::unboxed`)
                    "get" | "getOrDefault" => {
                        asked = true;
                        &["get_some"]
                    }
                    "GetValueOrDefault" => &["get_or_zeros"],
                    "find" => &["find_entry"],
                    "Remove" => &["remove_out"],
                    "erase" => &["erase_at"],
                    "poll" | "pollFirst" => &["remove"],
                    "pollLast" => &["removeLast"],
                    "peek" | "peekFirst" => &["element", "__sf_list_last"],
                    "peekLast" => &["getLast"],
                    "entry" => &["__added_at__", "__entry__", "__add_new__", "__slot__", "__modify_or_insert__"],
                    "Some" | "null" | "None" | "undefined" | "nil" | "Option" => &["get_some"],
                    "del" | "delete" => &["__delitem__", "discard"],
                    "Reverse" => &["__sf_LeastHeap"],
                    "power_set" => KEYS,
                    "Keys" => &["keys"],
                    "Values" => &["values"],
                    // (a list, set or map in another: as its key or value)
                    "List" | "Set" | "Map" if matches!(before[2], Some(Token::Less | Token::Comma)) => KEYS,
                    _ => &[],
                });
            }
            Token::LBracket | Token::LBrace if matches!(before[2], Some(Token::LBrace)) => {
                colons = 0;
                all(KEYS);
            }
            Token::LBracket => colons = 0,
            // (sets')
            Token::AmpersandAssign => all(&["intersection_update"]),
            Token::MinusAssign if !indexed => all(&["difference_update"]),
            Token::CaretAssign => all(&["symmetric_difference_update"]),
            Token::PipeAssign => all(&["update"]),
            Token::Colon | Token::ColonColon => {
                colons += if *token == Token::Colon { 1 } else { 2 };
                if colons == 2 {
                    all(&["__sliced__"]);
                }
            }
            // (`m[k] = v`, `m[k] += v`, `m[k]`)
            Token::Assign if indexed => put = true,
            Token::PlusAssign | Token::MinusAssign | Token::StarAssign | Token::PlusPlus | Token::MinusMinus if indexed => changed = true,
            // (Rust's `*xs = vec![];`: see `maps::stmt`)
            Token::Assign if before[1] == Some(&Token::Star) => all(&["__become__"]),
            // (Go's `v, ok := m[k]`)
            Token::ColonAssign => all(&["get_ok"]),
            _ => {
                got |= indexed;
                match token {
                    Token::Star if indexed && operator(0) => all(&["list_filled"]),
                    Token::Plus if operator(1) => all(&["__add__"]),
                    Token::Minus if operator(2) => all(&["difference"]),
                    Token::Ampersand if operator(3) => all(&["intersection"]),
                    Token::Pipe if operator(4) => all(&["union", "__or__"]),
                    Token::Caret if operator(5) => all(&["symmetric_difference"]),
                    Token::Less if operator(6) => all(&["__lt__"]),
                    Token::Greater if operator(7) => all(&["__gt__"]),
                    Token::LessEqual if operator(8) => all(&["issubset"]),
                    Token::GreaterEqual if operator(9) => all(&["issuperset"]),
                    Token::EqualEqual | Token::BangEqual if operator(10) => all(&["__eq__", "__key_eq__"]),
                    _ => {}
                }
            }
        }
        before = [before[1], before[2], Some(token)];
    }
    if put {
        all(&["__add_new__", "put"]);
    }
    // (`m[k] = m.get(k, 0) + 1`)
    if put && asked {
        all(&["__added_at__", "__slot__"]);
    }
    if changed {
        all(&["added", "added_slow", "__added_at__", "__at__", "zeros_slow"]);
    }
    if got {
        all(&["__getitem__", "__index__", "__at__", "__entry__", "at_index", "get", "missing_slow", "zeros_slow"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each function is where it's said to be in the text of its library, and the tables find what's in them.
    #[test]
    fn functions_are_where_they_are_said_to_be() {
        for (n, file) in FILES.iter().enumerate() {
            let text: Vec<char> = std::fs::read_to_string(format!("frontend/{file}")).unwrap().chars().collect();
            let mut last = 0;
            for f in FUNCTIONS.iter().filter(|f| usize::from(f.file) == n) {
                let own: String = text[f.from as usize..f.to as usize].iter().collect();
                assert!(own.starts_with(&format!("fn {}", f.name)) && own.ends_with('}'), "{file}: {own}");
                assert_eq!(own.matches('{').count(), own.matches('}').count(), "{file}: {own}");
                assert!(last <= f.from, "{file}: {}", f.name);
                last = f.to;
            }
            assert!(last > 0, "{file} has no functions");
        }
        for (i, f) in FUNCTIONS.iter().enumerate() {
            assert!(CALLED.get(f.name).unwrap().contains(&(i as u16)), "{}", f.name);
        }
        assert!(CALLED.get("sort").unwrap().iter().any(|i| FUNCTIONS[usize::from(*i)].name == "list_sort"));
        assert!(strukt("List") && strukt("BigInt") && !strukt("Lists") && !strukt(""));
        assert!(function("list_sort<int>") && function("sorted") == OWN.get("sorted").is_some() && !function("push"));
    }
}
