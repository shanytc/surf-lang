//! What's worked out as the compiler itself is built: which functions are in Surf's own libraries (`lists.sf`,
//! `maps.sf`, ...), where each is, and which others each may come to call, so that a program has only those read that it
//! can come to (see `frontend/libraries.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

include!("frontend/libraries/places.rs");

/// The libraries whose functions are read as they're needed.
const READ: [&str; 12] = ["bits", "random", "search", "heap", "deque", "ranges", "vectors", "lists", "arrays", "maps", "sets", "texts"];
/// Those of many structs, of which a program has one or two: the methods of one it doesn't name aren't read, whatever they're
/// called.
const NAMED: [&str; 2] = ["heap", "deque"];
/// Those whose functions' code goes with the runtime's, and their structs (see `libraries::function`, `libraries::strukt`).
const LIBRARIES: [&str; 18] =
    ["result", "search", "heap", "deque", "ranges", "vectors", "lists", "texts", "arrays", "maps", "sets", "tuples", "complex", "matrix", "threads", "bignum", "decimal", "fraction"];

/// The others, whose functions' code goes with the program's (see `libraries::beside`).
const BESIDE: [&str; 6] = ["bits", "random", "orders", "ordering", "args", "clongs"];

/// What the function that stands for a type's method starts with: `xs.sort()` is `list_sort(xs)` (see
/// `generics::LIBRARY_PREFIXES`).
const PREFIXES: [&str; 13] = ["list_", "map_", "set_", "matrix_", "text_", "__sf_number_", "channel_", "par_", "par_mut_", "par_range_", "pool_", "array_", "vector_"];

struct Function {
    file: usize,
    name: String,
    /// the struct it's a method of (none: "")
    owner: String,
    /// where it is in the file, in characters
    from: usize,
    to: usize,
    words: BTreeSet<String>,
    /// the methods a method calls, as often as it does (` .name` its own struct's, ` name` any's), as `generics::UNWRITTEN`
    /// has them
    says: String,
}

/// A struct of a library of `NAMED`, and the words of its fields.
struct Struct {
    name: String,
    words: BTreeSet<String>,
}

/// The words of `text` and its brackets, each with where it is: not those in comments, texts and characters.
fn words(text: &[char]) -> Vec<(usize, String)> {
    let at = |i: usize| text.get(i).copied().unwrap_or('\0');
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        match text[i] {
            '/' if at(i + 1) == '/' => {
                while i < text.len() && text[i] != '\n' {
                    i += 1;
                }
            }
            '"' => {
                i += 1;
                while at(i) != '"' {
                    i += if at(i) == '\\' { 2 } else { 1 };
                }
                i += 1;
            }
            '\'' if at(i + 1) == '\\' || at(i + 2) == '\'' => {
                i += if at(i + 1) == '\\' { 3 } else { 2 };
                while at(i) != '\'' {
                    i += 1;
                }
                i += 1;
            }
            c if c.is_alphabetic() || c == '_' => {
                let from = i;
                while at(i).is_alphanumeric() || at(i) == '_' {
                    i += 1;
                }
                out.push((from, text[from..i].iter().collect()));
            }
            c => {
                if "{}();<>.".contains(c) {
                    out.push((i, c.to_string()));
                }
                i += 1;
            }
        }
    }
    out
}

/// The functions of library `file`, whose text is `text`, added to `functions`, and its structs to `structs`.
fn functions_of(file: usize, text: &[char], functions: &mut Vec<Function>, structs: &mut Vec<Struct>) {
    let words = words(text);
    let is = |k: usize, w: &str| words[k].1 == w;
    let (mut k, mut depth, mut owner) = (0, 0, String::new());
    while k < words.len() {
        if is(k, "impl") && depth == 0 {
            // (`impl<T> List<T> {`, `impl<T> Drop for List<T> {`: the first name not in the `<...>` after `impl`, or that after `for`)
            let open = (k..words.len()).find(|&j| is(j, "{")).expect("an impl's `{`");
            let mut angles = 0;
            let mut names = Vec::new();
            for (_, word) in &words[k + 1..open] {
                match word.as_str() {
                    "<" => angles += 1,
                    ">" => angles -= 1,
                    name if angles == 0 => names.push(name),
                    _ => {}
                }
            }
            owner = names.iter().position(|n| *n == "for").map_or(names[0], |at| names[at + 1]).to_string();
        }
        if is(k, "struct") && depth == 0 {
            let close = (k..words.len()).find(|&j| is(j, "}")).expect("a struct's `}`");
            structs.push(Struct { name: words[k + 1].1.clone(), words: words[k + 2..close].iter().map(|(_, w)| w.clone()).collect() });
            k = close + 1;
            continue;
        }
        if is(k, "fn") && depth == usize::from(!owner.is_empty()) {
            let mut round = 0;
            let open = (k..words.len()).find(|&j| {
                round += i32::from(is(j, "(")) - i32::from(is(j, ")"));
                round == 0 && is(j, "{")
            });
            let open = open.expect("a function's `{`");
            let mut deep = 0;
            let close = (open..words.len()).find(|&j| {
                deep += i32::from(is(j, "{")) - i32::from(is(j, "}"));
                deep == 0
            });
            let close = close.expect("a function's `}`");
            let used = words[k + 2..close].iter().map(|(_, w)| w.clone()).filter(|w| w.starts_with(|c: char| c.is_alphabetic() || c == '_')).collect();
            let mut says = String::new();
            for j in open + 1..close {
                if !owner.is_empty() && words[j].1.starts_with(|c: char| c.is_alphabetic() || c == '_') && is(j - 1, ".") && is(j + 1, "(") {
                    says += if is(j - 2, "self") { " ." } else { " " };
                    says += &words[j].1;
                }
            }
            functions.push(Function { says, file, name: words[k + 1].1.clone(), owner: owner.clone(), from: words[k].0, to: words[close].0 + 1, words: used });
            k = close + 1;
            continue;
        }
        match words[k].1.as_str() {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 {
                    owner.clear();
                }
            }
            _ => {}
        }
        k += 1;
    }
}

