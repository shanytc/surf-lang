//! The preprocessor, between the lexer and the parser. It gives the parser one stream of tokens
//! for the whole program:
//!
//! - C's directives: `#define NAME value` and `#define SQ(x) ((x) * (x))` (replaced where they're
//!   used, then looked at again for more), `#undef`, `#ifdef`/`#ifndef`/`#if`/`#elif`/`#else`/
//!   `#endif` (with `defined(NAME)`), `#include "board.sf"` (`<stdio.h>` is skipped: Surf has
//!   C's library already), `#pragma once` and `#error`. The target defines `_WIN32`, `__linux__`,
//!   `__APPLE__`, `__x86_64__`, ..., and `-D NAME=value` on the command line defines more.
//! - Rust's `macro_rules! name { (pattern) => { body }; ... }`, used as `name!(...)`.
//! - The other files a program uses: `import board`, `from board import draw` (Python), `mod
//!   board;`, `use board::draw;` (Rust), `import { draw } from "./board"` (JavaScript). Each is
//!   read once, where it's first used; what it declares is the program's, so `draw()` works, and
//!   so do `board.draw()` and `board::draw()` (see `TokenStream::modules`).
//!
//! The files' texts are kept one after another (see `Sources`), so every token's span says which
//! file it's in; a macro's tokens get the span of where the macro is used.

mod settled;

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};
use std::sync::Arc;
use std::path::{Path, PathBuf};

use super::lexer::Lexer;
use super::token::Token;
use crate::backend::{Arch, Os, Target};
use crate::diagnostics::{Diagnostic, Sources, Span};

type Tok = (Token, Span);

/// Lists, written in Surf (added to a program that uses them).
const LISTS: &str = include_str!("lists.sf");
/// a list of texts kept one after the other (see `texts.rs`), added to a program that has a list of them
const TEXTS: &str = include_str!("texts.sf");

/// Arrays' functions, written in Surf (added to a program that may call one: see `may_use_arrays`).
const ARRAYS: &str = include_str!("arrays.sf");

/// Maps (dictionaries), written in Surf (added to a program that uses them).
const MAPS: &str = include_str!("maps.sf");

/// Sets, written in Surf (added to a program that uses them).
const SETS: &str = include_str!("sets.sf");

/// Searches by halves, written in Surf (added to a program that calls one, see `algorithms.rs`).
const SEARCH: &str = include_str!("search.sf");
/// Heaps, written in Surf (added to a program that uses one).
const HEAP: &str = include_str!("heap.sf");
const DEQUE: &str = include_str!("deque.sf");
/// what's done with the values from one place to another: C++'s `<algorithm>`, sorting in the program's own order (see `algorithms::ranges`)
pub(super) const RANGES: &str = include_str!("ranges.sf");
/// what C++'s vectors have that lists haven't by that name (see `algorithms::vectors`)
const VECTORS: &str = include_str!("vectors.sf");
/// what compares two values, and Rust's `Ordering` (see `orders.rs`)
const ORDERS: &str = include_str!("orders.sf");
const BITS_FILE: &str = include_str!("bits.sf");
const RANDOM_FILE: &str = include_str!("random.sf");
const ORDERING: &str = include_str!("ordering.sf");
/// Rust's `Result`, written in Surf (added to a program that uses it).
const RESULT: &str = include_str!("result.sf");

/// Tuples, written in Surf (added to a program that may write them: see `tuples::may_tuple`).
const TUPLES: &str = include_str!("tuples.sf");

/// Complex numbers, written in Surf (added to a program that uses them).
const COMPLEX: &str = include_str!("complex.sf");

/// Matrices, written in Surf (added to a program that uses them).
const MATRIX: &str = include_str!("matrix.sf");

/// Threads, written in Surf (added to a program that starts them).
const THREADS: &str = include_str!("threads.sf");

/// Big integers, written in Surf (added to a program that uses them).
const BIGNUM: &str = include_str!("bignum.sf");

/// Decimals, written in Surf (added to a program that uses them, with `bignum.sf`).
const DECIMAL: &str = include_str!("decimal.sf");
/// Fractions, written in Surf (added to a program that uses them, with `bignum.sf`).
const FRACTION: &str = include_str!("fraction.sf");
const ARGS: &str = include_str!("args.sf");
/// C's functions that give 64-bit whole numbers (added to a program that calls one).
const CLONGS: &str = include_str!("clongs.sf");

/// Python's modules that are Surf's own (`import threading`, `import queue`): nothing to read.
const BUILT_IN_MODULES: [&str; 16] = ["random", "functools", "bisect", "heapq", "sys", "threading", "queue", "concurrent.futures", "multiprocessing", "java.math", "java.math.BigInteger", "decimal", "fractions", "itertools", "collections", "numpy"];

/// Go's packages whose functions Surf has: there's nothing to read for them.
const GO_MODULES: [&str; 9] = ["math/big", "os", "math/bits", "sort", "slices", "cmp", "strings", "sync", "sync/atomic"];

/// Whether module `name` is Surf's own: one of `BUILT_IN_MODULES`, or Java's `java.util` (its
/// lists and maps: `java.util.HashMap`, `java.util.*`).
fn built_in_module(name: &str) -> bool {
    BUILT_IN_MODULES.contains(&name) || name == "java.util" || name.starts_with("java.util.")
}

/// The names of Surf's libraries written in Surf, as files of a program they're added to: they
/// may name things as the runtime does (`__sf_...`).
pub const LIBRARIES: [&str; 24] = ["texts.sf", "bits.sf", "random.sf", "orders.sf", "ordering.sf", "result.sf", "search.sf", "heap.sf", "deque.sf", "ranges.sf", "vectors.sf", "args.sf", "clongs.sf", "lists.sf", "arrays.sf", "maps.sf", "sets.sf", "tuples.sf", "complex.sf", "matrix.sf", "threads.sf", "bignum.sf", "decimal.sf", "fraction.sf"];

/// Tuples as other languages write them, made Surf's `TupleN<...>` (see `tuples.sf`): Python's
/// `tuple[int, str]` and `Tuple[int, str]`, C++'s `std::pair<A, B>` and `std::tuple<...>`;
/// `std::make_pair(a, b)` and `std::make_tuple(...)` are the tuple `(a, b)`, `std::get<1>(t)` is
/// its field, `(t)._1`, and `std::tie(a, b) = t;` is `a, b = t;` (see `Parser::unpacking`).
fn tuple_spellings(tokens: &mut Vec<Tok>) {
    // (where the brackets opened at `open` close, and how many values they hold, if they do)
    fn closing(tokens: &[Tok], open: usize) -> Option<(usize, usize)> {
        let (mut depth, mut values) = (0i32, 1);
        for (k, (t, _)) in tokens.iter().enumerate().skip(open) {
            match t {
                Token::LParen | Token::LBracket | Token::LBrace | Token::Less => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace | Token::Greater => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((k, values));
                    }
                }
                // (`>>` closing two)
                Token::Shr => {
                    depth -= 2;
                    if depth <= 0 {
                        return None;
                    }
                }
                Token::Comma if depth == 1 => values += 1,
                Token::SemiColon | Token::EOF => return None,
                _ => {}
            }
        }
        None
    }
    // a tuple's type among a generic's types, `Set<(int, int)>`, `HashMap<(i32, i32), i32>`:
    // `Tuple2<int, int>`, so that the copies made of it are named as its type names them
    let mut open: Vec<bool> = Vec::new(); // (each bracket open: whether it's a generic's `<`)
    let mut i = 0;
    while i < tokens.len() {
        let generic_open = |k: usize| matches!(&tokens[k].0, Token::Identifier(w) if w.chars().next().is_some_and(char::is_uppercase) || matches!(w.as_str(), "vector" | "list" | "set" | "map" | "unordered_map" | "unordered_set" | "deque" | "optional"));
        match tokens[i].0 {
            Token::Less if i > 0 && generic_open(i - 1) => open.push(true),
            Token::Greater if open.last() == Some(&true) => {
                open.pop();
            }
            Token::Shr if open.len() >= 2 && open[open.len() - 2..] == [true, true] => {
                open.truncate(open.len() - 2);
            }
            Token::LParen if open.last() == Some(&true) && i > 0 && matches!(tokens[i - 1].0, Token::Less | Token::Comma) => {
                if let Some((close, n)) = closing(tokens, i).filter(|(_, n)| (2..=super::tuples::MOST).contains(n)) {
                    tokens[close].0 = Token::Greater;
                    tokens[i].0 = Token::Less;
                    let span = tokens[i].1;
                    tokens.insert(i, (Token::Identifier(format!("Tuple{n}").into()), span));
                    open.push(true);
                    i += 2;
                    continue;
                }
                open.push(false);
            }
            // (and Python's `list[(int, str)]`: `list[Tuple2<int, str>]`)
            Token::LParen
                if i > 1
                    && tokens[i - 1].0 == Token::LBracket
                    && is_word(&tokens[i - 2].0, "list")
                    && matches!(tokens.get(i + 1), Some((Token::Identifier(w), _)) if super::parser::type_named(w).is_some() || w.chars().next().is_some_and(char::is_uppercase))
                    && matches!(tokens.get(i + 2), Some((Token::Comma | Token::Less | Token::LBracket, _)))
                    && closing(tokens, i).is_some_and(|(_, n)| (2..=super::tuples::MOST).contains(&n)) =>
            {
                let Some((close, n)) = closing(tokens, i) else { unreachable!("looked at above") };
                tokens[close].0 = Token::Greater;
                tokens[i].0 = Token::Less;
                let span = tokens[i].1;
                tokens.insert(i, (Token::Identifier(format!("Tuple{n}").into()), span));
                open.push(true);
                i += 2;
                continue;
            }
            Token::LParen | Token::LBracket | Token::LBrace => open.push(false),
            Token::RParen | Token::RBracket | Token::RBrace => {
                while open.last() == Some(&true) {
                    open.pop();
                }
                open.pop();
            }
            Token::SemiColon => open.clear(),
            _ => {}
        }
        i += 1;
    }
    let mut i = 0;
    while i < tokens.len() {
        let named = |k: usize, w: &str| tokens.get(k).is_some_and(|t| is_word(&t.0, w));
        let at = |k: usize| tokens.get(k).map(|t| &t.0);
        let after_dot = i > 0 && tokens[i - 1].0 == Token::Dot;
        let std = named(i, "std") && at(i + 1) == Some(&Token::ColonColon);
        // `tuple[int, str]`: `Tuple2<int, str>`
        if (named(i, "tuple") || named(i, "Tuple")) && !after_dot && at(i + 1) == Some(&Token::LBracket)
            && let Some((close, n)) = closing(tokens, i + 1)
            && (1..=super::tuples::MOST).contains(&n)
            && !tokens[i + 2..close].iter().any(|t| t.0 == Token::DotDot)
        {
            tokens[i].0 = Token::Identifier(format!("Tuple{n}").into());
            tokens[i + 1].0 = Token::Less;
            tokens[close].0 = Token::Greater;
            i += 2;
            continue;
        }
        if std && (named(i + 2, "pair") || named(i + 2, "tuple")) && at(i + 3) == Some(&Token::Less)
            && let Some((_, n)) = closing(tokens, i + 3)
            && (1..=super::tuples::MOST).contains(&n)
        {
            // `std::pair<A, B>`, `std::tuple<A, B, C>`: `Tuple2<A, B>`, `Tuple3<A, B, C>`
            tokens[i + 2].0 = Token::Identifier(format!("Tuple{n}").into());
            tokens.drain(i..i + 2);
            i += 2;
            continue;
        }
        if std && (named(i + 2, "make_pair") || named(i + 2, "make_tuple")) && at(i + 3) == Some(&Token::LParen) {
            // `std::make_pair(a, b)`: `(a, b)`
            tokens.drain(i..i + 3);
            i += 1;
            continue;
        }
        if std && named(i + 2, "get") && at(i + 3) == Some(&Token::Less) && matches!(at(i + 4), Some(Token::NumberLiteral(_))) && at(i + 5) == Some(&Token::Greater) && at(i + 6) == Some(&Token::LParen)
            && let Some((close, 1)) = closing(tokens, i + 6)
        {
            // `std::get<1>(t)`: `(t)._1`
            let Some(Token::NumberLiteral(n)) = at(i + 4).cloned() else { unreachable!("matched above") };
            let span = tokens[i].1;
            tokens.splice(close + 1..close + 1, [(Token::Dot, span), (Token::Identifier(format!("_{n}").into()), span)]);
            tokens.drain(i..i + 6);
            i += 1;
            continue;
        }
        if std && named(i + 2, "tie") && at(i + 3) == Some(&Token::LParen)
            && let Some((close, _)) = closing(tokens, i + 3)
            && at(close + 1) == Some(&Token::Assign)
        {
            // `std::tie(a, b) = t;`: `a, b = t;`
            tokens.remove(close);
            tokens.drain(i..i + 4);
            continue;
        }
        i += 1;
    }
}

/// Maps as other languages write them, made Surf's `Map<K, V>` (see `maps.sf`): Python's
/// `dict[str, int]` and `Dict[str, int]`, Rust's `HashMap<K, V>` and `BTreeMap<K, V>` (whose
/// `HashMap::default()` the parser reads: see `Parser::rust_map`), Go's `map[K]V` (see `go_maps`).
/// Whether the program uses maps.
fn map_spellings(tokens: &mut Vec<Tok>, collections: bool) -> bool {
    // (Python's `Counter` where the program has it from `collections`, not one of its own)
    let declares = |t: &Token| matches!(t, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union" | "def" | "fn"));
    let python_counter = (collections || tokens.iter().any(|t| is_word(&t.0, "collections"))) && !tokens.windows(2).any(|w| declares(&w[0].0) && is_word(&w[1].0, "Counter"));
    let mut any = go_maps(tokens);
    any |= cpp_maps(tokens);
    let mut i = 0;
    while i < tokens.len() {
        let word = |k: usize, w: &str| tokens.get(k).is_some_and(|t| is_word(&t.0, w));
        // Python's `Counter(xs)` (and `collections.Counter(xs)`): `counter(xs)`, how many times
        // each value is there (see `maps.sf`); `c.most_common()`, all of them: `most_common(-1)`
        if word(i, "collections") && tokens.get(i + 1).is_some_and(|t| t.0 == Token::Dot) && word(i + 2, "Counter") {
            tokens.drain(i..i + 2);
            continue;
        }
        if python_counter && word(i, "Counter") && tokens.get(i + 1).is_some_and(|t| t.0 == Token::LParen) && !(i > 0 && (tokens[i - 1].0 == Token::Dot || is_word(&tokens[i - 1].0, "fn") || is_word(&tokens[i - 1].0, "import") || is_word(&tokens[i - 1].0, "new"))) {
            tokens[i].0 = Token::Identifier(("counter").into());
            any = true;
            continue;
        }
        if python_counter && word(i, "most_common") && i > 0 && tokens[i - 1].0 == Token::Dot && tokens.get(i + 1).is_some_and(|t| t.0 == Token::LParen) && tokens.get(i + 2).is_some_and(|t| t.0 == Token::RParen) {
            let at = tokens[i + 2].1;
            tokens.insert(i + 2, (Token::Minus, at));
            tokens.insert(i + 3, (Token::NumberLiteral(("1").into()), at));
            continue;
        }
        // Python's `dict.fromkeys(keys, value)`: `fromkeys(keys, value)` (see `maps.sf`)
        if word(i, "dict") && tokens.get(i + 1).is_some_and(|t| t.0 == Token::Dot) && word(i + 2, "fromkeys") && tokens.get(i + 3).is_some_and(|t| t.0 == Token::LParen) {
            tokens.drain(i..i + 2);
            any = true;
            continue;
        }
        // Python's `dict(pairs)` (`dict(zip(keys, values))`), and a comprehension in braces of a
        // key and a value, `{k: v for x in xs if c}`, which is `dict([(k, v) for x in xs if c])`
        let value_here = i > 0 && (matches!(tokens[i - 1].0, Token::Assign | Token::ColonAssign | Token::LParen | Token::Comma | Token::LBracket) || is_word(&tokens[i - 1].0, "return") || is_word(&tokens[i - 1].0, "in"));
        if word(i, "dict") && tokens.get(i + 1).is_some_and(|t| t.0 == Token::LParen) && !(i > 0 && (tokens[i - 1].0 == Token::Dot || is_word(&tokens[i - 1].0, "fn") || is_word(&tokens[i - 1].0, "def"))) {
            any = true;
        }
        if tokens[i].0 == Token::LBrace
            && value_here
            && let Some((close, value, ..)) = super::generics::comprehension(tokens, i)
        {
            // (the `:` between the key and the value, outside any brackets in them)
            let at_for = i + 1 + value.len();
            let mut depth = 0i32;
            let mut colon = None;
            for k in i + 1..at_for {
                match tokens[k].0 {
                    Token::LBracket | Token::LParen | Token::LBrace => depth += 1,
                    Token::RBracket | Token::RParen | Token::RBrace => depth -= 1,
                    Token::Colon if depth == 0 && colon.is_none() => colon = Some(k),
                    _ => {}
                }
            }
            if let Some(colon) = colon {
                let (open, end, before) = (tokens[i].1, tokens[close].1, tokens[at_for].1);
                tokens[close].0 = Token::RBracket;
                tokens.insert(close + 1, (Token::RParen, end));
                tokens.insert(at_for, (Token::RParen, before));
                tokens[colon].0 = Token::Comma;
                tokens.splice(i..i + 1, [(Token::Identifier(("dict").into()), open), (Token::LParen, open), (Token::LBracket, open), (Token::LParen, open)]);
                any = true;
                continue;
            }
        }
        if word(i, "Map") && tokens.get(i + 1).is_some_and(|t| t.0 == Token::Less) {
            any = true;
        }
        // Python's `defaultdict(int)` and `OrderedDict()` (from `collections`), and `{}` given to a
        // variable of no type written (`let d = {}`): maps (see `Parser::python_dict`)
        if python_counter && (word(i, "defaultdict") || word(i, "OrderedDict")) && tokens.get(i + 1).is_some_and(|t| t.0 == Token::LParen) {
            any = true;
        }
        if i >= 2
            && matches!(&tokens[i - 2].0, Token::Identifier(w) if matches!(w.as_str(), "let" | "var" | "auto"))
            && matches!(tokens[i - 1].0, Token::Identifier(_))
            && tokens[i].0 == Token::Assign
            && tokens.get(i + 1).is_some_and(|t| t.0 == Token::LBrace)
            && tokens.get(i + 2).is_some_and(|t| t.0 == Token::RBrace)
        {
            any = true;
        }
        // JavaScript's `new Map()` (see `Parser::js_map`), and its `m.forEach((v, k) => ...)`, which
        // gives each value first: `forEach_js` (Java's `m.forEach((k, v) -> ...)` gives the key)
        if word(i, "new") && word(i + 1, "Map") && tokens.get(i + 2).is_some_and(|t| t.0 == Token::LParen) {
            any = true;
        }
        // (Rust's, Java's: `TreeMap<K, V>`, `LinkedHashMap<K, V>` (Java's `Map<K, V>` is Surf's), and
        // C#'s `Dictionary<K, V>`, `SortedDictionary<K, V>`)
        let rust = word(i, "HashMap") || word(i, "BTreeMap") || word(i, "TreeMap") || word(i, "LinkedHashMap") || word(i, "Dictionary") || word(i, "SortedDictionary");
        let arrow = |k: usize| matches!((tokens.get(k), tokens.get(k + 1)), (Some((Token::Assign, a)), Some((Token::Greater, b))) if a.end == b.start);
        let js_each = word(i, "forEach")
            && i > 0
            && tokens[i - 1].0 == Token::Dot
            && tokens.get(i + 1).is_some_and(|t| t.0 == Token::LParen)
            && tokens.get(i + 2).is_some_and(|t| t.0 == Token::LParen)
            && matches!(tokens.get(i + 3), Some((Token::Identifier(_), _)))
            && tokens.get(i + 4).is_some_and(|t| t.0 == Token::Comma)
            && matches!(tokens.get(i + 5), Some((Token::Identifier(_), _)))
            && tokens.get(i + 6).is_some_and(|t| t.0 == Token::RParen)
            && arrow(i + 7);
        // `dict[K, V]`: its brackets made `<` and `>` (nested ones are a list's or another map's)
        if (word(i, "dict") || word(i, "Dict")) && tokens.get(i + 1).is_some_and(|t| t.0 == Token::LBracket) {
            let mut depth = 0;
            let mut close = None;
            for (k, t) in tokens.iter().enumerate().skip(i + 1) {
                match t.0 {
                    Token::LBracket => depth += 1,
                    Token::RBracket => {
                        depth -= 1;
                        if depth == 0 {
                            close = Some(k);
                            break;
                        }
                    }
                    Token::SemiColon | Token::LBrace | Token::EOF => break,
                    _ => {}
                }
            }
            if let Some(close) = close {
                tokens[i].0 = Token::Identifier(("Map").into());
                tokens[i + 1].0 = Token::Less;
                tokens[close].0 = Token::Greater;
                any = true;
            }
        }
        // `HashMap<K, V>`, `BTreeMap<K, V>`: Surf's `Map<K, V>` (Rust's `HashMap::default()` too says
        // the program uses maps)
        if rust {
            any = true;
            if tokens.get(i + 1).is_some_and(|t| t.0 == Token::Less) {
                tokens[i].0 = Token::Identifier(("Map").into());
            }
        }
        if js_each {
            tokens[i].0 = Token::Identifier(("forEach_js").into());
        }
        i += 1;
    }
    if any {
        java_new_maps(tokens);
        js_set_chains(tokens, "set");
    }
    any
}

/// JavaScript's `m.set(a, 1).set(b, 2);` (each `set` giving the map, and each `add` the set, with
/// `method` `add`): a `set` after another, `m.set(a, 1); m.set(b, 2);`, where `m` (a name, or
/// names with `.` between) starts a statement.
fn js_set_chains(tokens: &mut Vec<Tok>, method: &str) {
    let starts = |tokens: &[Tok], k: usize| k == 0 || matches!(tokens[k - 1].0, Token::SemiColon | Token::LBrace | Token::RBrace);
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        if starts(tokens, i) && matches!(tokens[i].0, Token::Identifier(_)) {
            // the receiver: `m`, `this.m`, ...
            let mut k = i + 1;
            while tokens.get(k).is_some_and(|(t, _)| *t == Token::Dot) && matches!(tokens.get(k + 1), Some((Token::Identifier(_), _))) && !is_word(&tokens[k + 1].0, method) {
                k += 2;
            }
            let set_at = |k: usize| tokens.get(k).is_some_and(|(t, _)| *t == Token::Dot) && tokens.get(k + 1).is_some_and(|(t, _)| is_word(t, method)) && tokens.get(k + 2).is_some_and(|(t, _)| *t == Token::LParen);
            if set_at(k) && set_at(closing(tokens, k + 2) + 1) {
                let receiver: Vec<Tok> = tokens[i..k].to_vec();
                out.extend(receiver.iter().cloned());
                while set_at(k) {
                    let close = closing(tokens, k + 2);
                    if close >= tokens.len() {
                        break;
                    }
                    out.extend(tokens[k..=close].iter().cloned());
                    k = close + 1;
                    if set_at(k) {
                        out.push((Token::SemiColon, tokens[close].1));
                        out.extend(receiver.iter().cloned());
                    }
                }
                i = k;
                continue;
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    *tokens = out;
}

/// Java's `new HashMap<>()` (its name `Map` now): `{}`, a map of the type where it goes; and
/// `new HashMap<K, V>()`, `Map<K, V>::new()`.
fn java_new_maps(tokens: &mut Vec<Tok>) {
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let at = |k: usize| tokens.get(i + k).map(|(t, _)| t);
        if is_word(&tokens[i].0, "new") && at(1).is_some_and(|t| is_word(t, "Map")) && at(2) == Some(&Token::Less) {
            let span = tokens[i].1;
            // (the `>` closing the `<`)
            let mut depth = 0i32;
            let close = (i + 2..tokens.len()).find(|&k| {
                match tokens[k].0 {
                    Token::Less => depth += 1,
                    Token::Greater => depth -= 1,
                    Token::Shr => depth -= 2,
                    _ => {}
                }
                depth <= 0
            });
            if let Some(close) = close
                && depth == 0
                && tokens.get(close + 1).is_some_and(|(t, _)| *t == Token::LParen)
                && tokens.get(close + 2).is_some_and(|(t, _)| *t == Token::RParen)
            {
                if close == i + 3 {
                    out.extend([(Token::LBrace, span), (Token::RBrace, span)]);
                } else {
                    out.extend(tokens[i + 1..=close].iter().cloned());
                    out.extend([(Token::ColonColon, span), (Token::Identifier(("new").into()), span), (Token::LParen, span), (Token::RParen, span)]);
                }
                i = close + 3;
                continue;
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    *tokens = out;
}

/// Sets as Python writes them, made Surf's `Set<T>` (see `sets.sf`): `set[T]` and typing's
/// `Set[T]` as types are `Set<T>`, and a comprehension in braces, `{x * 2 for x in xs if x > 0}`,
/// is `set([x * 2 for x in xs if x > 0])` (a list's, made a set). Whether the program uses sets:
/// those, `Set<T>`, a call of `set(...)`, or values in braces where a value goes (`s = {1, 2}`,
/// `x in {1, 2}`: the parser says which braces are a set's, see `Parser::set_wanted`). A program
/// with its own `set` or `Set` has no Python's sets (see `own_set`).
fn set_spellings(tokens: &mut Vec<Tok>) -> bool {
    // (where a value goes: after these)
    let value_goes = |t: &Token| {
        matches!(
            t,
            Token::Assign | Token::LParen | Token::Comma | Token::LBracket | Token::Pipe | Token::Ampersand | Token::Minus | Token::Caret
                | Token::PipeAssign | Token::AmpersandAssign | Token::MinusAssign | Token::CaretAssign
                | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual
        ) || is_word(t, "in")
            || is_word(t, "return")
    };
    fn at(tokens: &[Tok], k: usize) -> Option<&Token> {
        tokens.get(k).map(|t| &t.0)
    }
    fn named(tokens: &[Tok], k: usize, w: &str) -> bool {
        tokens.get(k).is_some_and(|t| is_word(&t.0, w))
    }
    let mut any = other_sets(tokens);
    let mut i = 0;
    while i < tokens.len() {
        let after_dot = i > 0 && tokens[i - 1].0 == Token::Dot;
        // Python's `frozenset(xs)` and `frozenset[T]`: a set's (one that's another set's value is
        // shown as a `frozenset`, see `Seg::Set`)
        if named(tokens, i, "frozenset") && !after_dot && matches!(at(tokens, i + 1), Some(Token::LParen | Token::LBracket)) {
            tokens[i].0 = Token::Identifier(("set").into());
        }
        // `set[T]`, `Set[T]`: `Set<T>` (nested brackets are another type's: a list's)
        if (named(tokens, i, "set") || named(tokens, i, "Set")) && !after_dot && at(tokens, i + 1) == Some(&Token::LBracket) {
            let mut depth = 0;
            let mut close = None;
            for (k, t) in tokens.iter().enumerate().skip(i + 1) {
                match t.0 {
                    Token::LBracket => depth += 1,
                    Token::RBracket => {
                        depth -= 1;
                        if depth == 0 {
                            close = Some(k);
                            break;
                        }
                    }
                    Token::SemiColon | Token::LBrace | Token::EOF => break,
                    _ => {}
                }
            }
            if let Some(close) = close {
                tokens[i].0 = Token::Identifier(("Set").into());
                tokens[i + 1].0 = Token::Less;
                tokens[close].0 = Token::Greater;
                any = true;
            }
        }
        if named(tokens, i, "Set") && at(tokens, i + 1) == Some(&Token::Less) {
            any = true;
        }
        if named(tokens, i, "set") && !after_dot && at(tokens, i + 1) == Some(&Token::LParen) {
            any = true;
            // (`set(range(n))`: of a list of 0 to n - 1)
            if named(tokens, i + 2, "range") && at(tokens, i + 3) == Some(&Token::LParen) {
                tokens[i + 2].0 = Token::Identifier(super::generics::range_list(tokens, i + 3).into());
            }
        }
        // `itertools.product(a, b)`: `(a).product(b)` (see `Set::product`)
        if named(tokens, i, "itertools") && at(tokens, i + 1) == Some(&Token::Dot) && named(tokens, i + 2, "product") && at(tokens, i + 3) == Some(&Token::LParen) {
            let mut depth = 0;
            let mut comma = None;
            let mut close = None;
            for (k, t) in tokens.iter().enumerate().skip(i + 3) {
                match t.0 {
                    Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                    Token::RParen | Token::RBracket | Token::RBrace => {
                        depth -= 1;
                        if depth == 0 {
                            close = Some(k);
                            break;
                        }
                    }
                    Token::Comma if depth == 1 && comma.is_none() => comma = Some(k),
                    Token::SemiColon | Token::EOF => break,
                    _ => {}
                }
            }
            if let (Some(comma), Some(close)) = (comma, close) {
                let span = tokens[i].1;
                let first: Vec<Tok> = tokens[i + 4..comma].to_vec();
                // (values in braces as they are: `{1, 2}.product(b)` is a set's, see `Parser::braces_then_set_operator`)
                let braces = first.first().is_some_and(|t| t.0 == Token::LBrace) && super::generics::comprehension(&first, 0).is_none() && {
                    let mut depth = 0;
                    first.iter().position(|t| {
                        match t.0 {
                            Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
                            Token::RBrace | Token::RParen | Token::RBracket => depth -= 1,
                            _ => {}
                        }
                        depth == 0
                    }) == Some(first.len() - 1)
                };
                let mut made = Vec::new();
                if braces {
                    made.extend(first);
                } else {
                    made.push((Token::LParen, span));
                    made.extend(first);
                    made.push((Token::RParen, span));
                }
                made.extend([(Token::Dot, span), (Token::Identifier(("product").into()), span), (Token::LParen, span)]);
                made.extend(tokens[comma + 1..close].iter().cloned());
                made.push((Token::RParen, span));
                tokens.splice(i..close + 1, made);
                any = true;
            }
        }
        if tokens[i].0 == Token::LBrace && i > 0 && value_goes(&tokens[i - 1].0) {
            // `{v for x in xs if c}`: `set([v for x in xs if c])`
            if let Some(close) = super::generics::comprehension(tokens, i).map(|parts| parts.0)
                && tokens[i + 1..close].iter().all(|t| t.0 != Token::Colon)
            {
                let (open, end) = (tokens[i].1, tokens[close].1);
                tokens[i].0 = Token::LBracket;
                tokens[close].0 = Token::RBracket;
                tokens.insert(close + 1, (Token::RParen, end));
                tokens.splice(i..i, [(Token::Identifier(("set").into()), open), (Token::LParen, open)]);
                any = true;
                i += 3;
                continue;
            }
            // values, not a map's (`k: v`) nor a struct's fields (`x: 1`, `.x = 1`), nor a block's
            let mut depth = 0;
            let mut set_like = false;
            for t in &tokens[i..] {
                match t.0 {
                    Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
                    Token::RBrace | Token::RParen | Token::RBracket => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    Token::Colon | Token::SemiColon | Token::Assign | Token::EOF if depth == 1 => {
                        set_like = false;
                        break;
                    }
                    _ if depth == 1 => set_like = true,
                    _ => {}
                }
            }
            any |= set_like;
        }
        i += 1;
    }
    any
}

/// The other languages' sets made Surf's `Set<T>` (see `sets.sf`): Rust's `HashSet<T>` and
/// `BTreeSet<T>`, Java's `HashSet<T>`, `TreeSet<T>` and `LinkedHashSet<T>` (Java's `Set<T>` is
/// Surf's), C#'s `HashSet<T>` and `SortedSet<T>`, C++'s `std::set<T>` and `std::unordered_set<T>`
/// as types are `Set<T>` (whose values stay in the order they were first added, as every set's
/// do). Made: Rust's `HashSet::default()` and Java's `new HashSet<>()` (see `Parser::new_set`), and
/// JavaScript's `new Set(...)` the parser reads; Java's and C#'s `new HashSet<T>()` is
/// `Set<T>::made_new(how)`, `new HashSet<T>(xs)` `Set<T>::made_from(how, xs)` and C#'s
/// `new HashSet<T> { a, b }` `Set<T>::made_from(0, [a, b])`, `how` saying it's Java's (2: a type of
/// Java's, `Integer`, `String`, ...) or C#'s (0), for `print`. JavaScript's `s.add(a).add(b);`
/// is an `add` after another. Whether the program uses sets so.
fn other_sets(tokens: &mut Vec<Tok>) -> bool {
    const NAMES: [&str; 6] = ["HashSet", "BTreeSet", "TreeSet", "LinkedHashSet", "SortedSet", "HashBag"];
    const JAVA_TYPES: [&str; 9] = ["Integer", "String", "Long", "Character", "Boolean", "Double", "Float", "Short", "Byte"];
    let mut any = false;
    // (C++'s `std::set<T>`: `Set<T>`, the `std::` gone)
    let mut i = 0;
    while i + 3 < tokens.len() {
        if is_word(&tokens[i].0, "std") && tokens[i + 1].0 == Token::ColonColon && (is_word(&tokens[i + 2].0, "set") || is_word(&tokens[i + 2].0, "unordered_set")) && tokens[i + 3].0 == Token::Less {
            tokens[i + 2].0 = Token::Identifier(("Set").into());
            tokens.drain(i..i + 2);
            any = true;
        }
        i += 1;
    }
    for t in tokens.iter_mut() {
        if let Token::Identifier(w) = &t.0
            && NAMES[..5].contains(&w.as_str())
        {
            any = true;
        }
    }
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let named = |k: usize| match tokens.get(k) {
            Some((Token::Identifier(w), _)) => Some(w.as_str()),
            _ => None,
        };
        let token = |k: usize| tokens.get(k).map(|(t, _)| t);
        // `HashSet<T>`: `Set<T>`
        if named(i).is_some_and(|w| NAMES[..5].contains(&w)) && token(i + 1) == Some(&Token::Less) {
            let span = tokens[i].1;
            // `new HashSet<T>(...)` (Java's, C#'s): made here (`new HashSet<>()` by the parser)
            let close = (i + 2..tokens.len()).scan(0i32, |depth, k| {
                match tokens[k].0 {
                    Token::Less => *depth += 1,
                    Token::Greater => *depth -= 1,
                    Token::Shr => *depth -= 2,
                    _ => {}
                }
                Some((k, *depth))
            });
            let mut close_at = None;
            let mut depth_now = 1;
            for (k, depth) in close {
                depth_now = 1 + depth;
                if depth_now <= 0 {
                    close_at = Some(k);
                    break;
                }
                if matches!(tokens[k].0, Token::SemiColon | Token::LBrace | Token::LParen) {
                    break;
                }
            }
            let made_new = out.last().is_some_and(|t| is_word(&t.0, "new"));
            if made_new
                && let Some(close) = close_at
                && depth_now == 0
                && close > i + 2
                && matches!(token(close + 1), Some(Token::LParen | Token::LBrace))
            {
                out.pop(); // `new`
                let how = if named(i + 2).is_some_and(|w| JAVA_TYPES.contains(&w)) { "2" } else { "0" };
                let mut ty: Vec<Tok> = vec![(Token::Identifier(("Set").into()), span)];
                ty.extend(tokens[i + 1..=close].iter().cloned());
                out.extend(ty);
                out.push((Token::ColonColon, span));
                let number = |n: &str| (Token::NumberLiteral(n.into()), span);
                if token(close + 1) == Some(&Token::LParen) && token(close + 2) == Some(&Token::RParen) {
                    out.extend([(Token::Identifier(("made_new").into()), span), (Token::LParen, span), number(how), (Token::RParen, span)]);
                    i = close + 3;
                    continue;
                }
                // (`(xs)`, `{ a, b }`: the values, a list's)
                let last = closing(tokens, close + 1);
                out.extend([(Token::Identifier(("made_from").into()), span), (Token::LParen, span), number(how), (Token::Comma, span)]);
                let braces = token(close + 1) == Some(&Token::LBrace);
                if braces {
                    out.push((Token::LBracket, span));
                }
                out.extend(tokens[close + 2..last].iter().cloned());
                if braces {
                    out.push((Token::RBracket, span));
                }
                out.push((Token::RParen, span));
                i = last + 1;
                continue;
            }
            out.push((Token::Identifier(("Set").into()), span));
            i += 1;
            continue;
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    *tokens = out;
    // JavaScript's `new Set(...)`, Java's `Set.of(...)`
    any |= tokens.windows(3).any(|w| (is_word(&w[0].0, "new") && is_word(&w[1].0, "Set") && w[2].0 == Token::LParen) || (is_word(&w[0].0, "Set") && w[1].0 == Token::Dot && is_word(&w[2].0, "of")));
    if any {
        js_set_chains(tokens, "add");
    }
    any
}

/// Go's maps made Surf's (see `maps.sf`): `map[K]V` as a type is `Map<K, V>`; `make(map[K]V)`
/// (and `make(map[K]V, n)`) is `Map<K, V>::go_new()` and `map[K]V{k: v, ...}` is
/// `Map<K, V>::go_from({k: v, ...})`, maps whose keys read that aren't there are values of zeros;
/// `var m map[K]V` with no value is `var m Map<K, V> = Map<K, V>::go_nil()`, Go's nil map;
/// `delete(m, k)` is `(m).discard(k)`, and `struct{}{}` (a set's value) is `true`. Whether
/// there's one of Go's maps.
fn go_maps(tokens: &mut Vec<Tok>) -> bool {
    let after_dot = |out: &[Tok]| matches!(out.last(), Some((Token::Dot | Token::Arrow | Token::ColonColon, _)));
    let map_type = |tokens: &[Tok], k: usize| is_word(&tokens[k].0, "map") && tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::LBracket) && go_type(tokens, k).is_some();
    // (not `x.map[...]`; `-> map[K]V` is the type a function gives)
    let member = |out: &[Tok]| matches!(out.last(), Some((Token::Dot | Token::ColonColon, _)));
    let go = (0..tokens.len()).any(|k| map_type(tokens, k) && !member(&tokens[..k]));
    if !go {
        return false;
    }
    let word = |t: &str, span: Span| (Token::Identifier(t.into()), span);
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len() + 16);
    // (where a `)` goes after: the `}` of a map written out)
    let mut closes: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let span = tokens[i].1;
        let at = |k: usize, w: &str| tokens.get(i + k).is_some_and(|(t, _)| is_word(t, w));
        let is = |k: usize, t: Token| tokens.get(i + k).is_some_and(|(found, _)| *found == t);
        // `delete(m, k)`: `(m).discard(k)`
        if at(0, "delete") && is(1, Token::LParen) && !after_dot(&out) {
            let close = closing(tokens, i + 1);
            let mut depth = 0i32;
            let comma = (i + 2..close.min(tokens.len())).find(|&k| {
                match tokens[k].0 {
                    Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                    Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                    Token::Comma if depth == 0 => return true,
                    _ => {}
                }
                false
            });
            if let Some(comma) = comma
                && close < tokens.len()
            {
                out.push((Token::LParen, span));
                out.extend(tokens[i + 2..comma].iter().cloned());
                out.extend([(Token::RParen, span), (Token::Dot, span), word("discard", span), (Token::LParen, span)]);
                out.extend(tokens[comma + 1..=close].iter().cloned());
                i = close + 1;
                continue;
            }
        }
        // `struct{}{}`: a value that says nothing, `true`
        if at(0, "struct") && is(1, Token::LBrace) && is(2, Token::RBrace) && is(3, Token::LBrace) && is(4, Token::RBrace) {
            out.push(word("true", span));
            i += 5;
            continue;
        }
        if map_type(tokens, i)
            && !member(&out)
            && let Some((ty, end)) = go_type(tokens, i)
        {
            let new = |how: &str| [(Token::ColonColon, span), word(how, span), (Token::LParen, span)];
            // `make(map[K]V)`, `make(map[K]V, n)`
            if out.len() >= 2 && matches!(out.last(), Some((Token::LParen, _))) && is_word(&out[out.len() - 2].0, "make") && i > 0 {
                let close = closing(tokens, i - 1);
                if close < tokens.len() {
                    out.truncate(out.len() - 2);
                    out.extend(ty);
                    out.extend(new("go_new"));
                    out.push((Token::RParen, tokens[close].1));
                    i = close + 1;
                    continue;
                }
            }
            // `map[K]V{...}` where a value goes (not a function's body after the type it returns)
            let value_goes = match out.last().map(|(t, _)| t) {
                Some(Token::Assign | Token::ColonAssign | Token::LParen | Token::Comma | Token::Colon | Token::LBrace | Token::LBracket | Token::ChanArrow) => true,
                Some(Token::Identifier(w)) => w == "return",
                _ => false,
            };
            if value_goes && tokens.get(end).is_some_and(|(t, _)| *t == Token::LBrace) {
                let close = closing(tokens, end);
                if close < tokens.len() {
                    out.extend(ty);
                    out.extend(new("go_from"));
                    closes.push(close);
                    i = end;
                    continue;
                }
            }
            // `var m map[K]V` with no value: Go's nil map
            let declared = out.len() >= 2 && is_word(&out[out.len() - 2].0, "var") && matches!(out.last(), Some((Token::Identifier(_), _)));
            out.extend(ty.iter().cloned());
            if declared && !tokens.get(end).is_some_and(|(t, _)| *t == Token::Assign) {
                out.push((Token::Assign, span));
                out.extend(ty);
                out.extend(new("go_nil"));
                out.push((Token::RParen, span));
            }
            i = end;
            continue;
        }
        out.push(tokens[i].clone());
        while closes.last() == Some(&i) {
            closes.pop();
            out.push((Token::RParen, span));
        }
        i += 1;
    }
    *tokens = out;
    true
}

/// Java's method references to numbers' functions as lambdas: `Integer::sum` (and `Long::`,
/// `Double::`) is `(a, b) -> a + b`; `Integer::max`, `Math::max`, `::min` the larger, the smaller.
fn java_method_references(tokens: &mut Vec<Tok>) {
    let named = |tokens: &[Tok], k: usize| -> Option<&'static str> {
        let owner = matches!(&tokens[k].0, Token::Identifier(w) if matches!(w.as_str(), "Integer" | "Long" | "Double" | "Math"));
        if !owner || !tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::ColonColon) {
            return None;
        }
        match tokens.get(k + 2).map(|(t, _)| t) {
            Some(Token::Identifier(w)) if w == "sum" && !is_word(&tokens[k].0, "Math") => Some("sum"),
            Some(Token::Identifier(w)) if w == "max" => Some("max"),
            Some(Token::Identifier(w)) if w == "min" => Some("min"),
            _ => None,
        }
    };
    if !(0..tokens.len()).any(|k| named(tokens, k).is_some()) {
        return;
    }
    let mut out = Vec::with_capacity(tokens.len());
    let mut k = 0;
    while k < tokens.len() {
        // (not a call: `Math::max(a, b)` stays)
        if let Some(what) = named(tokens, k)
            && !tokens.get(k + 3).is_some_and(|(t, _)| *t == Token::LParen)
        {
            let span = tokens[k].1;
            let word = |w: &str| (Token::Identifier(w.into()), span);
            let (a, b) = (word("a_"), word("b_"));
            out.extend([(Token::LParen, span), a.clone(), (Token::Comma, span), b.clone(), (Token::RParen, span), (Token::Arrow, span)]);
            match what {
                "sum" => out.extend([a, (Token::Plus, span), b]),
                "max" => out.extend([a.clone(), (Token::Greater, span), b.clone(), (Token::Question, span), a, (Token::Colon, span), b]),
                _ => out.extend([a.clone(), (Token::Less, span), b.clone(), (Token::Question, span), a, (Token::Colon, span), b]),
            }
            k += 3;
            continue;
        }
        out.push(tokens[k].clone());
        k += 1;
    }
    *tokens = out;
}

/// C++'s `std::string` is Surf's `string`.
fn cpp_strings(tokens: &mut Vec<Tok>) {
    let named = |tokens: &[Tok], k: usize| {
        is_word(&tokens[k].0, "std")
            && tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::ColonColon)
            && tokens.get(k + 2).is_some_and(|(t, _)| is_word(t, "string"))
            && !(k > 0 && matches!(tokens[k - 1].0, Token::Dot | Token::Arrow | Token::ColonColon))
    };
    if !(0..tokens.len()).any(|k| named(tokens, k)) {
        return;
    }
    let mut out = Vec::with_capacity(tokens.len());
    let mut k = 0;
    while k < tokens.len() {
        if named(tokens, k) {
            k += 2;
            continue;
        }
        out.push(tokens[k].clone());
        k += 1;
    }
    *tokens = out;
}

/// C++'s maps made Surf's (see `maps.sf`): `std::map<K, V>` and `std::unordered_map<K, V>`
/// (and, after `using namespace std;`, `map<K, V>`) are `Map<K, V>`; one declared with no value
/// (`std::map<K, V> m;`) is `Map<K, V>::cpp_new()`, and one given `{{k, v}, ...}` (with `=` or
/// not) `Map<K, V>::cpp_from({k: v, ...})`: maps whose keys read that aren't there are added, as
/// C++'s are. `m.insert({k, v})`, `m.insert(std::make_pair(k, v))` and `m.insert(std::pair<K,
/// V>(k, v))` are `m.cpp_insert(k, v)`. Whether there's one of C++'s maps.
fn cpp_maps(tokens: &mut Vec<Tok>) -> bool {
    let std_names = tokens.windows(3).any(|w| is_word(&w[0].0, "using") && is_word(&w[1].0, "namespace") && is_word(&w[2].0, "std"));
    let named = |t: Option<&Tok>| matches!(t, Some((Token::Identifier(w), _)) if w == "map" || w == "unordered_map");
    let is = |tokens: &[Tok], k: usize, t: Token| tokens.get(k).is_some_and(|(found, _)| *found == t);
    let member = |tokens: &[Tok], k: usize| k > 0 && matches!(tokens[k - 1].0, Token::Dot | Token::Arrow | Token::ColonColon);
    // (how many tokens the spelling takes before its `<`)
    let head = |tokens: &[Tok], k: usize| -> Option<usize> {
        if is_word(&tokens[k].0, "std") && is(tokens, k + 1, Token::ColonColon) && named(tokens.get(k + 2)) && is(tokens, k + 3, Token::Less) && !member(tokens, k) {
            Some(3)
        } else if std_names && named(tokens.get(k)) && is(tokens, k + 1, Token::Less) && !member(tokens, k) {
            Some(1)
        } else {
            None
        }
    };
    if !(0..tokens.len()).any(|k| head(tokens, k).is_some()) {
        return false;
    }
    // where the `<` at `less` closes; a `>>` closing it and what's around it is two `>`s
    let close_of = |tokens: &mut Vec<Tok>, less: usize| -> Option<usize> {
        let mut depth = 0;
        for k in less..tokens.len() {
            match tokens[k].0 {
                Token::Less => depth += 1,
                Token::Greater => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(k);
                    }
                }
                Token::Shr if depth == 1 => {
                    let span = tokens[k].1;
                    tokens[k].0 = Token::Greater;
                    tokens.insert(k + 1, (Token::Greater, span));
                    return Some(k);
                }
                Token::Shr => {
                    depth -= 2;
                    if depth == 0 {
                        return Some(k);
                    }
                }
                Token::SemiColon | Token::LBrace | Token::RBrace | Token::EOF => return None,
                _ => {}
            }
        }
        None
    };
    let word = |t: &str, span: Span| (Token::Identifier(t.into()), span);
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len() + 16);
    // (whether each `{` open is a struct's or a class's, whose fields aren't given values here)
    let mut braces: Vec<bool> = Vec::new();
    let mut declares = false;
    let mut i = 0;
    while i < tokens.len() {
        let span = tokens[i].1;
        match &tokens[i].0 {
            Token::Identifier(w) if matches!(w.as_str(), "struct" | "class" | "union") => declares = true,
            Token::LBrace => braces.push(std::mem::take(&mut declares)),
            Token::RBrace => {
                braces.pop();
            }
            Token::SemiColon => declares = false,
            _ => {}
        }
        if let Some(skip) = head(tokens, i)
            && let Some(close) = close_of(tokens, i + skip)
        {
            let mut ty = vec![word("Map", span)];
            ty.extend(tokens[i + skip..=close].iter().cloned());
            out.extend(ty.iter().cloned());
            i = close + 1;
            // `std::map<K, V> m;`, `= {{k, v}, ...}`, `{{k, v}, ...}`: made C++'s way
            let in_struct = braces.last().copied().unwrap_or(false);
            if !in_struct && matches!(tokens.get(i), Some((Token::Identifier(_), _))) {
                let made = |out: &mut Vec<Tok>, how: &str| {
                    out.extend(ty.iter().cloned());
                    out.extend([(Token::ColonColon, span), word(how, span), (Token::LParen, span)]);
                };
                match tokens.get(i + 1).map(|(t, _)| t) {
                    Some(Token::SemiColon) => {
                        out.extend([tokens[i].clone(), (Token::Assign, span)]);
                        made(&mut out, "cpp_new");
                        out.push((Token::RParen, span));
                        i += 1;
                    }
                    Some(Token::Assign | Token::LBrace) => {
                        let open = if is(tokens, i + 1, Token::Assign) { i + 2 } else { i + 1 };
                        if is(tokens, open, Token::LBrace) {
                            let end = closing(tokens, open);
                            if let Some(pairs) = cpp_pairs(tokens, open, end) {
                                out.extend([tokens[i].clone(), (Token::Assign, span)]);
                                made(&mut out, "cpp_from");
                                out.extend(pairs);
                                out.push((Token::RParen, span));
                                i = end + 1;
                            }
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }
        // `m.insert({k, v})`, `m.insert(std::make_pair(k, v))`, `m.insert(std::pair<K, V>(k, v))`
        if matches!(out.last(), Some((Token::Dot | Token::Arrow, _))) && is_word(&tokens[i].0, "insert") && is(tokens, i + 1, Token::LParen) {
            let call_end = closing(tokens, i + 1);
            let mut k = i + 2;
            if is_word(&tokens.get(k).map_or(Token::EOF, |t| t.0.clone()), "std") && is(tokens, k + 1, Token::ColonColon) {
                k += 2;
            }
            // (a pair written `std::make_pair(k, v)` is the tuple `(k, v)` by now: see `algorithms::std_written`)
            let inner = if is(tokens, k, Token::LBrace) || is(tokens, k, Token::LParen) && closing(tokens, k) + 1 == call_end && two_values(tokens, k) {
                Some((k, closing(tokens, k)))
            } else if tokens.get(k).is_some_and(|(t, _)| is_word(t, "make_pair") || is_word(t, "pair")) {
                let mut open = k + 1;
                if is(tokens, open, Token::Less) {
                    open = close_of(tokens, open).map_or(tokens.len(), |c| c + 1);
                }
                is(tokens, open, Token::LParen).then(|| (open, closing(tokens, open)))
            } else {
                None
            };
            if let Some((open, end)) = inner
                && end + 1 == call_end
                && call_end < tokens.len()
            {
                out.extend([word("cpp_insert", span), (Token::LParen, span)]);
                out.extend(tokens[open + 1..end].iter().cloned());
                out.push((Token::RParen, tokens[call_end].1));
                i = call_end + 1;
                continue;
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    *tokens = out;
    true
}

/// Whether the bracket at `tokens[open]` holds more than one value: a comma outside any other bracket.
fn two_values(tokens: &[Tok], open: usize) -> bool {
    let mut depth = 0i32;
    tokens[open + 1..closing(tokens, open).min(tokens.len())].iter().any(|(t, _)| {
        match t {
            Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
            Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
            _ => {}
        }
        depth == 0 && *t == Token::Comma
    })
}

/// `{{k1, v1}, {k2, v2}}` (from `tokens[open]` to its `}` at `close`) written as a map is,
/// `{k1: v1, k2: v2}`; None if it isn't pairs.
fn cpp_pairs(tokens: &[Tok], open: usize, close: usize) -> Option<Vec<Tok>> {
    if close >= tokens.len() {
        return None;
    }
    let mut out = vec![tokens[open].clone()];
    let mut k = open + 1;
    while k < close {
        if tokens[k].0 != Token::LBrace {
            return None;
        }
        let end = closing(tokens, k);
        let mut depth = 0i32;
        let comma = (k + 1..end).find(|&m| {
            match tokens[m].0 {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                Token::Comma if depth == 0 => return true,
                _ => {}
            }
            false
        })?;
        out.extend(tokens[k + 1..comma].iter().cloned());
        out.push((Token::Colon, tokens[comma].1));
        out.extend(tokens[comma + 1..end].iter().cloned());
        k = end + 1;
        if k < close {
            if tokens[k].0 != Token::Comma {
                return None;
            }
            out.push(tokens[k].clone());
            k += 1;
        }
    }
    out.push(tokens[close].clone());
    Some(out)
}

/// (see `libraries`)
pub use super::libraries::{function as library_function, strukt as library_struct};

/// `tokens` with each language's way of writing decimals made Surf's (see `decimal.sf`): C#'s
/// `decimal` and Python's `decimal.Decimal` made `Decimal`; `Decimal(x)` made `(x as Decimal)`,
/// which picks its way by what `x` is (a string's digits, a float's, a whole number, a big
/// integer), and `Decimal("1.5")` the decimal `1.5m` as it's compiled; Python's `ROUND_HALF_UP`
/// (...) and C#'s `MidpointRounding.AwayFromZero` (...) the number of their way of rounding;
/// `d.quantize(e, rounding=...)` `d.quantize_rounding(e, ...)`; C#'s `decimal.Parse(s)`,
/// `decimal.Round` and `Math.Round(d, places, mode)` (C#'s rounding: no 0s added),
/// `Math.Floor`, `decimal.Zero`, ... Whether the program uses decimals.
fn decimal_spellings(tokens: &mut Vec<Tok>) -> bool {
    let declares = |k: &Token| matches!(k, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union"));
    if tokens.windows(2).any(|w| declares(&w[0].0) && (is_word(&w[1].0, "Decimal") || is_word(&w[1].0, "decimal"))) {
        return false;
    }
    let literal = |t: &Token| matches!(t, Token::NumberLiteral(text) if super::lexer::decimal_digits(text).is_some());
    // (`decimal` as a variable's name, `decimal = 2`, `let decimal`, `int decimal`: left alone)
    let variable = tokens.windows(3).any(|w| (is_word(&w[1].0, "decimal") && w[2].0 == Token::Assign && !matches!(w[0].0, Token::Colon | Token::Arrow)) || (matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "let" | "var" | "int" | "const" | "auto" | "mut")) && is_word(&w[1].0, "decimal")));
    let used = tokens.iter().any(|(t, _)| literal(t) || is_word(t, "Decimal") || is_word(t, "MidpointRounding"))
        || (!variable && tokens.iter().any(|(t, _)| is_word(t, "decimal")));
    if used {
        *tokens = spell_decimals(tokens, variable);
    }
    used
}

/// `tokens` with decimals spelled Surf's way (see `decimal_spellings`); `variable` if `decimal`
/// is a variable's name.
fn spell_decimals(tokens: &[Tok], variable: bool) -> Vec<Tok> {
    let word = |w: &str, span: Span| (Token::Identifier(w.into()), span);
    let number = |text: String, span: Span| (Token::NumberLiteral(text.into()), span);
    // (where the group opened at `tokens[k]` closes, and the commas at its top level)
    let close = |k: usize| -> (usize, Vec<usize>) {
        let mut depth = 0;
        let mut commas = Vec::new();
        let mut j = k;
        while j < tokens.len() {
            if opens(&tokens[j].0) {
                depth += 1;
            } else if closes(&tokens[j].0) {
                depth -= 1;
                if depth == 0 {
                    return (j, commas);
                }
            } else if depth == 1 && tokens[j].0 == Token::Comma {
                commas.push(j);
            }
            j += 1;
        }
        (tokens.len() - 1, commas)
    };
    // the number of each way of rounding (see `decimal_round_up`)
    let mode = |name: &str| -> Option<i64> {
        Some(match name {
            "ROUND_HALF_EVEN" | "ToEven" => 0,
            "ROUND_HALF_UP" | "AwayFromZero" => 1,
            "ROUND_HALF_DOWN" => 2,
            "ROUND_DOWN" | "ToZero" => 3,
            "ROUND_UP" => 4,
            "ROUND_CEILING" | "ToPositiveInfinity" => 5,
            "ROUND_FLOOR" | "ToNegativeInfinity" => 6,
            "ROUND_05UP" => 7,
            _ => return None,
        })
    };
    let module = |w: &Token| is_word(w, "decimal") || is_word(w, "Decimal");
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let at = |k: usize, w: &str| tokens.get(i + k).is_some_and(|(t, _)| is_word(t, w));
        let is = |k: usize, t: Token| tokens.get(i + k).is_some_and(|(x, _)| *x == t);
        let span = tokens[i].1;
        // Python's `decimal.Decimal`, `decimal.ROUND_UP`: as if imported
        if at(0, "decimal") && is(1, Token::Dot) && tokens.get(i + 2).is_some_and(|(t, _)| is_word(t, "Decimal") || matches!(t, Token::Identifier(n) if n.starts_with("ROUND_"))) {
            i += 2;
            continue;
        }
        // the ways of rounding: Python's `ROUND_HALF_UP`, C#'s `MidpointRounding.AwayFromZero`
        if let Some((Token::Identifier(name), _)) = tokens.get(i)
            && let Some(m) = mode(name).filter(|_| name.starts_with("ROUND_"))
        {
            out.push(number(m.to_string(), span));
            i += 1;
            continue;
        }
        if at(0, "MidpointRounding") && is(1, Token::Dot)
            && let Some((Token::Identifier(name), _)) = tokens.get(i + 2)
            && let Some(m) = mode(name)
        {
            out.push(number(m.to_string(), span));
            i += 3;
            continue;
        }
        // `d.quantize(e, rounding=ROUND_HALF_UP)`: `d.quantize_rounding(e, 1)`
        if is(0, Token::Dot) && at(1, "quantize") && is(2, Token::LParen) {
            let (end, commas) = close(i + 2);
            if let Some(&comma) = commas.first() {
                out.push(tokens[i].clone());
                out.push(word("quantize_rounding", tokens[i + 1].1));
                // (the way: what's after `rounding=`, if it's named)
                let mut way = comma + 1;
                if tokens.get(way).is_some_and(|(t, _)| is_word(t, "rounding")) && tokens.get(way + 1).is_some_and(|(t, _)| *t == Token::Assign) {
                    way += 2;
                }
                let way_end = commas.get(1).copied().unwrap_or(end);
                out.push(tokens[i + 2].clone());
                out.extend(spell_decimals(&tokens[i + 3..comma], variable));
                out.push(tokens[comma].clone());
                out.extend(spell_decimals(&tokens[way..way_end], variable));
                out.push(tokens[end].clone());
                i = end + 1;
                continue;
            }
        }
        // C#'s `decimal.Zero`, `decimal.One`, `decimal.MinusOne`
        if module(&tokens[i].0) && is(1, Token::Dot)
            && let Some((Token::Identifier(name), _)) = tokens.get(i + 2)
        {
            let constant = match name.as_str() {
                "Zero" => Some("0m"),
                "One" => Some("1m"),
                "MinusOne" => Some("-1m"),
                _ => None,
            };
            if let Some(c) = constant {
                out.push(number(c.to_string(), span));
                i += 3;
                continue;
            }
            // `decimal.Parse(s)`, `decimal.Truncate(d)`, `decimal.Add(a, b)`, ...
            let function = match name.as_str() {
                "Parse" => Some("decimal_parse"),
                "Truncate" => Some("trunc"),
                "Floor" => Some("floor"),
                "Ceiling" => Some("ceil"),
                _ => None,
            };
            if let Some(f) = function
                && is(3, Token::LParen)
            {
                out.push(word(f, span));
                i += 3;
                continue;
            }
            if matches!(name.as_str(), "Add" | "Subtract" | "Multiply" | "Divide" | "Remainder" | "Negate" | "Compare" | "Max" | "Min") && is(3, Token::LParen) {
                out.push(word(&format!("decimal_{name}"), span));
                i += 3;
                continue;
            }
        }
        // C#'s `Math.Round(d, places, mode)`, `decimal.Round(...)`: `decimal_round_cs(d, places, mode)`
        let rounds = (at(0, "Math") || module(&tokens[i].0)) && is(1, Token::Dot) && at(2, "Round") && is(3, Token::LParen);
        if rounds {
            let (end, commas) = close(i + 3);
            // (the arguments, spelled, and what's missing: 0 places, rounding half to even)
            let mut args: Vec<Vec<Tok>> = Vec::new();
            let mut start = i + 4;
            for &c in commas.iter().chain(std::iter::once(&end)) {
                args.push(spell_decimals(&tokens[start..c], variable));
                start = c + 1;
            }
            let mode_given = args.len() == 2 && at_mode(&tokens[commas[0] + 1..end]);
            let (places, way) = match args.len() {
                1 => (vec![number("0".to_string(), span)], vec![number("0".to_string(), span)]),
                2 if mode_given => (vec![number("0".to_string(), span)], args[1].clone()),
                2 => (args[1].clone(), vec![number("0".to_string(), span)]),
                _ => (args[1].clone(), args[2].clone()),
            };
            out.push(word("decimal_round_cs", span));
            out.push(tokens[i + 3].clone());
            out.extend(args[0].iter().cloned());
            out.push((Token::Comma, span));
            out.extend(places);
            out.push((Token::Comma, span));
            out.extend(way);
            out.push(tokens[end].clone());
            i = end + 1;
            continue;
        }
        // C#'s `Math.Floor(d)`, `Math.Ceiling`, `Math.Truncate`, `Math.Abs`: Surf's own
        if at(0, "Math") && is(1, Token::Dot) && is(3, Token::LParen)
            && let Some((Token::Identifier(name), _)) = tokens.get(i + 2)
        {
            let function = match name.as_str() {
                "Floor" => Some("floor"),
                "Ceiling" => Some("ceil"),
                "Truncate" => Some("trunc"),
                "Abs" => Some("abs"),
                _ => None,
            };
            if let Some(f) = function {
                out.push(word(f, span));
                i += 3;
                continue;
            }
        }
        // C#'s cast `(decimal)x`: `(x as Decimal)`, `x` a name or literal with what follows it
        // (`.f`, `(...)`, `[...]`), a group, or either after `-`
        if is(0, Token::LParen) && tokens.get(i + 1).is_some_and(|(t, _)| module(t)) && is(2, Token::RParen) && !(at(1, "decimal") && variable) {
            let mut k = i + 3;
            while tokens.get(k).is_some_and(|(t, _)| *t == Token::Minus) {
                k += 1;
            }
            let end = match tokens.get(k).map(|t| &t.0) {
                Some(t) if opens(t) => Some(close(k).0 + 1),
                Some(Token::Identifier(_) | Token::NumberLiteral(_) | Token::StringLiteral(_)) => {
                    let mut e = k + 1;
                    loop {
                        match tokens.get(e).map(|t| &t.0) {
                            Some(Token::Dot) if matches!(tokens.get(e + 1).map(|t| &t.0), Some(Token::Identifier(_))) => e += 2,
                            Some(t) if opens(t) && *t != Token::LBrace => e = close(e).0 + 1,
                            _ => break,
                        }
                    }
                    Some(e)
                }
                _ => None,
            };
            if let Some(end) = end {
                out.push((Token::LParen, span));
                out.extend(spell_decimals(&tokens[i + 3..end], variable));
                out.push(word("as", tokens[i + 1].1));
                out.push(word("Decimal", tokens[i + 1].1));
                out.push((Token::RParen, tokens[end - 1].1));
                i = end;
                continue;
            }
        }
        // C#'s `Convert.ToDecimal(x)` and `new decimal(x)`: `Decimal(x)`
        if at(0, "Convert") && is(1, Token::Dot) && at(2, "ToDecimal") && is(3, Token::LParen) {
            i += 2;
            out.push(word("Decimal", span));
            i += 1;
            continue;
        }
        if at(0, "new") && tokens.get(i + 1).is_some_and(|(t, _)| module(t)) && is(2, Token::LParen) {
            i += 1;
            continue;
        }
        // `Decimal(x)`: `(x as Decimal)`; `Decimal("1.5")`: the decimal `1.5m`
        let after_dot = matches!(out.last().map(|t| &t.0), Some(Token::Dot | Token::ColonColon));
        if module(&tokens[i].0) && is(1, Token::LParen) && !after_dot && !(at(0, "decimal") && variable) {
            let (end, _) = close(i + 1);
            if end == i + 3
                && let Token::StringLiteral(text) = &tokens[i + 2].0
            {
                let digits = text.trim().replace('_', "");
                let (sign, body) = match digits.strip_prefix('-') {
                    Some(rest) => ("-", rest.to_string()),
                    None => ("", digits.strip_prefix('+').unwrap_or(&digits).to_string()),
                };
                if super::operators::decimal_parts(&body).is_some() {
                    out.push(number(format!("{sign}{body}m"), span));
                    i = end + 1;
                    continue;
                }
            }
            let inner = spell_decimals(&tokens[i + 2..end], variable);
            out.push((Token::LParen, span));
            out.push((Token::LParen, span));
            out.extend(inner);
            out.push((Token::RParen, tokens[end].1));
            out.push(word("as", tokens[end].1));
            out.push(word("Decimal", tokens[end].1));
            out.push((Token::RParen, tokens[end].1));
            i = end + 1;
            continue;
        }
        // C#'s and Surf's `decimal`, the type
        if at(0, "decimal") && !variable && !after_dot {
            out.push(word("Decimal", span));
            i += 1;
            continue;
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    out
}

/// Whether `tokens` (an argument) is C#'s `MidpointRounding.X` (or the number made of it).
fn at_mode(tokens: &[Tok]) -> bool {
    tokens.first().is_some_and(|(t, _)| is_word(t, "MidpointRounding"))
}

/// Whether function `name` (an IR name) is Surf's libraries' own code: one of their functions, or
/// a method of one of their structs (`__sf_m6BigInt___add__`, a `List<int>`'s copy's).
pub fn library_code(name: &str) -> bool {
    library_function(name) || super::structs::method_parts(name).is_some_and(|(owner, _)| library_struct(owner.split("_of_").next().unwrap_or(owner)))
}

/// `tokens` with each language's way of starting a thread made `thread_spawn(f)` (see
/// `threads.sf`): Rust's `thread::spawn(f)` and `std::thread::spawn(f)`; and Go's
/// `sync.WaitGroup` made `WaitGroup`. Whether the program uses threads (those, Go's `go f(x)`,
/// a `WaitGroup`).
fn thread_spellings(tokens: &mut Vec<Tok>) -> bool {
    // (Go's `go f(x)`: a `go` followed by a name, which no variable called `go` can be)
    let mut used = tokens.windows(2).any(|w| is_word(&w[0].0, "go") && matches!(w[1].0, Token::Identifier(_)))
        || tokens.windows(3).any(|w| (is_word(&w[0].0, "threading") && w[1].0 == Token::Dot && is_word(&w[2].0, "Thread")) || (is_word(&w[0].0, "std") && w[1].0 == Token::ColonColon && is_word(&w[2].0, "thread")))
        || tokens.iter().any(|(t, _)| is_word(t, "WaitGroup") || is_word(t, "PTHREAD_MUTEX_INITIALIZER"));
    // (a `Lock` of the program's own: no lock is any language's `Lock` then)
    let own_lock = tokens.windows(2).any(|w| matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union")) && is_word(&w[1].0, "Lock"));
    used |= !own_lock && tokens.iter().any(|(t, _)| is_word(t, "Lock") || is_word(t, "LockGuard"));
    // (Rust's `Mutex<T>`, unless the program has a `Mutex` of its own)
    let own_mutex = tokens.windows(2).any(|w| matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union")) && is_word(&w[1].0, "Mutex"));
    used |= !own_mutex && tokens.windows(3).any(|w| is_word(&w[0].0, "Mutex") && w[1].0 == Token::ColonColon && is_word(&w[2].0, "new"));
    // (atomics: Rust's `AtomicI32`, ..., Go's `atomic.Int64`, ..., C11's `atomic_fetch_add`, ...)
    let rust_atomic = |w: &str| matches!(w, "AtomicI8" | "AtomicI16" | "AtomicI32" | "AtomicI64" | "AtomicU8" | "AtomicU16" | "AtomicU32" | "AtomicU64" | "AtomicUsize" | "AtomicIsize" | "AtomicBool");
    let go_atomic_type = |w: &str| matches!(w, "Int32" | "Int64" | "Uint32" | "Uint64" | "Uintptr" | "Bool");
    let go_atomic_function = |w: &str| ["Add", "Load", "Store", "Swap", "CompareAndSwap"].iter().any(|p| w.strip_prefix(p).is_some_and(|rest| matches!(rest, "Int32" | "Int64" | "Uint32" | "Uint64")));
    let own_atomic = tokens.windows(2).any(|w| matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union")) && is_word(&w[1].0, "Atomic"));
    used |= tokens.iter().any(|(t, _)| matches!(t, Token::Identifier(w) if rust_atomic(w) || w.starts_with("atomic_") || w == "_Atomic"))
        || tokens.windows(3).any(|w| is_word(&w[0].0, "atomic") && w[1].0 == Token::Dot && matches!(&w[2].0, Token::Identifier(n) if go_atomic_type(n) || go_atomic_function(n)));
    // (Rust's `m.lock().unwrap()` and `tx.send(v).unwrap()`: in a program with Rust's `Mutex` and
    // `mpsc` channels)
    let rust_mutex = !own_mutex && tokens.iter().any(|(t, _)| is_word(t, "Mutex"));
    let rust_channels = tokens.iter().any(|(t, _)| is_word(t, "mpsc") || is_word(t, "channel_sender"));
    // the `>` (or half a `>>`) that closes each Rust `Arc<` and `Rc<` left out: `Arc<T>` is `T`
    let mut closes: Vec<i32> = Vec::new();
    let lock = |span: Span| (Token::Identifier(("Lock").into()), span);
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let at = |k: usize, w: &str| tokens.get(i + k).is_some_and(|(t, _)| is_word(t, w));
        let path = |k: usize| tokens.get(i + k).is_some_and(|(t, _)| *t == Token::ColonColon);
        // (`std::thread::spawn`, `thread::spawn`)
        let dot = |k: usize| tokens.get(i + k).is_some_and(|(t, _)| *t == Token::Dot);
        // C's `pthread_create(...)`, `thrd_join(...)`, `pthread_mutex_lock(...)`: Surf's own, the
        // same on every system
        if let Some((Token::Identifier(w), span)) = tokens.get(i)
            && matches!(
                w.as_str(),
                "pthread_create" | "pthread_join" | "pthread_detach" | "thrd_create" | "thrd_join" | "thrd_detach" | "pthread_mutex_init" | "pthread_mutex_lock" | "pthread_mutex_unlock"
                    | "pthread_mutex_trylock" | "pthread_mutex_destroy" | "mtx_init" | "mtx_lock" | "mtx_unlock" | "mtx_trylock" | "mtx_destroy"
            )
        {
            used = true;
            out.push((Token::Identifier(format!("__sf_{w}").into()), *span));
            i += 1;
            continue;
        }
        // C++'s `std::thread` as a type (`std::vector<std::thread>`): a thread that gives nothing
        if at(0, "std") && path(1) && at(2, "thread") && tokens.get(i + 3).is_some_and(|(t, _)| matches!(t, Token::Greater | Token::Comma | Token::Ampersand | Token::Star | Token::RParen)) {
            used = true;
            let span = tokens[i].1;
            out.extend([(Token::Identifier(("Thread").into()), span), (Token::Less, span), (Token::Identifier(("int").into()), span), (Token::Greater, span)]);
            i += 3;
            continue;
        }
        // Rust's `std::sync::`: the names after it are Surf's (`Mutex`, `Arc`)
        if at(0, "std") && path(1) && at(2, "sync") && path(3) {
            i += 4;
            continue;
        }
        // Rust's `Arc::new(x)`, `Arc::clone(&x)`, `Rc::...`: `x`, shared and counted already
        if (at(0, "Arc") || at(0, "Rc")) && path(1) && (at(2, "new") || at(2, "clone")) && tokens.get(i + 3).is_some_and(|(t, _)| *t == Token::LParen) {
            out.push((Token::Identifier(("arc_new").into()), tokens[i].1));
            out.push(tokens[i + 3].clone());
            let amp = tokens.get(i + 4).is_some_and(|(t, _)| *t == Token::Ampersand);
            i += if amp { 5 } else { 4 };
            continue;
        }
        // Rust's `t.join().unwrap()` (or `.expect(...)`): `t.join()`, which gives what the thread
        // gave; and so `m.lock().unwrap()` (the guard) and `tx.send(v).unwrap()`
        let joined = matches!(out.last(), Some((Token::RParen, _))) && {
            let mut depth = 0;
            let open = (0..out.len()).rev().find(|&k| {
                match out[k].0 {
                    Token::RParen => depth += 1,
                    Token::LParen => depth -= 1,
                    _ => {}
                }
                depth == 0
            });
            open.is_some_and(|k| {
                k >= 2
                    && out[k - 2].0 == Token::Dot
                    && matches!(&out[k - 1].0, Token::Identifier(m) if (m == "join" && k + 1 == out.len() - 1) || (m == "lock" && rust_mutex) || (m == "send" && rust_channels))
            })
        };
        if joined && matches!(tokens[i].0, Token::Dot) && (at(1, "unwrap") || at(1, "expect")) && tokens.get(i + 2).is_some_and(|(t, _)| *t == Token::LParen) {
            let mut depth = 0;
            let mut k = i + 2;
            while k < tokens.len() {
                match tokens[k].0 {
                    Token::LParen => depth += 1,
                    Token::RParen => depth -= 1,
                    _ => {}
                }
                k += 1;
                if depth == 0 {
                    break;
                }
            }
            i = k;
            continue;
        }
        // C++'s `std::atomic<int>`, `std::atomic_int`, C11's `atomic_int`, `_Atomic(int)`: `_Atomic int`
        // (a bool's is an int, as an atomic is changed 4 bytes at a time: see `Parser::mark_atomic`)
        {
            let span = tokens[i].1;
            let atomic = || (Token::Identifier(("_Atomic").into()), span);
            let int = || (Token::Identifier(("int").into()), span);
            let named = |w: &str| matches!(w, "atomic_int" | "atomic_uint" | "atomic_bool");
            if at(0, "std") && path(1) && tokens.get(i + 2).is_some_and(|(t, _)| matches!(t, Token::Identifier(w) if named(w))) {
                used = true;
                out.extend([atomic(), int()]);
                i += 3;
                continue;
            }
            if tokens.get(i).is_some_and(|(t, _)| matches!(t, Token::Identifier(w) if named(w))) && !matches!(out.last(), Some((Token::Dot | Token::ColonColon, _))) {
                used = true;
                out.extend([atomic(), int()]);
                i += 1;
                continue;
            }
            // `std::atomic<T>`, `_Atomic(T)`: `_Atomic T`
            let angle = at(0, "std") && path(1) && at(2, "atomic") && tokens.get(i + 3).is_some_and(|(t, _)| *t == Token::Less);
            let paren = at(0, "_Atomic") && tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::LParen);
            if angle || paren {
                let (mut k, close) = if angle { (i + 4, Token::Greater) } else { (i + 2, Token::RParen) };
                let mut inner = Vec::new();
                while k < tokens.len() && tokens[k].0 != close {
                    inner.push(tokens[k].clone());
                    k += 1;
                }
                if k < tokens.len() {
                    used = true;
                    out.push(atomic());
                    if matches!(&inner[..], [(Token::Identifier(w), _)] if w == "bool") {
                        out.push(int());
                    } else {
                        out.extend(inner);
                    }
                    i = k + 1;
                    // C++'s `std::atomic<int> n{0};` and `n(0);`: `n = 0;`
                    if matches!(tokens.get(i), Some((Token::Identifier(_), _))) && tokens.get(i + 1).is_some_and(|(t, _)| matches!(t, Token::LBrace | Token::LParen)) {
                        let closer = if tokens[i + 1].0 == Token::LBrace { Token::RBrace } else { Token::RParen };
                        let end = (i + 2..tokens.len()).find(|&m| tokens[m].0 == closer);
                        if let Some(end) = end {
                            out.push(tokens[i].clone());
                            out.push((Token::Assign, tokens[i + 1].1));
                            if end == i + 2 {
                                out.push((Token::NumberLiteral(("0").into()), tokens[i + 1].1));
                            } else {
                                out.extend(tokens[i + 2..end].iter().map(|(t, s)| (if is_word(t, "false") { Token::NumberLiteral(("0").into()) } else if is_word(t, "true") { Token::NumberLiteral(("1").into()) } else { t.clone() }, *s)));
                            }
                            i = end + 1;
                        }
                    }
                    continue;
                }
            }
        }
        // Rust's `AtomicI32::new(5)`: `Atomic::of(5)`; `AtomicI32` as a type: `Atomic`; `Ordering::SeqCst`
        // (and the others): 0, as every step is the strongest (see `threads.sf`)
        if !own_atomic && let Some((Token::Identifier(w), span)) = tokens.get(i) && rust_atomic(w) {
            let span = *span;
            out.push((Token::Identifier(("Atomic").into()), span));
            if path(1) && at(2, "new") {
                out.extend([(Token::ColonColon, span), (Token::Identifier(("of").into()), span)]);
                i += 3;
            } else {
                i += 1;
            }
            continue;
        }
        if at(0, "atomic") && path(1) && (at(2, "Ordering") || tokens.get(i + 2).is_some_and(|(t, _)| matches!(t, Token::Identifier(w) if rust_atomic(w)))) {
            i += 2;
            continue;
        }
        if at(0, "Ordering") && path(1) && (at(2, "SeqCst") || at(2, "Relaxed") || at(2, "Acquire") || at(2, "Release") || at(2, "AcqRel")) {
            out.push((Token::NumberLiteral(("0").into()), tokens[i].1));
            i += 3;
            continue;
        }
        // Go's `atomic.Int64` (a type): `Atomic`; `atomic.AddInt64(&n, 1)`: `atomic_AddInt64(&n, 1)`
        if at(0, "atomic") && dot(1) && let Some((Token::Identifier(w), _)) = tokens.get(i + 2) {
            let span = tokens[i].1;
            if go_atomic_type(w) && !own_atomic {
                out.push((Token::Identifier(("Atomic").into()), span));
                i += 3;
                continue;
            }
            if go_atomic_function(w) {
                out.push((Token::Identifier(format!("atomic_{w}").into()), span));
                i += 3;
                continue;
            }
        }
        // Rust's `Mutex::new(x)`: `mutex_new(x)`, whose type comes from `x` (see `threads.sf`)
        if !own_mutex && at(0, "Mutex") && path(1) && at(2, "new") && tokens.get(i + 3).is_some_and(|(t, _)| *t == Token::LParen) {
            out.push((Token::Identifier(("mutex_new").into()), tokens[i].1));
            i += 3;
            continue;
        }
        // `Arc<T>` in a type: `T`
        if (at(0, "Arc") || at(0, "Rc")) && tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::Less) {
            closes.push(0);
            i += 2;
            continue;
        }
        if !closes.is_empty() {
            match tokens[i].0 {
                Token::Less => {
                    for c in closes.iter_mut() {
                        *c += 1;
                    }
                }
                Token::Greater | Token::Shr => {
                    let n = if tokens[i].0 == Token::Shr { 2 } else { 1 };
                    let mut dropped = 0;
                    for _ in 0..n {
                        for c in closes.iter_mut() {
                            *c -= 1;
                        }
                        if closes.last() == Some(&-1) {
                            closes.pop();
                            dropped += 1;
                        }
                    }
                    let span = tokens[i].1;
                    for _ in dropped..n {
                        out.push((Token::Greater, span));
                    }
                    i += 1;
                    continue;
                }
                _ => {}
            }
        }
        // C's `PTHREAD_MUTEX_INITIALIZER`: a lock not yet made (see `threads.sf`)
        if at(0, "PTHREAD_MUTEX_INITIALIZER") {
            out.push((Token::Identifier(("NULL").into()), tokens[i].1));
            i += 1;
            continue;
        }
        if !own_lock {
            let span = tokens[i].1;
            // Go's `mu.Lock()`: `lock` (a `Lock`'s method can't have its name)
            if at(0, "Lock") && matches!(out.last(), Some((Token::Dot, _))) && tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::LParen) {
                out.push((Token::Identifier(("lock").into()), span));
                i += 1;
                continue;
            }
            // C++'s `std::mutex`, `std::recursive_mutex`; Go's `sync.Mutex`, `sync.RWMutex`: a `Lock`
            if at(0, "std") && path(1) && (at(2, "mutex") || at(2, "recursive_mutex") || at(2, "timed_mutex")) {
                used = true;
                out.push(lock(span));
                i += 3;
                continue;
            }
            if at(0, "sync") && dot(1) && (at(2, "Mutex") || at(2, "RWMutex")) {
                used = true;
                out.push(lock(span));
                i += 3;
                continue;
            }
            // Python's `threading.Lock()`, `threading.RLock()`, and `Lock()` after `from
            // threading import Lock`: a new `Lock`
            let paren = |k: usize| tokens.get(i + k).is_some_and(|(t, _)| *t == Token::LParen) && tokens.get(i + k + 1).is_some_and(|(t, _)| *t == Token::RParen);
            let after_dot = matches!(out.last(), Some((Token::Dot | Token::ColonColon, _)));
            let skip = if at(0, "threading") && dot(1) && (at(2, "Lock") || at(2, "RLock")) && paren(3) {
                3
            } else if (at(0, "Lock") || at(0, "RLock")) && paren(1) && !after_dot {
                1
            } else {
                0
            };
            if skip > 0 {
                used = true;
                out.extend([lock(span), (Token::ColonColon, span), (Token::Identifier(("new").into()), span)]);
                i += skip;
                continue;
            }
            // C++'s `std::lock_guard<std::mutex> g(m);` (`unique_lock`, `scoped_lock`, with or without
            // the `<...>`, `(m)` or `{m}`): `let g = LockGuard::new(m);`
            if at(0, "std") && path(1) && (at(2, "lock_guard") || at(2, "unique_lock") || at(2, "scoped_lock")) {
                let mut k = i + 3;
                if tokens.get(k).is_some_and(|(t, _)| *t == Token::Less) {
                    let mut depth = 0;
                    while k < tokens.len() {
                        match tokens[k].0 {
                            Token::Less => depth += 1,
                            Token::Greater => depth -= 1,
                            Token::Shr => depth -= 2,
                            _ => {}
                        }
                        k += 1;
                        if depth <= 0 {
                            break;
                        }
                    }
                }
                let named = matches!(tokens.get(k), Some((Token::Identifier(_), _)));
                let opens = tokens.get(k + 1).is_some_and(|(t, _)| matches!(t, Token::LParen | Token::LBrace));
                if named && opens {
                    used = true;
                    let name = tokens[k].clone();
                    out.extend([(Token::Identifier(("let").into()), span), name, (Token::Assign, span)]);
                    out.extend([(Token::Identifier(("LockGuard").into()), span), (Token::ColonColon, span), (Token::Identifier(("new").into()), span), (Token::LParen, span)]);
                    // (the values, up to the bracket that closes)
                    let mut depth = 0;
                    let mut m = k + 2;
                    while m < tokens.len() {
                        match tokens[m].0 {
                            Token::LParen | Token::LBrace | Token::LBracket => depth += 1,
                            Token::RParen | Token::RBrace | Token::RBracket if depth == 0 => break,
                            Token::RParen | Token::RBrace | Token::RBracket => depth -= 1,
                            _ => {}
                        }
                        out.push(tokens[m].clone());
                        m += 1;
                    }
                    out.push((Token::RParen, tokens.get(m).map_or(span, |(_, s)| *s)));
                    i = m + 1;
                    continue;
                }
            }
        }
        // `sync.WaitGroup`
        if at(0, "sync") && dot(1) && at(2, "WaitGroup") {
            used = true;
            out.push((Token::Identifier(("WaitGroup").into()), tokens[i].1));
            i += 3;
            continue;
        }
        let skip = if at(0, "std") && path(1) && at(2, "thread") && path(3) && at(4, "spawn") {
            5
        } else if at(0, "thread") && path(1) && at(2, "spawn") && !matches!(out.last(), Some((Token::ColonColon | Token::Dot, _))) {
            3
        } else {
            0
        };
        if skip > 0 {
            used = true;
            out.push((Token::Identifier(("thread_spawn").into()), tokens[i].1));
            i += skip;
            continue;
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    *tokens = out;
    used
}

/// Go's type at `tokens[k]` after `chan` (or in `make(chan ...)`), as Surf writes it, and where
/// it ends: `int`, `*Node`, `[]int`, `struct{}` (a `bool`), `chan int` (`Channel<int>`, as are
/// `<-chan int` and `chan<- int`).
fn go_type(tokens: &[Tok], k: usize) -> Option<(Vec<Tok>, usize)> {
    let (token, span) = tokens.get(k)?.clone();
    let word = |k: usize, w: &str| tokens.get(k).is_some_and(|(t, _)| is_word(t, w));
    let arrow = |k: usize| matches!((tokens.get(k), tokens.get(k + 1)), (Some((Token::Less, a)), Some((Token::Minus, b))) if a.end == b.start);
    match token {
        Token::Identifier(w) if w == "struct" && tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::LBrace) && tokens.get(k + 2).is_some_and(|(t, _)| *t == Token::RBrace) => {
            Some((vec![(Token::Identifier(("bool").into()), span)], k + 3))
        }
        Token::Identifier(w) if w == "chan" => {
            let from = if arrow(k + 1) { k + 3 } else { k + 1 };
            let (inner, end) = go_type(tokens, from)?;
            let mut out = vec![(Token::Identifier(("Channel").into()), span), (Token::Less, span)];
            out.extend(inner);
            out.push((Token::Greater, span));
            Some((out, end))
        }
        Token::Less if arrow(k) && word(k + 2, "chan") => go_type(tokens, k + 2),
        // `map[K]V`: `Map<K, V>` (each a type: not C's `map[i]` of an array named `map`)
        Token::Identifier(w) if w == "map" && tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::LBracket) => {
            let typelike = |ty: &[Tok]| match ty.first().map(|(t, _)| t) {
                Some(Token::Identifier(w)) => super::parser::type_named(w).is_some() || w.chars().next().is_some_and(char::is_uppercase),
                Some(Token::Star | Token::LBracket) => true,
                _ => false,
            };
            let (key, after) = go_type(tokens, k + 2)?;
            if !tokens.get(after).is_some_and(|(t, _)| *t == Token::RBracket) || !typelike(&key) {
                return None;
            }
            let (value, end) = go_type(tokens, after + 1)?;
            if !typelike(&value) {
                return None;
            }
            let mut out = vec![(Token::Identifier(("Map").into()), span), (Token::Less, span)];
            out.extend(key);
            out.push((Token::Comma, span));
            out.extend(value);
            out.push((Token::Greater, span));
            Some((out, end))
        }
        Token::Identifier(_) => Some((vec![(token, span)], k + 1)),
        Token::Star => {
            let (inner, end) = go_type(tokens, k + 1)?;
            let mut out = vec![(token, span)];
            out.extend(inner);
            Some((out, end))
        }
        Token::LBracket if tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::RBracket) => {
            let (inner, end) = go_type(tokens, k + 2)?;
            let mut out = vec![(token, span), tokens[k + 1].clone()];
            out.extend(inner);
            Some((out, end))
        }
        // `[N]T`, an array: `[T; N]` (a map's key: `map[[2]int]bool`)
        Token::LBracket if matches!(tokens.get(k + 1), Some((Token::NumberLiteral(_), _))) && tokens.get(k + 2).is_some_and(|(t, _)| *t == Token::RBracket) => {
            let (inner, end) = go_type(tokens, k + 3)?;
            let mut out = vec![(token, span)];
            out.extend(inner);
            out.push((Token::SemiColon, span));
            out.push(tokens[k + 1].clone());
            out.push(tokens[k + 2].clone());
            Some((out, end))
        }
        _ => None,
    }
}

/// Where the bracket opened at `tokens[open]` closes (`tokens.len()` if it doesn't).
fn closing(tokens: &[Tok], open: usize) -> usize {
    let mut depth = 0i32;
    for (k, (t, _)) in tokens.iter().enumerate().skip(open) {
        match t {
            Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
            Token::RParen | Token::RBracket | Token::RBrace => {
                depth -= 1;
                if depth == 0 {
                    return k;
                }
            }
            _ => {}
        }
    }
    tokens.len()
}

/// `tokens` with each language's way of making and using a channel made Surf's (see
/// `threads.sf`):
/// - Go: `make(chan int)` and `make(chan int, 10)` (`channel_new<int>(10)`), `chan int` as a type
///   (`Channel<int>`, as are `<-chan int` and `chan<- int`), `<-` (a token of its own, which the
///   parser reads), `close(ch)` (`ch.close()`), `struct{}{}` (`true`)
/// - Rust: `let (tx, rx) = mpsc::channel();` (`let rx = channel_new(-1); let tx =
///   channel_sender(rx);`, what it carries worked out from what's sent), `mpsc::channel::<T>()`,
///   `mpsc::sync_channel(n)`, `Sender<T>`, `SyncSender<T>`, `Receiver<T>` (`Channel<T>`), and
///   `while let Ok(v) = rx.recv()` (`while let Some(v) = rx.recv().ok()`)
/// - Python: `queue.Queue()`, `queue.Queue(maxsize=10)`, `queue.Queue[int]()`, `Queue()` after
///   `from queue import Queue` (`queue_new(0)`)
///
/// Whether the program uses channels.
fn channel_spellings(tokens: &mut Vec<Tok>) -> bool {
    let declares = |k: &Token| matches!(k, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union"));
    let own = |name: &str| tokens.windows(2).any(|w| declares(&w[0].0) && is_word(&w[1].0, name));
    let adjacent_arrow = |tokens: &[Tok], k: usize| matches!((tokens.get(k), tokens.get(k + 1)), (Some((Token::Less, a)), Some((Token::Minus, b))) if a.end == b.start);
    // Go's: `chan` followed by a type (not a variable named `chan`)
    let go = (0..tokens.len()).any(|k| {
        is_word(&tokens[k].0, "chan")
            && !matches!(k.checked_sub(1).map(|p| &tokens[p].0), Some(Token::Dot | Token::Arrow | Token::ColonColon))
            && (matches!(tokens.get(k + 1), Some((Token::Identifier(_) | Token::Star | Token::LBracket, _))) || adjacent_arrow(tokens, k + 1))
    });
    let rust = tokens.iter().any(|(t, _)| is_word(t, "mpsc"));
    let from_queue = tokens.windows(3).any(|w| is_word(&w[0].0, "from") && is_word(&w[1].0, "queue") && is_word(&w[2].0, "import"));
    let python = !own("Queue") && (from_queue || tokens.windows(3).any(|w| is_word(&w[0].0, "queue") && w[1].0 == Token::Dot && is_word(&w[2].0, "Queue")));
    if !go && !rust && !python {
        return false;
    }
    let word = |t: &str, span: Span| (Token::Identifier(t.into()), span);
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let at = |k: usize, w: &str| tokens.get(i + k).is_some_and(|(t, _)| is_word(t, w));
        let is = |k: usize, t: Token| tokens.get(i + k).is_some_and(|(found, _)| *found == t);
        let span = tokens[i].1;
        let after_dot = matches!(out.last(), Some((Token::Dot | Token::Arrow | Token::ColonColon, _)));
        if go {
            // `make(chan T)`, `make(chan T, n)`: `channel_new<T>(0)`, `channel_new<T>(n)`
            // (`go_type` gives `Channel<T>`: `T` is what's inside)
            if at(0, "make") && is(1, Token::LParen) && at(2, "chan")
                && let Some((channel, end)) = go_type(tokens, i + 2)
                && channel.len() > 3
            {
                let ty = channel[2..channel.len() - 1].to_vec();
                let close = closing(tokens, i + 1);
                out.extend([word("channel_new", span), (Token::Less, span)]);
                out.extend(ty);
                out.extend([(Token::Greater, span), (Token::LParen, span)]);
                if tokens.get(end).is_some_and(|(t, _)| *t == Token::Comma) {
                    out.extend(tokens[end + 1..close.min(tokens.len())].iter().cloned());
                } else {
                    out.push((Token::NumberLiteral(("0").into()), span));
                }
                out.push((Token::RParen, tokens.get(close).map_or(span, |(_, s)| *s)));
                i = close + 1;
                continue;
            }
            // `chan T`, `<-chan T`, `chan<- T` as a type: `Channel<T>`
            let typed = (at(0, "chan") && !after_dot) || (adjacent_arrow(tokens, i) && at(2, "chan"));
            if typed && let Some((ty, end)) = go_type(tokens, i)
            {
                out.extend(ty);
                i = end;
                continue;
            }
            // `struct{}{}`: a value that says nothing, `true`
            if at(0, "struct") && is(1, Token::LBrace) && is(2, Token::RBrace) && is(3, Token::LBrace) && is(4, Token::RBrace) {
                out.push(word("true", span));
                i += 5;
                continue;
            }
            // `close(ch)`: `(ch).close()`
            if at(0, "close") && is(1, Token::LParen) && !after_dot && !matches!(out.last(), Some((Token::Identifier(k), _)) if matches!(k.as_str(), "fn" | "def" | "func")) {
                let close = closing(tokens, i + 1);
                if close < tokens.len() {
                    out.extend(tokens[i + 1..=close].iter().cloned());
                    out.extend([(Token::Dot, span), word("close", span), (Token::LParen, span), (Token::RParen, span)]);
                    i = close + 1;
                    continue;
                }
            }
            if adjacent_arrow(tokens, i) {
                out.push((Token::ChanArrow, Span::new(span.start, tokens[i + 1].1.end)));
                i += 2;
                continue;
            }
        }
        if rust {
            // `std::sync::mpsc::` and `mpsc::` before a channel's names
            let names = |k: usize| at(k, "channel") || at(k, "sync_channel") || at(k, "Sender") || at(k, "SyncSender") || at(k, "Receiver");
            if at(0, "std") && is(1, Token::ColonColon) && at(2, "sync") && is(3, Token::ColonColon) && at(4, "mpsc") && is(5, Token::ColonColon) && names(6) {
                i += 6;
                continue;
            }
            if at(0, "mpsc") && is(1, Token::ColonColon) && names(2) {
                i += 2;
                continue;
            }
            // `let (tx, rx) = channel();` (after `mpsc::` went), with `mut`s and a type maybe
            if at(0, "let") && is(1, Token::LParen) {
                let mut k = i + 2;
                let mut names = Vec::new();
                while names.len() < 2 {
                    if tokens.get(k).is_some_and(|(t, _)| is_word(t, "mut")) {
                        k += 1;
                    }
                    let Some((Token::Identifier(name), name_span)) = tokens.get(k) else { break };
                    names.push((name.clone(), *name_span));
                    k += 1;
                    if names.len() == 1 && tokens.get(k).is_some_and(|(t, _)| *t == Token::Comma) {
                        k += 1;
                    }
                }
                let closed = names.len() == 2 && tokens.get(k).is_some_and(|(t, _)| *t == Token::RParen);
                // `: (Sender<T>, Receiver<T>)`: `T`
                let mut ty: Option<Vec<Tok>> = None;
                k += 1;
                if closed && tokens.get(k).is_some_and(|(t, _)| *t == Token::Colon) {
                    let end = closing(tokens, k + 1);
                    let less = (k + 1..end).find(|&m| tokens[m].0 == Token::Less);
                    if let Some(less) = less {
                        let mut depth = 0;
                        let mut inner = Vec::new();
                        for (t, s) in &tokens[less + 1..end] {
                            match t {
                                Token::Less => depth += 1,
                                Token::Greater if depth == 0 => break,
                                Token::Greater => depth -= 1,
                                _ => {}
                            }
                            inner.push((t.clone(), *s));
                        }
                        ty = Some(inner);
                    }
                    k = end + 1;
                }
                let skip_path = |mut k: usize| {
                    for path in [["std", "sync"].as_slice(), ["mpsc"].as_slice()] {
                        if path.iter().enumerate().all(|(n, w)| tokens.get(k + 2 * n).is_some_and(|(t, _)| is_word(t, w)) && tokens.get(k + 2 * n + 1).is_some_and(|(t, _)| *t == Token::ColonColon)) {
                            k += 2 * path.len();
                        }
                    }
                    k
                };
                if closed && tokens.get(k).is_some_and(|(t, _)| *t == Token::Assign) {
                    let m = skip_path(k + 1);
                    let sync = tokens.get(m).is_some_and(|(t, _)| is_word(t, "sync_channel"));
                    if sync || tokens.get(m).is_some_and(|(t, _)| is_word(t, "channel")) {
                        let mut n = m + 1;
                        // `::<T>`
                        if tokens.get(n).is_some_and(|(t, _)| *t == Token::ColonColon) && tokens.get(n + 1).is_some_and(|(t, _)| *t == Token::Less) {
                            let mut depth = 0;
                            let mut inner = Vec::new();
                            n += 2;
                            while let Some((t, s)) = tokens.get(n) {
                                n += 1;
                                match t {
                                    Token::Less => depth += 1,
                                    Token::Greater if depth == 0 => break,
                                    Token::Greater => depth -= 1,
                                    _ => {}
                                }
                                inner.push((t.clone(), *s));
                            }
                            ty = Some(inner);
                        }
                        if tokens.get(n).is_some_and(|(t, _)| *t == Token::LParen) {
                            let close = closing(tokens, n);
                            let end = close + 1;
                            if tokens.get(end).is_some_and(|(t, _)| *t == Token::SemiColon) {
                                let (sender, receiver) = (&names[0], &names[1]);
                                // (what's made is where `channel` is written, the receiver given to the sender too)
                                let span = tokens[m].1;
                                out.extend([word("let", span), (Token::Identifier(receiver.0.clone()), receiver.1), (Token::Assign, span), word("channel_new", span)]);
                                if let Some(ty) = ty {
                                    out.push((Token::Less, span));
                                    out.extend(ty);
                                    out.push((Token::Greater, span));
                                }
                                out.push((Token::LParen, span));
                                if sync {
                                    out.extend(tokens[n + 1..close].iter().cloned());
                                } else {
                                    out.extend([(Token::Minus, span), (Token::NumberLiteral(("1").into()), span)]);
                                }
                                out.extend([(Token::RParen, span), (Token::SemiColon, span)]);
                                out.extend([word("let", span), (Token::Identifier(sender.0.clone()), sender.1), (Token::Assign, span), word("channel_sender", span)]);
                                out.extend([(Token::LParen, span), (Token::Identifier(receiver.0.clone()), span), (Token::RParen, span), (Token::SemiColon, span)]);
                                i = end + 1;
                                continue;
                            }
                        }
                    }
                }
            }
            // `SyncSender<T>`: `Sender<T>`; `Receiver<T>`: `Channel<T>`
            if is(1, Token::Less) && (at(0, "SyncSender") || at(0, "Receiver")) && !after_dot {
                out.push(word(if at(0, "Receiver") { "Channel" } else { "Sender" }, span));
                i += 1;
                continue;
            }
            // `while let Ok(v) = rx.recv() {` (and `if let`): `while let Some(v) = ...`, as what
            // `recv()` gives is an optional (see `threads.sf`)
            if at(0, "let") && at(1, "Ok") && is(2, Token::LParen) && matches!(out.last(), Some((Token::Identifier(w), _)) if w == "while" || w == "if") {
                out.extend([tokens[i].clone(), word("Some", tokens[i + 1].1)]);
                i += 2;
                continue;
            }
        }
        if python {
            // `queue.Queue(...)`, `Queue(...)`, `queue.Queue[int](...)`: `queue_new(maxsize)`
            let (named, skip) = if at(0, "queue") && is(1, Token::Dot) && (at(2, "Queue") || at(2, "SimpleQueue")) {
                (true, 3)
            } else if from_queue && (at(0, "Queue") || at(0, "SimpleQueue")) && !after_dot {
                (true, 1)
            } else {
                (false, 0)
            };
            if named {
                let mut k = i + skip;
                let mut ty = None;
                if tokens.get(k).is_some_and(|(t, _)| *t == Token::LBracket) {
                    let close = closing(tokens, k);
                    ty = Some(tokens[k + 1..close.min(tokens.len())].to_vec());
                    k = close + 1;
                }
                if tokens.get(k).is_some_and(|(t, _)| *t == Token::LParen) {
                    let close = closing(tokens, k);
                    out.push(word("queue_new", span));
                    if let Some(ty) = ty {
                        out.push((Token::Less, span));
                        out.extend(ty);
                        out.push((Token::Greater, span));
                    }
                    out.push((Token::LParen, span));
                    let mut inside = &tokens[k + 1..close.min(tokens.len())];
                    if matches!(inside, [(Token::Identifier(w), _), (Token::Assign, _), ..] if w == "maxsize") {
                        inside = &inside[2..];
                    }
                    if inside.is_empty() {
                        out.push((Token::NumberLiteral(("0").into()), span));
                    } else {
                        out.extend(inside.iter().cloned());
                    }
                    out.push((Token::RParen, span));
                    i = close + 1;
                    continue;
                }
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    *tokens = out;
    true
}

/// The values in the brackets opened at `tokens[open]`, split at the commas outside other
/// brackets (each as where it starts and ends), and where the brackets close.
fn arguments(tokens: &[Tok], open: usize) -> (Vec<(usize, usize)>, usize) {
    let close = closing(tokens, open);
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = open + 1;
    for k in open + 1..close.min(tokens.len()) {
        match tokens[k].0 {
            Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
            Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
            Token::Comma if depth == 0 => {
                parts.push((start, k));
                start = k + 1;
            }
            _ => {}
        }
    }
    if start < close {
        parts.push((start, close));
    }
    (parts, close)
}

/// Where the statement starting at `tokens[at]` ends (just after it): a block in braces, or up
/// to its `;`.
fn statement_end(tokens: &[Tok], at: usize) -> usize {
    if tokens.get(at).is_some_and(|(t, _)| *t == Token::LBrace) {
        return closing(tokens, at) + 1;
    }
    let mut depth = 0i32;
    let mut k = at;
    while k < tokens.len() {
        match tokens[k].0 {
            Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
            Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
            Token::SemiColon if depth == 0 => return k + 1,
            _ => {}
        }
        k += 1;
    }
    tokens.len()
}

/// Tokens of Surf's own, written where `span` is (for code made of a program's).
pub(super) fn words(text: &str, span: Span) -> Vec<Tok> {
    let mut lexer = Lexer::new(text);
    let mut out = Vec::new();
    loop {
        let (t, _) = lexer.next_token();
        if t == Token::EOF {
            return out;
        }
        out.push((t, span));
    }
}

/// `tokens` with each C++ lambda's `T& x` (a parameter it can change) made `T* x`, and `x` in its
/// body `(*x)`; `const T& x` is taken as the value. Whether there was one.
fn reference_params(tokens: &mut Vec<Tok>) -> bool {
    let mut found = false;
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].0 == Token::LParen && matches!(out.last(), Some((Token::RBracket, _))) {
            let close = closing(tokens, i);
            let mut refs = Vec::new();
            let mut params: Vec<Tok> = Vec::new();
            let mut constants = false;
            for k in i..=close.min(tokens.len() - 1) {
                let (t, s) = &tokens[k];
                if *t == Token::Ampersand && matches!(tokens.get(k + 1), Some((Token::Identifier(_), _))) && matches!(tokens.get(k + 2), Some((Token::Comma | Token::RParen, _))) {
                    let constant = (i..k).rev().take_while(|&m| tokens[m].0 != Token::Comma && tokens[m].0 != Token::LParen).any(|m| is_word(&tokens[m].0, "const"));
                    if constant {
                        let from = params.iter().rposition(|(t, _)| matches!(t, Token::Comma | Token::LParen)).unwrap_or(0);
                        if let Some(at) = params[from..].iter().position(|(t, _)| is_word(t, "const")) {
                            params.remove(from + at);
                        }
                        constants = true;
                    } else if let Some((Token::Identifier(name), _)) = tokens.get(k + 1) {
                        refs.push(name.clone());
                        params.push((Token::Star, *s));
                    }
                    continue;
                }
                params.push((t.clone(), *s));
            }
            if (constants || !refs.is_empty()) && tokens.get(close + 1).is_some_and(|(t, _)| *t == Token::LBrace) {
                found = true;
                let body_end = closing(tokens, close + 1);
                out.extend(params);
                for k in close + 1..=body_end.min(tokens.len() - 1) {
                    let (t, s) = &tokens[k];
                    let member = matches!(tokens.get(k - 1), Some((Token::Dot | Token::Arrow, _)));
                    if let Token::Identifier(n) = t
                        && refs.contains(n)
                        && !member
                    {
                        out.extend([(Token::LParen, *s), (Token::Star, *s), (t.clone(), *s), (Token::RParen, *s)]);
                        continue;
                    }
                    out.push((t.clone(), *s));
                }
                i = body_end + 1;
                continue;
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    *tokens = out;
    found
}

/// `tokens` with each language's way of writing a parallel loop made calls of `threads.sf`'s,
/// which split the work into pieces that threads take in turn (see `__sf_parallel`):
/// - OpenMP: `#pragma omp parallel for` (`reduction(+:sum)`, `reduction(max:m)`, ...) before a
///   C `for` loop counting up by one; `#pragma omp critical` and `atomic` (the statement after
///   it under one lock); `omp_get_max_threads()`. Other pragmas leave what follows as it is.
/// - Rust's rayon: `(a..b).into_par_iter()` (`par_range(a, b)`), closures' `|&x|` (`|x|`),
///   `.sum::<i64>()` (`.sum()`); the methods themselves are `threads.sf`'s.
/// - Python's pools: `ThreadPoolExecutor(...)`, `multiprocessing.Pool(...)` (`pool_new(0)`),
///   `list(ex.map(f, xs))` (`ex.map(f, xs)`), `ex.submit(f, x)` (`thread_spawn(|| f(x))`).
/// - C++17's algorithms (`std::execution::par` or not): `std::for_each(v.begin(), v.end(), f)`,
///   `std::transform(a.begin(), a.end(), b.begin(), f)`, `std::reduce(...)`,
///   `std::transform_reduce(..., init, std::plus<>(), f)`; and a C++ lambda's `int& x`, a
///   pointer whose value `x` stands for.
///
/// Whether the program has any.
fn parallel_spellings(tokens: &mut Vec<Tok>) -> bool {
    let has = |w: &str| tokens.iter().any(|(t, _)| is_word(t, w));
    let omp = has("__sf_omp");
    let rayon = has("par_iter") || has("into_par_iter") || has("par_iter_mut");
    let pools = has("ThreadPoolExecutor") || has("ProcessPoolExecutor") || tokens.windows(3).any(|w| is_word(&w[0].0, "multiprocessing") && w[1].0 == Token::Dot && is_word(&w[2].0, "Pool"));
    let from_pool = tokens.windows(4).any(|w| is_word(&w[0].0, "from") && is_word(&w[1].0, "multiprocessing") && is_word(&w[2].0, "import") && is_word(&w[3].0, "Pool"));
    let algorithms = tokens.windows(3).any(|w| is_word(&w[0].0, "std") && w[1].0 == Token::ColonColon && matches!(&w[2].0, Token::Identifier(n) if matches!(n.as_str(), "for_each" | "transform" | "reduce" | "transform_reduce" | "execution")));
    // (a C++ lambda's `int& x`: `[...](int& x)`)
    let references = tokens.windows(4).any(|w| w[0].0 == Token::RBracket && w[1].0 == Token::LParen) && tokens.windows(3).any(|w| matches!(w[0].0, Token::Identifier(_)) && w[1].0 == Token::Ampersand && matches!(w[2].0, Token::Identifier(_)));
    if references {
        reference_params(tokens);
    }
    if !omp && !rayon && !pools && !from_pool && !algorithms {
        return false;
    }
    let mut used = true;
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut made = 0;
    // what goes after a loop's or statement's last token (an OpenMP loop's ending, ...), the
    // innermost's first
    let mut inserts: HashMap<usize, Vec<Tok>> = HashMap::default();
    let mut i = 0;
    while i < tokens.len() {
        if let Some(ending) = inserts.remove(&i) {
            out.extend(ending);
        }
        let at = |k: usize, w: &str| tokens.get(i + k).is_some_and(|(t, _)| is_word(t, w));
        let is = |k: usize, t: Token| tokens.get(i + k).is_some_and(|(found, _)| *found == t);
        let span = tokens[i].1;
        let after_dot = matches!(out.last(), Some((Token::Dot | Token::Arrow | Token::ColonColon, _)));
        let text = |from: usize, to: usize| -> String { tokens[from..to].iter().map(|(t, _)| token_text(t)).collect::<Vec<_>>().join(" ") };
        // OpenMP's pragmas
        if at(0, "__sf_omp") && is(1, Token::LParen) {
            let close = closing(tokens, i + 1);
            let clauses = &tokens[i + 2..close.min(tokens.len())];
            let clause = |w: &str| clauses.iter().any(|(t, _)| is_word(t, w));
            let next = close + 1;
            if clause("for") && tokens.get(next).is_some_and(|(t, _)| is_word(t, "for")) && let Some((head, body, end, ending)) = omp_for(tokens, next, clauses, made, span) {
                made += 1;
                out.extend(head);
                inserts.entry(end).or_default().splice(0..0, ending);
                i = body;
                continue;
            }
            if (clause("critical") || clause("atomic")) && next < tokens.len() {
                let end = statement_end(tokens, next);
                out.extend(words("__sf_omp_lock();", span));
                if tokens[next].0 == Token::LBrace {
                    out.extend(words("if (1)", span));
                }
                inserts.entry(end).or_default().splice(0..0, words("__sf_omp_unlock();", span));
                i = next;
                continue;
            }
            i = close + 1;
            continue;
        }
        if omp && !after_dot && is(1, Token::LParen) {
            let made_call = match tokens[i].0 {
                Token::Identifier(ref w) if w == "omp_get_max_threads" || w == "omp_get_num_procs" => Some("__sf_cores"),
                _ => None,
            };
            if let Some(name) = made_call {
                out.push((Token::Identifier(name.into()), span));
                i += 1;
                continue;
            }
        }
        if rayon {
            // `(a..b).into_par_iter()`, `(a..=b).par_iter()`: `par_range(a, b)`
            if is(0, Token::LParen) {
                let close = closing(tokens, i);
                let dots = (i + 1..close.min(tokens.len())).find(|&k| matches!(tokens[k].0, Token::DotDot | Token::DotDotEq));
                let then = |k: usize, w: &str| tokens.get(close + k).is_some_and(|(t, _)| is_word(t, w));
                let parallel = tokens.get(close + 1).is_some_and(|(t, _)| *t == Token::Dot) && (then(2, "into_par_iter") || then(2, "par_iter"));
                if let Some(dots) = dots.filter(|_| parallel) {
                    let inclusive = tokens[dots].0 == Token::DotDotEq;
                    out.extend(words("par_range(", span));
                    out.extend(tokens[i + 1..dots].iter().cloned());
                    out.push((Token::Comma, span));
                    out.push((Token::LParen, span));
                    out.extend(tokens[dots + 1..close].iter().cloned());
                    out.push((Token::RParen, span));
                    if inclusive {
                        out.extend(words("+ 1", span));
                    }
                    out.push((Token::RParen, span));
                    // (past `.into_par_iter()`)
                    i = close + 5;
                    continue;
                }
            }
            // a closure's `|&x|`: `|x|`
            if is(0, Token::Ampersand) && matches!(out.last(), Some((Token::Pipe, _))) && matches!(tokens.get(i + 1), Some((Token::Identifier(_), _))) && is(2, Token::Pipe) {
                i += 1;
                continue;
            }
            // `.sum::<i64>()`: `.sum()`; `.copied()`, `.cloned()`: nothing
            if is(0, Token::ColonColon) && is(1, Token::Less) && matches!(out.last(), Some((Token::Identifier(w), _)) if matches!(w.as_str(), "sum" | "product" | "collect" | "min" | "max" | "count")) {
                let mut depth = 0;
                let mut k = i + 1;
                while k < tokens.len() {
                    match tokens[k].0 {
                        Token::Less => depth += 1,
                        Token::Greater => depth -= 1,
                        Token::Shr => depth -= 2,
                        _ => {}
                    }
                    k += 1;
                    if depth <= 0 {
                        break;
                    }
                }
                i = k;
                continue;
            }
            if is(0, Token::Dot) && (at(1, "copied") || at(1, "cloned")) && is(2, Token::LParen) && is(3, Token::RParen) {
                i += 4;
                continue;
            }
        }
        if pools || from_pool {
            // `ThreadPoolExecutor(...)` (after `concurrent.futures.` or not), `multiprocessing.Pool(...)`
            let skip = if at(0, "concurrent") && is(1, Token::Dot) && at(2, "futures") && is(3, Token::Dot) && (at(4, "ThreadPoolExecutor") || at(4, "ProcessPoolExecutor")) {
                Some(4)
            } else if (at(0, "ThreadPoolExecutor") || at(0, "ProcessPoolExecutor")) && !after_dot {
                Some(0)
            } else if at(0, "multiprocessing") && is(1, Token::Dot) && at(2, "Pool") {
                Some(2)
            } else if from_pool && at(0, "Pool") && !after_dot {
                Some(0)
            } else {
                None
            };
            if let Some(skip) = skip.filter(|s| is(s + 1, Token::LParen)) {
                let close = closing(tokens, i + skip + 1);
                out.extend(words("pool_new(0)", span));
                i = close + 1;
                continue;
            }
            // `list(ex.map(f, xs))`: `ex.map(f, xs)`, a list already
            if at(0, "list") && is(1, Token::LParen) && matches!(tokens.get(i + 2), Some((Token::Identifier(_), _))) && is(3, Token::Dot) && (at(4, "map") || at(4, "imap")) && !after_dot {
                let close = closing(tokens, i + 1);
                out.extend(tokens[i + 2..close].iter().cloned());
                i = close + 1;
                continue;
            }
            // `ex.submit(f, x)`: `thread_spawn(|| f(x))`, whose `result()` waits for it
            if matches!(tokens.get(i), Some((Token::Identifier(_), _))) && is(1, Token::Dot) && at(2, "submit") && is(3, Token::LParen) && !after_dot {
                let (parts, close) = arguments(tokens, i + 3);
                if let Some(&(f_from, f_to)) = parts.first() {
                    out.extend(words("thread_spawn(||", span));
                    out.extend(tokens[f_from..f_to].iter().cloned());
                    out.push((Token::LParen, span));
                    for (n, &(a, b)) in parts.iter().skip(1).enumerate() {
                        if n > 0 {
                            out.push((Token::Comma, span));
                        }
                        out.extend(tokens[a..b].iter().cloned());
                    }
                    out.extend(words("))", span));
                    i = close + 1;
                    continue;
                }
            }
        }
        if algorithms && at(0, "std") && is(1, Token::ColonColon) && is(3, Token::LParen) {
            let name = match &tokens[i + 2].0 {
                Token::Identifier(n) if matches!(n.as_str(), "for_each" | "transform" | "reduce" | "transform_reduce") => n.clone(),
                _ => String::new().into(),
            };
            if !name.is_empty() {
                let (mut parts, close) = arguments(tokens, i + 3);
                // (the execution policy goes: every one is parallel here)
                if parts.first().is_some_and(|&(a, b)| text(a, b).replace(' ', "").contains("execution::")) {
                    parts.remove(0);
                }
                // `v.begin()`, `v.end()`: `v`
                let list_of = |(a, b): (usize, usize)| -> Option<Name> {
                    let written = text(a, b).replace(' ', "");
                    written.strip_suffix(".begin()").map(str::to_string).map(Name::from)
                };
                let whole = |(a, b): (usize, usize)| text(a, b);
                let made_text = match (name.as_str(), parts.len()) {
                    ("for_each", 3) => list_of(parts[0]).map(|v| format!("par_mut_for_each(list_par_iter_mut({v}), {})", whole(parts[2]))),
                    ("transform", 4) => list_of(parts[0]).zip(list_of(parts[2])).map(|(a, b)| format!("par_transform({a}, {b}, {})", whole(parts[3]))),
                    ("reduce", 2..=4) => list_of(parts[0]).map(|v| {
                        let init = parts.get(2).map_or("0".to_string(), |&p| whole(p));
                        format!("({init} + par_sum(list_par_iter({v})))")
                    }),
                    ("transform_reduce", 5) => list_of(parts[0]).map(|v| format!("({} + par_sum(par_map(list_par_iter({v}), {})))", whole(parts[2]), whole(parts[4]))),
                    _ => None,
                };
                if let Some(made_text) = made_text {
                    // (what's inside keeps where it's written: made again from the program's tokens)
                    out.extend(words(&made_text, span));
                    i = close + 1;
                    continue;
                }
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    if let Some(ending) = inserts.remove(&tokens.len()) {
        out.extend(ending);
    }
    used |= made > 0;
    *tokens = out;
    used
}

/// OpenMP's `#pragma omp parallel for` (its `clauses`) before the `for` loop at `tokens[at]`, as
/// Surf: the rounds in pieces on several threads (see `__sf_parallel`), each of its reductions'
/// variables a piece's own (starting from nothing: 0, or 1 for `*`) and the pieces' values
/// combined in order after. `None` for a loop that doesn't count up by one, which stays as it is.
/// What goes before the loop's body (numbered `n`, for its hidden names), where the body starts
/// and ends, and what goes after it.
fn omp_for(tokens: &[Tok], at: usize, clauses: &[Tok], n: usize, span: Span) -> Option<(Vec<Tok>, usize, usize, Vec<Tok>)> {
    let text = |from: usize, to: usize| -> String { tokens[from..to].iter().map(|(t, _)| token_text(t)).collect::<Vec<_>>().join(" ") };
    let open = at + 1;
    if tokens.get(open).is_none_or(|(t, _)| *t != Token::LParen) {
        return None;
    }
    let close = closing(tokens, open);
    // `for (int i = a; i < b; i++)`: the type (if written), the variable, where it starts and stops
    let semis: Vec<usize> = (open + 1..close).filter(|&k| tokens[k].0 == Token::SemiColon).collect();
    let [first, second] = semis[..] else { return None };
    let assign = (open + 1..first).find(|&k| tokens[k].0 == Token::Assign)?;
    let Some((Token::Identifier(var), _)) = tokens.get(assign - 1) else { return None };
    let var = var.clone();
    let ty = if assign - 1 > open + 1 { text(open + 1, assign - 1) } else { "int".to_string() };
    let start = text(assign + 1, first);
    let cond = &tokens[first + 1..second];
    let (stop, inclusive) = match cond {
        [(Token::Identifier(v), _), (Token::Less, _), rest @ ..] if *v == var => (rest.iter().map(|(t, _)| token_text(t)).collect::<Vec<_>>().join(" "), false),
        [(Token::Identifier(v), _), (Token::LessEqual, _), rest @ ..] if *v == var => (rest.iter().map(|(t, _)| token_text(t)).collect::<Vec<_>>().join(" "), true),
        _ => return None,
    };
    let step = text(second + 1, close).replace(' ', "");
    if ![format!("{var}++"), format!("++{var}"), format!("{var}+=1")].contains(&step) {
        return None;
    }
    let body_end = statement_end(tokens, close + 1);
    // `reduction(op: a, b)`
    let mut reductions: Vec<(Name, Name)> = Vec::new();
    let mut k = 0;
    while k < clauses.len() {
        if is_word(&clauses[k].0, "reduction") && clauses.get(k + 1).is_some_and(|(t, _)| *t == Token::LParen) {
            let end = closing(clauses, k + 1);
            let colon = (k + 2..end).find(|&m| clauses[m].0 == Token::Colon);
            if let Some(colon) = colon {
                let op: String = clauses[k + 2..colon].iter().map(|(t, _)| token_text(t)).collect();
                for (t, _) in &clauses[colon + 1..end] {
                    if let Token::Identifier(name) = t {
                        reductions.push((op.as_str().into(), name.clone()));
                    }
                }
            }
            k = end;
        }
        k += 1;
    }
    let h = |what: &str| format!("__omp{n}_{what}");
    let mut s = String::new();
    s += &format!("let {} = {start}; ", h("from"));
    for (_, v) in &reductions {
        s += &format!("let {} = [{v}; 64]; ", h(v));
    }
    let rounds = if inclusive { format!("({stop}) + 1 - {}", h("from")) } else { format!("({stop}) - {}", h("from")) };
    s += &format!("let {} = __sf_parallel({rounds}, |{}, {}, {}| {{ ", h("pieces"), h("p"), h("lo"), h("hi"));
    for (op, v) in &reductions {
        let identity = match op.as_str() {
            "*" | "&&" => "1",
            "&" => "-1",
            "max" | "min" => "",
            _ => "0",
        };
        if identity.is_empty() {
            s += &format!("let {v} = {v}; ");
        } else {
            s += &format!("let {v} = __sf_like({v}, {identity}); ");
        }
    }
    let mut out = words(&s, span);
    out.extend(words(&format!("for ({ty} {var} = {from} + {lo}; {var} < {from} + {hi}; {var}++)", from = h("from"), lo = h("lo"), hi = h("hi")), span));
    let mut after = String::new();
    for (_, v) in &reductions {
        after += &format!("{}[{}] = {v}; ", h(v), h("p"));
    }
    after += "}); ";
    for (op, v) in &reductions {
        let part = format!("{}[{}]", h(v), h("q"));
        let combined = match op.as_str() {
            "max" => format!("{part} > {v} ? {part} : {v}"),
            "min" => format!("{part} < {v} ? {part} : {v}"),
            "-" => format!("{v} + {part}"),
            op => format!("{v} {op} {part}"),
        };
        after += &format!("for (int {q} = 0; {q} < {pieces}; {q}++) {v} = {combined}; ", q = h("q"), pieces = h("pieces"));
    }
    Some((out, close + 1, body_end, words(&after, span)))
}

/// A token as it's written.
fn token_text(t: &Token) -> String {
    match t {
        Token::Identifier(w) | Token::NumberLiteral(w) => w.to_string(),
        Token::StringLiteral(s) => format!("{s:?}"),
        Token::CharLiteral(c) => format!("{c:?}"),
        other => other.symbol().to_string(),
    }
}

/// `tokens` with every language's way of writing a big integer made Surf's (see `bignum.sf`):
/// JavaScript's `BigInt(5)` and `123n`; Java's and C#'s `BigInteger` (`BigInteger.valueOf(5)`,
/// `new BigInteger("123")`, `BigInteger.ONE`, C#'s `BigInteger.Parse(s)` and `BigInteger.Pow(a, n)`,
/// its properties `a.IsZero` and `a.Sign`, `using System.Numerics;`); Go's `math/big`
/// (`big.NewInt(5)`, `new(big.Int)`, `*big.Int`, `z.Exp(x, y, nil)`; `go`: the program imports it);
/// Rust's num-bigint (`BigInt::from(5)`, `"123".parse::<BigInt>()`, `n.to_bigint()`, `BigUint`).
/// Whether the program uses big integers (and has none of its own).
/// `tokens` with each language's way of writing fractions made Surf's (see `fraction.sf`):
/// Python's `Fraction(a, b)` made `fraction_of(a, b)`, `Fraction(x)` made `(x as Fraction)` (and
/// `Fraction()` 0), `fractions.Fraction` and `Fraction.from_float(x)` the same, and
/// `f.limit_denominator()` given Python's million; Go's `big.NewRat(a, b)`, `new(big.Rat)` and
/// the type `big.Rat` (`*big.Rat`); Rust's `Ratio::new(a, b)` (and `BigRational::`,
/// `Rational64::`), `Ratio::from_integer(n)`, and the types `Ratio<T>`, `BigRational`,
/// `Rational64`, `Rational32`. Whether the program uses fractions.
fn fraction_spellings(tokens: &mut Vec<Tok>) -> bool {
    let declares = |k: &Token| matches!(k, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union"));
    let rust_names = ["Ratio", "BigRational", "Rational64", "Rational32"];
    if tokens.windows(2).any(|w| declares(&w[0].0) && (is_word(&w[1].0, "Fraction") || rust_names.iter().any(|n| is_word(&w[1].0, n)))) {
        return false;
    }
    let go = tokens.windows(3).any(|w| is_word(&w[0].0, "big") && w[1].0 == Token::Dot && (is_word(&w[2].0, "Rat") || is_word(&w[2].0, "NewRat")));
    let rust = tokens.windows(2).any(|w| rust_names.iter().any(|n| is_word(&w[0].0, n)) && matches!(w[1].0, Token::ColonColon | Token::Less | Token::Greater | Token::Comma | Token::RParen | Token::Assign | Token::SemiColon | Token::LBrace | Token::RBrace | Token::Identifier(_)));
    if !go && !rust && !tokens.iter().any(|(t, _)| is_word(t, "Fraction")) {
        return false;
    }
    // (again while it changes anything: a fraction made in another's arguments)
    for _ in 0..8 {
        let spelled = spell_fractions(tokens, go);
        let same = spelled.len() == tokens.len() && spelled.iter().zip(tokens.iter()).all(|(a, b)| a.0 == b.0);
        *tokens = spelled;
        if same {
            break;
        }
    }
    true
}

/// One pass of `fraction_spellings` over `tokens` (`go`: the program uses Go's `big.Rat`).
fn spell_fractions(tokens: &[Tok], go: bool) -> Vec<Tok> {
    let rust_names = ["Ratio", "BigRational", "Rational64", "Rational32"];
    let word = |w: &str, span: Span| (Token::Identifier(w.into()), span);
    let number = |n: &str, span: Span| (Token::NumberLiteral(n.into()), span);
    // (where the group opened at `tokens[k]` closes)
    let close = |k: usize| -> usize {
        let mut depth = 0;
        let mut j = k;
        while j < tokens.len() {
            if opens(&tokens[j].0) {
                depth += 1;
            } else if closes(&tokens[j].0) {
                depth -= 1;
                if depth == 0 {
                    return j;
                }
            }
            j += 1;
        }
        tokens.len() - 1
    };
    // (the commas at the top level of the group opened at `tokens[k]`)
    let commas = |k: usize, end: usize| -> Vec<usize> {
        let mut depth = 0;
        let mut found = Vec::new();
        for j in k + 1..end {
            if opens(&tokens[j].0) {
                depth += 1;
            } else if closes(&tokens[j].0) {
                depth -= 1;
            } else if depth == 0 && tokens[j].0 == Token::Comma {
                found.push(j);
            }
        }
        found
    };
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let at = |k: usize, w: &str| tokens.get(i + k).is_some_and(|(t, _)| is_word(t, w));
        let is = |k: usize, t: Token| tokens.get(i + k).is_some_and(|(x, _)| *x == t);
        let span = tokens[i].1;
        let after_member = matches!(out.last().map(|t| &t.0), Some(Token::Dot | Token::ColonColon));
        // Python's `fractions.Fraction`: `Fraction`
        if at(0, "fractions") && is(1, Token::Dot) && at(2, "Fraction") {
            i += 2;
            continue;
        }
        // Go's `new(big.Rat)`: 0; `*big.Rat`, `big.Rat`: the type; `big.NewRat(a, b)`: `fraction_of(a, b)`
        if go {
            if at(0, "new") && is(1, Token::LParen) && at(2, "big") && is(3, Token::Dot) && at(4, "Rat") && is(5, Token::RParen) {
                out.extend([word("fraction_of", span), (Token::LParen, span), number("0", span), (Token::Comma, span), number("1", span), (Token::RParen, span)]);
                i += 6;
                continue;
            }
            let star = usize::from(is(0, Token::Star));
            if at(star, "big") && is(star + 1, Token::Dot) && at(star + 2, "Rat") && !is(star + 3, Token::LParen) {
                out.push(word("Fraction", span));
                i += star + 3;
                continue;
            }
            if at(0, "big") && is(1, Token::Dot) && at(2, "NewRat") && is(3, Token::LParen) {
                out.push(word("fraction_of", span));
                i += 3;
                continue;
            }
        }
        let rust_name = rust_names.iter().any(|n| at(0, n)) && !after_member;
        // Rust's `Ratio::new(a, b)`: `fraction_of(a, b)`; `Ratio::from_integer(n)`: `(n as Fraction)`
        if rust_name && is(1, Token::ColonColon) && is(3, Token::LParen) {
            if at(2, "new") {
                out.push(word("fraction_of", span));
                i += 3;
                continue;
            }
            if at(2, "from_integer") || at(2, "from") {
                let end = close(i + 3);
                out.push((Token::LParen, span));
                out.extend(tokens[i + 4..end].iter().cloned());
                out.extend([word("as", span), word("Fraction", span), (Token::RParen, span)]);
                i = end + 1;
                continue;
            }
        }
        // Rust's types: `Ratio<BigInt>` (its type's argument left out), `BigRational`, `Rational64`
        if rust_name {
            out.push(word("Fraction", span));
            i += 1;
            if tokens.get(i).is_some_and(|(t, _)| *t == Token::Less) && is_word(&tokens[i - 1].0, "Ratio") {
                let mut depth = 0;
                while i < tokens.len() {
                    match tokens[i].0 {
                        Token::Less => depth += 1,
                        Token::Greater => depth -= 1,
                        Token::Shr => depth -= 2,
                        _ => {}
                    }
                    i += 1;
                    if depth <= 0 {
                        break;
                    }
                }
            }
            continue;
        }
        // Python's `Fraction.from_float(x)`: `(x as Fraction)`
        if at(0, "Fraction") && is(1, Token::Dot) && at(2, "from_float") && is(3, Token::LParen) && !after_member {
            let end = close(i + 3);
            out.push((Token::LParen, span));
            out.extend(tokens[i + 4..end].iter().cloned());
            out.extend([word("as", span), word("Fraction", span), (Token::RParen, span)]);
            i = end + 1;
            continue;
        }
        // Python's `Fraction(a, b)`, `Fraction(x)`, `Fraction()`
        if at(0, "Fraction") && is(1, Token::LParen) && !after_member && !matches!(out.last().map(|t| &t.0), Some(Token::Identifier(k)) if matches!(k.as_str(), "fn" | "def" | "func")) {
            let end = close(i + 1);
            let parts = commas(i + 1, end);
            match parts.len() {
                _ if end == i + 2 => {
                    out.extend([word("fraction_of", span), (Token::LParen, span), number("0", span), (Token::Comma, span), number("1", span), (Token::RParen, span)]);
                }
                0 => {
                    out.push((Token::LParen, span));
                    out.extend(tokens[i + 2..end].iter().cloned());
                    out.extend([word("as", span), word("Fraction", span), (Token::RParen, span)]);
                }
                _ => {
                    out.push(word("fraction_of", span));
                    out.extend(tokens[i + 1..=end].iter().cloned());
                }
            }
            i = end + 1;
            continue;
        }
        // Python's `f.limit_denominator()`: at most a million
        if is(0, Token::Dot) && at(1, "limit_denominator") && is(2, Token::LParen) && is(3, Token::RParen) {
            out.extend([(Token::Dot, span), tokens[i + 1].clone(), (Token::LParen, span), number("1000000", span), (Token::RParen, span)]);
            i += 4;
            continue;
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    out
}

fn bignum_spellings(tokens: &mut Vec<Tok>, go: bool) -> bool {
    let declares = |k: &Token| matches!(k, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union"));
    let own = tokens.windows(2).any(|w| declares(&w[0].0) && ["BigInt", "bigint", "BigInteger", "BigUint"].iter().any(|n| is_word(&w[1].0, n)));
    if own {
        return false;
    }
    let go = go || tokens.windows(4).any(|w| is_word(&w[0].0, "big") && w[1].0 == Token::Dot && is_word(&w[2].0, "NewInt") && w[3].0 == Token::LParen);
    let csharp = tokens.iter().any(|(t, _)| is_word(t, "BigInteger"));
    let word = |w: &str, span: Span| (Token::Identifier(w.into()), span);
    // `big_of(n)` (`n` maybe negative)
    let number = |n: i64, span: Span| -> Vec<Tok> {
        let mut t = vec![word("big_of", span), (Token::LParen, span)];
        if n < 0 {
            t.push((Token::Minus, span));
        }
        t.push((Token::NumberLiteral(n.abs().to_string().into()), span));
        t.push((Token::RParen, span));
        t
    };
    // (where the group opened at `tokens[k]` closes)
    let close = |k: usize| -> usize {
        let mut depth = 0;
        let mut j = k;
        while j < tokens.len() {
            if opens(&tokens[j].0) {
                depth += 1;
            } else if closes(&tokens[j].0) {
                depth -= 1;
                if depth == 0 {
                    return j;
                }
            }
            j += 1;
        }
        tokens.len() - 1
    };
    // (how many tokens Rust's `.unwrap()` or `.expect("...")` at `tokens[k]` takes: they're left out)
    let unwrap = |k: usize| -> usize {
        let at = |j: usize, w: &str| tokens.get(j).is_some_and(|(t, _)| is_word(t, w));
        if tokens.get(k).is_some_and(|(t, _)| *t == Token::Dot) && (at(k + 1, "unwrap") || at(k + 1, "expect")) && tokens.get(k + 2).is_some_and(|(t, _)| *t == Token::LParen) {
            close(k + 2) + 1 - k
        } else {
            0
        }
    };
    let mut used = false;
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    // (Go's `nil`s that are big integers: see `Exp` below)
    let mut nothing: HashSet<usize> = HashSet::default();
    let mut i = 0;
    while i < tokens.len() {
        let at = |k: usize, w: &str| tokens.get(i + k).is_some_and(|(t, _)| is_word(t, w));
        let is = |k: usize, t: Token| tokens.get(i + k).is_some_and(|(x, _)| *x == t);
        let span = tokens[i].1;
        // C#'s `using System.Numerics;`: nothing to read
        if at(0, "using") && at(1, "System") && is(2, Token::Dot) && at(3, "Numerics") && is(4, Token::SemiColon) {
            used = true;
            i += 5;
            continue;
        }
        // Java's and C#'s `new BigInteger(...)`: `BigInteger(...)`
        if at(0, "new") && at(1, "BigInteger") && is(2, Token::LParen) {
            i += 1;
            continue;
        }
        if go {
            // `new(big.Int)`: 0
            if at(0, "new") && is(1, Token::LParen) && at(2, "big") && is(3, Token::Dot) && at(4, "Int") && is(5, Token::RParen) {
                used = true;
                out.extend(number(0, span));
                i += 6;
                continue;
            }
            // `*big.Int`, `big.Int`: the type
            let star = usize::from(is(0, Token::Star));
            if at(star, "big") && is(star + 1, Token::Dot) && at(star + 2, "Int") && !is(star + 3, Token::LParen) {
                used = true;
                out.push(word("BigInt", span));
                i += star + 3;
                continue;
            }
            // `big.NewInt(5)`
            if at(0, "big") && is(1, Token::Dot) && at(2, "NewInt") && is(3, Token::LParen) {
                used = true;
                out.push(word("big_of", span));
                i += 3;
                continue;
            }
            // `z.Exp(x, y, nil)`, `z.GCD(nil, nil, a, b)`: `nil` is no modulus, no cofactor
            if is(0, Token::Dot) && (at(1, "Exp") || at(1, "GCD")) && is(2, Token::LParen) {
                let end = close(i + 2);
                for k in i + 3..end {
                    if is_word(&tokens[k].0, "nil") && matches!(tokens[k - 1].0, Token::LParen | Token::Comma) && matches!(tokens[k + 1].0, Token::RParen | Token::Comma) {
                        nothing.insert(k);
                    }
                }
            }
            if nothing.contains(&i) {
                out.extend(number(0, span));
                i += 1;
                continue;
            }
        }
        // Rust's `"123".parse::<BigInt>()` and `n.to_bigint()` (each maybe `.unwrap()`ed): the
        // value before it made a big integer
        let parsed = is(0, Token::Dot) && at(1, "parse") && is(2, Token::ColonColon) && is(3, Token::Less) && (at(4, "BigInt") || at(4, "BigUint")) && is(5, Token::Greater) && is(6, Token::LParen) && is(7, Token::RParen);
        let converted = is(0, Token::Dot) && (at(1, "to_bigint") || at(1, "to_biguint")) && is(2, Token::LParen) && is(3, Token::RParen);
        if parsed || converted {
            let from = receiver_start(&out);
            let receiver: Vec<Tok> = out.split_off(from);
            used = true;
            out.push(word(if parsed { "big_parse" } else { "big_of" }, span));
            out.push((Token::LParen, span));
            out.extend(receiver);
            out.push((Token::RParen, span));
            i += if parsed { 8 } else { 4 };
            i += unwrap(i);
            continue;
        }
        // C#'s properties `a.IsZero`, `a.IsOne`, `a.IsEven`, `a.IsPowerOfTwo`, `a.Sign`: its methods
        if csharp && is(0, Token::Dot) && !is(2, Token::LParen) {
            let method = ["IsZero", "IsOne", "IsEven", "IsPowerOfTwo", "Sign"].iter().position(|w| at(1, w)).map(|k| ["is_zero", "is_one", "is_even", "is_power_of_two", "signum"][k]);
            if let Some(method) = method {
                out.extend([(Token::Dot, span), word(method, tokens[i + 1].1), (Token::LParen, span), (Token::RParen, span)]);
                i += 2;
                continue;
            }
        }
        // Rust's `&BigInt::from(5)`: a reference to a number just made is the number
        if is(0, Token::Ampersand) && (at(1, "BigInt") || at(1, "BigUint")) && is(2, Token::ColonColon) && !matches!(out.last().map(|t| &t.0), Some(Token::Identifier(_) | Token::NumberLiteral(_) | Token::RParen | Token::RBracket)) {
            i += 1;
            continue;
        }
        let big = at(0, "BigInt") || at(0, "bigint") || at(0, "BigInteger") || at(0, "BigUint");
        if big && (is(1, Token::Dot) || is(1, Token::ColonColon))
            && let Some((Token::Identifier(name), _)) = tokens.get(i + 2)
        {
            let called = is(3, Token::LParen);
            // `BigInteger.ONE`, `BigInteger.MinusOne`, Rust's `BigInt::zero()`
            let constant = match name.as_str() {
                "ZERO" | "Zero" | "zero" => Some(0),
                "ONE" | "One" | "one" => Some(1),
                "TWO" => Some(2),
                "TEN" => Some(10),
                "MinusOne" => Some(-1),
                _ => None,
            };
            if let Some(n) = constant {
                used = true;
                out.extend(number(n, span));
                i += if called && is(4, Token::RParen) { 5 } else { 3 };
                continue;
            }
            // `BigInteger.valueOf(5)`, `BigInt::from(5)`; `BigInteger.Parse(s)`, `BigInt::from_str(s)`
            let made = match name.as_str() {
                "valueOf" | "from" => Some("big_of"),
                "Parse" | "from_str" => Some("big_parse"),
                _ => None,
            };
            if let Some(made) = made
                && called
            {
                used = true;
                let end = close(i + 3);
                out.push(word(made, span));
                out.extend(tokens[i + 3..=end].iter().cloned());
                i = end + 1;
                // (Rust's `from_str` gives a `Result`)
                if name == "from_str" {
                    i += unwrap(i);
                }
                continue;
            }
            // C#'s `BigInteger.Pow(a, n)`: `big_Pow(a, n)` (see `bignum.sf`)
            let statics = ["Pow", "Abs", "ModPow", "GreatestCommonDivisor", "Remainder", "Divide", "Max", "Min", "Compare", "Negate", "Add", "Subtract", "Multiply"];
            if called && is(1, Token::Dot) && statics.contains(&name.as_str()) {
                used = true;
                out.push(word(&format!("big_{name}"), span));
                i += 3;
                continue;
            }
        }
        match &tokens[i].0 {
            Token::Identifier(_) if big => {
                // `BigInt(5)`: `big_of(5)`; `BigInt("123")`: `big_parse("123")`
                let called = is(1, Token::LParen) && !matches!(out.last().map(|t| &t.0), Some(Token::Dot | Token::ColonColon | Token::Identifier(_)));
                let text_given = called && matches!(tokens.get(i + 2), Some((Token::StringLiteral(_), _))) && is(3, Token::RParen);
                out.push(word(if text_given { "big_parse" } else if called { "big_of" } else { "BigInt" }, span));
                used = true;
                i += 1;
                continue;
            }
            Token::NumberLiteral(text) if super::lexer::big_written(text) => used = true,
            _ => {}
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    *tokens = out;
    used
}

/// Where the value that ends `out` starts: a name or literal, and what's after it (`.f`, `(...)`,
/// `[...]`), as in `line.trim()` or `"123"`.
fn receiver_start(out: &[Tok]) -> usize {
    let mut k = out.len();
    loop {
        // (a group, back to where it opened)
        while k > 0 && closes(&out[k - 1].0) {
            let mut depth = 0;
            while k > 0 {
                k -= 1;
                if closes(&out[k].0) {
                    depth += 1;
                } else if opens(&out[k].0) {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
        }
        if k > 0 && matches!(out[k - 1].0, Token::Identifier(_) | Token::StringLiteral(_) | Token::NumberLiteral(_)) {
            k -= 1;
        }
        if k > 0 && out[k - 1].0 == Token::Dot {
            k -= 1;
            continue;
        }
        return k;
    }
}

/// Whether a program has something of its own by the name `complex`: its numbers aren't Surf's then.
fn own_complex(tokens: &[Tok]) -> bool {
    let declares = |k: &str| matches!(k, "struct" | "class" | "enum" | "type" | "union" | "fn" | "def" | "function" | "let" | "var" | "const" | "mut" | "auto");
    tokens.windows(2).any(|w| matches!(&w[0].0, Token::Identifier(k) if declares(k)) && is_word(&w[1].0, "complex"))
        // (`complex = 5`, but not `let z: complex = 1j`, where it's the type)
        || tokens.windows(3).any(|w| {
            is_word(&w[1].0, "complex") && w[2].0 == Token::Assign && !matches!(w[0].0, Token::Colon | Token::Arrow | Token::Less | Token::Comma | Token::Star | Token::Ampersand | Token::Identifier(_))
        })
}

/// `tokens` with Python's ways of making a complex number made `complex::new(real, imag)`:
/// `4j` and `2.5j` (`complex::new(0.0, 4)`), `complex(3, 4)`, `complex(2)`, `complex()`.
/// Whether the program uses complex numbers (and has no `complex` of its own).
fn complex_spellings(tokens: &mut Vec<Tok>) -> bool {
    // (a `complex` of the program's own: a type, a function or a variable)
    if own_complex(tokens) {
        return false;
    }
    let mut used = false;
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    let mut inserts: HashMap<usize, Vec<Tok>> = HashMap::default();
    let name = |span: Span| -> Vec<Tok> {
        vec![(Token::Identifier(("complex").into()), span), (Token::ColonColon, span), (Token::Identifier(("new").into()), span)]
    };
    while i < tokens.len() {
        if let Some(missing) = inserts.remove(&i) {
            out.extend(missing);
        }
        let (token, span) = tokens[i].clone();
        match &token {
            Token::NumberLiteral(text) if text.ends_with(['j', 'J']) => {
                used = true;
                out.extend(name(span));
                out.push((Token::LParen, span));
                out.push((Token::NumberLiteral(("0.0").into()), span));
                out.push((Token::Comma, span));
                out.push((Token::NumberLiteral(text[..text.len() - 1].into()), span));
                out.push((Token::RParen, span));
            }
            Token::Identifier(w) if w == "complex" => {
                used = true;
                let before = out.last().map(|(t, _): &Tok| t.clone());
                let called = tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::LParen)
                    && !matches!(before, Some(Token::Dot | Token::ColonColon))
                    && !matches!(&before, Some(Token::Identifier(k)) if matches!(k.as_str(), "fn" | "def" | "function"));
                if !called {
                    out.push((token, span));
                    i += 1;
                    continue;
                }
                // `complex(...)`: how many values it's given (commas outside brackets)
                let mut depth = 0;
                let mut commas = 0;
                let mut close = i + 1;
                for (k, (t, _)) in tokens.iter().enumerate().skip(i + 1) {
                    match t {
                        Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                        Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                        Token::Comma if depth == 1 => commas += 1,
                        _ => {}
                    }
                    if depth == 0 {
                        close = k;
                        break;
                    }
                }
                // (what's missing is added before its `)`; what's inside is looked at as any tokens)
                let end = tokens.get(close).map_or(span, |(_, s)| *s);
                let zero = (Token::NumberLiteral(("0.0").into()), end);
                let missing = if close == i + 2 { vec![zero.clone(), (Token::Comma, end), zero] } else if commas == 0 { vec![(Token::Comma, end), zero] } else { Vec::new() };
                inserts.insert(close, missing);
                out.extend(name(span));
                i += 1;
                continue;
            }
            _ => out.push((token, span)),
        }
        i += 1;
    }
    *tokens = out;
    used
}

/// What the preprocessor is told besides the program: names defined on the command line (`-D`),
/// the target, and where files are looked for when the program isn't read from a file.
#[derive(Debug, Clone)]
pub struct Options {
    pub defines: Vec<(String, String)>,
    pub target: Target,
    pub dir: PathBuf,
    /// whether the libraries' methods all have their bodies, even those no name in the program seems to call: a
    /// program read without may have to be read again (see `generics::UNWRITTEN`)
    pub whole: bool,
    /// whether the program is made for speed, not size (`-Os`), if the copies of the libraries' generics are to be without what
    /// that and their types decide against (see `generics::decided`)
    pub fast: Option<bool>,
}

impl Default for Options {
    fn default() -> Self {
        Options { defines: Vec::new(), target: Target::host(), dir: PathBuf::from("."), whole: true, fast: None }
    }
}

/// The program's tokens after preprocessing, as the parser reads them.
#[derive(Debug, Clone)]
pub struct TokenStream {
    /// the text of every file (see `Sources`)
    pub(crate) input: Arc<Vec<char>>,
    tokens: Arc<Vec<Tok>>,
    /// the token read next, and the one that ends what's read (the last, or where a part of the program's
    /// functions does: see `parser::ahead`)
    pub(crate) next: usize,
    pub(crate) end: usize,
    pub(crate) errors: Vec<Diagnostic>,
    pub(crate) hit_unterminated_string: bool,
    pub sources: Arc<Sources>,
    /// the names files are used by (`board` for `board.sf`): in `board.draw()`, `board.` can be
    /// left out (the parser does, unless a variable has that name)
    pub modules: Arc<HashSet<Name>>,
    /// the program's generics, if it has any (see `generics`)
    pub(crate) generics: Option<Arc<super::generics::Generics>>,
    /// whether the runtime's functions are read without their bodies, and then those the program comes to call with them
    /// (see `lower::write_runtime`)
    pub(crate) runtime_abridged: bool,
    /// what's read of the libraries, if not all
    pub(crate) reading: Option<Arc<super::libraries::Reading>>,
    /// whether it has errors where it never runs, if that's found out apart (see `generics::never_run`)
    pub(crate) checked: Option<crate::practice::Checked>,
}

impl TokenStream {
    /// Whether what's left out of the program, as only what never runs in it asks for that, has errors: begun to be found
    /// out beside what else is done, if there's anything (see `generics::never_run`). `windows` says what it's for.
    pub(crate) fn apart(&self, windows: bool) -> Option<crate::practice::Checked> {
        let generics = self.generics.clone().filter(|generics| generics.leaves_off())?;
        let (tokens, sources, modules, reading) = (self.tokens.clone(), self.sources.clone(), self.modules.clone(), self.reading.clone());
        Some(crate::practice::Checked::begin(move || {
            let mut generics = (*generics).clone();
            let library: Vec<bool> = sources.files.iter().map(|f| f.library).collect();
            let tokens = generics.left_out(&tokens, &|at| library.get(sources.file_at(at)) == Some(&true));
            super::parser::Parser::has_no_errors(
                TokenStream {
                    generics: Some(Arc::new(generics)),
                    runtime_abridged: true,
                    reading,
                    input: sources.text.clone(),
                    end: tokens.len().saturating_sub(1),
                    tokens: Arc::new(tokens),
                    next: 0,
                    errors: Vec::new(),
                    hit_unterminated_string: false,
                    sources,
                    modules,
                    checked: None,
                },
                windows,
            )
        }))
    }

    /// The next token and where it is; at the end, `Token::EOF` (repeatedly).
    pub fn next_token(&mut self) -> Tok {
        let Some((token, at)) = self.tokens.get(self.next) else { return (Token::EOF, Span::at(0)) };
        if self.next >= self.end {
            return (Token::EOF, *at);
        }
        self.next += 1;
        (token.clone(), *at)
    }

    /// Go past the item whose first token was the first of the last `given`: the next one is what's after it. If it's not a
    /// library's it's a function, and only gone past if it's easy to see where that ends: `fn name(...) -> type { ... }`.
    /// Whether it was.
    pub(crate) fn past_item(&mut self, given: usize, library: bool) -> bool {
        let Some(at) = self.next.checked_sub(given) else { return false };
        let tokens = &self.tokens[..self.end];
        if !library {
            let mut round = 0i32;
            let body = (at + 2..tokens.len()).find(|&i| {
                match tokens[i].0 {
                    Token::LParen | Token::LBracket => round += 1,
                    Token::RParen | Token::RBracket => round -= 1,
                    _ => {}
                }
                round == 0 && matches!(tokens[i].0, Token::LBrace | Token::Colon | Token::SemiColon)
            });
            if !body.is_some_and(|i| tokens[i].0 == Token::LBrace) {
                return false;
            }
        }
        let (after, _) = super::generics::item_end(tokens, at, &self.input, at);
        self.next = after.max(at + 1);
        true
    }

    /// Every token, the last being `Token::EOF`.
    pub fn tokens(&self) -> &[Tok] {
        &self.tokens
    }

    /// The stream to read to find what types the calls of generic functions without types are
    /// made with (see `Generics::probe`), if there are such calls.
    pub(crate) fn probe(&self) -> Option<TokenStream> {
        let generics = self.generics.as_ref()?;
        if !generics.open_calls(&self.tokens) && !generics.may_grow(&self.tokens) {
            return None;
        }
        // (the bodies the parser would step over: see `written_out`)
        let written_out = self.written_out();
        let tokens = generics.probe(&self.tokens, |at| written_out && self.sources.in_library(at));
        Some(TokenStream { end: tokens.len().saturating_sub(1), tokens: Arc::new(tokens), next: 0, errors: Vec::new(), ..self.clone() })
    }

    /// The same tokens, none of them taken.
    pub(crate) fn from_the_start(&self) -> TokenStream {
        TokenStream { next: 0, ..self.clone() }
    }

    /// Whether the libraries' functions needn't be read past what they take and give to find which copies of generics
    /// are used: theirs are written out (see `generics::WRITTEN_OUT`).
    pub(crate) fn written_out(&self) -> bool {
        self.sources.files.iter().all(|f| !f.library || super::generics::WRITTEN_OUT.contains(&f.name.as_str())) && !self.generics.as_ref().is_some_and(|g| g.has_operators())
    }

    /// The calls in `found` made calls of the copies for their types (see `Generics::resolve`),
    /// to be read again from the start. Whether anything changed.
    pub(crate) fn resolve(&mut self, found: &[(Name, usize, Name, Vec<Name>)], copies: &[Name]) -> bool {
        let Some(generics) = self.generics.as_mut() else { return false };
        if found.is_empty() && !copies.iter().any(|copy| generics.wants(copy)) {
            return false;
        }
        let changed = Arc::make_mut(generics).resolve(Arc::make_mut(&mut self.tokens), found, copies);
        if changed {
            self.next = 0;
            self.end = self.tokens.len().saturating_sub(1);
        }
        changed
    }
}

/// Preprocess the program file `name`, whose text is `text`; `path` is where it is, if it's a
/// file: the files it uses are looked for next to it (else in `options.dir`).
/// C's `static`, `inline` and `const` before a function (`static int add(int a) { ... }`, a
/// function of this file only; `const int *first(...)`, whose result points to read-only values)
/// are left out: every function is the program's own. Before a variable they stay.
fn drop_c_static(tokens: &mut Vec<Tok>) {
    if !crate::fast::any_at(tokens.len(), |i| matches!(&tokens[i].0, Token::Identifier(w) if matches!(w.as_str(), "static" | "inline" | "const"))) {
        return;
    }
    let word = |tokens: &[Tok], i: usize| matches!(tokens.get(i), Some((Token::Identifier(_), _)));
    let is = |tokens: &[Tok], i: usize, w: &str| matches!(tokens.get(i), Some((Token::Identifier(k), _)) if k == w);
    let (mut braces, mut parens) = (0usize, 0usize);
    let mut dropped = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i].0 {
            Token::LBrace => braces += 1,
            Token::RBrace => braces = braces.saturating_sub(1),
            Token::LParen => parens += 1,
            Token::RParen => parens = parens.saturating_sub(1),
            Token::Identifier(w) if matches!(w.as_str(), "static" | "inline" | "const") && braces == 0 && parens == 0 => {
                // `[static] [inline] [const] [struct] Type [*...] name (`
                let mut j = i;
                while is(tokens, j, "static") || is(tokens, j, "inline") || is(tokens, j, "const") {
                    j += 1;
                }
                let words_end = j;
                if is(tokens, j, "struct") {
                    j += 1;
                }
                if word(tokens, j) {
                    j += 1;
                    while matches!(tokens.get(j), Some((Token::Star, _))) {
                        j += 1;
                    }
                    if word(tokens, j) && matches!(tokens.get(j + 1), Some((Token::LParen, _))) {
                        dropped.extend(i..words_end);
                    }
                }
                i = words_end;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    if !dropped.is_empty() {
        let mut dropped = dropped.into_iter().peekable();
        let mut i = 0;
        tokens.retain(|_| {
            i += 1;
            dropped.next_if_eq(&(i - 1)).is_none()
        });
    }
}

/// The tokens of the runtime's text `text`, Surf's own and written its way: none of what `preprocess` looks for in a
/// program is in it (see the test `runtime::tests::the_runtime_has_no_errors`), so it isn't looked for, and the text
/// is read once.
pub(super) fn own(name: &str, text: &str) -> TokenStream {
    let options = Options::default();
    let mut p = Pre { root: options.dir.clone(), ..Pre::default() };
    let built_in: String = predefined(options.target).iter().map(|(n, v)| format!("#define {n} {v}\n")).collect();
    p.file("<built-in>", &built_in, &options.dir, None);
    let main = p.sources.add(name, text);
    p.sources.main = main;
    let (start, end) = (p.sources.files[main].start, p.sources.files[main].end);
    // (cut where a function starts, each part made tokens on a thread)
    let chars = &p.sources.text[..end];
    let threads = crate::fast::threads(end - start, 32_000);
    let mut cuts = vec![start];
    for k in 1..threads {
        let from = (start + (end - start) * k / threads).max(cuts[k - 1] + 1);
        cuts.push((from..end).find(|&i| chars[i - 1] == '\n' && chars[i..].starts_with(&['f', 'n', ' '])).unwrap_or(end));
    }
    cuts.push(end);
    let mut pieces = Vec::with_capacity(threads);
    for (tokens, errors, unterminated) in crate::fast::abreast(threads, |k| lexed(&chars[..cuts[k + 1]], cuts[k])) {
        pieces.push(tokens);
        p.errors.extend(errors);
        p.hit_unterminated_string |= unterminated;
    }
    p.out = crate::fast::joined(pieces, 1, |_, _| {});
    let eof = p.out.last().map_or(start, |(_, s)| s.end);
    p.out.push((Token::EOF, Span::at(eof)));
    TokenStream {
        checked: None,
        generics: None,
        runtime_abridged: false,
        reading: None,
        input: p.sources.text.clone(),
        end: p.out.len().saturating_sub(1),
        tokens: Arc::new(p.out),
        next: 0,
        errors: p.errors,
        hit_unterminated_string: p.hit_unterminated_string,
        sources: Arc::new(p.sources),
        modules: Arc::new(p.modules),
    }
}

/// The queues' file for a program none of whose queues has a most it holds: nothing in it asks whether one is full.
fn never_full() -> String {
    let blank = |text: &str, asks: &str| text.replace(asks, &" ".repeat(asks.len()));
    let text = blank(&blank(DEQUE, "if self.maxlen >= 0 && self.full_slow(true) { return; }"), "if self.maxlen >= 0 && self.full_slow(false) { return; }");
    text.replace("self.maxlen >= 0", "false           ")
}

/// Whether `token` says a queue has a most it holds.
fn bounds(token: &Token) -> bool {
    matches!(token, Token::Identifier(w) if w == "bounded" || w == "from_bounded")
}

/// Whether `token` is one of C's functions of `long long`s that Surf has itself.
fn c_long(token: &Token) -> bool {
    matches!(token, Token::Identifier(w) if matches!(w.as_str(), "strtoll" | "strtoull" | "atoll" | "llabs"))
}

/// Whether `word` is the name of a tuple's type, `Tuple2`.
fn tuple_name(word: &str) -> bool {
    word.strip_prefix("Tuple").is_some_and(|n| n.parse::<u8>().is_ok())
}

/// Whether `tokens` declare a type whose name is `such`.
fn declares(tokens: &[Tok], such: impl Fn(&str) -> bool) -> bool {
    let word = |t: &Tok| if let Token::Identifier(w) = &t.0 { Some(w.as_str()) } else { None };
    tokens.windows(2).any(|w| matches!(word(&w[0]), Some("struct" | "class" | "enum" | "type" | "union")) && word(&w[1]).is_some_and(&such))
}

/// Whether there's a list of texts among `tokens`, which are Surf's spellings by now.
fn lists_texts(tokens: &[Tok]) -> bool {
    tokens.windows(3).any(|w| {
        (is_word(&w[0].0, "List") || is_word(&w[0].0, "list"))
            && matches!(w[1].0, Token::Less | Token::LBracket)
            && matches!(&w[2].0, Token::Identifier(t) if matches!(t.as_str(), "string" | "str" | "String"))
    })
}

/// The tokens of Surf's libraries, for the compiler being built to have (see `libraries::lexed`).
pub fn library_tokens() -> Vec<u8> {
    let never_full = never_full();
    let texts = [
        ("texts.sf", TEXTS), ("bits.sf", BITS_FILE), ("random.sf", RANDOM_FILE), ("orders.sf", ORDERS), ("ordering.sf", ORDERING), ("result.sf", RESULT),
        ("search.sf", SEARCH), ("heap.sf", HEAP), ("deque.sf", DEQUE), ("deque.sf", &never_full), ("ranges.sf", RANGES), ("vectors.sf", VECTORS),
        ("args.sf", ARGS), ("clongs.sf", CLONGS), ("lists.sf", LISTS), ("arrays.sf", ARRAYS), ("maps.sf", MAPS), ("sets.sf", SETS), ("tuples.sf", TUPLES),
        ("complex.sf", COMPLEX), ("matrix.sf", MATRIX), ("threads.sf", THREADS), ("bignum.sf", BIGNUM), ("decimal.sf", DECIMAL), ("fraction.sf", FRACTION),
    ];
    let of_targets: HashSet<&str> = Target::ALL.iter().flat_map(|target| predefined(*target)).map(|(name, _)| name).collect();
    let read = texts.map(|(file, text)| {
        let chars: Vec<char> = text.chars().chain(['\n']).collect();
        let (tokens, errors, unterminated) = lexed(&chars, 0);
        assert!(errors.is_empty() && !unterminated, "a library has errors: {errors:?}");
        // (a directive, a macro of the target's, or an import: see `Pre::run`)
        let plain = |t: &Token| !matches!(t, Token::Directive(_) | Token::Dollar) && !matches!(t, Token::Identifier(name) if matches!(name.as_str(), "import" | "mod" | "use") || of_targets.contains(name.as_str()));
        let plain = tokens.iter().all(|(t, _)| plain(t));
        let signs = settled::signs_in(file, &tokens);
        super::libraries::lexed::Read { text, tokens, plain, signs }
    });
    super::libraries::lexed::made(&read, &super::runtime::names_math)
}

pub fn preprocess(name: &str, text: &str, path: Option<&Path>, options: &Options) -> TokenStream {
    let dir = path.and_then(Path::parent).map(Path::to_path_buf).filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(|| options.dir.clone());
    let mut p = Pre { root: dir.clone(), ..Pre::default() };
    // the names the target and the command line define, as files of `#define`s
    let built_in: String = predefined(options.target).iter().map(|(n, v)| format!("#define {n} {v}\n")).collect();
    p.file("<built-in>", &built_in, &dir, None);
    p.of_target = p.macros.clone();
    if !options.defines.is_empty() {
        let defines: String = options.defines.iter().map(|(n, v)| format!("#define {n} {v}\n")).collect();
        p.file("<command line>", &defines, &dir, None);
    }
    p.main_given = path.map(Path::to_path_buf);
    let main = p.file(name, text, &dir, p.main_given.clone());
    crate::fast::done("files read");
    p.sources.main = main;
    p.sources.files[main].library = false;
    // (a big program's own names take longer to look through than a few functions more to compile)
    const FEW: usize = 50_000;
    p.in_part = (!options.whole && p.out.len() < FEW).then(Default::default);
    // (from here on `p.out` is the program's own, as long as it can be: see `settled`)
    p.apart = true;
    p.theirs_in_part = true;
    drop_c_static(&mut p.out);
    // (a program with its own `set` or `Set` has no Python's sets: asked before the library's
    // files are added, some of which have a `set` or `Set` method: maps', JavaScript's `m.set`)
    let mut found = Found { kinds: 0, stale: true };
    let own_set = found.has(&p.out, SETTING) && p.out.windows(2).any(|w| {
        matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "fn" | "def" | "struct" | "class" | "enum" | "type" | "union")) && (is_word(&w[1].0, "set") || is_word(&w[1].0, "Set"))
    });
    // the end of the file is after its last token (or at its start)
    let eof = p.out.last().map_or(p.sources.files[main].start, |(_, s)| s.end);
    if found.has(&p.out, NEWS) {
        super::algorithms::new_of_type(&mut p.out);
    }
    // a program that asks something of a number's bits gets the file that's written in
    // (and one that uses random numbers theirs, which asks that too)
    let random = found.has(&p.out, RANDOM) && super::random::random(&mut p.out, &p.imports);
    if random {
        p.expect(&["random.sf"]);
    }
    if found.has(&p.out, BITS) && super::bits::bits(&mut p.out) || random {
        p.file("bits.sf", BITS_FILE, &dir, None);
    }
    if random {
        p.file("random.sf", RANDOM_FILE, &dir, None);
    }
    // a program that searches by halves, any language's way, gets the file those are written in
    let orders = if found.has(&p.out, ORDERED) { super::orders::orders(&mut p.out, &p.imports) } else { Default::default() };
    if orders.compares {
        p.file("orders.sf", ORDERS, &dir, None);
    }
    if orders.ordering {
        p.file("ordering.sf", ORDERING, &dir, None);
    }
    let (searches, gives) = if found.has(&p.out, SEARCHES) { super::algorithms::searches(&mut p.out, &p.imports) } else { (false, false) };
    if gives || found.has(&p.out, RESULTS) && super::algorithms::uses_result(&p.out) {
        p.file("result.sf", RESULT, &dir, None);
    }
    if found.has(&p.out, STD) {
        super::algorithms::std_written(&mut p.out);
    }
    // (C++'s functions that go from one place to another)
    let ranges = found.has(&p.out, STD) && super::algorithms::ranges(&mut p.out) || orders.ranges;
    if ranges {
        p.expect(&["ranges.sf", "vectors.sf"]);
    }
    if searches || ranges {
        p.file("search.sf", SEARCH, &dir, None);
    }
    if ranges {
        p.file("ranges.sf", RANGES, &dir, None);
    }
    if found.has(&p.out, STD) && super::algorithms::vectors(&mut p.out) || ranges {
        p.file("vectors.sf", VECTORS, &dir, None);
    }
    if found.has(&p.out, HEAPS) && super::algorithms::heaps(&mut p.out, &p.imports) {
        p.file("heap.sf", HEAP, &dir, None);
    }
    if found.has(&p.out, QUEUES) && super::algorithms::queues(&mut p.out, &p.imports) {
        // (no `maxlen` in the program: nothing asks whether a queue is full)
        let most = p.out.iter().any(|(t, _)| bounds(t));
        if most {
            crate::ready::without_queues();
        }
        let text = if most { std::borrow::Cow::from(DEQUE) } else { never_full().into() };
        p.file("deque.sf", &text, &dir, None);
    }
    found.stale = true;
    // a program that uses matrices gets the file they're written in (see `matrix.sf`), unless it
    // has a `Matrix` of its own; then one that uses complex numbers (as matrices do), theirs
    // (numpy's functions, made Surf's matrices' and vectors', see `numpy_spellings`)
    let (numpy, numpy_names) = (p.numpy.clone(), p.numpy_names.clone());
    numpy_spellings(&mut p.out, &numpy, &numpy_names, &mut p.errors);
    crate::fast::done("tokens: numpy");
    // a program that reads its arguments gets the file they're read in (see `args.sf`)
    let arguments = argument_spellings(&mut p.out);
    if arguments {
        p.file("args.sf", ARGS, &dir, None);
    }
    // (C's `strtoll` and its kin, unless the program has its own)
    let calls = |w: &[(Token, Span)]| c_long(&w[1].0) && w[2].0 == Token::LParen;
    if p.out.windows(3).any(|w| calls(w) && w[0].0 != Token::Dot) && !p.out.windows(3).any(|w| calls(w) && matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "fn" | "def" | "func" | "function" | "int" | "long"))) {
        p.file("clongs.sf", CLONGS, &dir, None);
    }
    found.stale = true;
    let matrices = found.has(&p.out, MATRICES);
    let own_matrix = matrices && declares(&p.out, |w| w == "Matrix");
    // (and vectors, numpy's 1-D arrays: a program's own `Vector` stays its own, matrices' named
    // apart from it)
    let own_vector = matrices && declares(&p.out, |w| w == "Vector");
    let uses = |p: &Pre, name: &str| p.out.iter().any(|(t, _)| is_word(t, name));
    if !own_matrix && (matrices && (uses(&p, "Matrix") || (!own_vector && uses(&p, "Vector"))) || !numpy.is_empty() || !numpy_names.is_empty()) {
        let text = if own_vector { MATRIX.replace("Vector<", "MatrixVector<") } else { MATRIX.to_string() };
        p.file("matrix.sf", &text, &dir, None);
        found.stale = true;
    }
    // a program that starts threads (or uses channels) gets the file they're started and waited for in
    let channels = found.run(&mut p.out, CHANNELS, channel_spellings);
    let parallel = found.run(&mut p.out, PARALLEL, parallel_spellings);
    if found.run(&mut p.out, THREADING, thread_spellings) || channels || parallel {
        p.file("threads.sf", THREADS, &dir, None);
        found.stale = true;
    }
    if found.run(&mut p.out, COMPLEXES, complex_spellings) || p.signs & settled::COMPLEX_NUMBERS != 0 && !own_complex(&p.out) {
        p.file("complex.sf", COMPLEX, &dir, None);
        found.stale = true;
    }
    let decimals = found.run(&mut p.out, DECIMALS, decimal_spellings);
    let fractions = found.run(&mut p.out, FRACTIONS, fraction_spellings);
    let go_big = p.go_big;
    let bignums = if go_big { bignum_spellings(&mut p.out, true) } else { found.run(&mut p.out, BIGNUMS, |tokens| bignum_spellings(tokens, false)) };
    if bignums || decimals || fractions {
        p.file("bignum.sf", BIGNUM, &dir, None);
        found.stale = true;
    }
    if decimals {
        p.file("decimal.sf", DECIMAL, &dir, None);
        found.stale = true;
    }
    if fractions {
        p.file("fraction.sf", FRACTION, &dir, None);
        found.stale = true;
    }
    found.stale = true;
    found.run(&mut p.out, STD, cpp_strings);
    found.run(&mut p.out, JAVA, java_method_references);
    found.run(&mut p.out, GO_PACKAGES, go_packages);
    let mut keyword_errors = found.run(&mut p.out, KEYWORDS, python_keywords);
    p.errors.append(&mut keyword_errors);
    crate::fast::done("tokens: threads to keywords");
    let collections = p.collections;
    // a program that uses maps gets the file they're written in (see `maps.sf`), before lists:
    // a map's keys and values are given as lists (unless it has a `Map` of its own)
    let own_map = found.has(&p.out, MAPPING) && declares(&p.out, |w| w == "Map");
    if !own_map && found.run(&mut p.out, MAPPING | BRACES, |tokens| map_spellings(tokens, collections)) {
        p.file("maps.sf", MAPS, &dir, None);
        found.stale = true;
    }
    // and one that uses sets the file they're written in (see `sets.sf`), before lists too
    if !own_set && (found.run(&mut p.out, SETTING | STD | BRACES, set_spellings) || p.signs & settled::SET != 0) {
        p.file("sets.sf", SETS, &dir, None);
        found.stale = true;
    }
    // a program that may write tuples gets the file they're written in (see `tuples.sf`), unless
    // it has a `TupleN` of its own
    let own_tuple = found.has(&p.out, TUPLE_NAMES) && declares(&p.out, tuple_name);
    if !own_tuple {
        found.run(&mut p.out, TUPLED | STD, tuple_spellings);
        let named = |t: &Token| matches!(t, Token::Identifier(w) if tuple_name(w));
        if p.signs & settled::TUPLE != 0 || super::tuples::may_tuple(&p.out) || found.has(&p.out, TUPLE_NAMES) && p.out.iter().any(|(t, _)| named(t)) {
            p.file("tuples.sf", TUPLES, &dir, None);
            found.stale = true;
        }
    }
    // a program that uses lists gets the file they're written in (see `lists.sf`)
    // (unless it has a `List` of its own; every language's way of writing a list is made `List<T>` first)
    let own = found.has(&p.out, LISTING) && declares(&p.out, |w| w == "List");
    if !own {
        let (tokens, any) = super::generics::list_spellings(std::mem::take(&mut p.out), p.signs & settled::LIST != 0);
        p.out = tokens;
        // a program that may call an array's function gets the file they're written in (see
        // `arrays.sf`), and lists if one may make a list (not the runtime: it has none of a
        // program's arrays, nor its lists)
        let (arrays, listing) = if name == super::runtime::FILE { (false, false) } else { may_use_arrays(&p.out) };
        let (arrays, listing) = (arrays || p.signs & settled::ARRAY != 0, listing || p.signs & settled::ARRAY_TO_LIST != 0);
        let texts = any && (lists_texts(&p.out) || p.signs & settled::LIST_OF_TEXTS != 0);
        if texts {
            p.expect(&["texts.sf"]);
        }
        if arrays {
            p.expect(&["arrays.sf"]);
        }
        if any || listing {
            p.file("lists.sf", LISTS, &dir, None);
        }
        if texts {
            p.file("texts.sf", TEXTS, &dir, None);
        }
        if arrays {
            p.file("arrays.sf", ARRAYS, &dir, None);
        }
    }
    p.together();
    crate::fast::done("tokens: maps, sets, tuples, lists");
    p.out.push((Token::EOF, Span::at(eof)));
    // (generics are written out here, a copy for each use: see `generics`)
    let library: Vec<bool> = p.sources.files.iter().map(|f| f.library).collect();
    // (of the libraries read in part, all that's there is wanted)
    let reading = p.in_part.take().filter(|r| r.in_part()).map(Arc::new);
    let in_part: Vec<bool> = p.sources.files.iter().map(|f| f.library && !(reading.is_some() && super::libraries::read_in_part(&f.name))).collect();
    // (what never runs in it is looked through for errors apart, with all it asks for: see `apart`)
    let off = if options.whole { Vec::new() } else { super::generics::never_run(&p.out, &|at| library.get(p.sources.file_at(at)) == Some(&true)) };
    let (tokens, mut generics) = super::generics::expand(p.out, &p.sources.text, options.whole, options.fast, off, &|at| library.get(p.sources.file_at(at)) == Some(&true), &|at| in_part.get(p.sources.file_at(at)) == Some(&true));
    if let Some(generics) = generics.as_mut() {
        p.errors.append(&mut generics.errors);
        generics.read_in_part(reading.clone());
    }
    let sources = Arc::new(p.sources);
    crate::fast::done("generics written out");
    TokenStream {
        checked: None,
        generics: generics.map(Arc::new),
        runtime_abridged: !options.whole,
        reading,
        input: sources.text.clone(),
        end: tokens.len().saturating_sub(1),
        tokens: Arc::new(tokens),
        next: 0,
        errors: p.errors,
        hit_unterminated_string: p.hit_unterminated_string,
        sources,
        modules: Arc::new(p.modules),
    }
}

// What a program's tokens have that the passes of `preprocess` look for (see `Found`): one bit each.
const CHANNELS: u32 = 1;
const PARALLEL: u32 = 1 << 1;
const THREADING: u32 = 1 << 2;
const COMPLEXES: u32 = 1 << 3;
const DECIMALS: u32 = 1 << 4;
const FRACTIONS: u32 = 1 << 5;
const BIGNUMS: u32 = 1 << 6;
const STD: u32 = 1 << 7;
const JAVA: u32 = 1 << 8;
const GO_PACKAGES: u32 = 1 << 9;
const KEYWORDS: u32 = 1 << 10;
const MAPPING: u32 = 1 << 11;
/// braces where a value goes: a set's or a map's values
const BRACES: u32 = 1 << 12;
const SETTING: u32 = 1 << 13;
const TUPLED: u32 = 1 << 14;
const TUPLE_NAMES: u32 = 1 << 15;
const MATRICES: u32 = 1 << 16;
const LISTING: u32 = 1 << 17;
/// searches by halves, see `algorithms.rs`
const SEARCHES: u32 = 1 << 18;
/// Rust's `Result`
const RESULTS: u32 = 1 << 19;
/// heaps, see `algorithms.rs`
const HEAPS: u32 = 1 << 20;
/// queues and stacks, see `algorithms.rs`
const QUEUES: u32 = 1 << 21;
const NEWS: u32 = 1 << 22;
/// sorts by an order of the program's own, and what compares two values
const ORDERED: u32 = 1 << 23;
/// what's asked of a number's bits, see `bits.rs`
const BITS: u32 = 1 << 24;
/// random numbers, see `random.rs`
const RANDOM: u32 = 1 << 25;

/// Which of the other languages' spellings a program's tokens may have, found in one look through
/// them: each pass that writes some of them Surf's way is run only if there's a word (or a number,
/// or brackets) it does something with. Most programs have next to none, and a big one is read
/// in a fraction of the time.
struct Found {
    kinds: u32,
    /// the tokens may have changed since
    stale: bool,
}

impl Found {
    /// Whether `tokens` may have any of `kinds`.
    fn has(&mut self, tokens: &[Tok], kinds: u32) -> bool {
        if self.stale {
            self.kinds = kinds_in(tokens);
            self.stale = false;
        }
        self.kinds & kinds != 0
    }

    /// `pass` run on `tokens` if they may have any of `kinds`; else what a pass that did nothing gives.
    fn run<T: Default>(&mut self, tokens: &mut Vec<Tok>, kinds: u32, pass: impl FnOnce(&mut Vec<Tok>) -> T) -> T {
        if !self.has(tokens, kinds) {
            return T::default();
        }
        self.stale = true;
        pass(tokens)
    }
}

/// The kinds of spellings `tokens` may have (see `Found`). A pass that looks for another word needs
/// it here too.
fn kinds_in(tokens: &[Tok]) -> u32 {
    crate::fast::runs(tokens.len(), |run| kinds_of_run(tokens, run)).into_iter().fold(0, |all, kinds| all | kinds)
}

/// The kinds `tokens[run]` may have.
fn kinds_of_run(tokens: &[Tok], run: std::ops::Range<usize>) -> u32 {
    let mut kinds = 0;
    let mut before = run.start.checked_sub(1).map_or(&Token::EOF, |last| &tokens[last].0);
    for (token, _) in &tokens[run] {
        match token {
            Token::Identifier(w) => kinds |= w.kinds(kinds_of),
            Token::NumberLiteral(text) => {
                if text.ends_with(['j', 'J']) {
                    kinds |= COMPLEXES;
                }
                if text.ends_with(['m', 'M']) {
                    kinds |= DECIMALS;
                }
                if text.bytes().any(|c| !c.is_ascii_digit()) && super::lexer::big_written(text) {
                    kinds |= BIGNUMS;
                }
            }
            Token::LParen if *before == Token::RBracket => kinds |= PARALLEL, // (a C++ lambda)
            Token::LBrace => {
                let value_goes = matches!(
                    before,
                    Token::Assign | Token::ColonAssign | Token::LParen | Token::Comma | Token::LBracket | Token::Pipe | Token::Ampersand | Token::Minus | Token::Caret
                        | Token::PipeAssign | Token::AmpersandAssign | Token::MinusAssign | Token::CaretAssign
                        | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual
                ) || is_word(before, "in")
                    || is_word(before, "return");
                if value_goes {
                    kinds |= BRACES;
                }
            }
            // (a generic's, which may have a tuple's type in it: `Set<(int, int)>`)
            Token::Less if matches!(before, Token::Identifier(w) if w.chars().next().is_some_and(char::is_uppercase) || matches!(w.as_str(), "vector" | "list" | "set" | "map" | "unordered_map" | "unordered_set" | "deque" | "optional")) => {
                kinds |= TUPLED;
            }
            Token::LBracket if is_word(before, "list") => kinds |= TUPLED,
            _ => {}
        }
        before = token;
    }
    kinds
}

/// The kinds of spellings the word `w` is in (see `Found`).
fn kinds_of(w: &str) -> u32 {
    match w {
        "queue" => CHANNELS | QUEUES,
        "chan" => CHANNELS,
        "deque" | "Deque" | "VecDeque" | "ArrayDeque" | "Queue" | "stack" | "Stack" | "LinkedList" => QUEUES,
        "mpsc" => CHANNELS | THREADING,
        "__sf_omp" | "par_iter" | "into_par_iter" | "par_iter_mut" | "ThreadPoolExecutor" | "ProcessPoolExecutor" | "multiprocessing" => PARALLEL,
        "std" => STD | PARALLEL | THREADING,
        "go" | "threading" | "thread" | "WaitGroup" | "PTHREAD_MUTEX_INITIALIZER" | "Lock" | "LockGuard" | "RLock" | "Mutex" | "RWMutex" | "Arc" | "Rc" | "sync" | "channel_sender" | "unwrap" | "expect" | "_Atomic" => THREADING,
        "complex" => COMPLEXES,
        "Decimal" | "decimal" | "MidpointRounding" => DECIMALS,
        "Fraction" | "Ratio" | "BigRational" | "Rational64" | "Rational32" => FRACTIONS,
        "big" => FRACTIONS | BIGNUMS,
        "BigInt" | "bigint" | "BigInteger" | "BigUint" | "Numerics" | "to_bigint" | "to_biguint" => BIGNUMS,
        "Integer" | "Long" | "Double" | "Math" => JAVA,
        "maps" => GO_PACKAGES,
        "slices" => GO_PACKAGES | ORDERED,
        "sort" | "sorted" => KEYWORDS | ORDERED,
        "move_to_end" | "popitem" | "min" | "max" => KEYWORDS,
        "sort_less" | "sorted_less" | "sort_down" | "sort_range" | "sort_by" | "sort_unstable" | "sort_unstable_by" | "sort_by_key" | "sort_unstable_by_key" | "sort_by_cached_key" | "toSorted" | "Sort" | "OrderBy" | "OrderByDescending" | "cmp" | "partial_cmp"
        | "total_cmp" | "compareTo" | "CompareTo" | "compare" | "Compare" | "Collections" | "Arrays" | "Array" | "dedup" | "dedup_by_key" | "retain" | "truncate" | "select_nth_unstable" | "drain" => ORDERED,
        "map" | "unordered_map" | "collections" | "Counter" | "most_common" | "dict" | "Dict" | "Map" | "defaultdict" | "OrderedDict" | "HashMap" | "BTreeMap" | "TreeMap" | "LinkedHashMap" | "Dictionary" | "SortedDictionary" | "forEach" => MAPPING,
        "set" | "Set" | "frozenset" | "itertools" | "HashSet" | "BTreeSet" | "TreeSet" | "LinkedHashSet" | "SortedSet" => SETTING,
        "Ordering" => THREADING | ORDERED,
        "tuple" => TUPLED,
        "Matrix" | "Vector" => MATRICES,
        "List" => LISTING,
        "bisect" | "bisect_left" | "bisect_right" | "insort" | "insort_left" | "insort_right" | "binary_search" | "binarySearch" | "BinarySearch" | "partition_point" | "lower_bound" | "upper_bound" | "Search"
        | "SearchInts" | "SearchStrings" | "SearchFloat64s" => SEARCHES,
        "Result" => RESULTS,
        "new" => NEWS,
        "heapq" | "heapify" | "heappush" | "heappop" | "heapreplace" | "heappushpop" | "nsmallest" | "nlargest" | "BinaryHeap" | "PriorityQueue" | "priority_queue" => HEAPS,
        _ if w.starts_with("Tuple") => TUPLED | TUPLE_NAMES,
        _ if ["atomic", "Atomic", "pthread_", "thrd_", "mtx_"].iter().any(|p| w.starts_with(p)) => THREADING,
        "random" => RANDOM,
        _ if super::bits::asks(w) => BITS,
        _ => 0,
    }
}

/// The program's arguments as each language reads them, made calls of `args.sf`'s functions: Python's `sys.argv`, Go's
/// `os.Args`, JavaScript's `process.argv`, Rust's `std::env::args()` (with `.skip(1)` and `.collect()`), and the
/// parameters of C's `main(int argc, char **argv)` and Java's `main(String[] args)`, made variables of it. (And how each
/// ends the program, `sys.exit(1)`: `exit(1)`.) Returns whether the program reads any.
fn argument_spellings(tokens: &mut Vec<Tok>) -> bool {
    let word = |tokens: &[Tok], i: usize, w: &str| tokens.get(i).is_some_and(|(t, _)| is_word(t, w));
    let is = |tokens: &[Tok], i: usize, t: Token| tokens.get(i).is_some_and(|(u, _)| *u == t);
    let maybe = crate::fast::any_at(tokens.len().saturating_sub(2), |i| match &tokens[i].0 {
        Token::Identifier(w) => match w.as_str() {
            "sys" | "os" => tokens[i + 1].0 == Token::Dot,
            "env" | "process" => matches!(tokens[i + 1].0, Token::ColonColon | Token::Dot),
            "main" => tokens[i + 1].0 == Token::LParen && tokens[i + 2].0 != Token::RParen,
            "Main" => tokens[i + 1].0 == Token::LParen,
            "std" => tokens[i + 1].0 == Token::ColonColon && is_word(&tokens[i + 2].0, "process"),
            _ => false,
        },
        _ => false,
    });
    let in_class = main_in_class(tokens);
    if !maybe && in_class.is_none() {
        return false;
    }
    let mut reads = false;
    // `.skip(1)` (Rust), `.slice(2)` (JavaScript) at `end`: the number, for `[1:]`, and where what follows is
    let part = |tokens: &[Tok], end: usize, method: &str| -> Option<(Vec<Tok>, usize)> {
        let (number @ Token::NumberLiteral(_), at) = tokens.get(end + 3).cloned()? else { return None };
        (is(tokens, end, Token::Dot) && word(tokens, end + 1, method) && is(tokens, end + 2, Token::LParen) && is(tokens, end + 4, Token::RParen))
            .then(|| (vec![(Token::LBracket, at), (number, at), (Token::Colon, at), (Token::RBracket, at)], end + 5))
    };
    // (C#'s `Main`, where the program has no `main`)
    let sharp = !tokens.windows(2).any(|w| is_word(&w[0].0, "main") && w[1].0 == Token::LParen);
    let call = |name: &str, at: Span| vec![(Token::Identifier(name.into()), at), (Token::LParen, at), (Token::RParen, at)];
    // (a program's own variable, struct or module named so)
    let own = |tokens: &[Tok], name: &str| tokens.windows(2).any(|w| matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "let" | "var" | "const" | "struct" | "class" | "fn" | "mut" | "mod")) && is_word(&w[1].0, name));
    let free: Vec<&str> = ["sys", "os", "process", "env"].into_iter().filter(|name| !own(tokens, name)).collect();
    let mut i = 0;
    while i + 2 < tokens.len() {
        let before = i.checked_sub(1).map(|k| tokens[k].0.clone());
        let Token::Identifier(mut name) = tokens[i].0.clone() else {
            i += 1;
            continue;
        };
        if name == "Main" && sharp && tokens[i + 1].0 == Token::LParen && matches!(&before, Some(Token::Identifier(w)) if w == "void" || w == "int") {
            name = ("main").into();
            tokens[i].0 = Token::Identifier(name.clone());
        }
        if matches!(before, Some(Token::Dot | Token::ColonColon)) || name != "std" && name != "main" && !free.contains(&name.as_str()) {
            i += 1;
            continue;
        }
        let at = tokens[i].1;
        if tokens[i + 1].0 == Token::Dot {
            let read = match (name.as_str(), &tokens[i + 2].0) {
                ("sys", Token::Identifier(w)) if w == "argv" => Some("__sf_argv"),
                ("os", Token::Identifier(w)) if w == "Args" => Some("__sf_argv"),
                ("process", Token::Identifier(w)) if w == "argv" => Some("__sf_argv_js"),
                ("sys" | "process", Token::Identifier(w)) if w == "exit" && is(tokens, i + 3, Token::LParen) => {
                    tokens.drain(i..i + 2);
                    None
                }
                ("os", Token::Identifier(w)) if w == "Exit" && is(tokens, i + 3, Token::LParen) => {
                    tokens.splice(i..i + 3, [(Token::Identifier(("exit").into()), at)]);
                    None
                }
                _ => None,
            };
            if let Some(read) = read {
                let span = Span::new(at.start, tokens[i + 2].1.end);
                let mut read = call(read, span);
                let mut end = i + 3;
                if let Some((more, after)) = part(tokens, end, "slice") {
                    read.extend(more);
                    end = after;
                }
                tokens.splice(i..end, read);
                reads = true;
            }
        } else if tokens[i + 1].0 == Token::ColonColon {
            // `std::process::exit(1)`, `process::exit(1)`; `std::env::args()`, `env::args()`
            let k = if name == "std" { i + 2 } else { i };
            if word(tokens, k, "process") && is(tokens, k + 1, Token::ColonColon) && word(tokens, k + 2, "exit") && is(tokens, k + 3, Token::LParen) {
                tokens.drain(i..k + 2);
            } else if word(tokens, k, "env") && is(tokens, k + 1, Token::ColonColon) && word(tokens, k + 2, "args") && is(tokens, k + 3, Token::LParen) && is(tokens, k + 4, Token::RParen) {
                let span = Span::new(at.start, tokens[k + 4].1.end);
                let mut read = call("__sf_argv", span);
                let mut end = k + 5;
                if let Some((more, after)) = part(tokens, end, "skip") {
                    read.extend(more);
                    end = after;
                }
                // (`.collect()`, `.collect::<Vec<String>>()`: it's a list already)
                if is(tokens, end, Token::Dot) && word(tokens, end + 1, "collect") {
                    let mut close = end + 2;
                    if is(tokens, close, Token::ColonColon) {
                        while close < tokens.len() && !matches!(tokens[close].0, Token::LParen | Token::SemiColon) {
                            close += 1;
                        }
                    }
                    if is(tokens, close, Token::LParen) && is(tokens, close + 1, Token::RParen) {
                        end = close + 2;
                    }
                }
                tokens.splice(i..end, read);
                reads = true;
            }
        } else if name == "main" && tokens[i + 1].0 == Token::LParen {
            reads |= main_parameters(tokens, i);
        }
        i += 1;
    }
    // (Java's and C#'s, in a class: the program's calls it)
    if let Some((class, returns, at)) = in_class {
        let word = |w: &str| (Token::Identifier(w.into()), at);
        let mark = |t: Token| (t, at);
        tokens.extend([word("fn"), word("main"), mark(Token::LParen), mark(Token::RParen)]);
        if returns {
            tokens.extend([mark(Token::Arrow), word("int")]);
        }
        tokens.push(mark(Token::LBrace));
        if returns {
            tokens.push(word("return"));
        }
        tokens.extend([word(&class), mark(Token::Dot), word("main"), mark(Token::LParen), mark(Token::RParen), mark(Token::SemiColon), mark(Token::RBrace)]);
    }
    reads
}

/// The class that has the program's `static void main(...)` (Java; C#'s `Main`), if no function outside one is called
/// that: its name, whether its `main` returns a number, and where that's written.
fn main_in_class(tokens: &[Tok]) -> Option<(Name, bool, Span)> {
    let is_main = |k: usize| (is_word(&tokens[k].0, "main") || is_word(&tokens[k].0, "Main")) && tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::LParen);
    let named = crate::fast::any_at(tokens.len(), |k| k > 1 && is_main(k) && (is_word(&tokens[k - 2].0, "static") || is_word(&tokens[k - 2].0, "async")));
    if !named {
        return None;
    }
    let mut depth = 0i32;
    let mut class = None;
    let mut found = None;
    for k in 0..tokens.len() {
        match &tokens[k].0 {
            Token::LBrace => depth += 1,
            Token::RBrace => depth -= 1,
            Token::Identifier(w) if w == "class" && depth == 0 => {
                class = match tokens.get(k + 1) {
                    Some((Token::Identifier(name), _)) => Some(name.clone()),
                    _ => None,
                }
            }
            Token::Identifier(_) if k > 1 && is_main(k) => match (depth, &class) {
                (0, _) => return None,
                (1, Some(class)) if found.is_none() && is_word(&tokens[k - 2].0, "static") => found = Some((class.clone(), is_word(&tokens[k - 1].0, "int"), tokens[k].1)),
                _ => {}
            },
            _ => {}
        }
    }
    found
}

/// The parameters of the `main` at `i`, if it's defined there with some, made variables its body starts with: a
/// program's `main` is given none on Windows. Returns whether its body uses any.
fn main_parameters(tokens: &mut Vec<Tok>, i: usize) -> bool {
    let mut depth = 0i32;
    let Some(close) = (i + 1..tokens.len()).find(|&k| {
        match tokens[k].0 {
            Token::LParen | Token::LBracket => depth += 1,
            Token::RParen | Token::RBracket => depth -= 1,
            _ => {}
        }
        depth == 0
    }) else {
        return false;
    };
    let given: Vec<Tok> = tokens[i + 2..close].to_vec();
    if given.is_empty() || given.len() == 1 && is_word(&given[0].0, "void") {
        return false;
    }
    // (its body: after `-> int`, or nothing)
    let Some(open) = (close + 1..tokens.len().min(close + 8)).find(|&k| matches!(tokens[k].0, Token::LBrace | Token::SemiColon)).filter(|&k| tokens[k].0 == Token::LBrace) else { return false };
    let named = |part: &[Tok]| -> Option<Tok> {
        let colon = part.iter().position(|(t, _)| *t == Token::Colon);
        let end = colon.or_else(|| part.iter().position(|(t, _)| *t == Token::LBracket && part.last().is_some_and(|(t, _)| *t == Token::RBracket))).unwrap_or(part.len());
        part[..end].iter().rev().find(|(t, _)| matches!(t, Token::Identifier(_))).cloned()
    };
    let parts: Vec<&[Tok]> = given.split(|(t, _)| *t == Token::Comma).collect();
    let pointers = |part: &[Tok]| part.iter().any(|(t, _)| *t == Token::Colon) && part.iter().any(|(t, _)| matches!(t, Token::Star));
    let made: Vec<(Option<Tok>, &str)> = match &parts[..] {
        [all] => vec![(named(all), if pointers(all) { "__sf_argv_c" } else { "__sf_argv_rest" })],
        [count, texts] => vec![(named(count), "__sf_argc"), (named(texts), if pointers(texts) { "__sf_argv_c" } else { "__sf_argv" })],
        _ => return false,
    };
    let mut depth = 0i32;
    let end = (open..tokens.len())
        .find(|&k| {
            match tokens[k].0 {
                Token::LBrace => depth += 1,
                Token::RBrace => depth -= 1,
                _ => {}
            }
            depth == 0
        })
        .unwrap_or(tokens.len());
    let mut first = Vec::new();
    for (name, function) in made {
        let Some((Token::Identifier(name), at)) = name else { continue };
        // (one the body has no use for isn't worked out)
        if tokens[open..end].iter().any(|(t, _)| is_word(t, &name)) {
            let text = |w: &str| (Token::Identifier(w.into()), at);
            first.extend([text("let"), text(&name), (Token::Assign, at), text(function), (Token::LParen, at), (Token::RParen, at), (Token::SemiColon, at)]);
        }
    }
    let reads = !first.is_empty();
    tokens.splice(open + 1..open + 1, first);
    tokens.drain(i + 2..close);
    reads
}

/// Whether a program may call one of an array's functions (see `arrays.sf`): a method by one of
/// their names (`a.reverse()`), or `x in a` (not a `for` loop's `in`); and whether one that makes
/// a list of an array's values (`a[1:3]`, `a.map(f)`), which needs lists.
fn may_use_arrays(tokens: &[Tok]) -> (bool, bool) {
    const METHODS: [&str; 16] = ["contains", "includes", "index", "indexOf", "count", "first", "last", "reverse", "fill", "swap", "rotate_left", "rotate_right", "sort", "sort_by_key", "any", "all"];
    const LISTING: [&str; 12] = ["slice", "to_vec", "iter", "into_iter", "map", "filter", "some", "every", "forEach", "windows", "chunks", "join"];
    // (whether any `n` tokens after one another are what `is` says)
    fn any(tokens: &[Tok], n: usize, is: impl Fn(&[Tok]) -> bool + Sync) -> bool {
        crate::fast::any_at((tokens.len() + 1).saturating_sub(n), |i| is(&tokens[i..i + n]))
    }
    let named = |names: &[&str]| any(tokens, 3, |w| w[0].0 == Token::Dot && matches!(&w[1].0, Token::Identifier(m) if names.contains(&m.as_str())) && w[2].0 == Token::LParen);
    let (method, listing) = (named(&METHODS), named(&LISTING));
    // (a part of one: `a[1:3]`, `a[1..3]`, an index followed by `:` or `..` in its brackets)
    let part = crate::fast::any_at(tokens.len().saturating_sub(1), |i| {
        let w = &tokens[i..i + 2];
        matches!(w[0].0, Token::Identifier(_) | Token::RBracket | Token::RParen) && w[1].0 == Token::LBracket && {
            let mut depth = 0i32;
            let mut found = false;
            // (`a[c ? 1 : 2]`: a choice's `:`)
            let mut chosen = false;
            for (t, _) in &tokens[i + 1..] {
                match t {
                    Token::LBracket | Token::LParen | Token::LBrace => depth += 1,
                    Token::RBracket | Token::RParen | Token::RBrace => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    Token::Question if depth == 1 => chosen = true,
                    Token::Colon if depth == 1 && !chosen => found = true,
                    Token::DotDot | Token::DotDotEq if depth == 1 => found = true,
                    _ => {}
                }
            }
            found
        }
    });
    // (and Python's functions of one: `reversed(a)`, `list(a)`; and those sorting by a key,
    // which sort as an array's `sort_by_key` does, see `python_keywords`)
    let function = any(tokens, 2, |w| {
        matches!(&w[0].0, Token::Identifier(f) if matches!(f.as_str(), "reversed" | "list" | "sorted_by" | "sorted_by_desc" | "sort_by_key_desc")) && w[1].0 == Token::LParen
    });
    // (a `for` loop's `in` comes after `for` and the names it gives: `for (x, y) in`, `for i, x in`)
    let looping = |at: usize| {
        let mut k = at;
        while k > 0 {
            k -= 1;
            match &tokens[k].0 {
                Token::Identifier(w) if w == "for" || w == "foreach" => return true,
                Token::Identifier(_) | Token::Comma | Token::LParen | Token::RParen | Token::Ampersand | Token::Star => {}
                _ => return false,
            }
        }
        false
    };
    // (and two arrays put together, `a + b`: names declared as arrays, `a: [int; 3]`, `a = [1, 2]`,
    // C's `int a[3]`, on both sides of a `+`)
    const C_TYPES: [&str; 20] = ["int", "char", "float", "double", "long", "short", "unsigned", "bool", "u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "usize", "size_t", "string", "String"];
    let arrays = crate::fast::runs(tokens.len().saturating_sub(2), |run| {
        let mut arrays: Vec<&str> = Vec::new();
        for k in run {
            let w = &tokens[k..k + 3];
            if let Token::Identifier(name) = &w[0].0 {
                let declared = matches!((&w[1].0, &w[2].0), (Token::Colon | Token::Assign, Token::LBracket))
                    || (w[1].0 == Token::LBracket && k > 0 && matches!(&tokens[k - 1].0, Token::Identifier(t) if C_TYPES.contains(&t.as_str())));
                if declared {
                    arrays.push(name.as_str());
                }
            }
        }
        arrays
    });
    let arrays: HashSet<&str> = arrays.into_iter().flatten().collect();
    let joined = !arrays.is_empty()
        && any(tokens, 3, |w| w[1].0 == Token::Plus && matches!((&w[0].0, &w[2].0), (Token::Identifier(a), Token::Identifier(b)) if arrays.contains(a.as_str()) && arrays.contains(b.as_str())));
    let lists = listing || part || function || joined;
    (lists || method || crate::fast::any_at(tokens.len(), |i| is_word(&tokens[i].0, "in") && !looping(i)), lists)
}

/// Go's `maps` and `slices` packages, made what Surf's maps and lists do (unless the program names
/// something `maps` or `slices` itself): `maps.Keys(m)` is `(m).keys()`, `maps.Values(m)`
/// `(m).values()`, `maps.Clone(m)` `(m).copy()`, `maps.Copy(dst, src)` `(dst).update(src)`,
/// `maps.DeleteFunc(m, f)` `(m).delete_func(f)`, `maps.Equal(a, b)` `(a) == (b)`; `slices.Sorted(xs)`
/// `sorted(xs)`, `slices.Sort(s)` `(s).sort()`, `slices.Reverse(s)` `(s).reverse()`,
/// `slices.Contains(s, x)` `(x) in (s)`, `slices.Index(s, x)` `(s).index(x)`, `slices.Max(s)`
/// `max(s)`, `slices.Min(s)` `min(s)`, `slices.Equal(a, b)` `(a) == (b)`.
fn go_packages(tokens: &mut Vec<Tok>) {
    let named = |tokens: &[Tok], package: &str| {
        tokens.windows(2).any(|w| (is_word(&w[0].0, package) && matches!(w[1].0, Token::ColonAssign | Token::Assign | Token::Colon)) || (matches!(&w[0].0, Token::Identifier(k) if k == "let" || k == "var") && is_word(&w[1].0, package)))
    };
    let (maps, slices) = (!named(tokens, "maps"), !named(tokens, "slices"));
    let mut i = 0;
    while i + 3 < tokens.len() {
        let package = match &tokens[i].0 {
            Token::Identifier(p) if (p == "maps" && maps) || (p == "slices" && slices) => p.clone(),
            _ => {
                i += 1;
                continue;
            }
        };
        let Token::Identifier(function) = tokens[i + 2].0.clone() else {
            i += 1;
            continue;
        };
        if tokens[i + 1].0 != Token::Dot || tokens[i + 3].0 != Token::LParen || (i > 0 && tokens[i - 1].0 == Token::Dot) {
            i += 1;
            continue;
        }
        // (the call's values, each a run of tokens)
        let mut depth = 0i32;
        let mut close = None;
        let mut args: Vec<Vec<Tok>> = vec![Vec::new()];
        for k in i + 3..tokens.len() {
            match tokens[k].0 {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(k);
                        break;
                    }
                }
                Token::Comma if depth == 1 => {
                    args.push(Vec::new());
                    continue;
                }
                _ => {}
            }
            if k > i + 3 {
                args.last_mut().unwrap().push(tokens[k].clone());
            }
        }
        let Some(close) = close else { break };
        // (from where the call starts to where it ends: the spans its values' are among)
        let (at, end) = (tokens[i].1, tokens[close].1);
        let group = |part: &[Tok]| {
            let mut out = vec![(Token::LParen, at)];
            out.extend(part.iter().cloned());
            out.push((Token::RParen, end));
            out
        };
        let method = |receiver: &[Tok], name: &str, rest: &[Vec<Tok>]| {
            let mut out = group(receiver);
            out.extend([(Token::Dot, at), (Token::Identifier(name.into()), at), (Token::LParen, at)]);
            for (n, part) in rest.iter().enumerate() {
                if n > 0 {
                    out.push((Token::Comma, at));
                }
                out.extend(part.iter().cloned());
            }
            out.push((Token::RParen, end));
            out
        };
        let call = |name: &str, part: &[Tok]| {
            let mut out = vec![(Token::Identifier(name.into()), at), (Token::LParen, at)];
            out.extend(part.iter().cloned());
            out.push((Token::RParen, end));
            out
        };
        let between = |a: &[Tok], op: Token, b: &[Tok]| {
            let mut out = vec![(Token::LParen, at)];
            out.extend(group(a));
            out.push((op, at));
            out.extend(group(b));
            out.push((Token::RParen, end));
            out
        };
        let made = match (package.as_str(), function.as_str(), &args[..]) {
            ("maps", "Keys", [m]) => method(m, "keys", &[]),
            ("maps", "Values", [m]) => method(m, "values", &[]),
            ("maps", "Clone", [m]) => method(m, "copy", &[]),
            ("maps", "Copy", [dst, src]) => method(dst, "update", &[src.clone()]),
            ("maps", "DeleteFunc", [m, f]) => method(m, "delete_func", &[f.clone()]),
            ("maps" | "slices", "Equal", [a, b]) => between(a, Token::EqualEqual, b),
            ("slices", "Sorted", [xs]) => call("sorted", xs),
            ("slices", "Max", [xs]) => call("max", xs),
            ("slices", "Min", [xs]) => call("min", xs),
            ("slices", "Sort", [s]) => method(s, "sort", &[]),
            ("slices", "Reverse", [s]) => method(s, "reverse", &[]),
            ("slices", "Index", [s, x]) => method(s, "index", &[x.clone()]),
            ("slices", "Contains", [s, x]) => {
                let mut out = vec![(Token::LParen, at)];
                out.extend(group(x));
                out.push((Token::Identifier(("in").into()), at));
                out.extend(group(s));
                out.push((Token::RParen, end));
                out
            }
            _ => {
                i += 1;
                continue;
            }
        };
        tokens.splice(i..close + 1, made);
        i += 1;
    }
}

/// numpy's functions, where the program imports numpy (`import numpy as np`: `aliases` are the
/// names it's imported as; `names` those imported alone, `from numpy import zeros`), made Surf's
/// matrices and vectors (see `matrix.sf`):
/// - `np.array([[1, 2], [3, 4]])` a matrix and `np.array([1, 2])` a vector, of the type of the
///   values (or `dtype=`); `np.array(xs)` of a list (or a list of lists) the same;
/// - `np.zeros(n)`, `np.zeros((r, c))` (floats, unless `dtype=`), `ones`, `empty`, `full`, `eye`,
///   `identity`, `arange`, `linspace`;
/// - `np.dot(a, b)` and `np.matmul(a, b)` are `a @ b`; `np.sum(x)`, `mean`, `min`, ... and
///   `np.linalg.det(m)`, `inv`, `solve`, ... Surf's functions of matrices; `np.pi`, `np.e`;
/// - and a matrix's or a vector's `x.reshape((r, c))` is `x.reshape(r, c)`, `x.reshape(n)` (or
///   `-1`) a vector, `x.reshape1(n)`.
///
/// Arrays of more than two dimensions are an error: Surf's have one or two.
fn numpy_spellings(tokens: &mut Vec<Tok>, aliases: &[Name], names: &[Name], errors: &mut Vec<Diagnostic>) {
    if aliases.is_empty() && names.is_empty() {
        return;
    }
    // (the parts of the brackets opened at `open`, split at their commas, and where they close)
    fn parts(tokens: &[Tok], open: usize) -> Option<(Vec<Vec<Tok>>, usize)> {
        let mut depth = 0i32;
        let mut out: Vec<Vec<Tok>> = vec![Vec::new()];
        for k in open..tokens.len() {
            match tokens[k].0 {
                Token::LParen | Token::LBracket | Token::LBrace => {
                    depth += 1;
                    if depth == 1 {
                        continue;
                    }
                }
                Token::RParen | Token::RBracket | Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        if out.last().is_some_and(|p| p.is_empty()) {
                            out.pop();
                        }
                        return Some((out, k));
                    }
                }
                Token::Comma if depth == 1 => {
                    out.push(Vec::new());
                    continue;
                }
                _ => {}
            }
            out.last_mut()?.push(tokens[k].clone());
        }
        None
    }
    // (a part that's brackets alone, `(a, b)` or `[a, b]`: its parts)
    fn bracketed(part: &[Tok]) -> Option<Vec<Vec<Tok>>> {
        if !matches!(part.first().map(|t| &t.0), Some(Token::LParen | Token::LBracket)) {
            return None;
        }
        let (inner, close) = parts(part, 0)?;
        (close == part.len() - 1).then_some(inner)
    }
    // (Surf's type for numpy's `dtype=`)
    fn dtype(value: &[Tok]) -> Option<&'static str> {
        let name = match value.last().map(|t| &t.0) {
            Some(Token::Identifier(n)) | Some(Token::StringLiteral(n)) => n.as_str(),
            _ => return None,
        };
        match name {
            "float" | "float64" | "float32" | "double" | "float_" => Some("float"),
            "int" | "int64" | "int32" | "int_" | "intp" | "long" => Some("int"),
            "bool" | "bool_" => Some("bool"),
            "complex" | "complex128" | "complex64" | "complex_" => Some("complex"),
            _ => None,
        }
    }
    let mut i = 0;
    while i < tokens.len() {
        let at = tokens[i].1;
        let after_dot = i > 0 && tokens[i - 1].0 == Token::Dot;
        // `np.name`, `np.linalg.name`, or a name imported alone
        let head = match &tokens[i].0 {
            Token::Identifier(a) if aliases.contains(a) && !after_dot && tokens.get(i + 1).is_some_and(|t| t.0 == Token::Dot) => {
                match (tokens.get(i + 2).map(|t| &t.0), tokens.get(i + 3).map(|t| &t.0), tokens.get(i + 4).map(|t| &t.0)) {
                    (Some(Token::Identifier(l)), Some(Token::Dot), Some(Token::Identifier(f))) if l == "linalg" => Some((Name::from(format!("linalg.{f}")), i + 5)),
                    (Some(Token::Identifier(f)), ..) => Some((f.clone(), i + 3)),
                    _ => None,
                }
            }
            // (not a method's name, `Vector<float>::zeros(3)`, which a name imported alone is made)
            Token::Identifier(f)
                if names.contains(f)
                    && !after_dot
                    && !(i > 0 && tokens[i - 1].0 == Token::ColonColon)
                    && tokens.get(i + 1).is_some_and(|t| t.0 == Token::LParen)
                    && !(i > 0 && matches!(&tokens[i - 1].0, Token::Identifier(k) if matches!(k.as_str(), "fn" | "def"))) =>
            {
                Some((f.clone(), i + 1))
            }
            _ => None,
        };
        let id = |s: &str| (Token::Identifier(s.into()), at);
        let number = |n: &str| (Token::NumberLiteral(n.into()), at);
        // `x.reshape((r, c))` and `x.reshape(n)`
        // a reduction as a method with an axis, `keepdims=` or `ddof=` (`m.sum(axis=0)`,
        // `m.mean(1)`, `v.std(ddof=1)`): the function for it (see `numpy_reduction`)
        if head.is_none()
            && tokens[i].0 == Token::Dot
            && let Some(Token::Identifier(name)) = tokens.get(i + 1).map(|t| &t.0)
            && NUMPY_REDUCTIONS.contains(&name.as_str())
            && tokens.get(i + 2).is_some_and(|t| t.0 == Token::LParen)
            && let Some((args, close)) = parts(tokens, i + 2)
            && !args.is_empty()
        {
            let name = name.clone();
            match numpy_reduction(&name, &args, tokens[i + 1].1, tokens[close].1) {
                Ok(Some(made)) => {
                    tokens.splice(i + 1..close + 1, made);
                }
                Ok(None) => {}
                Err(e) => errors.push(e),
            }
            i += 1;
            continue;
        }
        if head.is_none() && tokens[i].0 == Token::Dot && is_word(&tokens.get(i + 1).map_or(Token::EOF, |t| t.0.clone()), "reshape") && tokens.get(i + 2).is_some_and(|t| t.0 == Token::LParen) {
            if let Some((args, close)) = parts(tokens, i + 2) {
                // (a closing bracket where the call's closes: the call's values are within it)
                let end = tokens[close].1;
                let t = |token: Token| {
                    let span = if matches!(token, Token::RParen | Token::RBracket) { end } else { at };
                    (token, span)
                };
                if let [only] = &args[..] {
                    let made: Vec<Tok> = match bracketed(only) {
                        Some(sides) if sides.len() == 2 => {
                            let mut out = vec![t(Token::Dot), id("reshape"), t(Token::LParen)];
                            out.extend(sides[0].iter().cloned());
                            out.push(t(Token::Comma));
                            out.extend(sides[1].iter().cloned());
                            out.push(t(Token::RParen));
                            out
                        }
                        Some(sides) if sides.len() == 1 => [t(Token::Dot), id("reshape1"), t(Token::LParen)].into_iter().chain(sides[0].iter().cloned()).chain([t(Token::RParen)]).collect(),
                        Some(_) => Vec::new(),
                        None => [t(Token::Dot), id("reshape1"), t(Token::LParen)].into_iter().chain(only.iter().cloned()).chain([t(Token::RParen)]).collect(),
                    };
                    if !made.is_empty() {
                        tokens.splice(i..close + 1, made);
                    }
                }
            }
            i += 1;
            continue;
        }
        let Some((function, next)) = head else {
            i += 1;
            continue;
        };
        // (numbers: `np.pi`, `np.e`)
        if tokens.get(next).is_none_or(|t| t.0 != Token::LParen) {
            let value = match function.as_str() {
                "pi" => Some("3.141592653589793"),
                "e" => Some("2.718281828459045"),
                _ => None,
            };
            if let Some(value) = value {
                tokens.splice(i..next, [number(value)]);
            }
            i += 1;
            continue;
        }
        let Some((all, close)) = parts(tokens, next) else { break };
        // (a closing bracket where the call's closes: the call's values are within it)
        let end = tokens[close].1;
        let t = |token: Token| {
            let span = if matches!(token, Token::RParen | Token::RBracket) { end } else { at };
            (token, span)
        };
        // (the values given, and those given by name: `dtype=float`)
        let mut args: Vec<Vec<Tok>> = Vec::new();
        let mut named: Vec<(Name, Vec<Tok>)> = Vec::new();
        for part in all {
            match (part.first().map(|t| &t.0), part.get(1).map(|t| &t.0)) {
                (Some(Token::Identifier(k)), Some(Token::Assign)) => named.push((k.clone(), part[2..].to_vec())),
                _ => args.push(part),
            }
        }
        let keyword = |name: &str| named.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
        let kind = keyword("dtype").map(|v| dtype(&v).ok_or(v));
        let kind = match kind {
            Some(Err(v)) => {
                let text: Vec<Name> = v.iter().map(|t| match &t.0 { Token::Identifier(n) | Token::NumberLiteral(n) | Token::StringLiteral(n) => n.clone(), other => other.symbol().into() }).collect();
                errors.push(Diagnostic::error(format!("numpy's dtype `{}` isn't one Surf has", text.join(""))).label(at, "here").help("a matrix or a vector holds bools, ints, floats or complex numbers: `dtype=bool`, `int`, `float` or `complex`"));
                i += 1;
                continue;
            }
            Some(Ok(k)) => Some(k),
            None => None,
        };
        let joined = |list: &[Vec<Tok>]| -> Vec<Tok> {
            let mut out = Vec::new();
            for (n, part) in list.iter().enumerate() {
                if n > 0 {
                    out.push(t(Token::Comma));
                }
                out.extend(part.iter().cloned());
            }
            out
        };
        let call = |name: &str, list: &[Vec<Tok>]| -> Vec<Tok> { [id(name), t(Token::LParen)].into_iter().chain(joined(list)).chain([t(Token::RParen)]).collect() };
        // (`Matrix<float>::zeros(...)`)
        let made_by = |strukt: &str, ty: &str, method: &str, list: &[Vec<Tok>]| -> Vec<Tok> {
            [id(strukt), t(Token::Less), id(ty), t(Token::Greater), t(Token::ColonColon), id(method), t(Token::LParen)].into_iter().chain(joined(list)).chain([t(Token::RParen)]).collect()
        };
        // (`np.sum(x)` is `(x).sum()`: the matrix's, not a function of the program's named so)
        let method_of = |name: &str, list: &[Vec<Tok>]| -> Option<Vec<Tok>> {
            let (first, rest) = list.split_first()?;
            let mut out: Vec<Tok> = [t(Token::LParen)].into_iter().chain(first.iter().cloned()).chain([t(Token::RParen), t(Token::Dot), id(name), t(Token::LParen)]).collect();
            out.extend(joined(rest));
            out.push(t(Token::RParen));
            Some(out)
        };
        // (`np.sum(x, axis=0)` is `(x).sum(axis=0)`: the keywords go with it)
        let method_with = |name: &str, list: &[Vec<Tok>]| -> Option<Vec<Tok>> {
            let mut out = method_of(name, list)?;
            let close = out.pop()?;
            for (n, (k, v)) in named.iter().enumerate() {
                if n > 0 || list.len() > 1 {
                    out.push(t(Token::Comma));
                }
                out.extend([id(k), t(Token::Assign)]);
                out.extend(v.iter().cloned());
            }
            out.push(close);
            Some(out)
        };
        let cast = |part: &[Tok], ty: &str| -> Vec<Tok> { [t(Token::LParen)].into_iter().chain(part.iter().cloned()).chain([t(Token::RParen), id("as"), id(ty)]).collect() };
        let grouped = |part: &[Tok]| -> Vec<Tok> { [t(Token::LParen)].into_iter().chain(part.iter().cloned()).chain([t(Token::RParen)]).collect() };
        let too_many = |n: usize, errors: &mut Vec<Diagnostic>| {
            errors.push(Diagnostic::error(format!("an array of {n} dimensions")).label(at, "made here").help("Surf's arrays have one dimension (a vector) or two (a matrix)"));
        };
        // (a shape: `(r, c)` two sides, `n` or `(n,)` one)
        let shape = |part: &[Tok]| -> Vec<Vec<Tok>> { bracketed(part).unwrap_or_else(|| vec![part.to_vec()]) };
        let made: Option<Vec<Tok>> = match (function.as_str(), &args[..]) {
            ("array" | "asarray", [values]) => match bracketed(values) {
                Some(items) if matches!(values[0].0, Token::LBracket) => {
                    let rows: Vec<Option<Vec<Vec<Tok>>>> = items.iter().map(|item| bracketed(item).filter(|_| matches!(item[0].0, Token::LBracket))).collect();
                    if rows.iter().all(|r| r.is_some()) && !rows.is_empty() {
                        let rows: Vec<Vec<Vec<Tok>>> = rows.into_iter().flatten().collect();
                        let cols = rows[0].len();
                        if rows.iter().flatten().any(|item| matches!(item.first().map(|t| &t.0), Some(Token::LBracket))) {
                            too_many(3, errors);
                            None
                        } else if rows.iter().any(|r| r.len() != cols) {
                            errors.push(Diagnostic::error(format!("setting an array element with a sequence. The requested array has an inhomogeneous shape after 1 dimensions. The detected shape was ({},) + inhomogeneous part.", rows.len())).label(at, "rows of different lengths"));
                            None
                        } else {
                            let values: Vec<Vec<Tok>> = rows.iter().flatten().map(|v| match kind { Some(k) => cast(v, k), None => v.clone() }).collect();
                            let list: Vec<Tok> = [t(Token::LBracket)].into_iter().chain(joined(&values)).chain([t(Token::RBracket)]).collect();
                            let sides = vec![vec![number(&rows.len().to_string())], vec![number(&cols.to_string())], list];
                            Some(match kind {
                                Some(k) => made_by("Matrix", k, "of", &sides),
                                None => call("matrix_array", &sides),
                            })
                        }
                    } else if rows.iter().any(|r| r.is_some()) {
                        errors.push(Diagnostic::error(format!("setting an array element with a sequence. The requested array has an inhomogeneous shape after 1 dimensions. The detected shape was ({},) + inhomogeneous part.", items.len())).label(at, "values and lists together"));
                        None
                    } else {
                        let values: Vec<Vec<Tok>> = items.iter().map(|v| match kind { Some(k) => cast(v, k), None => v.clone() }).collect();
                        let list: Vec<Tok> = [t(Token::LBracket)].into_iter().chain(joined(&values)).chain([t(Token::RBracket)]).collect();
                        Some(match kind {
                            Some(k) => made_by("Vector", k, "of", &[list]),
                            None => call("vector_array", &[list]),
                        })
                    }
                }
                _ => Some(call("numpy_array", &[values.clone()])),
            },
            ("zeros" | "ones" | "empty", [size]) => {
                let sides = shape(size);
                let method = if function == "ones" { "ones" } else { "zeros" };
                let ty = kind.unwrap_or("float");
                match sides.len() {
                    1 => Some(made_by("Vector", ty, method, &sides)),
                    2 => Some(made_by("Matrix", ty, method, &sides)),
                    n => {
                        too_many(n, errors);
                        None
                    }
                }
            }
            ("full", [size, value]) => {
                let sides = shape(size);
                let value = match kind {
                    Some(k) => cast(value, k),
                    None => value.clone(),
                };
                let mut list = sides.clone();
                list.push(value);
                match (sides.len(), kind) {
                    (1, Some(k)) => Some(made_by("Vector", k, "full", &list)),
                    (2, Some(k)) => Some(made_by("Matrix", k, "full", &list)),
                    (1, None) => Some(call("vector_full", &list)),
                    (2, None) => Some(call("matrix_full", &list)),
                    (n, _) => {
                        too_many(n, errors);
                        None
                    }
                }
            }
            ("eye" | "identity", [n]) => Some(made_by("Matrix", kind.unwrap_or("float"), "eye", &[n.clone()])),
            ("arange", list) if (1..=3).contains(&list.len()) => {
                let list: Vec<Vec<Tok>> = list.iter().map(|v| match kind { Some(k) => cast(v, k), None => v.to_vec() }).collect();
                Some(call(&format!("vector_arange{}", list.len()), &list))
            }
            ("linspace", [start, stop, rest @ ..]) if rest.len() <= 1 => {
                let num = rest.first().cloned().or_else(|| keyword("num")).unwrap_or_else(|| vec![number("50")]);
                let endpoint = keyword("endpoint").unwrap_or_else(|| vec![id("true")]);
                Some(call("vector_linspace", &[start.clone(), stop.clone(), num, endpoint]))
            }
            ("dot" | "matmul", [a, b]) => Some([t(Token::LParen)].into_iter().chain(grouped(a)).chain([t(Token::AtSign)]).chain(grouped(b)).chain([t(Token::RParen)]).collect()),
            ("transpose", [x]) => Some(grouped(x).into_iter().chain([t(Token::Dot), id("T")]).collect()),
            ("copy" | "shape" | "ndim" | "size", [x]) => Some(grouped(x).into_iter().chain([t(Token::Dot), id(&function), t(Token::LParen), t(Token::RParen)]).collect()),
            ("reshape", [x, rest @ ..]) if !rest.is_empty() => {
                let mut out = grouped(x);
                out.extend([t(Token::Dot), id("reshape"), t(Token::LParen)]);
                out.extend(joined(rest));
                out.push(t(Token::RParen));
                Some(out)
            }
            (f, list) if NUMPY_REDUCTIONS.contains(&f) => method_with(f, list),
            ("amin", list) => method_with("min", list),
            ("amax", list) => method_with("max", list),
            ("trace" | "allclose", list) if named.is_empty() => method_of(&function, list),
            ("linalg.det" | "linalg.inv" | "linalg.solve" | "linalg.norm" | "linalg.cholesky", list) if named.is_empty() => method_of(&function["linalg.".len()..], list),
            ("linalg.matrix_rank", list) => method_of("rank", list),
            ("linalg.matrix_power", list) => method_of("power", list),
            _ => {
                errors.push(Diagnostic::error(format!("numpy's `{function}` isn't one Surf has, as it's written here")).label(at, "called here").help("see the guide's matrices (docs/guide/arrays-and-pointers.md): numpy's functions Surf has, and how they're written"));
                None
            }
        };
        if let Some(made) = made {
            tokens.splice(i..close + 1, made);
        }
        i += 1;
    }
}

/// numpy's reductions, as methods of a matrix or a vector (or `np.sum(x, ...)`, made one).
const NUMPY_REDUCTIONS: &[&str] = &["sum", "prod", "mean", "min", "max", "any", "all", "argmin", "argmax", "std", "var", "cumsum", "cumprod"];

/// Reduction `name` (see `NUMPY_REDUCTIONS`) called as a method with `args` (each a run of tokens)
/// at `at`, its closing parenthesis at `end`: the call of its function for the axis,
/// `keepdims=True` and `ddof=` given, from the name to the closing parenthesis: `sum_axis(0)`,
/// `max_kept(1)` (all the values: `max_kept(MATRIX_MISSING)`), `std_ddof(1)`, `var_axis(0, 1)`
/// (see `matrix.sf`). None where it isn't numpy's spelling: more values than an axis, or an axis
/// that isn't a number written (a function of the program's own, say).
fn numpy_reduction(name: &str, args: &[Vec<Tok>], at: Span, end: Span) -> Result<Option<Vec<Tok>>, Diagnostic> {
    let deviation = matches!(name, "std" | "var");
    let running = matches!(name, "cumsum" | "cumprod");
    let (mut axis, mut keep, mut ddof, mut positional) = (None, false, None, 0);
    for part in args {
        match (part.first().map(|t| &t.0), part.get(1).map(|t| &t.0)) {
            (Some(Token::Identifier(k)), Some(Token::Assign)) => {
                let value = part[2..].to_vec();
                let word = match &value[..] {
                    [(Token::Identifier(w), _)] => Some(w.as_str()),
                    _ => None,
                };
                match k.as_str() {
                    "axis" => axis = (word != Some("None")).then_some(value),
                    "keepdims" if !running => {
                        keep = match word {
                            Some("True" | "true") => true,
                            Some("False" | "false") => false,
                            _ => return Err(Diagnostic::error(format!("`keepdims=` of `{name}` is `True` or `False`, written out")).label(part[0].1, "here")),
                        }
                    }
                    "ddof" if deviation => ddof = Some(value),
                    other => {
                        let takes = if deviation { "`axis=`, `keepdims=True` and `ddof=`" } else if running { "`axis=`" } else { "`axis=` and `keepdims=True`" };
                        return Err(Diagnostic::error(format!("numpy's `{name}` takes no `{other}=` in Surf")).label(part[0].1, "this").help(format!("it takes {takes}")));
                    }
                }
            }
            _ => {
                positional += 1;
                let number = matches!(&part[..], [(Token::NumberLiteral(_), _)] | [(Token::Minus, _), (Token::NumberLiteral(_), _)]);
                if positional > 1 || !number {
                    return Ok(None);
                }
                axis = Some(part.clone());
            }
        }
    }
    let mut values: Vec<Vec<Tok>> = Vec::new();
    let suffix = if keep {
        values.push(axis.unwrap_or_else(|| vec![(Token::Identifier(("MATRIX_MISSING").into()), at)]));
        "_kept"
    } else if let Some(axis) = axis {
        values.push(axis);
        "_axis"
    } else if deviation && ddof.is_some() {
        "_ddof"
    } else {
        ""
    };
    if deviation && !suffix.is_empty() {
        values.push(ddof.unwrap_or_else(|| vec![(Token::NumberLiteral(("0").into()), at)]));
    }
    let mut out = vec![(Token::Identifier(format!("{name}{suffix}").into()), at), (Token::LParen, at)];
    for (n, value) in values.into_iter().enumerate() {
        if n > 0 {
            out.push((Token::Comma, at));
        }
        out.extend(value);
    }
    out.push((Token::RParen, end));
    Ok(Some(out))
}

/// Python's keyword arguments to its built-ins, made calls of the functions they stand for (see
/// `lists.sf`): `sorted(xs, key=f, reverse=True)` is `sorted_by_desc(xs, f)`, `max(xs, key=f)`
/// `max_by(xs, f)`, `min(xs, default=d)` `min_or(xs, d)`, `xs.sort(key=f, reverse=True)`
/// `xs.sort_by_key_desc(f)`. A key that isn't a lambda is called by one (`key=len` is
/// `|k| len(k)`, `key=d.get` `|k| d.get(k)`). `reverse=` is `True` or `False` written out. The
/// errors: a keyword a built-in doesn't take.
fn python_keywords(tokens: &mut Vec<Tok>) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    let mut i = 0;
    while i + 1 < tokens.len() {
        let method = i > 0 && tokens[i - 1].0 == Token::Dot;
        let Token::Identifier(name) = &tokens[i].0 else {
            i += 1;
            continue;
        };
        let name = name.clone();
        let known = if method { matches!(name.as_str(), "sort" | "move_to_end" | "popitem") } else { matches!(name.as_str(), "sorted" | "min" | "max") };
        let declared = i > 0 && matches!(&tokens[i - 1].0, Token::Identifier(w) if w == "fn" || w == "def");
        if !known || declared || tokens[i + 1].0 != Token::LParen {
            i += 1;
            continue;
        }
        // (the call's values, each a run of tokens, at the depth of its parentheses)
        let mut depth = 0i32;
        let mut close = None;
        let mut parts: Vec<Vec<Tok>> = vec![Vec::new()];
        for k in i + 1..tokens.len() {
            match tokens[k].0 {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(k);
                        break;
                    }
                }
                Token::Comma if depth == 1 => {
                    parts.push(Vec::new());
                    continue;
                }
                _ => {}
            }
            if k > i + 1 {
                parts.last_mut().unwrap().push(tokens[k].clone());
            }
        }
        let Some(close) = close else { break };
        let keyword = |part: &[Tok]| match (part.first(), part.get(1)) {
            (Some((Token::Identifier(w), at)), Some((Token::Assign, _))) => Some((w.clone(), *at)),
            _ => None,
        };
        if !parts.iter().any(|p| keyword(p).is_some()) {
            i += 1;
            continue;
        }
        let mut positional = Vec::new();
        let (mut key, mut default, mut reverse, mut last) = (None, None, false, true);
        let mut bad = None;
        for part in &parts {
            match keyword(part) {
                None => positional.push(part.clone()),
                Some((w, at)) => {
                    let value = part[2..].to_vec();
                    let truth = |v: &[Tok]| match v {
                        [(Token::Identifier(t), _)] if t == "True" || t == "true" => Some(true),
                        [(Token::Identifier(f), _)] if f == "False" || f == "false" => Some(false),
                        _ => None,
                    };
                    match w.as_str() {
                        "key" => key = Some(value),
                        "default" if !method => default = Some(value),
                        "reverse" if matches!(name.as_str(), "sort" | "sorted") => match truth(&value) {
                            Some(r) => reverse = r,
                            None => bad = Some((at, format!("`reverse=` of `{name}` is `True` or `False`, written out"))),
                        },
                        // (an `OrderedDict`'s: `od.move_to_end(k, last=False)`, `od.popitem(last=False)`)
                        "last" if matches!(name.as_str(), "move_to_end" | "popitem") => match truth(&value) {
                            Some(l) => last = l,
                            None => bad = Some((at, format!("`last=` of `{name}` is `True` or `False`, written out"))),
                        },
                        other => bad = Some((at, format!("`{name}` takes no `{other}=`"))),
                    }
                }
            }
        }
        if let Some((at, message)) = bad {
            errors.push(Diagnostic::error(message).label(at, "here").note("Python's built-ins take `key=`, `reverse=` (sorting) and `default=` (`min`, `max`)"));
            i = close + 1;
            continue;
        }
        let at = tokens[i].1;
        // (a key that isn't a lambda, called by one; `key=d.get` of a map's keys reads `d[k]`, as
        // each key is there)
        let key = key.map(|k| {
            if let [(Token::Identifier(map), map_at), (Token::Dot, _), (Token::Identifier(get), _)] = &k[..]
                && get == "get"
            {
                let x = (Token::Identifier(("key_value_").into()), at);
                return vec![(Token::Pipe, at), x.clone(), (Token::Pipe, at), (Token::Identifier(map.clone()), *map_at), (Token::LBracket, at), x, (Token::RBracket, at)];
            }
            let lambda = matches!(k.first(), Some((Token::Pipe, _))) || matches!(k.first(), Some((Token::Identifier(w), _)) if w == "lambda");
            if lambda {
                return k;
            }
            let x = (Token::Identifier(("key_value_").into()), at);
            let mut wrapped = vec![(Token::Pipe, at), x.clone(), (Token::Pipe, at)];
            wrapped.extend(k);
            wrapped.extend([(Token::LParen, at), x, (Token::RParen, at)]);
            wrapped
        });
        let target = match (name.as_str(), key.is_some(), reverse, default.is_some()) {
            ("sorted", true, true, _) => "sorted_by_desc",
            ("sorted", true, false, _) => "sorted_by",
            ("sorted", false, true, _) => "sorted_desc",
            ("sorted", false, false, _) => "sorted",
            ("sort", true, true, _) => "sort_by_key_desc",
            ("sort", true, false, _) => "sort_by_key",
            ("sort", false, true, _) => "sort_desc",
            ("sort", false, false, _) => "sort",
            ("min", true, _, true) => "min_by_or",
            ("min", true, _, false) => "min_by",
            ("min", false, _, true) => "min_or",
            ("max", true, _, true) => "max_by_or",
            ("max", true, _, false) => "max_by",
            ("max", false, _, true) => "max_or",
            ("move_to_end", ..) if !last => "move_to_front",
            ("popitem", ..) if !last => "popitem_first",
            (other, ..) => other,
        };
        let mut call = vec![(Token::Identifier(target.into()), at), (Token::LParen, tokens[i + 1].1)];
        let mut values: Vec<Vec<Tok>> = positional;
        values.extend(key);
        values.extend(default);
        for (n, v) in values.into_iter().enumerate() {
            if n > 0 {
                call.push((Token::Comma, at));
            }
            call.extend(v);
        }
        call.push((Token::RParen, tokens[close].1));
        let added = call.len();
        tokens.splice(i..close + 1, call);
        i += added;
    }
    errors
}

/// The names the target defines, as C compilers do.
fn predefined(target: Target) -> Vec<(&'static str, &'static str)> {
    let mut names = vec![("__SURF__", "1")];
    match target.os {
        Os::Windows => {
            names.push(("_WIN32", "1"));
            if target.is_64_bit() {
                names.push(("_WIN64", "1"));
            }
        }
        Os::Linux => names.extend([("__linux__", "1"), ("__unix__", "1")]),
        Os::MacOs => names.extend([("__APPLE__", "1"), ("__MACH__", "1"), ("__unix__", "1")]),
    }
    match target.arch {
        Arch::X64 => names.push(("__x86_64__", "1")),
        Arch::X86 => names.push(("__i386__", "1")),
    }
    names
}

/// A C macro: its parameters if it's function-like (`#define SQ(x) ...`), and what it stands for.
#[derive(Debug, Clone)]
struct Macro {
    params: Option<Vec<Name>>,
    body: Vec<Tok>,
}

/// An `#if` (or `#ifdef`, ...) being read.
#[derive(Debug, Clone)]
struct Cond {
    /// the code around it is used
    parent: bool,
    /// one of its branches was used
    taken: bool,
    /// the code in the current branch is used
    now: bool,
    /// an `#else` was read
    else_seen: bool,
    span: Span,
}

/// Part of a `macro_rules!` pattern.
#[derive(Debug, Clone)]
enum Matcher {
    /// a token written as itself
    Token(Token),
    /// `$name:kind` (`expr`, `ident`, `ty`, `tt`, `literal`, `block`, ...)
    Var(Name, Name),
    /// `$( ... ) sep op`: what's inside, any number of times (`*`), at least once (`+`) or at
    /// most once (`?`), separated by `sep`
    Repeat(Vec<Matcher>, Option<Token>, char),
}

/// One rule of a `macro_rules!`: what it matches, and what it becomes.
#[derive(Debug, Clone)]
struct Rule {
    pattern: Vec<Matcher>,
    body: Vec<Tok>,
}

/// What a `macro_rules!` variable matched: tokens (and their kind), or one match per round of a
/// repetition.
#[derive(Debug, Clone)]
enum Bound {
    One(Vec<Tok>, Name),
    Many(Vec<HashMap<Name, Bound>>),
}

#[derive(Default)]
struct Pre {
    sources: Sources,
    out: Vec<Tok>,
    errors: Vec<Diagnostic>,
    hit_unterminated_string: bool,
    macros: HashMap<Name, Macro>,
    /// Those of the target, all that Surf's libraries know: a program's `#define count 7` isn't meant for them.
    of_target: HashMap<Name, Macro>,
    rules: HashMap<Name, Vec<Rule>>,
    /// files with `#pragma once`
    once: HashSet<PathBuf>,
    /// files imported (each is read once)
    imported: HashSet<PathBuf>,
    /// files being read (an include of one of them would never end)
    reading: Vec<PathBuf>,
    /// the main file as it's given, till it's known how the system names it (see `name_main`)
    main_given: Option<PathBuf>,
    modules: HashSet<Name>,
    /// what it imports from Python's modules of algorithms (see `algorithms.rs`)
    imports: super::algorithms::Imports,
    /// the main file's folder: other files are named from it
    root: PathBuf,
    /// the same, as the system names it (asked once)
    whole_root: std::cell::OnceCell<PathBuf>,
    /// files found when reading ahead: how the system names each
    found: HashMap<PathBuf, PathBuf>,
    /// files soon to be imported, their tokens made ahead (see `read_ahead`)
    ahead: HashMap<PathBuf, Ahead>,
    /// files' tokens that go in `out` as they are: before which of its tokens, how far their places in the
    /// text are moved, and they themselves (see `settle`)
    whole: Vec<(usize, usize, Vec<Tok>)>,
    /// Go's `import "math/big"` was read (see `bignum_spellings`)
    go_big: bool,
    /// whether the program imports Python's `collections` (its `Counter`, see `map_spellings`)
    collections: bool,
    /// the names the program imports numpy as (`import numpy as np`), and the names it imports
    /// from it alone (`from numpy import zeros`): see `numpy_spellings`
    numpy: Vec<Name>,
    numpy_names: Vec<Name>,
    /// what's read of the libraries, if not all of each
    in_part: Option<super::libraries::Reading>,
    /// the names in what's read of them (see `libraries::lexed`)
    names: super::libraries::lexed::Names,
    /// whether the libraries' tokens are kept apart from the program's: those, and what the passes would find in them (see
    /// `settled`)
    apart: bool,
    theirs: Vec<Tok>,
    /// whether all of them are of libraries read in part
    theirs_in_part: bool,
    signs: u32,
}

/// A file read ahead of its import: its text, and its tokens as if the program were this file alone.
struct Ahead {
    text: Name,
    /// the same as characters, a line ending after it, and where the line endings are
    chars: Vec<char>,
    ends: Vec<usize>,
    tokens: Vec<Tok>,
    errors: Vec<Diagnostic>,
    hit_unterminated_string: bool,
    /// the names in it, if they're all that may change it (a macro's, a file's): it has no directive and
    /// imports nothing
    names: Option<HashSet<Name>>,
}

/// The names in `tokens`, if nothing but one that's a macro's or a file's makes them anything else than
/// they are (see `Ahead::names`).
fn names_of_plain(tokens: &[Tok]) -> Option<HashSet<Name>> {
    let mut names: HashSet<Name> = HashSet::default();
    for (token, _) in tokens {
        match token {
            Token::Directive(_) | Token::Dollar => return None,
            Token::Identifier(name) if !names.contains(name) => {
                if matches!(name.as_str(), "import" | "from" | "mod" | "use" | "pub" | "crate" | "macro_rules") {
                    return None;
                }
                names.insert(name.clone());
            }
            _ => {}
        }
    }
    Some(names)
}

/// The tokens of `text` from `start` on, and the errors in it.
/// The braces of `text`, Surf's: whether each opens, and past which character it is. None if there's something in
/// it that's no token.
pub fn braces(text: &str) -> Option<Vec<(bool, usize)>> {
    let chars: Vec<char> = text.chars().collect();
    let (tokens, _, _) = lexed(&chars, 0);
    Some(tokens.iter().filter(|(t, _)| matches!(t, Token::LBrace | Token::RBrace)).map(|(t, at)| (*t == Token::LBrace, at.end)).collect())
}

fn lexed(text: &[char], start: usize) -> (Vec<Tok>, Vec<Diagnostic>, bool) {
    let mut lexer = Lexer::over(text, start);
    // (about as many as there are: a list that grows takes twice the room, and what it took before)
    let mut tokens = Vec::with_capacity((text.len() - start.min(text.len())) * 2 / 5 + 16);
    loop {
        let (token, span) = lexer.next_token();
        if token == Token::EOF {
            return (tokens, lexer.errors, lexer.hit_unterminated_string);
        }
        tokens.push((token, span));
    }
}

/// Whether `token` opens a group: `(`, `[` or `{`.
fn opens(token: &Token) -> bool {
    matches!(token, Token::LParen | Token::LBracket | Token::LBrace)
}

fn closes(token: &Token) -> bool {
    matches!(token, Token::RParen | Token::RBracket | Token::RBrace)
}

/// The tokens inside the group opened at `tokens[i]`, and where after it the group ends.
fn group(tokens: &[Tok], i: usize) -> Option<(Vec<Tok>, usize)> {
    if !tokens.get(i).is_some_and(|(t, _)| opens(t)) {
        return None;
    }
    let mut depth = 0usize;
    for (j, (t, _)) in tokens.iter().enumerate().skip(i) {
        if opens(t) {
            depth += 1;
        } else if closes(t) {
            depth -= 1;
            if depth == 0 {
                return Some((tokens[i + 1..j].to_vec(), j + 1));
            }
        }
    }
    None
}

/// `tokens`, each placed at `span` (where the macro making them is used).
fn respan(tokens: &[Tok], span: Span) -> Vec<Tok> {
    tokens.iter().map(|(t, _)| (t.clone(), span)).collect()
}

fn is_word(token: &Token, word: &str) -> bool {
    matches!(token, Token::Identifier(w) if w == word)
}

impl Pre {
    /// Libraries soon to be read (see `libraries::Reading::expect`).
    fn expect(&mut self, files: &[&str]) {
        if let Some(reading) = &mut self.in_part {
            reading.expect(files);
        }
    }

    /// Read file `name` (its `text`; `path` if it's a file), in folder `dir`; returns its number.
    fn file(&mut self, name: &str, text: &str, dir: &Path, path: Option<PathBuf>) -> usize {
        let library = path.is_none() && LIBRARIES.contains(&name);
        let ahead = path.as_ref().and_then(|p| self.ahead.remove(p)).filter(|ahead| ahead.errors.is_empty() && ahead.text == text);
        let ready = if library { super::libraries::lexed::Lexed::of(text) } else { None };
        let ahead = ahead.map(|mut ahead| (self.sources.add_read(name, &ahead.chars, std::mem::take(&mut ahead.ends)), ahead));
        let (index, ahead) = match ahead {
            Some((index, ahead)) => (index, Some(ahead)),
            None if ready.is_some() => (self.sources.add_plain(name, text), None),
            None => (self.sources.add(name, text), None),
        };
        self.sources.files[index].library = library;
        let (start, end) = (self.sources.files[index].start, self.sources.files[index].end);
        let known = |name: &Name| self.macros.contains_key(name) || self.modules.contains(name) || self.rules.contains_key(name);
        let (mut tokens, errors, unterminated) = match ahead {
            Some(ahead) if ahead.names.as_ref().is_some_and(|names| !names.iter().any(known)) => {
                self.whole.push((self.out.len(), start, ahead.tokens));
                self.hit_unterminated_string |= ahead.hit_unterminated_string;
                return index;
            }
            Some(mut ahead) => {
                ahead.tokens.iter_mut().for_each(|(_, at)| *at = Span::new(at.start + start, at.end + start));
                (ahead.tokens, ahead.errors, ahead.hit_unterminated_string)
            }
            // (of a library, what the program can come to)
            None if library => {
                let parts = match &mut self.in_part {
                    Some(reading) if super::libraries::read_in_part(name) => {
                        let sources = &self.sources;
                        let theirs: Vec<bool> = sources.files.iter().map(|f| f.library && super::libraries::read_in_part(&f.name)).collect();
                        // (most tokens are of the file the one before them is of)
                        let mut last = 0;
                        let theirs_read = if self.theirs_in_part { &[][..] } else { &self.theirs[..] };
                        let own = self.out.iter().chain(theirs_read).filter(|(_, at)| {
                            if !(sources.files[last].start..sources.files[last].end).contains(&at.start) {
                                last = sources.file_at(at.start);
                            }
                            !theirs[last]
                        });
                        reading.parts(name, end - start, own)
                    }
                    _ => vec![(0, end - start)],
                };
                if let Some(ready) = ready {
                    // (nothing in them is another thing to this program: they're its tokens as they are)
                    let as_they_are = ready.plain && self.modules.is_empty() && self.whole.is_empty();
                    if !as_they_are {
                        self.together();
                    }
                    let to = if self.apart { &mut self.theirs } else { &mut self.out };
                    let mut tokens = if as_they_are { std::mem::take(to) } else { Vec::new() };
                    let about = parts.iter().map(|(from, to)| to - from).sum::<usize>() / 5;
                    if tokens.capacity() - tokens.len() < about {
                        tokens.reserve(about + (1 << 13));
                    }
                    let math = parts.iter().fold(false, |math, (from, to)| ready.put(*from, *to, start, &mut self.names, &mut tokens) | math);
                    self.sources.files[index].math = Some(math);
                    if as_they_are {
                        if self.apart {
                            self.theirs_in_part &= super::libraries::read_in_part(name);
                            parts.iter().for_each(|(from, to)| self.signs |= ready.signs(*from, *to));
                        }
                        *if self.apart { &mut self.theirs } else { &mut self.out } = tokens;
                        return index;
                    }
                    (tokens, Vec::new(), false)
                } else {
                    self.together();
                    let (mut tokens, mut errors, mut unterminated) = (Vec::new(), Vec::new(), false);
                    for (from, to) in parts {
                        let part = lexed(&self.sources.text[..start + to], start + from);
                        tokens.extend(part.0);
                        errors.extend(part.1);
                        unterminated |= part.2;
                    }
                    (tokens, errors, unterminated)
                }
            }
            None => lexed(&self.sources.text[..end], start),
        };
        self.read_ahead(&tokens, dir);
        if let Some(p) = &path {
            self.reading.push(p.clone());
        }
        let rules = if library { std::mem::take(&mut self.rules) } else { HashMap::default() };
        if library {
            std::mem::swap(&mut self.macros, &mut self.of_target);
        }
        let skipped = self.run(&mut tokens, dir, path.as_deref());
        if library {
            std::mem::swap(&mut self.macros, &mut self.of_target);
            self.rules = rules;
        }
        if path.is_some() {
            self.reading.pop();
        }
        // what's in code an `#if` leaves out isn't checked
        let left_out = |at: usize| skipped.iter().any(|s| s.start <= at && at < s.end.max(s.start + 1));
        self.errors.extend(errors.into_iter().filter(|e| !e.span().is_some_and(|s| left_out(s.start))));
        self.hit_unterminated_string |= unterminated;
        if self.reading.is_empty() {
            self.settle();
        }
        index
    }

    /// The program's own tokens and the libraries' in one list, from now on.
    fn together(&mut self) {
        self.apart = false;
        self.signs = 0;
        if !self.theirs.is_empty() {
            // (and the token that ends them)
            self.out.reserve_exact(self.theirs.len() + 1);
            self.out.append(&mut self.theirs);
        }
    }

    /// Put the tokens of the files that go in `out` as they are (see `whole`) there.
    fn settle(&mut self) {
        if self.whole.is_empty() {
            return;
        }
        let mut rest = std::mem::take(&mut self.out);
        let mut pieces = Vec::new();
        let mut moved = Vec::new();
        for (at, by, tokens) in std::mem::take(&mut self.whole).into_iter().rev() {
            pieces.extend([rest.split_off(at), tokens]);
            moved.extend([0, by]);
        }
        pieces.push(rest);
        moved.push(0);
        pieces.reverse();
        moved.reverse();
        // (room for the token that ends them, too: one more would make a list twice as long)
        let more = pieces.iter().map(Vec::len).sum::<usize>() / 32 + 16;
        self.out = crate::fast::joined(pieces, more, |i, piece| {
            if moved[i] > 0 {
                piece.iter_mut().for_each(|(_, at)| *at = Span::new(at.start + moved[i], at.end + moved[i]));
            }
        });
    }

    /// Make the tokens of the files a file with `tokens`, in folder `dir`, imports, on several threads: those
    /// it names the usual ways (`import "board.sf"`, `import board`, `from board import draw`).
    fn read_ahead(&mut self, tokens: &[Tok], dir: &Path) {
        let named = tokens.windows(2).filter(|w| is_word(&w[0].0, "import") || is_word(&w[0].0, "from")).filter_map(|w| match &w[1].0 {
            Token::StringLiteral(file) => Some(dir.join(file)),
            Token::Identifier(module) => Some(dir.join(format!("{module}.sf"))),
            _ => None,
        });
        let named: Vec<PathBuf> = named.collect();
        if crate::fast::threads(named.len(), 4) < 2 {
            return;
        }
        let found = crate::fast::parts_of(&named, 4, |part| {
            let read = part.iter().filter_map(|path| {
                let named = path.clone();
                let path = path.is_file().then(|| path.canonicalize().ok()).flatten()?;
                let text = crate::incremental::read(&path).ok()?;
                let mut chars: Vec<char> = text.chars().collect();
                chars.push('\n');
                let (tokens, errors, hit_unterminated_string) = lexed(&chars, 0);
                let names = names_of_plain(&tokens);
                let ends = crate::diagnostics::line_ends(&chars);
                Some((named, path, Ahead { text: text.into(), chars, ends, tokens, errors, hit_unterminated_string, names }))
            });
            read.collect::<Vec<_>>()
        });
        self.name_main();
        // (room for them all at once)
        let chars: usize = found.iter().flatten().map(|(.., ahead)| ahead.chars.len()).sum();
        self.sources.reserve(chars + chars / 32);
        for (named, path, ahead) in found.into_iter().flatten() {
            self.found.insert(named, path.clone());
            if !self.imported.contains(&path) {
                self.ahead.insert(path, ahead);
            }
        }
    }

    /// Whether the text between offsets `a` and `b` has no line ending (but one after `\`).
    fn same_line(&self, a: usize, b: usize) -> bool {
        let text = &self.sources.text[a.min(b)..b.max(a)];
        !text.iter().enumerate().any(|(i, &c)| c == '\n' && !(i > 0 && (text[i - 1] == '\\' || (text[i - 1] == '\r' && i > 1 && text[i - 2] == '\\'))))
    }

    /// Where the line of `tokens[i]` ends: the index after its last token.
    fn line_end(&self, tokens: &[Tok], i: usize) -> usize {
        let mut j = i + 1;
        while j < tokens.len() && self.same_line(tokens[j - 1].1.end, tokens[j].1.start) {
            j += 1;
        }
        j
    }

    /// The tokens of one file, `#`-directives and imports done; returns where the tokens an `#if`
    /// leaves out are.
    fn run(&mut self, tokens: &mut [Tok], dir: &Path, path: Option<&Path>) -> Vec<Span> {
        let mut skipped = Vec::new();
        let mut conds: Vec<Cond> = Vec::new();
        let mut segment: Vec<Tok> = Vec::with_capacity(tokens.len());
        let mut depth = 0i64;
        let mut i = 0;
        while i < tokens.len() {
            let active = conds.last().is_none_or(|c| c.now);
            if let (Token::Directive(word), span) = &tokens[i] {
                let end = self.line_end(tokens, i);
                self.flush(&mut segment);
                self.directive(word, *span, &tokens[i + 1..end], &mut conds, dir, path);
                i = end;
                continue;
            }
            if !active {
                skipped.push(tokens[i].1);
                i += 1;
                continue;
            }
            let starts = |tokens: &[Tok]| i == 0
                || matches!(tokens[i - 1].0, Token::SemiColon | Token::RBrace | Token::LBrace)
                || !self.same_line(tokens[i - 1].1.end, tokens[i].1.start);
            if depth == 0 && starts(tokens) && self.at_import(tokens, i) {
                self.flush(&mut segment);
                i = self.import(tokens, i, dir);
                continue;
            }
            match tokens[i].0 {
                Token::LBrace => depth += 1,
                Token::RBrace => depth -= 1,
                _ => {}
            }
            // (a name's or a number's text goes with it: what's behind is looked at no more, but for its kind)
            let (token, span) = &mut tokens[i];
            let taken = match token {
                Token::Identifier(s) => Token::Identifier(std::mem::take(s)),
                Token::NumberLiteral(s) => Token::NumberLiteral(std::mem::take(s)),
                other => other.clone(),
            };
            segment.push((taken, *span));
            i += 1;
        }
        self.flush(&mut segment);
        if let Some(c) = conds.first() {
            self.errors.push(Diagnostic::error("`#if` without `#endif`").label(c.span, "never closed").help("end it with `#endif`"));
        }
        skipped
    }

    /// Macros replaced in `segment` (code between directives), and it added to the output.
    fn flush(&mut self, segment: &mut Vec<Tok>) {
        if segment.is_empty() {
            return;
        }
        let tokens = std::mem::take(segment);
        let c_macros = tokens.iter().any(|(t, _)| matches!(t, Token::Identifier(name) if self.macros.contains_key(name)));
        let expanded = if c_macros { self.expand(&tokens, &HashSet::default(), 0) } else { tokens };
        let rust = expanded.windows(2).any(|w| w[1].0 == Token::Bang && matches!(&w[0].0, Token::Identifier(name) if name == "macro_rules" || self.rules.contains_key(name)));
        let mut expanded = if rust { self.rust_macros(expanded, 0) } else { expanded };
        // (and what's to come after it, at once: a list that grows is copied each time)
        if self.out.capacity() - self.out.len() < expanded.len() {
            self.out.reserve(expanded.len() + (1 << 13));
        }
        // `board::draw` is `draw`: a file's names are the program's
        let mut i = 0;
        while i < expanded.len() {
            // `$` is for `macro_rules!` only
            if expanded[i].0 == Token::Dollar {
                self.errors.push(Diagnostic::error("unknown character `$`").label(expanded[i].1, "Surf doesn't use this character"));
                self.out.push((Token::Invalid, expanded[i].1));
                i += 1;
                continue;
            }
            if let Token::Identifier(m) = &expanded[i].0
                && (self.modules.contains(m) || m == "crate")
                && expanded.get(i + 1).is_some_and(|(t, _)| *t == Token::ColonColon)
                && expanded.get(i + 2).is_some_and(|(t, _)| matches!(t, Token::Identifier(_)))
            {
                i += 2;
                continue;
            }
            let span = expanded[i].1;
            self.out.push((std::mem::replace(&mut expanded[i].0, Token::Invalid), span));
            i += 1;
        }
    }

    // ------------------------------------------------------------ C's macros

    /// `tokens` with the C macros in them replaced (and what they're replaced by, again), except
    /// those in `hide` (being replaced already).
    fn expand(&mut self, tokens: &[Tok], hide: &HashSet<Name>, depth: usize) -> Vec<Tok> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < tokens.len() {
            let (token, span) = &tokens[i];
            if let Token::Identifier(name) = token
                && !hide.contains(name)
                && depth < 200
                && let Some(m) = self.macros.get(name).cloned()
            {
                let mut inner = hide.clone();
                inner.insert(name.clone());
                match &m.params {
                    None => {
                        let body = respan(&m.body, *span);
                        out.extend(self.expand(&body, &inner, depth + 1));
                        i += 1;
                        continue;
                    }
                    Some(params) if tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::LParen) => {
                        let Some((args, end)) = self.arguments(tokens, i + 1) else {
                            self.errors.push(Diagnostic::error(format!("`{name}(` isn't closed")).label(*span, "its `(` has no `)`"));
                            return out;
                        };
                        let call = Span::new(span.start, tokens[end - 1].1.end);
                        let given = if params.is_empty() && args.len() == 1 && args[0].is_empty() { 0 } else { args.len() };
                        if given != params.len() {
                            self.errors.push(
                                Diagnostic::error(format!("the macro `{name}` takes {} but {given} given", count(params.len())))
                                    .label(call, format!("{given} given")),
                            );
                            // (reported: the parser says nothing more about it)
                            out.push((Token::Invalid, call));
                            i = end;
                            continue;
                        }
                        // each parameter is its argument, with its macros replaced
                        let args: Vec<Vec<Tok>> = args.iter().map(|a| self.expand(a, hide, depth + 1)).collect();
                        let mut body = Vec::new();
                        for (t, s) in &m.body {
                            match t {
                                Token::Identifier(w) if params.contains(w) => {
                                    let k = params.iter().position(|p| p == w).unwrap();
                                    body.extend(respan(&args[k], call));
                                }
                                _ => body.push((t.clone(), *s)),
                            }
                        }
                        let body = respan(&body, call);
                        out.extend(self.expand(&body, &inner, depth + 1));
                        i = end;
                        continue;
                    }
                    Some(_) => {}
                }
            }
            out.push(tokens[i].clone());
            i += 1;
        }
        out
    }

    /// The arguments of a macro used at `tokens[open]` (its `(`), split at the `,`s outside
    /// brackets, and where after its `)` is.
    fn arguments(&self, tokens: &[Tok], open: usize) -> Option<(Vec<Vec<Tok>>, usize)> {
        let (inner, end) = group(tokens, open)?;
        let mut args = vec![Vec::new()];
        let mut depth = 0usize;
        for t in inner {
            if opens(&t.0) {
                depth += 1;
            } else if closes(&t.0) {
                depth -= 1;
            } else if t.0 == Token::Comma && depth == 0 {
                args.push(Vec::new());
                continue;
            }
            args.last_mut().unwrap().push(t);
        }
        Some((args, end))
    }

    // ------------------------------------------------------------ directives

    /// Directive `#word` (at `span`) with the rest of its line `line`.
    fn directive(&mut self, word: &str, span: Span, line: &[Tok], conds: &mut Vec<Cond>, dir: &Path, path: Option<&Path>) {
        let active = conds.last().is_none_or(|c| c.now);
        let whole = Span::new(span.start, line.last().map_or(span.end, |(_, s)| s.end));
        match word {
            "ifdef" | "ifndef" => {
                let value = match line.first() {
                    Some((Token::Identifier(name), _)) if active => self.macros.contains_key(name) == (word == "ifdef"),
                    Some(_) => false,
                    None => {
                        self.errors.push(Diagnostic::error(format!("`#{word}` needs a name")).label(span, "no name after it"));
                        false
                    }
                };
                conds.push(Cond { parent: active, taken: value, now: value, else_seen: false, span });
            }
            "if" => {
                let value = active && self.condition(line, whole);
                conds.push(Cond { parent: active, taken: value, now: value, else_seen: false, span });
            }
            "elif" => {
                let Some(c) = conds.last().cloned() else {
                    self.errors.push(Diagnostic::error("`#elif` without `#if`").label(span, "no `#if` before it"));
                    return;
                };
                if c.else_seen {
                    self.errors.push(Diagnostic::error("`#elif` after `#else`").label(span, "after the `#else`").secondary(c.span, "this `#if`'s"));
                }
                let now = c.parent && !c.taken && self.condition(line, whole);
                let c = conds.last_mut().unwrap();
                c.now = now;
                c.taken |= now;
            }
            "else" => match conds.last_mut() {
                Some(c) => {
                    if c.else_seen {
                        let error = Diagnostic::error("`#else` written twice").label(span, "a second `#else`").secondary(c.span, "for this `#if`");
                        self.errors.push(error);
                    }
                    c.now = c.parent && !c.taken;
                    c.taken = true;
                    c.else_seen = true;
                }
                None => self.errors.push(Diagnostic::error("`#else` without `#if`").label(span, "no `#if` before it")),
            },
            "endif" => {
                if conds.pop().is_none() {
                    self.errors.push(Diagnostic::error("`#endif` without `#if`").label(span, "no `#if` before it"));
                }
            }
            _ if !active => {}
            "define" => self.define(span, line),
            "undef" => {
                if let Some((Token::Identifier(name), _)) = line.first() {
                    self.macros.remove(name);
                } else {
                    self.errors.push(Diagnostic::error("`#undef` needs a name").label(span, "no name after it"));
                }
            }
            "include" => match line.first() {
                Some((Token::StringLiteral(file), at)) => {
                    let found = dir.join(file);
                    self.include(&found, file, *at);
                }
                // `#include <stdio.h>`: C's library is Surf's already
                Some((Token::Less, _)) => {}
                _ => self.errors.push(Diagnostic::error("`#include` needs a file").label(whole, "for example `#include \"board.sf\"`")),
            },
            "pragma" => {
                if line.first().is_some_and(|(t, _)| is_word(t, "once"))
                    && let Some(p) = path
                {
                    self.once.insert(p.canonicalize().unwrap_or_else(|_| p.to_path_buf()));
                }
                // OpenMP's `#pragma omp parallel for ...`: `__sf_omp(parallel for ...)`, for what
                // follows it (see `parallel_spellings`)
                if active && line.first().is_some_and(|(t, _)| is_word(t, "omp")) {
                    self.out.push((Token::Identifier(("__sf_omp").into()), span));
                    self.out.push((Token::LParen, span));
                    self.out.extend(line[1..].iter().cloned());
                    self.out.push((Token::RParen, whole));
                }
            }
            "error" => {
                let message = match line {
                    [(Token::StringLiteral(text), _)] => text.clone(),
                    _ => {
                        let text: String = self.sources.text[span.end..whole.end].iter().collect();
                        text.trim().into()
                    }
                };
                self.errors.push(Diagnostic::error(message).label(whole, "`#error`"));
            }
            _ => {}
        }
    }

    /// `#define NAME tokens` or `#define NAME(a, b) tokens` (no space before the `(`).
    fn define(&mut self, span: Span, line: &[Tok]) {
        let Some((Token::Identifier(name), name_span)) = line.first().cloned() else {
            self.errors.push(Diagnostic::error("`#define` needs a name").label(span, "for example `#define MAX 10`"));
            return;
        };
        let function_like = matches!(line.get(1), Some((Token::LParen, s)) if s.start == name_span.end);
        if !function_like {
            self.macros.insert(name, Macro { params: None, body: line[1..].to_vec() });
            return;
        }
        let mut params = Vec::new();
        let mut i = 2;
        loop {
            match line.get(i) {
                Some((Token::RParen, _)) if params.is_empty() => {
                    i += 1;
                    break;
                }
                Some((Token::Identifier(p), _)) => {
                    params.push(p.clone());
                    i += 1;
                    match line.get(i) {
                        Some((Token::Comma, _)) => i += 1,
                        Some((Token::RParen, _)) => {
                            i += 1;
                            break;
                        }
                        _ => {
                            self.errors.push(Diagnostic::error(format!("the parameters of `{name}` aren't closed")).label(name_span, "expected `,` or `)`"));
                            return;
                        }
                    }
                }
                _ => {
                    self.errors.push(Diagnostic::error(format!("the parameters of `{name}` must be names")).label(name_span, "for example `#define SQ(x) ((x) * (x))`"));
                    return;
                }
            }
        }
        self.macros.insert(name, Macro { params: Some(params), body: line[i..].to_vec() });
    }

    /// The value of `#if`'s condition `line` (written at `span`): `defined(NAME)`, macros,
    /// numbers, and C's operators.
    fn condition(&mut self, line: &[Tok], span: Span) -> bool {
        let mut tokens = Vec::new();
        let mut i = 0;
        while i < line.len() {
            if is_word(&line[i].0, "defined") {
                let (name, next) = match (line.get(i + 1), line.get(i + 2), line.get(i + 3)) {
                    (Some((Token::LParen, _)), Some((Token::Identifier(n), _)), Some((Token::RParen, _))) => (Some(n.clone()), i + 4),
                    (Some((Token::Identifier(n), _)), _, _) => (Some(n.clone()), i + 2),
                    _ => (None, i + 1),
                };
                let value = name.is_some_and(|n| self.macros.contains_key(&n));
                tokens.push((Token::NumberLiteral((if value { "1" } else { "0" }).into()), line[i].1));
                i = next;
                continue;
            }
            tokens.push(line[i].clone());
            i += 1;
        }
        let tokens = self.expand(&tokens, &HashSet::default(), 0);
        if tokens.is_empty() {
            self.errors.push(Diagnostic::error("`#if` needs a condition").label(span, "nothing to check"));
            return false;
        }
        let mut eval = Eval { tokens: &tokens, pos: 0 };
        match eval.ternary().and_then(|v| if eval.pos == tokens.len() { Ok(v) } else { Err("an operator".to_string()) }) {
            Ok(v) => v != 0,
            Err(expected) => {
                let at = tokens.get(eval.pos).map_or(span, |(_, s)| *s);
                let found = tokens.get(eval.pos).map_or_else(|| "the end of the line".to_string(), |(t, _)| t.describe());
                self.errors.push(Diagnostic::error(format!("expected {expected} in `#if`, found {found}")).label(at, "here"));
                false
            }
        }
    }

    /// The name a file is shown by: its path from the main file's folder.
    fn shown_name(&self, path: &Path) -> String {
        let root = self.whole_root.get_or_init(|| self.root.canonicalize().unwrap_or_else(|_| self.root.clone()));
        let shown = path.strip_prefix(root).unwrap_or(path);
        shown.to_string_lossy().replace('\\', "/")
    }

    /// The main file is named as the system does from now on, as the files it uses are: asked once there's one, which
    /// most programs have none of.
    fn name_main(&mut self) {
        let Some(given) = self.main_given.take() else { return };
        let Ok(whole) = given.canonicalize() else { return };
        self.reading.iter_mut().filter(|file| **file == given).for_each(|file| file.clone_from(&whole));
        self.imported.insert(whole);
    }

    /// `#include "file"` (written `written`, at `at`): its text pasted here, unless it has
    /// `#pragma once` and was read already.
    fn include(&mut self, found: &Path, written: &str, at: Span) {
        self.name_main();
        let Ok(text) = crate::incremental::read(found) else {
            let _ = found;
            self.errors.push(Diagnostic::error(format!("cannot find `{written}`")).label(at, "looked for next to this file"));
            return;
        };
        let canonical = found.canonicalize().unwrap_or_else(|_| found.to_path_buf());
        if self.once.contains(&canonical) {
            return;
        }
        if self.reading.contains(&canonical) {
            self.errors.push(Diagnostic::error(format!("`{written}` includes itself")).label(at, "included again while it's being read"));
            return;
        }
        // (an import of it later finds it read)
        self.imported.insert(canonical.clone());
        let name = self.shown_name(&canonical);
        crate::incremental::file(&name, &canonical);
        let dir = canonical.parent().map(Path::to_path_buf).unwrap_or_default();
        self.file(&name, &text, &dir, Some(canonical));
    }

    /// File `found` used by an import (at `at`, `written` as the program writes it): read once.
    fn import_file(&mut self, candidates: &[PathBuf], written: &str, at: Span) -> bool {
        let Some(found) = candidates.iter().find(|p| self.found.contains_key(*p) || p.is_file()) else {
            self.errors.push(Diagnostic::error(format!("cannot find `{written}`")).label(at, "looked for next to this file"));
            return false;
        };
        let canonical = match self.found.get(found) {
            Some(path) => path.clone(),
            None => found.canonicalize().unwrap_or_else(|_| found.clone()),
        };
        if !self.imported.insert(canonical.clone()) || self.reading.contains(&canonical) {
            return true; // read already (or being read)
        }
        let text = match self.ahead.get(&canonical) {
            Some(ahead) => ahead.text.clone(),
            None => (match crate::incremental::read(&canonical) {
                Ok(text) => text,
                Err(_) => return false,
            }).into(),
        };
        let name = self.shown_name(&canonical);
        crate::incremental::file(&name, &canonical);
        let dir = canonical.parent().map(Path::to_path_buf).unwrap_or_default();
        self.file(&name, &text, &dir, Some(canonical));
        true
    }

    // ------------------------------------------------------------ imports

    /// Whether an import starts at `tokens[i]` (at a statement's start, outside braces).
    fn at_import(&self, tokens: &[Tok], i: usize) -> bool {
        let word = |k: usize| match tokens.get(i + k) {
            Some((Token::Identifier(w), _)) => Some(w.as_str()),
            _ => None,
        };
        let token = |k: usize| tokens.get(i + k).map(|(t, _)| t);
        match word(0) {
            // Python's `import board`, JavaScript's `import { draw } from "./board"`, `import "./board"`
            Some("import") => matches!(token(1), Some(Token::Identifier(_) | Token::LBrace | Token::Star | Token::StringLiteral(_))),
            // Python's `from board import draw`
            Some("from") => {
                let end = self.line_end(tokens, i);
                matches!(token(1), Some(Token::Identifier(_) | Token::Dot)) && (i..end).any(|k| is_word(&tokens[k].0, "import"))
            }
            // Rust's `mod board;` and `use board::draw;`
            Some("mod") => word(1).is_some() && matches!(token(2), Some(Token::SemiColon)),
            Some("use") => word(1).is_some() && matches!(token(2), Some(Token::ColonColon | Token::SemiColon)),
            Some("pub") => matches!(word(1), Some("mod" | "use")) && word(2).is_some(),
            _ => false,
        }
    }

    /// Whether the module `names` name, imported in folder `dir`, is Surf's own: not where the program has a file of that
    /// name there, which is the one meant, as in Python. (But a `random.sf` that imports `random` doesn't mean itself, nor
    /// is a file with a `main` one to import: that's another program, which happens to have the name.)
    fn surfs_own(&self, names: &[Name], dir: &Path) -> bool {
        let theirs = |name: &str| {
            let file = dir.join(name).with_extension("sf");
            let mains = |text: String| {
                let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '(').filter(|w| !w.is_empty()).collect();
                words.windows(2).any(|w| matches!(w[0], "fn" | "def" | "func" | "function" | "int" | "void") && w[1].starts_with("main("))
            };
            file.is_file() && !self.reading.contains(&file.canonicalize().unwrap_or_else(|_| file.clone())) && !crate::incremental::read(&file).is_ok_and(mains)
        };
        built_in_module(&names.join(".")) && !matches!(names, [name] if theirs(name))
    }

    /// The import at `tokens[i]`, in folder `dir`: its files read; returns where after it the
    /// program goes on.
    fn import(&mut self, tokens: &[Tok], i: usize, dir: &Path) -> usize {
        self.name_main();
        let i = if is_word(&tokens[i].0, "pub") { i + 1 } else { i };
        let at = tokens[i].1;
        let ident = |k: usize| match tokens.get(k) {
            Some((Token::Identifier(w), _)) => Some(w.clone()),
            _ => None,
        };
        match ident(i).as_deref() {
            Some("mod") => {
                let name = ident(i + 1).unwrap_or_default();
                self.modules.insert(name.clone());
                self.import_file(&[dir.join(format!("{name}.sf")), dir.join(&name).join("mod.sf")], &format!("{name}.sf"), Span::new(at.start, tokens[i + 1].1.end));
                i + 3
            }
            Some("use") => {
                let mut end = i;
                while end < tokens.len() && tokens[end].0 != Token::SemiColon {
                    end += 1;
                }
                // the path's names up to `{` or `*`: the files are the longest part of it there is
                let mut names = Vec::new();
                let mut k = i + 1;
                while let Some(n) = ident(k) {
                    names.push(n);
                    if tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::ColonColon) {
                        k += 2;
                    } else {
                        break;
                    }
                }
                let names: Vec<Name> = names.into_iter().skip_while(|n| matches!(n.as_str(), "crate" | "self" | "super")).collect();
                let span = Span::new(at.start, tokens[end.min(tokens.len() - 1)].1.end);
                // Rust's own library: nothing to read (nor rayon's, Surf's own: see `threads.sf`)
                // (nor num-bigint's, Surf's own big integers: see `bignum.sf`)
                if names.first().is_some_and(|n| matches!(n.as_str(), "std" | "core" | "alloc" | "rayon" | "num" | "num_bigint" | "num_traits" | "num_integer" | "num_rational")) || names.is_empty() {
                    return end + 1;
                }
                let found = (1..=names.len()).rev().find(|&n| {
                    let base = names[..n].iter().fold(dir.to_path_buf(), |p, s| p.join(s));
                    base.with_extension("sf").is_file() || base.join("mod.sf").is_file()
                });
                match found {
                    Some(n) => {
                        self.modules.extend(names[..n].iter().cloned());
                        let base = names[..n].iter().fold(dir.to_path_buf(), |p, s| p.join(s));
                        self.import_file(&[base.with_extension("sf"), base.join("mod.sf")], &format!("{}.sf", names[..n].join("/")), span);
                    }
                    None => {
                        let base = dir.join(&names[0]);
                        self.import_file(&[base.with_extension("sf")], &format!("{}.sf", names[0]), span);
                    }
                }
                end + 1
            }
            Some("import") if matches!(tokens.get(i + 1), Some((Token::Identifier(_), _))) && !self.js_import(tokens, i) => {
                // Python: `import a.b as c, d`
                let end = self.line_end(tokens, i);
                let mut k = i + 1;
                while k < end {
                    let mut names = Vec::new();
                    let start = tokens[k].1.start;
                    while let Some(n) = ident(k).filter(|_| k < end) {
                        names.push(n);
                        k += 1;
                        if k < end && tokens[k].0 == Token::Dot {
                            k += 1;
                        } else {
                            break;
                        }
                    }
                    if names.is_empty() {
                        break;
                    }
                    let span = Span::new(start, tokens[k - 1].1.end);
                    // (Python's `threading`: Surf's own, see `threads.sf`)
                    let built_in = self.surfs_own(&names, dir);
                    self.collections |= names.join(".") == "collections";
                    let numpy = names.join(".") == "numpy";
                    if !built_in {
                        self.modules.extend(names.iter().cloned());
                    }
                    if k < end && is_word(&tokens[k].0, "as") {
                        if let Some(alias) = ident(k + 1) {
                            if numpy {
                                self.numpy.push(alias);
                            } else if built_in {
                                self.imports.modules.push((alias, names.join(".").into()));
                            } else {
                                self.modules.insert(alias);
                            }
                        }
                        k += 2;
                    } else if numpy {
                        self.numpy.push(("numpy").into());
                    } else if built_in {
                        self.imports.modules.push((names.join(".").into(), names.join(".").into()));
                    }
                    let base = names.iter().fold(dir.to_path_buf(), |p, s| p.join(s));
                    if !built_in {
                        self.import_file(&[base.with_extension("sf"), base.join("mod.sf")], &format!("{}.sf", names.join("/")), span);
                    }
                    if k < end && tokens[k].0 == Token::Comma {
                        k += 1;
                    } else {
                        break;
                    }
                }
                let mut next = end;
                if tokens.get(next).is_some_and(|(t, _)| *t == Token::SemiColon) && self.same_line(tokens[next - 1].1.end, tokens[next].1.start) {
                    next += 1;
                }
                next
            }
            Some("from") => {
                // Python: `from a.b import x, y`
                let end = self.line_end(tokens, i);
                let mut names = Vec::new();
                let mut k = i + 1;
                while let Some(n) = ident(k) {
                    if n == "import" {
                        break;
                    }
                    names.push(n);
                    k += 1;
                    if tokens.get(k).is_some_and(|(t, _)| *t == Token::Dot) {
                        k += 1;
                    }
                }
                let span = Span::new(at.start, tokens[k.min(end) - 1].1.end);
                if self.surfs_own(&names, dir) {
                    self.collections |= names.join(".") == "collections";
                    // (`from bisect import insort as put, bisect`)
                    let mut n = k + 1;
                    while n < end {
                        if let Some(name) = ident(n) {
                            let alias = if n + 2 < end && is_word(&tokens[n + 1].0, "as") { ident(n + 2) } else { None };
                            n += if alias.is_some() { 2 } else { 0 };
                            self.imports.names.push((alias.unwrap_or_else(|| name.clone()), names.join("."), name));
                        }
                        n += 1;
                    }
                    // (`from numpy import zeros, ones`: those names, numpy's)
                    if names.join(".") == "numpy" {
                        for n in k + 1..end {
                            if let Token::Identifier(name) = &tokens[n].0 {
                                self.numpy_names.push(name.clone());
                            }
                        }
                    }
                    return end;
                }
                self.modules.extend(names.iter().cloned());
                let base = names.iter().fold(dir.to_path_buf(), |p, s| p.join(s));
                self.import_file(&[base.with_extension("sf"), base.join("mod.sf")], &format!("{}.sf", names.join("/")), span);
                end
            }
            // Go's `import "math/big"`: Surf's own (see `bignum.sf`); and `import "os"` (see `args.sf`)
            _ if matches!(tokens.get(i + 1), Some((Token::StringLiteral(path), _)) if GO_MODULES.contains(&path.as_str())) => {
                self.go_big |= matches!(tokens.get(i + 1), Some((Token::StringLiteral(path), _)) if path == "math/big");
                let next = i + 2;
                if tokens.get(next).is_some_and(|(t, _)| *t == Token::SemiColon) { next + 1 } else { next }
            }
            _ => {
                // JavaScript: `import { a } from "./b"`, `import * as b from "./b"`, `import b from "./b"`, `import "./b"`
                let mut k = i + 1;
                while k < tokens.len() && !matches!(tokens[k].0, Token::StringLiteral(_)) {
                    if is_word(&tokens[k].0, "as") || (is_word(&tokens[k].0, "from") && k == i + 2) {
                        // `* as board`, or a default import's name
                        let name = if is_word(&tokens[k].0, "as") { ident(k + 1) } else { ident(k - 1) };
                        if let Some(name) = name {
                            self.modules.insert(name);
                        }
                    }
                    k += 1;
                }
                let Some((Token::StringLiteral(written), file_at)) = tokens.get(k).cloned() else {
                    self.errors.push(Diagnostic::error("expected the file this imports from").label(at, "an import"));
                    return k;
                };
                let written = if Path::new(&*written).extension().is_some() { written } else { format!("{written}.sf").into() };
                let file = dir.join(written);
                if let Some(stem) = file.file_stem() {
                    self.modules.insert((&*stem.to_string_lossy()).into());
                }
                self.import_file(&[file], &written, Span::new(at.start, file_at.end));
                let mut next = k + 1;
                if tokens.get(next).is_some_and(|(t, _)| *t == Token::SemiColon) {
                    next += 1;
                }
                next
            }
        }
    }

    /// Whether the `import` at `tokens[i]` is JavaScript's (`import b from "./b"`).
    fn js_import(&self, tokens: &[Tok], i: usize) -> bool {
        is_word(&tokens.get(i + 2).map_or(Token::EOF, |(t, _)| t.clone()), "from")
            && matches!(tokens.get(i + 3), Some((Token::StringLiteral(_), _)))
    }

    // ------------------------------------------------------------ Rust's macro_rules!

    /// `tokens` with `macro_rules!` definitions taken out and their macros' uses replaced.
    fn rust_macros(&mut self, tokens: Vec<Tok>, depth: usize) -> Vec<Tok> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < tokens.len() {
            let (token, span) = &tokens[i];
            // `macro_rules! name { rules }`
            if is_word(token, "macro_rules")
                && tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::Bang)
                && let Some((Token::Identifier(name), _)) = tokens.get(i + 2).cloned()
                && let Some((inner, end)) = group(&tokens, i + 3)
            {
                match self.rules_of(&inner) {
                    Ok(rules) => {
                        self.rules.insert(name, rules);
                    }
                    Err((message, at)) => self.errors.push(Diagnostic::error(message).label(at.unwrap_or(*span), "in this `macro_rules!`")),
                }
                i = end;
                if tokens.get(i).is_some_and(|(t, _)| *t == Token::SemiColon) {
                    i += 1;
                }
                continue;
            }
            // `name!(...)`
            if let Token::Identifier(name) = token
                && tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::Bang)
                && let Some(rules) = self.rules.get(name).cloned()
                && let Some((input, end)) = group(&tokens, i + 2)
            {
                let call = Span::new(span.start, tokens[end - 1].1.end);
                let used = rules.iter().find_map(|rule| {
                    let mut bound = HashMap::default();
                    (matches(&rule.pattern, &input, 0, &mut bound, None) == Some(input.len())).then(|| (rule.clone(), bound))
                });
                let error = match used {
                    Some((rule, bound)) if depth < 64 => match transcribe(&rule.body, &bound, call) {
                        Ok(made) => {
                            out.extend(self.rust_macros(made, depth + 1));
                            None
                        }
                        Err(message) => Some(Diagnostic::error(message).label(call, format!("in `{name}!`"))),
                    },
                    Some(_) => Some(Diagnostic::error(format!("`{name}!` uses itself forever")).label(call, "used here")),
                    None => Some(
                        Diagnostic::error(format!("no rule of `{name}!` matches these values"))
                            .label(call, "used here")
                            .note(format!("`{name}!` has {} rule{}", rules.len(), if rules.len() == 1 { "" } else { "s" })),
                    ),
                };
                if let Some(error) = error {
                    self.errors.push(error);
                    out.push((Token::Invalid, call));
                }
                i = end;
                continue;
            }
            out.push(tokens[i].clone());
            i += 1;
        }
        out
    }

    /// The rules of a `macro_rules!` (the tokens inside its braces).
    fn rules_of(&self, tokens: &[Tok]) -> Result<Vec<Rule>, (Name, Option<Span>)> {
        let mut rules = Vec::new();
        let mut i = 0;
        while i < tokens.len() {
            let Some((pattern, after)) = group(tokens, i) else {
                return Err((("expected a rule: `(pattern) => { ... }`").into(), Some(tokens[i].1)));
            };
            let arrow = matches!((tokens.get(after), tokens.get(after + 1)), (Some((Token::Assign, _)), Some((Token::Greater, _))));
            if !arrow {
                return Err((("expected `=>` after a rule's pattern").into(), tokens.get(after).map(|(_, s)| *s)));
            }
            let Some((body, next)) = group(tokens, after + 2) else {
                return Err((("expected the rule's body in braces after `=>`").into(), tokens.get(after + 2).map(|(_, s)| *s)));
            };
            rules.push(Rule { pattern: matchers(&pattern)?, body });
            i = next;
            if tokens.get(i).is_some_and(|(t, _)| *t == Token::SemiColon) {
                i += 1;
            }
        }
        if rules.is_empty() {
            return Err((("a `macro_rules!` needs a rule").into(), None));
        }
        Ok(rules)
    }
}