/// `names` and what each has, as a table looked up by `place`: twice as many places as names.
fn table(out: &mut String, name: &str, ty: &str, all: &BTreeMap<String, String>) {
    table_of(out, name, ty, &all.iter().map(|(key, value)| (key.as_str(), value.clone())).collect::<Vec<_>>());
}

/// `table`, in the order `all` has them.
fn table_of(out: &mut String, name: &str, ty: &str, all: &[(&str, String)]) {
    let size = (all.len() * 2).next_power_of_two();
    let mut places = vec![0u16; size];
    writeln!(out, "pub static {name}: Table<{ty}, {}, {size}> = Table {{ all: [", all.len()).unwrap();
    for (n, (key, value)) in all.iter().enumerate() {
        writeln!(out, "({key:?}, {value}),").unwrap();
        let mut at = place(key) & (size - 1);
        while places[at] != 0 {
            at = (at + 1) & (size - 1);
        }
        places[at] = n as u16 + 1;
    }
    writeln!(out, "], places: {places:?} }};").unwrap();
}

fn libraries() {
    let read = |file: &str| {
        println!("cargo:rerun-if-changed=frontend/{file}.sf");
        std::fs::read_to_string(format!("frontend/{file}.sf")).unwrap_or_else(|e| panic!("{file}.sf: {e}"))
    };
    let (mut functions, mut named) = (Vec::new(), Vec::new());
    for (n, file) in READ.iter().enumerate() {
        let mut structs = Vec::new();
        functions_of(n, &read(file).chars().collect::<Vec<char>>(), &mut functions, &mut structs);
        if NAMED.contains(file) {
            named.append(&mut structs);
        }
    }
    let names = |words: &BTreeSet<String>| named.iter().enumerate().filter(|(_, s)| words.contains(&s.name)).map(|(n, _)| n).collect::<BTreeSet<usize>>();
    // each name a function may be called by
    let mut called: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for (n, function) in functions.iter().enumerate() {
        called.entry(function.name.clone()).or_default().insert(n);
        let short = function.name.strip_suffix("_py").or_else(|| function.name.strip_suffix("_void")).unwrap_or(&function.name);
        for prefix in PREFIXES.iter().chain(&[""]) {
            if let Some(rest) = short.strip_prefix(prefix) {
                called.entry(rest.to_string()).or_default().insert(n);
            }
        }
    }
    let list = |of: &BTreeSet<usize>| format!("&{:?}", of.iter().collect::<Vec<_>>());
    let mut out = String::new();
    writeln!(out, "pub static FILES: [&str; {}] = {:?};", READ.len(), READ.map(|f| format!("{f}.sf"))).unwrap();
    writeln!(out, "pub static FUNCTIONS: [Function; {}] = [", functions.len()).unwrap();
    for f in &functions {
        let calls: BTreeSet<usize> = f.words.iter().filter_map(|w| called.get(w)).flatten().copied().collect();
        let of = named.iter().position(|s| s.name == f.owner).map_or("NONE".to_string(), |n| n.to_string());
        writeln!(out, "Function {{ file: {}, name: {:?}, owner: {:?}, of: {of}, from: {}, to: {}, calls: {}, names: {}, says: {:?} }},", f.file, f.name, f.owner, f.from, f.to, list(&calls), list(&names(&f.words)), f.says).unwrap();
    }
    writeln!(out, "];").unwrap();
    table(&mut out, "CALLED", "&[u16]", &called.iter().map(|(name, all)| (name.clone(), list(all))).collect());
    let all: Vec<String> = named.iter().map(|s| format!("({:?}, {})", s.name, list(&names(&s.words)))).collect();
    writeln!(out, "pub static NAMED: [(&str, &[u8]); {}] = [{}];", all.len(), all.join(", ")).unwrap();
    let (mut structs, mut own, mut beside) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for file in LIBRARIES.into_iter().chain(BESIDE) {
        let (structs, own) = if BESIDE.contains(&file) { (&mut BTreeMap::new(), &mut beside) } else { (&mut structs, &mut own) };
        for line in read(file).lines() {
            let word = |rest: &str| rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>();
            let inner = line.trim_start();
            if let Some(rest) = inner.strip_prefix("pub ").unwrap_or(inner).strip_prefix("struct ") {
                structs.insert(word(rest), "()".to_string());
            }
            if let Some(rest) = line.strip_prefix("fn ").or_else(|| line.strip_prefix("pub fn ")) {
                own.insert(word(rest), "()".to_string());
            }
        }
    }
    table(&mut out, "STRUCTS", "()", &structs);
    table(&mut out, "OWN", "()", &own);
    table(&mut out, "BESIDE", "()", &beside);
    let path = std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo's OUT_DIR")).join("libraries.rs");
    std::fs::write(&path, out).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// The tables of doubles in the math (`math.sf`'s `let NAME: [float; N] = [` and lines of numbers), each a double's 8 bytes one
/// after another: a program that may use math has them as they are, instead of reading thousands of numbers (see
/// `runtime::table`).
fn tables() {
    println!("cargo:rerun-if-changed=frontend/math.sf");
    let text = std::fs::read_to_string("frontend/math.sf").unwrap_or_else(|e| panic!("math.sf: {e}"));
    let (mut bytes, mut all) = (Vec::new(), BTreeMap::new());
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some((name, len)) = line.strip_prefix("let ").and_then(|rest| rest.strip_suffix("] = [")).and_then(|rest| rest.split_once(": [float; ")) else { continue };
        let from = bytes.len();
        for line in lines.by_ref().take_while(|line| line.trim_end() != "];") {
            for number in line.split("//").next().unwrap_or_default().split(',').map(str::trim).filter(|n| !n.is_empty()) {
                let number: f64 = number.parse().unwrap_or_else(|_| panic!("math.sf's {name}: `{number}` isn't a number"));
                bytes.extend(number.to_le_bytes());
            }
        }
        assert_eq!((bytes.len() - from) / 8, len.parse::<usize>().expect("a table's length"), "math.sf's {name}");
        all.insert(name.to_string(), format!("({from}, {})", bytes.len()));
    }
    let mut out = String::new();
    table(&mut out, "TABLES", "(usize, usize)", &all);
    let folder = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo's OUT_DIR"));
    std::fs::write(folder.join("tables.rs"), out).unwrap_or_else(|e| panic!("tables.rs: {e}"));
    std::fs::write(folder.join("tables.bin"), bytes).unwrap_or_else(|e| panic!("tables.bin: {e}"));
}