fn count(n: usize) -> String {
    format!("{n} value{}", if n == 1 { "" } else { "s" })
}

/// A `macro_rules!` pattern's parts.
fn matchers(tokens: &[Tok]) -> Result<Vec<Matcher>, (Name, Option<Span>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].0 == Token::Dollar {
            match (tokens.get(i + 1), tokens.get(i + 2), tokens.get(i + 3)) {
                (Some((Token::Identifier(name), _)), Some((Token::Colon, _)), Some((Token::Identifier(kind), _))) => {
                    out.push(Matcher::Var(name.clone(), kind.clone()));
                    i += 4;
                    continue;
                }
                (Some((Token::LParen, _)), _, _) => {
                    let Some((inner, after)) = group(tokens, i + 1) else {
                        return Err((("`$(` isn't closed").into(), Some(tokens[i].1)));
                    };
                    let op = |t: Option<&Tok>| match t.map(|(t, _)| t) {
                        Some(Token::Star) => Some('*'),
                        Some(Token::Plus) => Some('+'),
                        Some(Token::Question) => Some('?'),
                        _ => None,
                    };
                    let (sep, op, next) = match op(tokens.get(after)) {
                        Some(op) => (None, op, after + 1),
                        None => match op(tokens.get(after + 1)) {
                            Some(op) => (tokens.get(after).map(|(t, _)| t.clone()), op, after + 2),
                            None => return Err((("expected `*`, `+` or `?` after `$( ... )`").into(), tokens.get(after).map(|(_, s)| *s))),
                        },
                    };
                    out.push(Matcher::Repeat(matchers(&inner)?, sep, op));
                    i = next;
                    continue;
                }
                _ => return Err((("expected `$name:kind` or `$( ... )`").into(), Some(tokens[i].1))),
            }
        }
        out.push(Matcher::Token(tokens[i].0.clone()));
        i += 1;
    }
    Ok(out)
}

/// The variables of a pattern (inside repetitions too).
fn variables(pattern: &[Matcher], out: &mut Vec<Name>) {
    for m in pattern {
        match m {
            Matcher::Var(name, _) => out.push(name.clone()),
            Matcher::Repeat(inner, _, _) => variables(inner, out),
            Matcher::Token(_) => {}
        }
    }
}

/// Match `pattern` against `input` from `pos`, binding its variables; `follow` is the token that
/// comes after it (an expression stops there). Returns where the match ends.
fn matches(pattern: &[Matcher], input: &[Tok], mut pos: usize, bound: &mut HashMap<Name, Bound>, follow: Option<&Token>) -> Option<usize> {
    for (k, m) in pattern.iter().enumerate() {
        // what comes after this part: the next token written in the pattern, or what follows it
        let next = match pattern.get(k + 1) {
            Some(Matcher::Token(t)) => Some(t),
            Some(Matcher::Repeat(..)) => None,
            Some(Matcher::Var(..)) => None,
            None => follow,
        };
        match m {
            Matcher::Token(t) => {
                if input.get(pos).map(|(x, _)| x) != Some(t) {
                    return None;
                }
                pos += 1;
            }
            Matcher::Var(name, kind) => {
                let end = fragment(kind, input, pos, next)?;
                bound.insert(name.clone(), Bound::One(input[pos..end].to_vec(), kind.clone()));
                pos = end;
            }
            Matcher::Repeat(inner, sep, op) => {
                let mut rounds = Vec::new();
                loop {
                    let mut at = pos;
                    if !rounds.is_empty() {
                        match sep {
                            Some(s) if input.get(at).map(|(x, _)| x) == Some(s) => at += 1,
                            Some(_) => break,
                            None => {}
                        }
                    }
                    if at >= input.len() {
                        break;
                    }
                    let mut round = HashMap::default();
                    match matches(inner, input, at, &mut round, sep.as_ref().or(next)) {
                        Some(end) if end > at => {
                            rounds.push(round);
                            pos = end;
                        }
                        _ => break,
                    }
                    if *op == '?' {
                        break;
                    }
                }
                if *op == '+' && rounds.is_empty() {
                    return None;
                }
                let mut names = Vec::new();
                variables(inner, &mut names);
                for name in names {
                    bound.insert(name, Bound::Many(rounds.clone()));
                }
            }
        }
    }
    Some(pos)
}