/// What's known of the runtime's functions (`runtime.facts`, a line for each: see `runtime::Fact`), as a table: a program is
/// told of them without a text taken apart each time.
fn facts() {
    println!("cargo:rerun-if-changed=frontend/runtime.facts");
    let text = std::fs::read_to_string("frontend/runtime.facts").unwrap_or_else(|e| panic!("runtime.facts: {e}"));
    let (mut variables, mut all) = (String::new(), Vec::new());
    for line in text.lines() {
        if let Some(variable) = line.strip_prefix('=') {
            variables.extend([variable, "\n"]);
            continue;
        }
        let parts: Vec<&str> = line.split(';').collect();
        let [name, flags, takes, gives, calls, ref small @ ..] = parts[..] else { panic!("runtime.facts: `{line}`") };
        all.push((name, flags, takes, gives, [calls, small.first().copied().unwrap_or(calls)].map(|calls| calls.split_whitespace().collect::<Vec<_>>())));
    }
    // (which of them call each, for pointers of 8 bytes and of 4, each as often as it does)
    let mut by: BTreeMap<&str, [Vec<usize>; 2]> = BTreeMap::new();
    for (n, (.., calls)) in all.iter().enumerate() {
        for (size, calls) in calls.iter().enumerate() {
            calls.iter().for_each(|called| by.entry(*called).or_default()[size].push(n));
        }
    }
    let facts = all.iter().map(|(name, flags, takes, gives, [calls, calls_32])| {
        let [math, still, quiet] = ['m', 's', 'q'].map(|flag| flags.contains(flag));
        let [by, by_32] = by.remove(name).unwrap_or_default();
        (*name, format!("Fact {{ math: {math}, still: {still}, quiet: {quiet}, takes: {takes:?}, gives: {gives:?}, calls: &{calls:?}, calls_32: &{calls_32:?}, called_by: &{by:?}, called_by_32: &{by_32:?} }}"))
    });
    let facts: Vec<(&str, String)> = facts.collect();
    let mut out = format!("static VARIABLES: &str = {variables:?};\n");
    table_of(&mut out, "FACTS", "Fact", &facts);
    // (and what they call that's none of them)
    let others: Vec<String> = by.iter().map(|(name, [by, by_32])| format!("({name:?}, &{by:?}, &{by_32:?})")).collect();
    writeln!(out, "static CALLED_OUTSIDE: &[(&str, &[u16], &[u16])] = &[{}];", others.join(", ")).unwrap();
    let path = std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo's OUT_DIR")).join("facts.rs");
    std::fs::write(&path, out).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=frontend/libraries/places.rs");
    libraries();
    tables();
    facts();
}