/// Where a `$x:kind` starting at `input[pos]` ends (before `follow`, for an expression).
fn fragment(kind: &str, input: &[Tok], pos: usize, follow: Option<&Token>) -> Option<usize> {
    let first = &input.get(pos)?.0;
    match kind {
        "ident" => matches!(first, Token::Identifier(_)).then_some(pos + 1),
        "literal" => match first {
            Token::NumberLiteral(_) | Token::StringLiteral(_) | Token::CharLiteral(_) | Token::ByteLiteral(_) => Some(pos + 1),
            Token::Identifier(w) if matches!(w.as_str(), "true" | "false") => Some(pos + 1),
            Token::Minus if matches!(input.get(pos + 1), Some((Token::NumberLiteral(_), _))) => Some(pos + 2),
            _ => None,
        },
        "tt" => match group(input, pos) {
            Some((_, end)) => Some(end),
            None if closes(first) => None,
            None => Some(pos + 1),
        },
        "block" => matches!(first, Token::LBrace).then(|| group(input, pos).map(|(_, end)| end)).flatten(),
        // `expr`, `ty`, `pat`, `path`, `stmt`: up to the `,` or `;` (or what follows) outside brackets
        _ => {
            let mut depth = 0usize;
            let mut end = pos;
            while end < input.len() {
                let t = &input[end].0;
                if depth == 0 && (matches!(t, Token::Comma | Token::SemiColon) || Some(t) == follow || (*t == Token::Assign && matches!(input.get(end + 1), Some((Token::Greater, _))))) {
                    break;
                }
                if opens(t) {
                    depth += 1;
                } else if closes(t) {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                end += 1;
            }
            (end > pos).then_some(end)
        }
    }
}

/// A rule's `body` with its variables replaced by what they matched (`bound`), placed at `span`.
fn transcribe(body: &[Tok], bound: &HashMap<Name, Bound>, span: Span) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < body.len() {
        if body[i].0 == Token::Dollar {
            match body.get(i + 1) {
                Some((Token::Identifier(name), _)) => {
                    match bound.get(name) {
                        Some(Bound::One(tokens, kind)) => {
                            // an expression stays one: `square!(1 + 2)` is `(1 + 2) * (1 + 2)`
                            let wrap = kind == "expr" && tokens.len() > 1;
                            if wrap {
                                out.push((Token::LParen, span));
                            }
                            out.extend(respan(tokens, span));
                            if wrap {
                                out.push((Token::RParen, span));
                            }
                        }
                        Some(Bound::Many(_)) => return Err(format!("`${name}` matched many times: use it inside `$( ... )*`")),
                        None => return Err(format!("no `${name}` in the rule's pattern")),
                    }
                    i += 2;
                    continue;
                }
                Some((Token::LParen, _)) => {
                    let Some((inner, after)) = group(body, i + 1) else { return Err("`$(` isn't closed".to_string()) };
                    let (sep, next) = match body.get(after).map(|(t, _)| t) {
                        Some(Token::Star | Token::Plus | Token::Question) => (None, after + 1),
                        Some(t) => (Some(t.clone()), after + 2),
                        None => return Err("expected `*` after `$( ... )`".to_string()),
                    };
                    // the rounds of the repetitions whose variables are used inside
                    let rounds = inner
                        .iter()
                        .filter_map(|(t, _)| match t {
                            Token::Identifier(n) => match bound.get(n) {
                                Some(Bound::Many(rounds)) => Some(rounds.clone()),
                                _ => None,
                            },
                            _ => None,
                        })
                        .max_by_key(Vec::len)
                        .unwrap_or_default();
                    for (k, round) in rounds.iter().enumerate() {
                        if k > 0
                            && let Some(s) = &sep
                        {
                            out.push((s.clone(), span));
                        }
                        let mut here = bound.clone();
                        here.extend(round.clone());
                        out.extend(transcribe(&inner, &here, span)?);
                    }
                    i = next;
                    continue;
                }
                _ => {}
            }
        }
        out.push((body[i].0.clone(), span));
        i += 1;
    }
    Ok(out)
}

/// Works out an `#if`'s condition: C's operators (and Python's `and`, `or`, `not`) on ints.
struct Eval<'a> {
    tokens: &'a [Tok],
    pos: usize,
}

impl Eval<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos).map(|(t, _)| t)
    }

    fn eat(&mut self, ops: &[Token]) -> Option<Token> {
        let t = self.peek()?.clone();
        let (or, and) = (is_word(&t, "or"), is_word(&t, "and"));
        let found = ops.contains(&t) || (ops.contains(&Token::OrOr) && or) || (ops.contains(&Token::AndAnd) && and);
        if !found {
            return None;
        }
        self.pos += 1;
        Some(if or {
            Token::OrOr
        } else if and {
            Token::AndAnd
        } else {
            t
        })
    }

    fn ternary(&mut self) -> Result<i64, String> {
        let cond = self.binary(0)?;
        if self.eat(&[Token::Question]).is_some() {
            let a = self.ternary()?;
            if self.eat(&[Token::Colon]).is_none() {
                return Err("`:`".to_string());
            }
            let b = self.ternary()?;
            return Ok(if cond != 0 { a } else { b });
        }
        Ok(cond)
    }

    /// Binary operators, loosest first.
    fn binary(&mut self, level: usize) -> Result<i64, String> {
        const LEVELS: &[&[Token]] = &[
            &[Token::OrOr],
            &[Token::AndAnd],
            &[Token::Pipe],
            &[Token::Caret],
            &[Token::Ampersand],
            &[Token::EqualEqual, Token::BangEqual],
            &[Token::Less, Token::LessEqual, Token::Greater, Token::GreaterEqual],
            &[Token::Shl, Token::Shr],
            &[Token::Plus, Token::Minus],
            &[Token::Star, Token::Slash, Token::Percent],
        ];
        if level == LEVELS.len() {
            return self.unary();
        }
        let mut left = self.binary(level + 1)?;
        while let Some(op) = self.eat(LEVELS[level]) {
            let right = self.binary(level + 1)?;
            left = match op {
                Token::OrOr => i64::from(left != 0 || right != 0),
                Token::AndAnd => i64::from(left != 0 && right != 0),
                Token::Pipe => left | right,
                Token::Caret => left ^ right,
                Token::Ampersand => left & right,
                Token::EqualEqual => i64::from(left == right),
                Token::BangEqual => i64::from(left != right),
                Token::Less => i64::from(left < right),
                Token::LessEqual => i64::from(left <= right),
                Token::Greater => i64::from(left > right),
                Token::GreaterEqual => i64::from(left >= right),
                Token::Shl => left.wrapping_shl(right as u32),
                Token::Shr => left.wrapping_shr(right as u32),
                Token::Plus => left.wrapping_add(right),
                Token::Minus => left.wrapping_sub(right),
                Token::Star => left.wrapping_mul(right),
                Token::Slash | Token::Percent if right == 0 => return Err("a number other than 0 to divide by".to_string()),
                Token::Slash => left / right,
                _ => left % right,
            };
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<i64, String> {
        if self.eat(&[Token::Bang]).is_some() {
            return Ok(i64::from(self.unary()? == 0));
        }
        if self.peek().is_some_and(|t| is_word(t, "not")) {
            self.pos += 1;
            return Ok(i64::from(self.unary()? == 0));
        }
        if self.eat(&[Token::Minus]).is_some() {
            return Ok(self.unary()?.wrapping_neg());
        }
        if self.eat(&[Token::Tilde]).is_some() {
            return Ok(!self.unary()?);
        }
        if self.eat(&[Token::Plus]).is_some() {
            return self.unary();
        }
        let Some(token) = self.peek().cloned() else { return Err("a value".to_string()) };
        self.pos += 1;
        match token {
            Token::NumberLiteral(text) => Ok(super::lexer::whole_number(&text).map(|n| n as i64).or_else(|| text.parse::<f64>().ok().map(|f| f as i64)).unwrap_or(0)),
            Token::CharLiteral(c) => Ok(c as i64),
            Token::ByteLiteral(b) => Ok(i64::from(b)),
            Token::Identifier(w) if w == "true" || w == "True" => Ok(1),
            // a name that isn't a macro is 0, as in C
            Token::Identifier(_) => Ok(0),
            Token::LParen => {
                let value = self.ternary()?;
                if self.eat(&[Token::RParen]).is_none() {
                    return Err("`)`".to_string());
                }
                Ok(value)
            }
            _ => {
                self.pos -= 1;
                Err("a value".to_string())
            }
        }
    }
}
