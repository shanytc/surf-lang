//! Generics: a function, struct or enum written once for any type.
//!
//! - Rust, TypeScript, Java, C#: `fn max<T>(a: T, b: T) -> T`, `struct Pair<T> { a: T, b: T }`,
//!   `impl<T> Pair<T> { ... }`, `enum Either<A, B> { ... }`, Java's `<T> T max(T a, T b)`
//! - C++: `template <typename T> T max(T a, T b) { ... }`, `template <class T, int N> struct ...`
//! - Go: `type Pair[T any] struct { ... }`, used as `Pair[int]`
//! - Python: `def first[T](a: T, b: T) -> T:`, `class Pair[T]:`
//!
//! Used with its types written (`Pair<int>`, `max<float>(1.5, 2.5)`), or left to be worked out
//! from a call's values (`max(1, 2)`: see `infer`). A parameter can have a default
//! (`struct Buffer<T = int>`) and can be a number (`struct Grid<T, const N: int>`).
//!
//! Each use with types of its own is a copy, as in Rust and C++: `max<int>` and `max<float>`
//! are two functions, and `Pair<int>` is a struct of two ints. The copies are made here, of
//! tokens, before the parser reads the program: a generic definition is cut out and kept as a
//! template, each use becomes one name (`Pair<int>`: a name the parser reads as any other), and
//! for each such name the template is written out once more with its parameters replaced by
//! the types, until no new name appears. What a copy does with its types is checked as any code
//! is, in the copy.

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};
use std::collections::VecDeque;

use super::token::Token;
use crate::diagnostics::{Diagnostic, Span};

type Tok = (Token, Span);

/// One parameter of a generic: its name, and the type (or number) it is when none is given.
#[derive(Debug, Clone)]
struct Param {
    name: Name,
    default: Option<Vec<Token>>,
}

/// A generic definition, cut out of the program.
#[derive(Debug, Clone)]
struct Template {
    params: Vec<Param>,
    /// its tokens, without its list of parameters
    item: Vec<Tok>,
    /// where its name is among them
    name_at: usize,
    /// whether it's a function (a use of it is followed by `(`)
    function: bool,
    /// the `impl` blocks written for it: each one's own names for the parameters, and its tokens
    impls: Vec<(Vec<Name>, Vec<Tok>, Vec<Body>)>,
    /// whether it's one of Surf's libraries'
    library: bool,
}

/// What the functions of `threads.sf` that stand for some types' methods start with: a
/// channel's (`rx.iter()` is `channel_iter(rx)`), a parallel iterator's (`it.map(f)` is
/// `par_map(it, f)`), a pool's.
const LIBRARY_PREFIXES: [&str; 8] = ["__sf_number_", "channel_", "par_", "par_mut_", "par_range_", "pool_", "array_", "vector_"];

fn word(tok: Option<&Tok>) -> Option<&str> {
    match tok {
        Some((Token::Identifier(w), _)) => Some(w.as_str()),
        _ => None,
    }
}

/// A token as it's written, for the name of a copy (`Pair<int>`, `Grid<int,3>`).
fn text(token: &Token) -> String {
    match token {
        Token::Identifier(w) | Token::NumberLiteral(w) => w.to_string(),
        other => other.symbol().to_string(),
    }
}

/// Where the list opened at `tokens[open]` (a `<` or a `[`) closes; a `>>` closes two.
/// `None` if what's inside isn't a list of types and numbers.
fn close_of(tokens: &[Tok], open: usize) -> Option<usize> {
    let square = tokens[open].0 == Token::LBracket;
    let mut depth = 0i32;
    let mut i = open;
    while i < tokens.len() {
        match &tokens[i].0 {
            Token::Less if !square => depth += 1,
            Token::LBracket => depth += 1,
            Token::Greater if !square => depth -= 1,
            Token::Shr if !square => depth -= 2,
            Token::RBracket => depth -= 1,
            Token::Identifier(_) | Token::NumberLiteral(_) | Token::Comma | Token::Star | Token::Ampersand | Token::Colon | Token::Assign | Token::SemiColon | Token::ColonColon | Token::Question => {}
            // (a function's type among them: `List<fn(int) -> int>`)
            Token::LParen | Token::RParen | Token::Arrow if i > open => {}
            Token::Less | Token::Greater | Token::Shr => {}
            _ if i == open => {}
            _ => return None,
        }
        if depth <= 0 && i > open {
            return (depth == 0).then_some(i);
        }
        i += 1;
    }
    None
}

/// Where the `(` at `tokens[open]` closes.
fn close_of_round(tokens: &[Tok], open: usize) -> Option<usize> {
    let mut depth = 0i32;
    (open..tokens.len()).find(|&k| {
        match tokens[k].0 {
            Token::LParen => depth += 1,
            Token::RParen => depth -= 1,
            _ => {}
        }
        depth == 0
    })
}

/// Where the `;` and the `]` of the `[value; count]` at `tokens[open]` are, if it's one.
fn repeated(tokens: &[Tok], open: usize) -> Option<(usize, usize)> {
    let (mut depth, mut semi) = (0i32, None);
    for (k, (token, _)) in tokens.iter().enumerate().skip(open) {
        match token {
            Token::LBracket | Token::LParen | Token::LBrace => depth += 1,
            Token::RBracket | Token::RParen | Token::RBrace => depth -= 1,
            Token::SemiColon if depth == 1 => semi = Some(k),
            _ => {}
        }
        if depth == 0 {
            return semi.map(|semi| (semi, k));
        }
    }
    None
}

/// The parts of a list between `tokens[open]` and `tokens[close]`, split at its commas.
fn parts(tokens: &[Tok], open: usize, close: usize) -> Vec<Vec<Tok>> {
    let mut out = vec![Vec::new()];
    let mut depth = 0i32;
    for tok in &tokens[open + 1..close] {
        match tok.0 {
            Token::Less | Token::LBracket | Token::LParen => depth += 1,
            Token::Greater | Token::RBracket | Token::RParen => depth -= 1,
            Token::Shr => depth -= 2,
            Token::Comma if depth == 0 => {
                out.push(Vec::new());
                continue;
            }
            _ => {}
        }
        out.last_mut().unwrap().push(tok.clone());
    }
    // (a `>>` that closes the list closes the one inside it too: that one's `>` is put back)
    if tokens[close].0 == Token::Shr
        && let Some(last) = out.last_mut()
    {
        last.push((Token::Greater, tokens[close].1));
    }
    if out.last().is_some_and(Vec::is_empty) {
        out.pop();
    }
    out
}

/// The parameters written in a list: `T`, `T: Shape`, `T extends Shape`, `T any` (Go),
/// `typename T`, `class T = int`, `const N: int`, `int N` (C++).
fn params(list: Vec<Vec<Tok>>) -> Vec<Param> {
    list.into_iter()
        .filter_map(|part| {
            let (own, default) = match part.iter().position(|(t, _)| *t == Token::Assign) {
                Some(at) => (&part[..at], Some(part[at + 1..].iter().map(|(t, _)| t.clone()).collect())),
                None => (&part[..], None),
            };
            let words: Vec<&str> = own.iter().take_while(|(t, _)| *t != Token::Colon).filter_map(|t| word(Some(t))).collect();
            let name = match &words[..] {
                ["typename" | "class" | "const", name, ..] => name,
                // (`int N`: a number; `T any`, `T extends Shape`: a type)
                [kind, name] if super::parser::type_named(kind).is_some() => name,
                [name, ..] => name,
                [] => return None,
            };
            Some(Param { name: name.into(), default })
        })
        .collect()
}

/// Where the `{` and `}` of a function's body are, `at` being its `fn`, if what's before them says what it gives (no type
/// left to be worked out from the body).
fn body(tokens: &[Tok], at: usize) -> Option<(usize, usize)> {
    if word(tokens.get(at)) != Some("fn") || word(tokens.get(at + 1)).is_none() || tokens.get(at + 2).is_none_or(|(t, _)| *t != Token::LParen) {
        return None;
    }
    let mut open = close_of_round(tokens, at + 2)? + 1;
    if tokens.get(open)?.0 == Token::Arrow {
        open += 1;
        while match &tokens.get(open)?.0 {
            Token::Identifier(w) => !matches!(w.as_str(), "_" | "auto" | "var"),
            Token::Star | Token::Less | Token::Greater | Token::Shr | Token::Comma => true,
            _ => false,
        } {
            open += 1;
        }
    }
    if tokens.get(open)?.0 != Token::LBrace {
        return None;
    }
    let mut depth = 0usize;
    let close = (open..tokens.len()).find(|&k| {
        match tokens[k].0 {
            Token::LBrace => depth += 1,
            Token::RBrace => depth -= 1,
            _ => {}
        }
        depth == 0
    })?;
    Some((open, close))
}

/// (`head` is where the whole definition starts: its first word.)
/// Where the item that starts at `tokens[start]` ends (the index after its last token): after
/// the `}` that closes its first `{`, or at a `;` before any `{` (`struct Wrapper<T>(T);`); for
/// Python's `def name(...):`, before the first line that isn't indented more than the `def`.
pub(super) fn item_end(tokens: &[Tok], start: usize, input: &[char], head: usize) -> (usize, Option<usize>) {
    let column = |pos: usize| {
        let line = input[..pos.min(input.len())].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
        pos - line
    };
    let new_line = |from: usize, to: usize| input[from.min(input.len())..to.min(input.len())].contains(&'\n');
    let mut round = 0i32;
    let mut i = start;
    while i < tokens.len() {
        match tokens[i].0 {
            Token::LParen | Token::LBracket => round += 1,
            Token::RParen | Token::RBracket => round -= 1,
            Token::SemiColon if round == 0 => return (i + 1, None),
            Token::LBrace if round == 0 => {
                let mut depth = 0i32;
                while i < tokens.len() {
                    match tokens[i].0 {
                        Token::LBrace => depth += 1,
                        Token::RBrace => {
                            depth -= 1;
                            if depth == 0 {
                                let after = i + 1;
                                return (if tokens.get(after).is_some_and(|(t, _)| *t == Token::SemiColon) { after + 1 } else { after }, None);
                            }
                        }
                        Token::EOF => return (i, None),
                        _ => {}
                    }
                    i += 1;
                }
                return (i, None);
            }
            // Python: the `:` that ends the line
            Token::Colon if round == 0 && tokens.get(i + 1).is_some_and(|(_, next)| tokens[i].1.start < next.start && new_line(tokens[i].1.start, next.start)) => {
                let indent = column(tokens[head].1.start);
                let mut j = i + 1;
                while j < tokens.len() && tokens[j].0 != Token::EOF && column(tokens[j].1.start) > indent {
                    j += 1;
                }
                return (j, Some(i));
            }
            Token::EOF => return (i, None),
            _ => {}
        }
        i += 1;
    }
    (i, None)
}

/// The tokens `tokens[from..end]` of a definition; one whose body is the lines indented under a
/// `:` (Python; the `:` is `tokens[colon]`) gets braces around its body, so that where it ends
/// doesn't depend on what's written after it (a copy is written elsewhere).
fn braced(tokens: &[Tok], from: usize, end: usize, colon: Option<usize>) -> Vec<Tok> {
    let mut item: Vec<Tok> = tokens[from..end].to_vec();
    if let Some(colon) = colon.filter(|c| (from..end).contains(c)) {
        item[colon - from].0 = Token::LBrace;
        let last = item.last().map_or(Span::at(0), |(_, span)| *span);
        item.push((Token::RBrace, last));
    }
    item
}

/// A Go struct's fields (`name Type`, one on each line, between the braces of `item`) written
/// `name: Type,`.
fn go_fields(item: &mut Vec<Tok>, input: &[char]) {
    let line = |pos: usize| input[..pos.min(input.len())].iter().filter(|&&c| c == '\n').count();
    let Some(open) = item.iter().position(|(t, _)| *t == Token::LBrace) else { return };
    let mut out: Vec<Tok> = item[..=open].to_vec();
    let mut k = open + 1;
    while k < item.len() && item[k].0 != Token::RBrace {
        let at = line(item[k].1.start);
        out.push(item[k].clone());
        out.push((Token::Colon, item[k].1));
        k += 1;
        while k < item.len() && item[k].0 != Token::RBrace && line(item[k].1.start) == at {
            if item[k].0 != Token::Comma && item[k].0 != Token::SemiColon {
                out.push(item[k].clone());
            }
            k += 1;
        }
        out.push((Token::Comma, item[k - 1].1));
    }
    out.extend(item[k..].iter().cloned());
    *item = out;
}

/// `tokens` with every language's way of writing a list made Surf's own, `List<T>` (see
/// `lists.sf`), and what makes one:
///
/// - `Vec<int>`, `std::vector<int>`, `ArrayList<int>`, `list[int]`, `int[]`, Go's `[]int`
/// - `vec![1, 2, 3]` and Go's `[]int{1, 2, 3}`: the values in brackets (an array, which is a
///   list where one is wanted or as soon as it grows)
/// - `Vec::new()`, `list()`: no values, in brackets; `new ArrayList<int>()`, `make([]int, 0)`:
///   a new `List<int>`
/// - `std::vector<int> xs = {1, 2, 3};`: its braces are brackets
/// - Go's `xs = append(xs, 4)`: `xs.push(4)`
///
/// Whether there's any sign of a list in them (the file lists are written in is added if so).
/// `theirs`: there is in the libraries' it uses.
pub fn list_spellings(mut tokens: Vec<Tok>, theirs: bool) -> (Vec<Tok>, bool) {
    // (a `range` of the program's own is left alone)
    let own_range = own_range(&tokens);
    // (a big program's functions, on several threads: nothing written of a list goes on after a `}`
    // that ends one, outside every other)
    let threads = crate::fast::threads(tokens.len(), 50_000);
    if threads > 1 && !crate::fast::any_at(tokens.len(), |i| may_be_list(&tokens, i)) {
        return if theirs { (new_lists(tokens), true) } else { (tokens, false) };
    }
    if threads < 2 {
        let (tokens, any) = lists_written(tokens, own_range);
        return if any || theirs { (new_lists(tokens), true) } else { (tokens, false) };
    }
    let (each, mut depth, mut from) = (tokens.len() / (threads * 4), 0i32, 0);
    let mut ends = Vec::new();
    for (i, w) in tokens.windows(2).enumerate() {
        match w[0].0 {
            Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
            Token::RParen | Token::RBracket => depth -= 1,
            Token::RBrace => {
                depth -= 1;
                if depth == 0 && i - from >= each && word(Some(&w[1])).is_some() {
                    ends.push(i + 1 - from);
                    from = i + 1;
                }
            }
            _ => {}
        }
    }
    let mut parts = Vec::new();
    let mut rest = &mut tokens[..];
    for len in ends {
        let (part, more) = rest.split_at_mut(len);
        parts.push(std::sync::Mutex::new(part));
        rest = more;
    }
    parts.push(std::sync::Mutex::new(rest));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let made = crate::fast::abreast(threads, |_| {
        let mut made = Vec::new();
        loop {
            let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some(part) = parts.get(at) else { return made };
            let own: Vec<Tok> = part.lock().unwrap().iter_mut().map(taken).collect();
            let (own, any) = lists_written(own, own_range);
            made.push((at, own, any));
        }
    });
    let mut made: Vec<_> = made.into_iter().flatten().collect();
    made.sort_by_key(|(at, ..)| *at);
    let any = theirs || made.iter().any(|(_, _, any)| *any);
    if any {
        // (those parts that have what that looks for)
        let looked_for = |own: &[Tok]| own.iter().any(|t| matches!(word(Some(t)), Some("List" | "append")));
        let parts: Vec<std::sync::Mutex<&mut Vec<Tok>>> = made.iter_mut().map(|(_, own, _)| std::sync::Mutex::new(own)).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        crate::fast::abreast(threads, |_| {
            while let Some(part) = parts.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let mut own = part.lock().unwrap();
                if looked_for(&own) {
                    **own = new_lists(std::mem::take(&mut **own));
                }
            }
        });
    }
    let more = made.iter().map(|(_, own, _)| own.len()).sum::<usize>() / 8;
    (crate::fast::joined(made.into_iter().map(|(_, own, _)| own).collect(), more, |_, _| {}), any)
}

/// Whether `tokens` have a `range` of their own.
pub fn own_range(tokens: &[Tok]) -> bool {
    tokens.windows(2).any(|w| super::algorithms::declares(&w[0].0) && word(Some(&w[1])) == Some("range"))
}

/// Whether there's something at `tokens[i]` that `lists_written` may change, or see a sign of a list in.
fn may_be_list(tokens: &[Tok], i: usize) -> bool {
    let next = tokens.get(i + 1).map(|(t, _)| t);
    match &tokens[i].0 {
        Token::Identifier(w) => {
            matches!(w.as_str(), "List" | "Arrays" | "std" | "vec" | "Vec" | "vector" | "list" | "ArrayList" | "LinkedList") || (next == Some(&Token::LParen) && (takes_lists(w) || takes_generated(w) || w == "range"))
        }
        Token::LBracket => next == Some(&Token::RBracket) || comprehension(tokens, i).is_some(),
        Token::Dot => word(tokens.get(i + 1)).is_some_and(lists_method),
        _ => false,
    }
}

/// Whether `f` is one of Python's functions of lists, which take an array's values as a list too.
fn takes_lists(f: &str) -> bool {
    matches!(f, "sum" | "sorted" | "zip" | "sorted_by" | "sorted_desc" | "sorted_by_desc" | "min_by" | "max_by" | "min_or" | "max_or" | "min_by_or" | "max_by_or" | "enumerate")
}

/// Whether `f` is one of Python's functions that go through what a generator gives, `f(x * x for x in xs)`.
fn takes_generated(f: &str) -> bool {
    matches!(f, "sum" | "any" | "all" | "min" | "max" | "sorted" | "list" | "set" | "tuple" | "join")
}

/// Whether what comes after `before` is what a `for` goes through: `for i in`, `for (a, b) in`.
fn after_for(before: &[Tok]) -> bool {
    word(before.last()) == Some("in")
        && before[..before.len() - 1]
            .iter()
            .rev()
            .find(|(t, _)| !matches!(t, Token::Comma | Token::LParen | Token::RParen) && !matches!(t, Token::Identifier(w) if !matches!(w.as_str(), "for" | "if" | "while" | "and" | "or" | "not" | "return" | "elif" | "in")))
            .is_some_and(|(t, _)| matches!(t, Token::Identifier(w) if w == "for"))
}

/// Whether `method` is one of a list's (or gives one).
fn lists_method(method: &str) -> bool {
    matches!(method, "push" | "append" | "push_back" | "add" | "insert" | "pop" | "pop_at" | "remove" | "clear" | "extend" | "reserve" | "sort" | "split" | "split_whitespace" | "splitlines" | "lines" | "join")
}

/// The first half of `list_spellings`: the types made `List<...>` and the values `[...]`, and whether
/// there may be any list.
fn lists_written(mut tokens: Vec<Tok>, own_range: bool) -> (Vec<Tok>, bool) {
    let builtin = |t: Option<&Tok>| word(t).is_some_and(|w| super::parser::type_named(w).is_some() || w.chars().next().is_some_and(char::is_uppercase));
    let list = |span: Span| (Token::Identifier(("List").into()), span);
    let mut any = false;
    // Java's `List.of(a, b)` and `Arrays.asList(a, b)`: the values in brackets, `[a, b]`
    let mut i = 0;
    while i + 3 < tokens.len() {
        let named = |k: usize, w: &str| word(tokens.get(i + k)) == Some(w);
        let after_dot = i > 0 && tokens[i - 1].0 == Token::Dot;
        if !after_dot && ((named(0, "List") && named(2, "of")) || (named(0, "Arrays") && named(2, "asList"))) && tokens[i + 1].0 == Token::Dot && tokens[i + 3].0 == Token::LParen {
            let mut depth = 0;
            let close = (i + 3..tokens.len()).find(|&k| {
                match tokens[k].0 {
                    Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                    Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                    _ => {}
                }
                depth == 0
            });
            if let Some(close) = close {
                tokens[close].0 = Token::RBracket;
                tokens[i + 3].0 = Token::LBracket;
                tokens.drain(i..i + 3);
                any = true;
                continue;
            }
        }
        i += 1;
    }
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let (token, span) = (&tokens[i].0, tokens[i].1);
        let next = |k: usize| tokens.get(i + k).map(|(t, _)| t);
        let name = word(tokens.get(i));
        // `[[1, 2, 3], [4], []]`: a list of lists
        if *token == Token::LBracket
            && next(1) == Some(&Token::LBracket)
            && let Some((made, close)) = list_of_lists(&tokens, i, &out)
        {
            any = true;
            tokens.splice(i..=close, made);
            // (its `[`, and on to what's in it)
            out.push(taken(&mut tokens[i]));
            i += 1;
            continue;
        }
        // Python's `[x * 2 for x in xs if x > 0]`: `(xs).filter(|x| x > 0).map(|x| x * 2)`
        if *token == Token::LBracket
            && let Some(parts) = comprehension(&tokens, i)
        {
            any = true;
            let (close, value, variable, mut source, condition, at_for, at_if) = parts;
            // (`range(n)` where a list is wanted)
            if word(source.first()) == Some("range") && source.get(1).is_some_and(|(t, _)| *t == Token::LParen) {
                source[0].0 = Token::Identifier(range_list(&source, 1).into());
            }
            let lambda = |out: &mut Vec<Tok>, method: &str, at: Span, body: &[Tok]| {
                out.extend([(Token::Dot, at), (Token::Identifier(method.into()), at), (Token::LParen, at), (Token::Pipe, at), variable.clone(), (Token::Pipe, at)]);
                out.extend(body.iter().cloned());
                out.push((Token::RParen, at));
            };
            let mut made = vec![(Token::LParen, span)];
            made.extend(source);
            made.push((Token::RParen, span));
            if let (Some(condition), Some(at)) = (&condition, at_if) {
                lambda(&mut made, "filter", at, condition);
            }
            lambda(&mut made, "map", at_for, &value);
            // (and on to what's in it)
            tokens.splice(i..=close, made);
            continue;
        }
        // Python's `sum(x * x for x in xs)`: of the list `[x * x for x in xs]`. `any(x > 2 for x in xs if x < 9)`
        // stops at the first that is: `(xs).some(|x| (x < 9) && (x > 2))`, and `all` at the first that isn't
        if *token == Token::LParen
            && let Some(f) = word(out.last()).filter(|f| takes_generated(f)).map(str::to_string)
            && let Some((close, value, variable, mut source, condition, at_for, _)) = comprehension(&tokens, i)
        {
            any = true;
            let of = out.len() >= 2 && matches!(out[out.len() - 2].0, Token::Dot | Token::ColonColon);
            if of || !matches!(f.as_str(), "any" | "all") {
                let end = tokens[close].1;
                // (`list(...)` of one: the list itself)
                if f == "list" && !of {
                    out.pop();
                    (tokens[i].0, tokens[close].0) = (Token::LBracket, Token::RBracket);
                    continue;
                }
                tokens.insert(close, (Token::RBracket, end));
                tokens.insert(i + 1, (Token::LBracket, span));
                out.push(taken(&mut tokens[i]));
                i += 1;
                continue;
            }
            if !own_range && word(source.first()) == Some("range") && source.get(1).is_some_and(|(t, _)| *t == Token::LParen) {
                source[0].0 = Token::Identifier(range_list(&source, 1).into());
            }
            out.pop();
            let mut made = vec![(Token::LParen, span)];
            made.extend(source);
            let method = if f == "any" { "some" } else { "every" };
            made.extend([(Token::RParen, span), (Token::Dot, at_for), (Token::Identifier(method.into()), at_for), (Token::LParen, at_for), (Token::Pipe, at_for), variable, (Token::Pipe, at_for)]);
            if let Some(condition) = condition {
                if f == "all" {
                    made.push((Token::Bang, at_for));
                }
                made.push((Token::LParen, at_for));
                made.extend(condition);
                made.extend([(Token::RParen, at_for), (if f == "any" { Token::AndAnd } else { Token::OrOr }, at_for)]);
            }
            made.push((Token::LParen, at_for));
            made.extend(value);
            made.extend([(Token::RParen, at_for), (Token::RParen, tokens[close].1)]);
            tokens.splice(i..=close, made);
            continue;
        }
        // Python's `range(...)` where it isn't what a `for` goes through: the list of its numbers, and with no list
        // made, `sum(range(n))` and `x in range(a, b)`
        if name == Some("range") && !own_range && next(1) == Some(&Token::LParen) {
            let before = out.last().map(|(t, _)| t);
            let given_to = |f: &str| before == Some(&Token::LParen) && word(out.len().checked_sub(2).and_then(|k| out.get(k))) == Some(f) && !(out.len() >= 3 && out[out.len() - 3].0 == Token::Dot);
            let (summed, listed) = (given_to("sum"), given_to("list"));
            let alone = || {
                let mut depth = 0;
                let close = (i + 1..tokens.len()).find(|&k| {
                    match tokens[k].0 {
                        Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                        Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                        _ => {}
                    }
                    depth == 0
                });
                close.is_some_and(|k| tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::RParen))
            };
            let made = match before {
                Some(Token::Identifier(w)) if w == "in" => (!after_for(&out)).then(|| match range_list(&tokens, i + 1) {
                    "list_range" => "__sf_range_to",
                    "list_range_from" => "__sf_range_from",
                    _ => "__sf_range_step",
                }),
                Some(Token::LParen) if summed && alone() => Some(match range_list(&tokens, i + 1) {
                    "list_range" => "__sf_range_sum_to",
                    "list_range_from" => "__sf_range_sum_from",
                    _ => "__sf_range_sum_step",
                }),
                Some(Token::LParen) if word(out.len().checked_sub(2).and_then(|k| out.get(k))) == Some("reversed") && after_for(&out[..out.len() - 2]) => None,
                Some(Token::LParen | Token::Comma | Token::Assign | Token::LBracket | Token::LBrace | Token::Colon) => Some(range_list(&tokens, i + 1)),
                Some(Token::Identifier(w)) if w == "return" => Some(range_list(&tokens, i + 1)),
                _ => None,
            };
            if let Some(made) = made {
                any = true;
                if summed && made.starts_with("__sf_range_sum") || listed && alone() {
                    // (`sum(...)` around it stays as brackets, and so does `list(...)`: it's the list itself)
                    out.remove(out.len() - 2);
                }
                out.push((Token::Identifier(made.into()), span));
                i += 1;
                continue;
            }
        }
        // `std::vector<`: the `std::` goes
        if name == Some("std") && next(1) == Some(&Token::ColonColon) && word(tokens.get(i + 2)) == Some("vector") {
            i += 2;
            continue;
        }
        // Rust's `vec![value; count]`: a list of that many of the value, however many that is (one
        // written out inside another, `vec![vec![0; 3]; n]`, is made anew for each)
        if name == Some("vec")
            && next(1) == Some(&Token::Bang)
            && next(2) == Some(&Token::LBracket)
            && let Some((semi, close)) = repeated(&tokens, i + 2)
        {
            any = true;
            let of = |name: &str| (Token::Identifier(name.into()), span);
            let value = i + 3;
            let inner = (word(tokens.get(value)) == Some("vec") && tokens.get(value + 2).is_some_and(|(t, _)| *t == Token::LBracket)).then(|| repeated(&tokens, value + 2)).flatten().filter(|(_, end)| end + 1 == semi);
            let mut made = match inner {
                Some((inner_semi, inner_close)) => {
                    let mut made = vec![of("list_rows"), (Token::LParen, span)];
                    made.extend(tokens[value + 3..inner_semi].iter().cloned());
                    made.push((Token::Comma, tokens[inner_semi].1));
                    made.extend(tokens[inner_semi + 1..inner_close].iter().cloned());
                    made
                }
                None => {
                    let mut made = vec![of("list_filled"), (Token::LParen, span)];
                    made.extend(tokens[value..semi].iter().cloned());
                    made
                }
            };
            made.push((Token::Comma, tokens[semi].1));
            made.extend(tokens[semi + 1..close].iter().cloned());
            made.push((Token::RParen, tokens[close].1));
            tokens.splice(i..=close, made);
            continue;
        }
        // `vec![...]`: the values in brackets
        if name == Some("vec") && next(1) == Some(&Token::Bang) && next(2) == Some(&Token::LBracket) {
            any = true;
            i += 2;
            continue;
        }
        // `Vec::new()`, `list()`: no values
        if (name == Some("Vec") && next(1) == Some(&Token::ColonColon) && word(tokens.get(i + 2)) == Some("new") && next(3) == Some(&Token::LParen) && next(4) == Some(&Token::RParen))
            || (name == Some("list") && next(1) == Some(&Token::LParen) && next(2) == Some(&Token::RParen) && !matches!(out.last().map(|(t, _)| t), Some(Token::Dot)))
        {
            any = true;
            out.push((Token::LBracket, span));
            out.push((Token::RBracket, span));
            i += if name == Some("Vec") { 5 } else { 3 };
            continue;
        }
        // `list(s)`: a function of `lists.sf`
        if name == Some("list") && next(1) == Some(&Token::LParen) && !out.last().is_some_and(|(t, _)| *t == Token::Dot || super::algorithms::declares(t)) {
            any = true;
        }
        // Java's `new ArrayList<>()`: an empty list (`[]`), of the type where it goes
        if matches!(name, Some("ArrayList" | "LinkedList"))
            && next(1) == Some(&Token::Less)
            && next(2) == Some(&Token::Greater)
            && next(3) == Some(&Token::LParen)
            && next(4) == Some(&Token::RParen)
        {
            any = true;
            if matches!(out.last().map(|(t, _)| t), Some(Token::Identifier(w)) if w == "new") {
                out.pop();
            }
            out.extend([(Token::LBracket, span), (Token::RBracket, span)]);
            i += 5;
            continue;
        }
        // `Vec<`, `vector<`, `ArrayList<`, `list[int]`
        if matches!(name, Some("Vec" | "vector" | "ArrayList")) && next(1) == Some(&Token::Less) {
            any = true;
            // (`new ArrayList<int>()`: the `new` goes, and the copy's `new` is called)
            if matches!(out.last().map(|(t, _)| t), Some(Token::Identifier(w)) if w == "new") {
                out.pop();
            }
            out.push(list(span));
            i += 1;
            continue;
        }
        // (and of lists and maps, `list[list[int]]`)
        let inside = word(tokens.get(i + 2)).is_some_and(|w| matches!(w, "list" | "dict" | "set" | "tuple" | "deque")) && next(3) == Some(&Token::LBracket);
        if name == Some("list") && next(1) == Some(&Token::LBracket) && (inside || builtin(tokens.get(i + 2)) && matches!(next(3), Some(Token::RBracket | Token::LBracket | Token::Less))) {
            any = true;
            out.push(list(span));
            i += 1;
            continue;
        }
        // `int[]` where a type goes (not C's `int a[]`, which has a name between)
        if builtin(tokens.get(i)) && next(1) == Some(&Token::LBracket) && next(2) == Some(&Token::RBracket) && !matches!(out.last().map(|(t, _)| t), Some(Token::Dot | Token::Identifier(_))) {
            any = true;
            out.extend([list(span), (Token::Less, span), tokens[i].clone(), (Token::Greater, span)]);
            i += 3;
            continue;
        }
        if builtin(tokens.get(i)) && next(1) == Some(&Token::LBracket) && next(2) == Some(&Token::RBracket) && matches!(out.last().map(|(t, _)| t), Some(Token::Identifier(w)) if matches!(w.as_str(), "let" | "var" | "const" | "mut" | "return" | "static" | "final")) {
            any = true;
            out.extend([list(span), (Token::Less, span), tokens[i].clone(), (Token::Greater, span)]);
            i += 3;
            continue;
        }
        // Go's `[]int`; with `{...}` after it, the values in brackets
        if *token == Token::LBracket && next(1) == Some(&Token::RBracket) && builtin(tokens.get(i + 2)) && !matches!(out.last().map(|(t, _)| t), Some(Token::Identifier(_) | Token::RParen | Token::RBracket)) {
            any = true;
            if next(3) == Some(&Token::LBrace) {
                let mut depth = 0i32;
                let close = (i + 3..tokens.len()).find(|&k| {
                    match tokens[k].0 {
                        Token::LBrace => depth += 1,
                        Token::RBrace => depth -= 1,
                        _ => {}
                    }
                    depth == 0
                });
                if let Some(close) = close {
                    out.push((Token::LBracket, span));
                    out.extend(tokens[i + 4..close].iter().cloned());
                    out.push((Token::RBracket, tokens[close].1));
                    i = close + 1;
                    continue;
                }
            }
            out.extend([list(span), (Token::Less, span), tokens[i + 2].clone(), (Token::Greater, span)]);
            i += 3;
            continue;
        }
        // (and Python's functions of lists, which take an array's values as a list too:
        // `sum([1, 2])`, `sorted(xs)`, `zip(a, b)`, `enumerate(xs)` but a loop's)
        let after_dot = i > 0 && tokens[i - 1].0 == Token::Dot;
        let after_in = word(out.last()) == Some("in");
        any |= !after_dot
            && next(1) == Some(&Token::LParen)
            && name.is_some_and(takes_lists)
            && !(name == Some("enumerate") && after_in);
        any |= name == Some("List") || (*token == Token::Dot && word(tokens.get(i + 1)).is_some_and(lists_method));
        // (what's behind is looked at no more, but for whether it's a dot)
        out.push(taken(&mut tokens[i]));
        i += 1;
    }
    (out, any)
}

/// The values in brackets at `open`, each in brackets itself, as a list's of lists: `[list_collect<int>([1, 2]),
/// List<int>::new()]`, and where they end. Where a list of lists goes (after `List<List<int>> xs =`, before it in `before`), or
/// where they aren't all as long as each other, which an array's can't be; else `None`, an array of arrays.
fn list_of_lists(tokens: &[Tok], open: usize, before: &[Tok]) -> Option<(Vec<Tok>, usize)> {
    // (an index: `xs[[1, 2][0]]`)
    if matches!(before.last(), Some((Token::RParen | Token::RBracket | Token::StringLiteral(_), _))) || word(before.last()).is_some_and(|w| !matches!(w, "return" | "in" | "else" | "yield" | "print")) {
        return None;
    }
    let mut parts: Vec<&[Tok]> = Vec::new();
    let mut counts = Vec::new();
    let mut k = open + 1;
    let close = loop {
        if tokens.get(k)?.0 != Token::LBracket {
            return None;
        }
        let (mut depth, mut many) = (0i32, 1);
        let end = (k..tokens.len()).find(|&at| {
            match tokens[at].0 {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                Token::Comma if depth == 1 && tokens[at + 1].0 != Token::RBracket => many += 1,
                _ => {}
            }
            depth == 0
        })?;
        if tokens[k + 1..end].iter().any(|(t, _)| matches!(t, Token::SemiColon | Token::EOF)) || comprehension(tokens, k).is_some() {
            return None;
        }
        counts.push(if end == k + 1 { 0 } else { many });
        parts.push(&tokens[k..=end]);
        match tokens.get(end + 1)?.0 {
            Token::RBracket => break end + 1,
            Token::Comma if tokens.get(end + 2)?.0 == Token::RBracket => break end + 2,
            Token::Comma => k = end + 2,
            _ => return None,
        }
    };
    let element = list_element_before(before);
    if element.is_none() && (counts.windows(2).all(|w| w[0] == w[1]) || counts.iter().all(|n| *n == 0)) {
        return None;
    }
    let at = tokens[open].1;
    let name = |w: &str| (Token::Identifier(w.into()), at);
    // (what one of them has in it, for those of none)
    let value: Vec<Tok> = parts.iter().filter(|part| part.len() > 2).map(|part| {
        let mut depth = 0i32;
        part[1..part.len() - 1].iter().take_while(|(t, _)| {
            match t {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                _ => {}
            }
            depth > 0 || *t != Token::Comma
        }).cloned().collect()
    }).next().unwrap_or_default();
    let mut made = vec![tokens[open].clone()];
    for (n, part) in parts.iter().enumerate() {
        if n > 0 {
            made.push((Token::Comma, part[0].1));
        }
        match (&element, part.len()) {
            (Some(ty), 2) => {
                made.extend(ty.iter().cloned());
                made.extend([(Token::ColonColon, at), name("new"), (Token::LParen, at), (Token::RParen, at)]);
            }
            (None, 2) => {
                made.extend([name("list_none"), (Token::LParen, at)]);
                made.extend(value.iter().cloned());
                made.push((Token::RParen, at));
            }
            (ty, _) => {
                made.push((Token::Identifier(("list_collect").into()), part[0].1));
                // (`List<int>`: the `<int>` of it)
                made.extend(ty.iter().flat_map(|ty| ty[1..].iter().cloned()));
                made.push((Token::LParen, part[0].1));
                made.extend(part.iter().cloned());
                made.push((Token::RParen, part[part.len() - 1].1));
            }
        }
    }
    made.push(tokens[close].clone());
    Some((made, close))
}

/// The type of the values of the list written before what comes next, if they're lists too: `List<int>` after `xs: List<List<int>>
/// =`, `List<List<int>> xs =` and `list_collect<List<int>>(`.
fn list_element_before(before: &[Tok]) -> Option<Vec<Tok>> {
    let mut end = before.len().checked_sub(1)?;
    match before[end].0 {
        Token::Assign if word(before.get(end.checked_sub(1)?)).is_some() => end -= 2,
        Token::Assign | Token::LParen => end -= 1,
        _ => return None,
    }
    // (`>>` closes two)
    let mut depth = 0i32;
    let mut k = end;
    loop {
        match before.get(k)?.0 {
            Token::Greater => depth += 1,
            Token::Shr => depth += 2,
            Token::Less => depth -= 1,
            Token::SemiColon | Token::LBrace | Token::RBrace | Token::Assign => return None,
            _ => {}
        }
        if depth <= 0 {
            break;
        }
        k = k.checked_sub(1)?;
    }
    if k == end || !matches!(word(before.get(k.checked_sub(1)?)), Some("List" | "list_collect")) || word(before.get(k + 1)) != Some("List") {
        return None;
    }
    let mut ty = before[k + 1..=end].to_vec();
    let at = ty.last()?.1;
    match ty.last()?.0 {
        Token::Shr => *ty.last_mut()? = (Token::Greater, at),
        _ => {
            ty.pop();
        }
    }
    Some(ty)
}

/// The other half, for a program that has lists: new ones written with `List<...>` now, and Go's `append`.
fn new_lists(mut tokens: Vec<Tok>) -> Vec<Tok> {
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let span = tokens[i].1;
        // `make(List<int>, ...)` (Go), `new List<int>(...)`, `List<int>()`: a new list
        let close = (word(tokens.get(i)) == Some("List") && tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::Less)).then(|| close_of(&tokens, i + 1)).flatten();
        if let Some(close) = close {
            let made = matches!(out.last().map(|(t, _)| t), Some(Token::LParen)) && out.len() >= 2 && word(out.get(out.len() - 2)) == Some("make");
            let called = tokens.get(close + 1).is_some_and(|(t, _)| *t == Token::LParen) && tokens.get(close + 2).is_some_and(|(t, _)| *t == Token::RParen);
            let new = [(Token::ColonColon, span), (Token::Identifier(("new").into()), span), (Token::LParen, span), (Token::RParen, span)];
            if made {
                // (up to the `)` of `make(`)
                let mut depth = 1i32;
                let end = (close + 1..tokens.len()).find(|&k| {
                    match tokens[k].0 {
                        Token::LParen => depth += 1,
                        Token::RParen => depth -= 1,
                        _ => {}
                    }
                    depth == 0
                });
                if let Some(end) = end {
                    out.pop();
                    out.pop();
                    out.extend(tokens[i..=close].iter().cloned());
                    out.extend(new);
                    i = end + 1;
                    continue;
                }
            }
            if called {
                out.extend(tokens[i..=close].iter().cloned());
                out.extend(new);
                i = close + 3;
                continue;
            }
            // `List<int> xs = {1, 2, 3};` (C++): the braces are brackets
            if word(tokens.get(close + 1)).is_some() && tokens.get(close + 2).is_some_and(|(t, _)| *t == Token::Assign) && tokens.get(close + 3).is_some_and(|(t, _)| *t == Token::LBrace) {
                let mut depth = 0i32;
                let end = (close + 3..tokens.len()).find(|&k| {
                    match tokens[k].0 {
                        Token::LBrace => depth += 1,
                        Token::RBrace => depth -= 1,
                        _ => {}
                    }
                    depth == 0
                });
                if let Some(end) = end {
                    out.extend(tokens[i..close + 3].iter().cloned());
                    out.push((Token::LBracket, tokens[close + 3].1));
                    out.extend(tokens[close + 4..end].iter().cloned());
                    out.push((Token::RBracket, tokens[end].1));
                    i = end + 1;
                    continue;
                }
            }
        }
        // Go's `xs = append(xs, value)`: `xs.push(value)`
        if let (Some(target), Some((Token::Assign, _)), Some("append"), Some((Token::LParen, _)), Some(same), Some((Token::Comma, _))) =
            (word(tokens.get(i)), tokens.get(i + 1), word(tokens.get(i + 2)), tokens.get(i + 3), word(tokens.get(i + 4)), tokens.get(i + 5))
            && target == same
        {
            out.extend([tokens[i].clone(), (Token::Dot, span), (Token::Identifier(("push").into()), span), (Token::LParen, span)]);
            i += 6;
            continue;
        }
        out.push(taken(&mut tokens[i]));
        i += 1;
    }
    out
}

/// The function of `lists.sf` that makes Python's `range(...)` a list, by how many values the
/// call whose `(` is at `tokens[open]` is given: `list_range(n)`, `list_range_from(a, b)` or
/// `list_range_step(a, b, step)`.
pub(super) fn range_list(tokens: &[Tok], open: usize) -> &'static str {
    let mut depth = 0i32;
    let mut commas = 0;
    for (t, _) in &tokens[open..] {
        match t {
            Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
            Token::RParen | Token::RBracket | Token::RBrace => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            Token::Comma if depth == 1 => commas += 1,
            _ => {}
        }
    }
    match commas {
        0 => "list_range",
        1 => "list_range_from",
        _ => "list_range_step",
    }
}

/// The parts of a comprehension that starts at the `[` at `tokens[open]`, if it's one: where its
/// `]` is, the value's tokens, the variable, what's gone through, the condition if it has one,
/// and where its `for` and `if` are written.
#[allow(clippy::type_complexity)]
pub(super) fn comprehension(tokens: &[Tok], open: usize) -> Option<(usize, Vec<Tok>, Tok, Vec<Tok>, Option<Vec<Tok>>, Span, Option<Span>)> {
    let mut depth = 0i32;
    let (mut at_for, mut at_in, mut at_if, mut close) = (None, None, None, None);
    for k in open..tokens.len() {
        match &tokens[k].0 {
            Token::LBracket | Token::LParen | Token::LBrace => depth += 1,
            Token::RBracket | Token::RParen | Token::RBrace => {
                depth -= 1;
                if depth == 0 {
                    close = Some(k);
                    break;
                }
            }
            Token::SemiColon | Token::EOF => return None,
            Token::Identifier(w) if depth == 1 && w == "for" && at_for.is_none() && k > open + 1 => at_for = Some(k),
            Token::Identifier(w) if depth == 1 && w == "in" && at_for.is_some() && at_in.is_none() => at_in = Some(k),
            Token::Identifier(w) if depth == 1 && w == "if" && at_in.is_some() && at_if.is_none() => at_if = Some(k),
            _ => {}
        }
    }
    let (close, at_for, at_in) = (close?, at_for?, at_in?);
    // (one variable, between `for` and `in`)
    if at_in != at_for + 2 || word(tokens.get(at_for + 1)).is_none() {
        return None;
    }
    let source_end = at_if.unwrap_or(close);
    Some((
        close,
        tokens[open + 1..at_for].to_vec(),
        tokens[at_for + 1].clone(),
        tokens[at_in + 1..source_end].to_vec(),
        at_if.map(|k| tokens[k + 1..close].to_vec()),
        tokens[at_for].1,
        at_if.map(|k| tokens[k].1),
    ))
}

/// What's kept of a program's generics once the copies its tokens ask for are written: the
/// templates, for the copies that calls without types turn out to need (see `resolve`).
#[derive(Debug, Clone, Default)]
pub struct Generics {
    templates: HashMap<Name, Template>,
    /// the copies made
    made: Made,
    /// where each copy is among the tokens: its name, and its first token and the one after its last
    copies: Vec<(Name, usize, usize)>,
    /// the tokens before the first copy: the program as written
    base: usize,
    /// what's wrong with how the generics are used (too many types)
    pub errors: Vec<Diagnostic>,
    /// a reading that found no array to make a list has been done: no need for another
    grown: bool,
    /// the names a method of a library's struct may be called by, if they've been looked for: the copies' other
    /// methods have no body (see `UNWRITTEN`)
    kept: Option<HashSet<Name>>,
    /// whether the program is made for speed, if what that and the types decide is to be left out of the copies (see `decided`)
    fast: Option<bool>,
    /// what's read of the libraries, if not all
    reading: Option<std::sync::Arc<super::libraries::Reading>>,
}

/// The body of a method of a library's struct written out with none, as nothing seen may call it: a call of this, with
/// the methods its own calls are of after it, each after a space (`.` before those of its own struct). A
/// program that turns out to come to one is compiled again, with all of them (see `optimize::drop_unreached`).
pub const UNWRITTEN: &str = "__sf_unwritten";

/// The body of a copy of a library's generic that only what never runs asks for (see `never_run`): that it calls nothing.
const IDLE: &str = "__sf_unwritten ";

/// What's after that where the body of a library's generic function is left out for the code of it made ahead (see
/// `ready::library`): one that may be called.
pub const AHEAD: &str = "_ahead";

/// The most tokens a program has whose libraries' functions may be had made ahead: a big one is made without (see
/// `lower::write_runtime`).
const FEW_ENOUGH: usize = 40_000;

/// The libraries whose functions call generic ones with their types only (`list_sort<T>(xs)`, never
/// `list_sort(xs)`): which copies those need is plain from their tokens. The bodies needn't be read to find out,
/// as the program's own have to be (see `Parser::function_def`).
pub const WRITTEN_OUT: [&str; 16] = ["texts.sf", "bits.sf", "random.sf", "orders.sf", "result.sf", "search.sf", "heap.sf", "deque.sf", "ranges.sf", "vectors.sf", "args.sf", "lists.sf", "arrays.sf", "maps.sf", "sets.sf", "tuples.sf"];

/// The methods of the libraries' structs that the compiler itself has calls of, where the program names none.
pub const FORESEEN: &[&str] = &[
    "new", "drop", "from", "len", "push", "append", "filled", "value_at", "from_list", "deref", "try_send", "__index__", "__setitem__", "__getitem__", "__made__", "__hole__", "__key_eq__",
    "__added_at__", "__at__", "__add__", "__coerce__", "__ends__", "__key_hash__", "__str__", "add", "discard", "remove_out", "count_of",
    "key_at", "get_some", "get_ok", "__entry__", "__slot__", "__kept__", "__add_new__", "__delitem__", "__next__sf", "__room__", "to_list",
];

/// Those of a matrix (`m[i, j]`, `m[1:3]`: see `matrices`).
const OF_MATRICES: &[&str] = &[
    "get", "set", "of", "copy", "slice", "transpose", "__len__", "__eq__", "__lt__", "__gt__", "__neg__", "__matrix__", "__vector__", "__row__", "__rows__", "__column__", "__block__", "__part__", "__set_row__",
    "__set_column__", "__set_block__", "__set_part__", "__fill_row__", "__fill_column__", "__fill_block__", "__fill_part__",
];

/// The names in `tokens` that could be a method's: those of the program (what isn't in `library`), those the
/// libraries' functions of such names use in turn, and so on.
fn names_needed<'t>(lists: &[&'t [Tok]], library: &dyn Fn(usize) -> bool) -> HashSet<Name> {
    // (each function of the libraries, generic or a method or neither: the names in it, up to the next one)
    let mut inside: HashMap<&'t str, Vec<&'t str>> = HashMap::default();
    let mut todo: Vec<&'t str> = FORESEEN.to_vec();
    for tokens in lists {
        let mut current: Option<&'t str> = None;
        for (k, tok) in tokens.iter().enumerate() {
            // (Rust's `*xs = vec![];`: see `maps::stmt`)
            if tok.0 == Token::Star && matches!(tokens.get(k + 2), Some((Token::Assign, _))) && !library(tok.1.start) {
                todo.push("__become__");
            }
            let Some(w) = word(Some(tok)) else { continue };
            if w == "Matrix" {
                todo.extend(OF_MATRICES);
            }
            if !library(tok.1.start) {
                todo.push(w);
            } else if w == "fn" && word(tokens.get(k + 1)).is_some() {
                current = word(tokens.get(k + 1));
            } else if let Some(name) = current {
                inside.entry(name).or_default().push(w);
            } else {
                todo.push(w);
            }
        }
    }
    // (`xs.sort()` is `list_sort(xs)`: a function is called by what follows a prefix as well)
    let mut called: HashMap<&str, Vec<&str>> = HashMap::default();
    for name in inside.keys() {
        called.entry(name).or_default().push(name);
        let short = name.strip_suffix("_py").or_else(|| name.strip_suffix("_void")).unwrap_or(name);
        for prefix in ["list_", "map_", "set_", "matrix_", "text_", ""].iter().chain(&LIBRARY_PREFIXES) {
            if let Some(rest) = short.strip_prefix(prefix)
                && rest != *name
            {
                called.entry(rest).or_default().push(name);
            }
        }
    }
    let mut found: HashSet<Name> = HashSet::default();
    while let Some(name) = todo.pop() {
        if !found.contains(name) {
            found.insert(name.into());
            for function in called.get(name).into_iter().flatten() {
                todo.extend(&inside[function]);
            }
        }
    }
    found
}

/// A function in an `impl`: its name, where its body's `{` and `}` are, and what stands for the body if it's left out as
/// nothing may call it (nothing, of a library read in part: those there are wanted).
type Body = (Name, usize, usize, Name);

/// The functions in `item` (an `impl`) that have bodies; with what stands for each if `all` of the library is there.
fn bodies(item: &[Tok], all: bool) -> Vec<Body> {
    // (the methods called between two places, as `UNWRITTEN` has them)
    let stub = |open: usize, close: usize| {
        let mut stub = UNWRITTEN.to_string();
        for k in open + 1..close {
            if item[k].0 == Token::Dot
                && let Some(name) = word(item.get(k + 1))
                && item.get(k + 2).is_some_and(|(t, _)| *t == Token::LParen)
            {
                stub.push(' ');
                if word(item.get(k - 1)) == Some("self") {
                    stub.push('.');
                }
                stub.push_str(name);
            }
        }
        stub
    };
    let mut found = Vec::new();
    let (mut depth, mut current) = (0, None);
    for (k, (token, _)) in item.iter().enumerate() {
        match token {
            Token::Identifier(w) if w == "fn" && depth == 1 => current = word(item.get(k + 1)).map(|name| (Name::from(name), 0)),
            Token::LBrace => {
                depth += 1;
                if let Some((_, open @ 0)) = &mut current
                    && depth == 2
                {
                    *open = k;
                }
            }
            Token::RBrace => {
                depth -= 1;
                if depth == 1
                    && let Some((name, open)) = current.take()
                {
                    found.push((name, open, k, if all { stub(open, k).into() } else { Name::default() }));
                }
            }
            _ => {}
        }
    }
    found
}

/// What a generic struct's methods say of its types: each method's parameters after `self` that are of one
/// alone (`x: T`: which one) or a list of them (`xs: List<T>`).
pub type Says = Vec<(Name, Vec<Option<(usize, bool)>>)>;

impl Generics {
    /// How many types generic struct `name` takes, and what its methods say of them (see `Types::new_generic`);
    /// nothing if it isn't one.
    pub fn says(&self, name: &str) -> Option<(usize, Says)> {
        let template = self.templates.get(name).filter(|t| !t.function)?;
        let mut says = Says::new();
        for (params, item, _) in &template.impls {
            for (i, tok) in item.iter().enumerate() {
                if word(Some(tok)) != Some("fn") || !matches!(item.get(i + 2), Some((Token::LParen, _))) {
                    continue;
                }
                let Some(method) = word(item.get(i + 1)) else { continue };
                // (each parameter: its tokens, up to a `,` or the `)`)
                let (mut depth, mut k, mut given, mut part) = (0i32, i + 2, Vec::new(), Vec::new());
                while let Some((token, _)) = item.get(k) {
                    match token {
                        Token::LParen | Token::Less | Token::LBracket => depth += 1,
                        Token::RParen | Token::Greater | Token::RBracket => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 || (depth == 1 && *token == Token::Comma) {
                        given.push(std::mem::take(&mut part));
                        if depth == 0 {
                            break;
                        }
                    } else if k > i + 2 {
                        part.push(token);
                    }
                    k += 1;
                }
                let own = |part: &&Vec<&Token>| !part.iter().any(|t| matches!(t, Token::Identifier(w) if w == "self"));
                let which = |t: &Token| if let Token::Identifier(w) = t { params.iter().position(|p| p == w) } else { None };
                let parts = given
                    .iter()
                    .filter(own)
                    .filter(|part| !part.is_empty())
                    .map(|part| match &part[..] {
                        [_, Token::Colon, one] => which(one).map(|n| (n, false)),
                        [_, Token::Colon, Token::Identifier(list), Token::Less, one, Token::Greater] if list == "List" => which(one).map(|n| (n, true)),
                        _ => None,
                    })
                    .collect();
                says.push((method.into(), parts));
            }
        }
        Some((template.params.len(), says))
    }

    /// Whether methods may have been left without their bodies.
    pub fn abridged(&self) -> bool {
        self.kept.is_some()
    }

    /// `tokens`, the program's, with what's left out of them as only what never runs asks for it (see `never_run`), and
    /// without what all else of the `library`'s does: that's looked through already.
    pub fn left_out(&mut self, tokens: &[Tok], library: &dyn Fn(usize) -> bool) -> Vec<Tok> {
        let mut out = Vec::with_capacity(tokens.len());
        let heads = |at: std::ops::Range<usize>, out: &mut Vec<Tok>| {
            let mut i = at.start;
            while i < at.end {
                if library(tokens[i].1.start)
                    && let Some((open, close)) = body(tokens, i)
                {
                    out.extend_from_slice(&tokens[i..=open]);
                    out.push((Token::Identifier(IDLE.into()), tokens[open].1));
                    i = close;
                }
                out.push(tokens[i].clone());
                i += 1;
            }
        };
        heads(0..self.base, &mut out);
        self.base = out.len();
        // (those left out are written after the others, and what these ask for that isn't there)
        for (name, first, last) in std::mem::take(&mut self.copies) {
            let at = self.made.iter().position(|made| *made == name).expect("it's made");
            if self.made.idle[at] && self.templates.get(types_of(&name).0).is_some_and(|t| t.library) {
                self.made.idle[at] = false;
                self.made.todo.push_back(at);
                continue;
            }
            let from = out.len();
            heads(first..last, &mut out);
            self.copies.push((name, from, out.len()));
        }
        self.made.off.clear();
        self.write_out(&mut out);
        out.extend(tokens.last().cloned());
        out
    }

    /// Whether the libraries' functions that only what never runs asks for are (see `never_run`): what's wrong with
    /// their use isn't seen then.
    pub fn leaves_off(&self) -> bool {
        !self.made.off.is_empty()
    }

    /// What's `read` of the libraries: a generic function of theirs that's asked for and wasn't is remembered.
    pub fn read_in_part(&mut self, reading: Option<std::sync::Arc<super::libraries::Reading>>) {
        self.reading = reading;
    }

    /// The template of generic `name`.
    fn template(&self, name: &str) -> Option<&Template> {
        let found = self.templates.get(name);
        if found.is_none()
            && let Some(reading) = &self.reading
        {
            reading.is_unread("", name);
        }
        found
    }

    /// What to add to an error at `at` in the text, if that's inside a generic: which copies of
    /// it there are, since the error is in one of them.
    pub fn note_for(&self, at: usize) -> Option<Name> {
        let (name, _) = self.templates.iter().find(|(_, t)| {
            let inside = |item: &[Tok]| matches!((item.first(), item.last()), (Some((_, first)), Some((_, last))) if first.start <= at && at < last.end.max(last.start + 1));
            inside(&t.item) || t.impls.iter().any(|(_, item, _)| inside(item))
        })?;
        let copies: Vec<&Name> = self.made.iter().filter(|copy| types_of(copy).0 == *name).collect();
        match &copies[..] {
            [] => None,
            [one] => Some(format!("this is in `{one}`: `{name}` written out for the types it's used with").into()),
            many => {
                const ENOUGH: usize = 8;
                let mut named: Vec<Name> = many.iter().take(ENOUGH).map(|c| format!("`{c}`")).map(Name::from).collect();
                if many.len() > ENOUGH {
                    named.push(format!("... ({} in all)", many.len()).into());
                }
                Some(format!("`{name}` is written out for each use; this is in one of {}", named.join(", ")).into())
            }
        }
    }

    /// Whether `name` is a generic struct or function (`Set`).
    pub fn is_template(&self, name: &str) -> bool {
        self.templates.contains_key(name)
    }

    /// Whether an operator is written as a generic function (`fn __add__<T>(...)`): any function that uses the
    /// operator may need a copy of it.
    pub fn has_operators(&self) -> bool {
        self.templates.iter().any(|(name, t)| t.function && name.starts_with("__") && !name.starts_with("__sf_"))
    }

    /// Whether `name` is a generic function.
    pub fn is_function(&self, name: &str) -> bool {
        self.template(name).is_some_and(|t| t.function)
    }

    /// The generic functions an operator's free function `python` may also be written as, for
    /// other types (`__add___vector` for two vectors, beside `__add__` for two matrices: see
    /// `matrix.sf`), in order.
    pub fn alternates(&self, python: &str) -> Vec<Name> {
        let prefix = format!("{python}_");
        let mut names: Vec<Name> = self.templates.iter().filter(|(name, t)| t.function && name.starts_with(&prefix)).map(|(name, _)| name.clone()).collect();
        names.sort();
        names
    }

    /// Whether a generic function is called somewhere in `tokens` without its types.
    pub fn open_calls(&self, tokens: &[Tok]) -> bool {
        // (a generic function of an operator, `fn __add__<A, B>(...)`: which copies the program's
        // operators need only a reading says)
        if self.templates.iter().any(|(name, t)| t.function && name.starts_with("__") && name.ends_with("__")) {
            return true;
        }
        // (an array's function, `arrays.sf`'s: which arrays a method or `x in a` is of, and what
        // their values are, only a reading says)
        if self.templates.contains_key("array_contains") && self.made.todo.is_empty() && !self.grown {
            return true;
        }
        // (after a `.` too: `xs.sort()` is `sort(xs)`; and a channel's, `rx.iter()` is `channel_iter(rx)`)
        tokens.windows(3).any(|w| word(Some(&w[1])).is_some_and(|name| self.is_function(name)) && w[2].0 == Token::LParen && !matches!(word(Some(&w[0])), Some("fn")))
            || tokens.windows(3).any(|w| w[0].0 == Token::Dot && word(Some(&w[1])).is_some_and(|name| LIBRARY_PREFIXES.iter().any(|p| self.is_function(&format!("{p}{name}")))) && w[2].0 == Token::LParen)
    }

    /// Whether something in `tokens` may make an array a list (`xs.push(4)`), if the program has
    /// lists: which arrays, if any, only a reading of the program says.
    pub fn may_grow(&self, tokens: &[Tok]) -> bool {
        if !self.made.todo.is_empty() || self.grown {
            return false;
        }
        // (and what's a function of `lists.sf` under a method's name, or Python's own: `xs.map(f)`, `sum(xs)`)
        let named = |w: &str| self.templates.contains_key(format!("list_{w}").as_str()) || matches!(w, "split" | "split_whitespace" | "splitlines" | "lines" | "join" | "chars" | "range");
        let lists = self.templates.contains_key("List")
            && tokens.windows(2).any(|w| {
                (w[0].0 == Token::Dot && matches!(word(Some(&w[1])), Some("push" | "append" | "add" | "push_back" | "insert" | "pop" | "remove" | "clear" | "extend" | "sort" | "par_iter" | "par_iter_mut" | "into_par_iter")))
                    || (word(Some(&w[0])).is_some_and(named) && w[1].0 == Token::LParen)
            });
        // (and tuples written out, whose copies their values' types say: see `tuples`)
        lists || (self.templates.contains_key("Tuple2") && super::tuples::may_tuple(tokens))
    }

    /// `tokens` with each generic function declared once under its own name, taking as many
    /// values of any type and giving something not known: a program that can be read to find
    /// the types of the values each call without types is made with. (What such a call gives
    /// isn't known in that reading: a call that needs it waits for the next one, when the call
    /// it depends on has its copy.) The functions at the places in the text that `without` says are left without what's
    /// in their bodies.
    pub fn probe(&self, tokens: &[Tok], without: impl Fn(usize) -> bool) -> Vec<Tok> {
        let mut out = Vec::with_capacity(tokens.len());
        let (eof, tokens) = tokens.split_last().map_or((None, tokens), |(eof, rest)| (Some(eof.clone()), rest));
        let (mut from, mut i) = (0, 0);
        while i < tokens.len() {
            if let Some((open, close)) = body(tokens, i)
                && without(tokens[i + 1].1.start)
            {
                out.extend_from_slice(&tokens[from..=open]);
                (from, i) = (close, close);
            }
            i += 1;
        }
        out.extend_from_slice(&tokens[from..]);
        for (name, template) in &self.templates {
            let Some(span) = template.item.first().map(|(_, span)| *span) else { continue };
            if !template.function {
                continue;
            }
            let takes = self.parameters(template).map_or(0, |p| p.len());
            let mut stub = vec![Token::Identifier(("fn").into()), Token::Identifier(name.clone()), Token::LParen];
            for k in 0..takes {
                if k > 0 {
                    stub.push(Token::Comma);
                }
                stub.push(Token::Identifier(format!("a{k}").into()));
            }
            stub.extend([Token::RParen, Token::Arrow, Token::Identifier(("_").into()), Token::LBrace, Token::RBrace]);
            out.extend(stub.into_iter().map(|t| (t, span)));
        }
        out.extend(eof);
        out
    }

    /// The parameters of generic function `template`, as written: the parts of its `(...)`.
    fn parameters(&self, template: &Template) -> Option<Vec<Vec<Tok>>> {
        let open = template.item.iter().position(|(t, _)| *t == Token::LParen)?;
        let mut depth = 0i32;
        let close = (open..template.item.len()).find(|&k| {
            match template.item[k].0 {
                Token::LParen => depth += 1,
                Token::RParen => depth -= 1,
                _ => {}
            }
            depth == 0
        })?;
        Some(parts(&template.item, open, close))
    }

    /// The types generic function `name` is used with in a call whose values have the types
    /// named in `args` (`None` where that isn't known): each parameter's type is matched with
    /// its value's (`a: T` with `int`, `p: *T` with `*float`, `pair: Pair<T>` with `Pair<int>`).
    /// `None` if a type parameter is left without a type.
    pub fn types_for(&self, name: &str, args: &[Option<Name>]) -> Option<Vec<Name>> {
        let template = self.templates.get(name)?;
        let mut found: Vec<Option<Name>> = vec![None; template.params.len()];
        // (the type parameters that are what a function given to it gives: `f: fn(T) -> U`)
        let mut results = vec![false; template.params.len()];
        for (written, given) in self.parameters(template)?.iter().zip(args) {
            let Some(given) = given else { continue };
            for (n, param) in template.params.iter().enumerate() {
                if found[n].is_some() || !written.iter().any(|t| word(Some(t)) == Some(&param.name)) {
                    continue;
                }
                // `Pair<T>`: the type's place in the list, and the value's type's at that place
                // `f: fn(T) -> U`: from the function given, what it takes and gives
                if let Some(at) = written.iter().position(|t| matches!(word(Some(t)), Some("fn" | "func"))) {
                    let Some((takes, gives)) = given.strip_prefix("fn(").map(|rest| rest.rsplit_once(") -> ").unwrap_or((rest.trim_end_matches(')'), "void"))) else { continue };
                    let arrow = written.iter().position(|(t, _)| *t == Token::Arrow);
                    let is_result = arrow.is_some_and(|a| written.len() == a + 2 && word(written.get(a + 1)) == Some(&param.name));
                    if is_result {
                        results[n] = true;
                        if gives != "_" && gives != "void" {
                            found[n] = Some(gives.into());
                        }
                    } else if let Some(close) = close_of_round(written, at + 1) {
                        let place = parts(written, at + 1, close).iter().position(|part| part.len() == 1 && word(part.first()) == Some(&param.name));
                        let taken: Vec<&str> = takes.split(", ").collect();
                        if let Some(ty) = place.and_then(|p| taken.get(p)).filter(|ty| **ty != "_") {
                            found[n] = Some(ty.into());
                        }
                    }
                    continue;
                }
                let listed = |t: &Token| matches!(t, Token::Less | Token::LBracket);
                let inside = written.iter().position(|(t, _)| listed(t)).and_then(|less| {
                    let close = close_of(written, less)?;
                    let place = parts(written, less, close).iter().position(|part| part.len() == 1 && word(part.first()) == Some(&param.name))?;
                    let generic = word(written.get(less.checked_sub(1)?))?;
                    let (base, types) = types_of(given);
                    (base == generic).then(|| types.get(place).cloned()).flatten()
                });
                // (an array written out, given for a list: `[1.5, 2]` for a `List<T>`, of its
                // values' type)
                let inside = inside.or_else(|| {
                    let less = written.iter().position(|(t, _)| *t == Token::Less)?;
                    let list = word(written.get(less.checked_sub(1)?)) == Some("List") && word(written.get(less + 1)) == Some(&param.name) && written.get(less + 2).is_some_and(|(t, _)| *t == Token::Greater);
                    let (element, _) = given.strip_prefix('[')?.rsplit_once(';')?;
                    ((list && !element.starts_with('[')).then(|| element.to_string())).map(Name::from)
                });
                // (or deeper in: `pairs: List<Tuple2<K, V>>` given a `List<Tuple2<string,int>>`)
                let inside = inside.or_else(|| {
                    let colon = written.iter().position(|(t, _)| *t == Token::Colon)?;
                    bound(&written[colon + 1..], given, &param.name)
                });
                found[n] = match inside {
                    Some(ty) => Some(ty),
                    None if written.iter().any(|(t, _)| listed(t)) => None,
                    None => {
                        // `T`, `*T`, `T*`: as many `*` fewer than the value's type has
                        let stars = written.iter().filter(|(t, _)| *t == Token::Star).count();
                        let pointers = given.chars().take_while(|c| *c == '*').count();
                        // (a pointer to an array is one to its values: `&numbers` for a `*T`)
                        let pointed = given.get(stars..).unwrap_or_default();
                        let pointed = match pointed.strip_prefix('[').and_then(|rest| rest.rsplit_once(';')) {
                            Some((element, _)) if stars > 0 => element,
                            _ => pointed,
                        };
                        ((pointers >= stars && !pointed.starts_with('[') && !pointed.is_empty() && given != "_").then(|| pointed.to_string())).map(Name::from)
                    }
                };
            }
        }
        // (what a function given to it gives, when the function doesn't say: what it takes)
        let first = found.first().cloned().flatten();
        for (n, slot) in found.iter_mut().enumerate() {
            if slot.is_none() && results[n] {
                *slot = first.clone();
            }
        }
        template
            .params
            .iter()
            .zip(found)
            .map(|(param, found)| found.or_else(|| param.default.as_ref().map(|d| d.iter().map(text).collect::<String>().into())))
            .collect()
    }

    /// Whether `copy` (`List<int>`) is one of a generic of the program's that isn't made yet.
    pub fn wants(&self, copy: &Name) -> bool {
        self.templates.contains_key(types_of(copy).0) && self.made.iter().position(|made| made == copy).is_none_or(|k| self.made.idle[k])
    }

    /// `tokens` with each call in `found` (the function it's in, where its name is written, and
    /// the types worked out for it) made a call of the copy for those types, and the copies it
    /// needs written out. Whether anything changed.
    pub fn resolve(&mut self, tokens: &mut Vec<Tok>, found: &[(Name, usize, Name, Vec<Name>)], copies: &[Name]) -> bool {
        let mut changed = false;
        // (copies asked for by name: a `List<int>` for an array that grows)
        for copy in copies {
            if self.wants(copy) {
                if !self.made.wake(copy) {
                    self.made.push(copy.to_string(), false);
                }
                changed = true;
            }
        }
        for (from, start, target, types) in found {
            // (a call in a copy is looked for in that copy: the copies of one template have
            // their tokens at the same places in the text)
            let copy = self.copies.iter().find(|(name, ..)| from == name || from.strip_prefix(name.as_str()).is_some_and(|rest| rest.starts_with(['.', ':'])));
            let (first, last) = copy.map_or((0, self.base), |(_, first, last)| (*first, *last));
            // (whether it's one that never runs)
            let idle = match copy {
                Some((name, ..)) if !self.made.off.is_empty() => self.made.iter().position(|made| made == name).is_some_and(|k| self.made.idle[k]),
                Some(_) => false,
                None => self.made.is_idle(*start),
            };
            // (the name as written: the function's, or a method's that stands for one, as
            // `map` does for `list_map`)
            let written = |w: &str| {
                w == target
                    // (an array's function, once what it's of is a list)
                    || w.strip_prefix("array_").and_then(|rest| rest.split_once('<')).is_some_and(|(rest, _)| target.strip_prefix("list_") == Some(rest))
                    || target.strip_prefix("list_").is_some_and(|rest| rest == w || rest == format!("{w}_py"))
                    // (Python's `s.split()`, `s.splitlines()` and `list(s)`)
                    || matches!((w, target.as_str()), ("split", "list_split_whitespace") | ("splitlines", "list_lines") | ("list", "list_chars"))
                    || target.strip_prefix("set_").is_some_and(|rest| rest == w)
                    || target.strip_prefix("map_").is_some_and(|rest| rest == w)
                    || target.strip_prefix("matrix_").is_some_and(|rest| rest == w)
                    || target.strip_prefix("text_").is_some_and(|rest| rest == w)

                    || LIBRARY_PREFIXES.iter().any(|p| target.strip_prefix(p).is_some_and(|rest| rest == w))
                    || target.strip_suffix("_void") == Some(w)
                    // (numpy's `np.array(x)`, by what `x` is: see `Parser::generic_calls`)
                    || (w == "numpy_array" && matches!(target.as_str(), "vector_list" | "matrix_rows" | "matrix_numpy_copy" | "vector_numpy_copy"))
            };
            let Some(at) = (first..last.min(tokens.len())).find(|&k| tokens[k].1.start == *start && word(tokens.get(k)).is_some_and(written)) else { continue };
            // (a function that isn't generic: the name alone)
            let whole = if self.is_function(target) { format!("{target}<{}>", types.join(",")) } else { target.to_string() };
            if self.is_function(target) && !self.made.contains(&Name::from(&whole)) {
                self.made.push(whole.clone(), idle);
            } else if !idle {
                self.made.wake(&whole);
            }
            tokens[at].0 = Token::Identifier(whole.into());
            changed = true;
        }
        let eof = tokens.pop();
        self.write_out(tokens);
        tokens.extend(eof);
        // (a reading that changed nothing was the last one needed for arrays that grow)
        self.grown = !changed;
        changed
    }

    /// The copies named so far and not yet written, written after `tokens` (and those they name
    /// in turn).
    fn write_out(&mut self, tokens: &mut Vec<Tok>) {
        while let Some(at) = self.made.todo.pop_front().or_else(|| self.made.later.pop_front()) {
            // (one thought to be asked for only by what never runs, and since by what does: written already, or to be)
            let written = if self.made.off.is_empty() { None } else { self.copies.iter().position(|(name, ..)| *name == self.made[at]) };
            if let Some(written) = written {
                if self.made.idle[at] {
                    continue;
                }
                let (_, first, last) = self.copies.remove(written);
                tokens.drain(first..last);
                for (_, from, to) in self.copies.iter_mut().filter(|(_, from, _)| *from >= last) {
                    (*from, *to) = (*from - (last - first), *to - (last - first));
                }
            }
            let name = self.made[at].clone();
            self.made.now = Some(at);
            let copy = uses(instance(&name, &self.templates, self.kept.as_ref(), self.fast, self.made.idle[at]), &self.templates, &mut self.made, &mut self.errors);
            let first = tokens.len();
            if tokens.capacity() - first < copy.len() {
                tokens.reserve(copy.len() + (1 << 13));
            }
            tokens.extend(copy);
            self.copies.push((name.into(), first, tokens.len()));
        }
        self.made.now = None;
    }
}

/// Whether the program `tokens` may have the libraries' functions that are made ahead: one that starts threads is made without
/// (see `lower::write_runtime`), a big one too, and one that defines a struct by the name of a library's, whose methods are
/// functions by the names of that one's.
fn may_have_ahead(tokens: &[Tok], library: &dyn Fn(usize) -> bool) -> bool {
    crate::ready::is_used()
        && tokens.len() <= FEW_ENOUGH
        && !tokens.windows(2).any(|w| match (word(Some(&w[0])), word(Some(&w[1]))) {
            (Some("fn"), Some("thread_spawn" | "channel_new")) => true,
            (Some("struct" | "class" | "enum" | "trait" | "interface" | "type" | "union"), Some(name)) => super::libraries::strukt(name) && !library(w[0].1.start),
            _ => false,
        })
}

/// The program's tokens with its generics written out, a copy for each use (see the module's
/// description), and what's kept of the generics if it has any. `input` is the program's text.
/// The methods of Surf's libraries' structs whose names, and so whose bodies (see `Generics::kept`), aren't seen to be
/// needed are written without one unless `whole`; what `fast` decides is left out of the libraries' (see `decided`); `off` is what never runs (see `never_run`); `library` says which places in the text are the libraries', and `all` which
/// of those are of one that's all there (see `libraries`).
pub fn expand(mut tokens: Vec<Tok>, input: &[char], whole: bool, fast: Option<bool>, off: Vec<std::ops::Range<usize>>, library: &dyn Fn(usize) -> bool, all: &dyn Fn(usize) -> bool) -> (Vec<Tok>, Option<Generics>) {
    let ahead = !whole && may_have_ahead(&tokens, library);
    crate::ready::with_libraries(ahead);
    // (most programs have none: nothing to do)
    let maybe = crate::fast::any_at(tokens.len().saturating_sub(2), |i| {
        let w = &tokens[i..i + 3];
        // (`<T> T max(...)`: a `<` where a definition starts)
        (matches!(w[0].0, Token::SemiColon | Token::RBrace) && w[1].0 == Token::Less && word(Some(&w[2])).is_some())
            || tokens.first().is_some_and(|(t, _)| *t == Token::Less)
            || matches!(word(Some(&w[0])), Some("template" | "impl")) && w[1].0 == Token::Less
            || (matches!(word(Some(&w[0])), Some("fn" | "struct" | "class" | "enum" | "trait" | "interface" | "type" | "union")) && word(Some(&w[1])).is_some() && matches!(w[2].0, Token::Less | Token::LBracket))
    });
    if !maybe {
        return (tokens, None);
    }
    let mut templates: HashMap<Name, Template> = HashMap::default();
    let mut rest: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut pending_impls: Vec<(Name, Vec<Name>, Vec<Tok>)> = Vec::new();
    let mut depth = 0i32;
    let mut i = 0;
    while i < tokens.len() {
        let token = &tokens[i].0;
        match token {
            Token::LBrace => depth += 1,
            Token::RBrace => depth -= 1,
            _ => {}
        }
        if depth != 0 || *token == Token::LBrace || *token == Token::RBrace {
            rest.push(taken(&mut tokens[i]));
            i += 1;
            continue;
        }
        let first = word(tokens.get(i));
        let next = tokens.get(i + 1).map(|(t, _)| t);
        // (the methods of a struct of theirs that's no generic)
        if first == Some("impl")
            && library(tokens[i].1.start)
            && let Some(owner) = word(tokens.get(i + 1))
            && let Some(open) = tokens[i..].iter().position(|(t, _)| *t == Token::LBrace).map(|at| i + at)
        {
            let owner = if next_is_for(&tokens, i + 2) { word(tokens.get(i + 3)).unwrap_or(owner) } else { owner }.to_string();
            rest.extend(tokens[i..=open].iter_mut().map(taken));
            i = open + 1;
            let mut depth = 1;
            while depth > 0 {
                if depth == 1
                    && word(tokens.get(i)) == Some("fn")
                    && word(tokens.get(i + 1)).is_some_and(|method| method_ahead(&owner, method))
                    && let Some((open, close)) = body(&tokens, i)
                {
                    rest.extend(tokens[i..=open].iter_mut().map(taken));
                    rest.push((Token::Identifier(format!("{UNWRITTEN}{AHEAD}").into()), rest[rest.len() - 1].1));
                    i = close;
                    rest.push(taken(&mut tokens[i]));
                    i += 1;
                    continue;
                }
                match tokens[i].0 {
                    Token::LBrace => depth += 1,
                    Token::RBrace => depth -= 1,
                    _ => {}
                }
                rest.push(taken(&mut tokens[i]));
                i += 1;
            }
            continue;
        }
        // (a function of the libraries' there's the code of: what its body asks for needn't be made)
        if first == Some("fn")
            && library(tokens[i].1.start)
            && word(tokens.get(i + 1)).is_some_and(|name| crate::ready::library(name).is_some())
            && let Some((open, close)) = body(&tokens, i)
        {
            rest.extend(tokens[i..=open].iter_mut().map(taken));
            rest.push((Token::Identifier(format!("{UNWRITTEN}{AHEAD}").into()), rest[rest.len() - 1].1));
            rest.push(taken(&mut tokens[close]));
            i = close + 1;
            continue;
        }
        // `template <typename T> ...` (C++)
        if first == Some("template") && next == Some(&Token::Less) {
            if let Some(close) = close_of(&tokens, i + 1) {
                let list = params(parts(&tokens, i + 1, close));
                let (end, colon) = item_end(&tokens, close + 1, input, i);
                let item: Vec<Tok> = braced(&tokens, close + 1, end, colon);
                // a struct's name follows `struct` or `class`; a function's is before its `(`
                let keyword = item.iter().position(|t| matches!(word(Some(t)), Some("struct" | "class" | "union")));
                let paren = item.iter().position(|(t, _)| *t == Token::LParen);
                let brace = item.iter().position(|(t, _)| *t == Token::LBrace);
                let (name_at, function) = match (keyword, paren) {
                    (Some(k), _) if brace.is_none_or(|b| k < b) && paren.is_none_or(|p| k < p) => (k + 1, false),
                    (_, Some(p)) if p > 0 => (p - 1, true),
                    _ => (0, false),
                };
                if let Some(name) = word(item.get(name_at)).map(str::to_string) {
                    templates.insert(name.into(), Template { params: list, item, name_at, function, impls: Vec::new(), library: library(tokens[i].1.start) });
                    i = end;
                    continue;
                }
            }
        }
        // `<T> T max(T a, T b) { ... }` (Java), `static <T> ...`, `public <T> ...`
        let starts = rest.last().is_none_or(|(t, _)| matches!(t, Token::SemiColon | Token::RBrace) || matches!(t, Token::Identifier(w) if matches!(w.as_str(), "static" | "public" | "private")));
        if *token == Token::Less && starts {
            if let Some(close) = close_of(&tokens, i) {
                let list = params(parts(&tokens, i, close));
                let (end, colon) = item_end(&tokens, close + 1, input, i);
                let item: Vec<Tok> = braced(&tokens, close + 1, end, colon);
                let paren = item.iter().position(|(t, _)| *t == Token::LParen);
                if let Some(p) = paren.filter(|p| *p > 0)
                    && let Some(name) = word(item.get(p - 1)).map(str::to_string)
                    && !list.is_empty()
                {
                    templates.insert(name.into(), Template { params: list, item, name_at: p - 1, function: true, impls: Vec::new(), library: library(tokens[i].1.start) });
                    i = end;
                    continue;
                }
            }
        }
        // `impl<T> Pair<T> { ... }`, `impl<T> Shape for Pair<T> { ... }`
        if first == Some("impl") && next == Some(&Token::Less) {
            if let Some(close) = close_of(&tokens, i + 1) {
                let own: Vec<Name> = params(parts(&tokens, i + 1, close)).into_iter().map(|p| p.name).collect();
                let (end, colon) = item_end(&tokens, close + 1, input, i);
                let mut item = vec![tokens[i].clone()];
                item.extend(braced(&tokens, close + 1, end, colon));
                // the generic it's for: the last name with a list before the `{`
                let brace = item.iter().position(|(t, _)| *t == Token::LBrace).unwrap_or(item.len());
                let target = (0..brace).rev().find(|&k| word(item.get(k)).is_some() && item.get(k + 1).is_some_and(|(t, _)| *t == Token::Less));
                if let Some(k) = target {
                    pending_impls.push((word(item.get(k)).unwrap_or_default().into(), own, item));
                    i = end;
                    continue;
                }
            }
        }
        // `fn max<T>(...)`, `struct Pair<T> { ... }`, `enum Either<A, B> { ... }`,
        // `type Pair[T any] struct { ... }` (Go), `def first[T](...)`, `class Pair[T]:` (Python)
        if matches!(first, Some("fn" | "struct" | "class" | "enum" | "trait" | "interface" | "type" | "union"))
            && word(tokens.get(i + 1)).is_some()
            && matches!(tokens.get(i + 2).map(|(t, _)| t), Some(Token::Less | Token::LBracket))
            && let Some(close) = close_of(&tokens, i + 2)
        {
            let square = tokens[i + 2].0 == Token::LBracket;
            let function = first == Some("fn");
            // (`fn` and a `[` list: only before the `(` of its parameters; `type X[...]` only before `struct`)
            let after = tokens.get(close + 1).map(|(t, _)| t);
            let fits = match (first, square) {
                (Some("fn"), _) => after == Some(&Token::LParen),
                (Some("type"), _) => square && matches!(word(tokens.get(close + 1)), Some("struct" | "interface")),
                (_, true) => matches!(after, Some(Token::Colon | Token::LParen | Token::LBrace)),
                _ => true,
            };
            let list = params(parts(&tokens, i + 2, close));
            if fits && !list.is_empty() {
                // (what's written before it, `pub` say, goes with it)
                let (end, colon) = item_end(&tokens, close + 1, input, i);
                let mut item: Vec<Tok> = tokens[i..i + 2].to_vec();
                item.extend(braced(&tokens, close + 1, end, colon));
                // (Go's `type Box[T any] struct { ... }` is kept as `struct Box { ... }`, its
                // fields written `name: Type,`)
                if first == Some("type") {
                    item.remove(2);
                    item[0].0 = Token::Identifier(("struct").into());
                    go_fields(&mut item, input);
                }
                let name = word(tokens.get(i + 1)).unwrap_or_default().to_string();
                templates.insert(name.into(), Template { params: list, item, name_at: 1, function, impls: Vec::new(), library: library(tokens[i].1.start) });
                i = end;
                continue;
            }
        }
        rest.push(taken(&mut tokens[i]));
        i += 1;
    }
    // (a function the program writes itself, by the name of a generic one that came with a
    // file added to it, such as `sort` in `lists.sf`: the program's is the one meant)
    let mut depth = 0i32;
    for k in 0..rest.len() {
        match rest[k].0 {
            Token::LBrace => depth += 1,
            Token::RBrace => depth -= 1,
            _ => {}
        }
        if depth == 0
            && let Some(name) = word(rest.get(k))
            && templates.get(name).is_some_and(|t| t.function)
            && rest.get(k + 1).is_some_and(|(t, _)| *t == Token::LParen)
        {
            let mut round = 0i32;
            let close = (k + 1..rest.len()).find(|&j| {
                match rest[j].0 {
                    Token::LParen => round += 1,
                    Token::RParen => round -= 1,
                    _ => {}
                }
                round == 0
            });
            if close.is_some_and(|c| matches!(rest.get(c + 1).map(|(t, _)| t), Some(Token::LBrace | Token::Arrow))) {
                let name = name.to_string();
                templates.remove(name.as_str());
            }
        }
    }
    if templates.is_empty() {
        // (as it was: the texts that went along are given back)
        let mut texts = rest.into_iter().filter(|(t, _)| matches!(t, Token::Identifier(_) | Token::NumberLiteral(_)));
        for tok in tokens.iter_mut().filter(|(t, _)| matches!(t, Token::Identifier(s) | Token::NumberLiteral(s) if s.is_empty())) {
            tok.0 = texts.next().expect("each went along").0;
        }
        return (tokens, None);
    }
    for (name, own, item) in pending_impls {
        match templates.get_mut(&name) {
            Some(template) => {
                let at = item.first().map_or(0, |(_, span)| span.start);
                let bodies = if all(at) || ahead && library(at) { bodies(&item, all(at)) } else { Vec::new() };
                template.impls.push((own, item, bodies))
            }
            None => {
                let at = rest.len().saturating_sub(1);
                rest.splice(at..at, item);
            }
        }
    }
    // each use becomes a name, and each new name a copy of its template (whose own uses are
    // looked at in turn)
    let eof = rest.pop();
    // (a big program's own names take longer to look through than a few methods more to compile)
    const FEW: usize = 50_000;
    let kept = (!whole && rest.len() < FEW && templates.values().any(|t| t.impls.iter().any(|(.., bodies)| !bodies.is_empty()))).then(|| {
        let mut lists: Vec<&[Tok]> = vec![&rest];
        for template in templates.values() {
            lists.push(&template.item);
            lists.extend(template.impls.iter().map(|(_, item, _)| &item[..]));
        }
        names_needed(&lists, library)
    });
    // (a program that can be read again, whole, has nothing done with what only what never runs in it asks for)
    let mut made = Made { off: if kept.is_some() { off } else { Vec::new() }, ..Made::default() };
    let mut errors = Vec::new();
    let mut out = uses(rest, &templates, &mut made, &mut errors);
    let mut generics = Generics { templates, made, copies: Vec::new(), base: out.len(), errors, grown: false, kept, fast, reading: None };
    generics.write_out(&mut out);
    out.extend(eof);
    (out, Some(generics))
}

/// `tok` with its text, if it's a name or a number: what's left behind has none.
fn taken(tok: &mut Tok) -> Tok {
    let token = match &mut tok.0 {
        Token::Identifier(text) => Token::Identifier(std::mem::take(text)),
        Token::NumberLiteral(text) => Token::NumberLiteral(std::mem::take(text)),
        other => other.clone(),
    };
    (token, tok.1)
}

/// `tokens` with each use of a generic (`Pair<int>`, `max<float>(...)`, `Pair[int]`, or the
/// name alone of one whose parameters all have defaults) made one name; names not seen before
/// are added to `made`.
fn uses(mut tokens: Vec<Tok>, templates: &HashMap<Name, Template>, made: &mut Made, errors: &mut Vec<Diagnostic>) -> Vec<Tok> {
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let Some(template) = word(tokens.get(i)).and_then(|w| templates.get(w)) else {
            out.push(taken(&mut tokens[i]));
            i += 1;
            continue;
        };
        let name = word(tokens.get(i)).unwrap_or_default();
        let span = tokens[i].1;
        // (`x.max`: a field or a method of that name; after `->` comes a function's result type)
        let member = matches!(out.last().map(|(t, _)| t), Some(Token::Dot));
        let listed = matches!(tokens.get(i + 1).map(|(t, _)| t), Some(Token::Less | Token::LBracket)).then(|| close_of(&tokens, i + 1)).flatten().filter(|&close| {
            // (a function called with its types, or given to another, `sort(from, to, less<int>)`: nothing's compared with a `)`)
            let given = tokens[i + 1].0 == Token::Less;
            close > i + 2 && (!template.function || tokens.get(close + 1).is_some_and(|(t, _)| *t == Token::LParen || given && matches!(t, Token::RParen | Token::Comma | Token::SemiColon)))
        });
        let given: Vec<Vec<Tok>> = match listed {
            _ if member => {
                out.push(tokens[i].clone());
                i += 1;
                continue;
            }
            Some(close) => {
                let given = parts(&tokens, i + 1, close);
                i = close + 1;
                given
            }
            // the name alone: a use only if every parameter has a default (a function's name
            // alone is a call whose types are worked out: see `infer`)
            None if !template.function && template.params.iter().all(|p| p.default.is_some()) => {
                i += 1;
                Vec::new()
            }
            None => {
                out.push(tokens[i].clone());
                i += 1;
                continue;
            }
        };
        // (more types than it takes: said once, and the first ones are used)
        if given.len() > template.params.len() {
            let count = |n: usize| format!("{n} type{}", if n == 1 { "" } else { "s" });
            errors.push(
                Diagnostic::error(format!("`{name}` takes {}, but {} are given", count(template.params.len()), given.len()))
                    .label(span, format!("{} here", count(given.len())))
                    .help(format!("write `{name}<{}>`", template.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))),
            );
        }
        // what's given, each itself looked at for uses, then the defaults of the rest
        let mut types: Vec<Name> = Vec::new();
        for (k, param) in template.params.iter().enumerate() {
            let part: Vec<Tok> = match (given.get(k), &param.default) {
                (Some(part), _) => part.clone(),
                (None, Some(default)) => default.iter().map(|t| (t.clone(), span)).collect(),
                (None, None) => Vec::new(),
            };
            let part = uses(numpy_types(part), templates, made, errors);
            // (a type with several names is named one way: `Vec<String>` is `List<string>`, as a
            // list of strings worked out from its values is)
            let built_in = match part.as_slice() {
                [(Token::Identifier(w), _)] => crate::frontend::parser::type_named(w).filter(|t| !matches!(t, crate::frontend::Type::Infer | crate::frontend::Type::Auto | crate::frontend::Type::Void)).map(|t| t.name()),
                _ => None,
            };
            types.push(built_in.unwrap_or_else(|| part.iter().map(|(t, _)| text(t)).collect::<Vec<_>>().join(" ").replace(" ", "")).into());
        }
        let whole = format!("{name}<{}>", types.join(","));
        if !made.contains(&Name::from(&whole)) {
            // (a copy that needs another of a type made of its own, and so on: there's no end to them)
            if let Some(last) = made.endless(name, &whole) {
                let message = format!("`{name}` would be written out for more and more types, without an end");
                let last = last.to_string();
                if !errors.iter().any(|e| e.message() == message) {
                    errors.push(
                        Diagnostic::error(message)
                            .label(span, "each copy needs another one, of a type made of its own")
                            .help(format!("a generic can use itself with the types it's given, `{name}<{}>`, not with ones made of them", template.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))),
                    );
                }
                // (a type that's there, for one error where there'd be two)
                out.push((Token::Identifier(if template.function { whole.into() } else { last.into() }), span));
                continue;
            }
            made.push(whole.clone(), made.is_idle(span.start));
        } else if !made.is_idle(span.start) {
            made.wake(&whole);
        }
        out.push((Token::Identifier(whole.into()), span));
    }
    out
}

/// The copies made of the generics, by name (`max<int>`), in the order they're first needed.
#[derive(Debug, Clone, Default)]
struct Made {
    names: Vec<Name>,
    /// for each, the copy that needs it first (none: the program itself)
    by: Vec<Option<usize>>,
    /// the copy that's being written out
    now: Option<usize>,
    /// where the program has what never runs (see `never_run`)
    off: Vec<std::ops::Range<usize>>,
    /// for each copy, whether only that asks for it
    idle: Vec<bool>,
    /// those to be written out: and those only asked for by what never runs, after them, as what they do is left out
    todo: VecDeque<usize>,
    later: VecDeque<usize>,
}

impl std::ops::Deref for Made {
    type Target = [Name];

    fn deref(&self) -> &[Name] {
        &self.names
    }
}

impl Made {
    /// Copy `name`, which is new, is asked for: only by what never runs if `idle`.
    fn push(&mut self, name: String, idle: bool) {
        if idle { &mut self.later } else { &mut self.todo }.push_back(self.names.len());
        self.names.push(name.into());
        self.by.push(self.now);
        self.idle.push(idle);
    }

    /// Whether what's written at `at` in the text, or in the copy that's being written out, never runs.
    fn is_idle(&self, at: usize) -> bool {
        match self.now {
            Some(copy) => self.idle[copy],
            None => self.off.iter().any(|off| off.contains(&at)),
        }
    }

    /// Copy `name` is asked for by what may run: if that wasn't so before, it's to be written out, whole. Whether it is.
    fn wake(&mut self, name: &str) -> bool {
        let asleep = if self.off.is_empty() { None } else { (0..self.names.len()).find(|&k| self.idle[k] && self.names[k] == name) };
        if let Some(k) = asleep {
            (self.idle[k], self.by[k]) = (false, self.now);
            self.todo.push_back(k);
        }
        asleep.is_some()
    }

    /// Whether there'd be no end to the copies of generic `base` if the one being written out had a copy named `whole`:
    /// one of its copies needed another of a type made of its own, that one another, and so on. Its last copy then.
    fn endless(&self, base: &str, whole: &str) -> Option<&str> {
        const ENOUGH: usize = 5;
        let (mut at, mut inside, mut times, mut last) = (self.now, nesting(whole), 0, None);
        while let Some(k) = at {
            let name = &self.names[k];
            if name.split('<').next() == Some(base) && nesting(name) < inside {
                (inside, times) = (nesting(name), times + 1);
                last = last.or(Some(&name[..]));
            }
            at = self.by[k];
        }
        last.filter(|_| times >= ENOUGH)
    }
}

/// How many types are inside each other in a copy's name.
fn nesting(name: &str) -> usize {
    let (mut depth, mut most) = (0usize, 0);
    for c in name.bytes() {
        match c {
            b'<' => depth += 1,
            b'>' => depth = depth.saturating_sub(1),
            _ => continue,
        }
        most = most.max(depth);
    }
    most
}

/// The types in a copy's name: `Pair<int,Pair<float>>` gives `int` and `Pair<float>`.
/// The type that type parameter `name` stands for where a parameter of type `written`
/// (`List<Tuple2<K, V>>`, as written) is given a value of type `given` (`List<Tuple2<string,int>>`),
/// if `written` says.
fn bound(written: &[Tok], given: &str, name: &str) -> Option<Name> {
    if written.len() == 1 && word(written.first()) == Some(name) {
        return ((given != "_").then(|| given.to_string())).map(Name::from);
    }
    let less = written.iter().position(|(t, _)| *t == Token::Less)?;
    let close = close_of(written, less)?;
    let generic = word(written.get(less.checked_sub(1)?))?;
    let (base, types) = types_of(given);
    if base != generic {
        return None;
    }
    parts(written, less, close).iter().zip(types.iter()).find_map(|(part, ty)| bound(part, ty, name))
}

fn types_of(name: &str) -> (&str, Vec<Name>) {
    let Some(open) = name.find('<') else { return (name, Vec::new()) };
    let inside = &name[open + 1..name.len() - 1];
    let mut out = vec![String::new()];
    let mut depth = 0;
    for c in inside.chars() {
        match c {
            '<' | '[' => depth += 1,
            '>' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(String::new());
                continue;
            }
            _ => {}
        }
        out.last_mut().unwrap().push(c);
    }
    (&name[..open], out.into_iter().map(Name::from).collect())
}

/// The copy named `name` (`Pair<int>`) of its template: the template's tokens with each
/// parameter replaced by its type, the generic's own name by the copy's, and its `impl` blocks
/// after it. One of the libraries' is without its bodies if it's `idle`.
fn instance(name: &str, templates: &HashMap<Name, Template>, kept: Option<&HashSet<Name>>, fast: Option<bool>, idle: bool) -> Vec<Tok> {
    let (base, types) = types_of(name);
    // (a `BinaryHeap` of `Reverse(x)`s has a template of its own, for the `x`s: see `heap.sf`)
    if base == "BinaryHeap"
        && let [reversed] = &types[..]
        && let ("Reverse", [_]) = (types_of(reversed).0, &types_of(reversed).1[..])
        && let Some(template) = templates.get("__sf_LeastHeap")
    {
        let mut copy = written(template, "__sf_LeastHeap", name, &types_of(reversed).1, kept, idle);
        // (its methods are the copy's: `impl __sf_LeastHeap<int> {`)
        while let Some(at) = copy.iter().position(|t| word(Some(t)) == Some("__sf_LeastHeap")) {
            let open = (at..copy.len()).find(|&k| copy[k].0 == Token::LBrace).unwrap_or(copy.len());
            let span = copy[at].1;
            copy.splice(at..open, [(Token::Identifier(name.into()), span)]);
        }
        return numpy_types(copy);
    }
    let Some(template) = templates.get(base) else { return Vec::new() };
    let copy = numpy_types(written(template, base, name, &types, kept, idle));
    // (there's the code of this one, or it never runs: what its body asks for needn't be made)
    let ahead = crate::ready::library(name).is_some();
    if template.library
        && template.function
        && (ahead || idle)
        && let Some((open, close)) = body(&copy, 0)
    {
        let mut head = copy[..=open].to_vec();
        head.push((Token::Identifier(if ahead { format!("{UNWRITTEN}{AHEAD}").into() } else { IDLE.into() }), copy[open].1));
        head.push(copy[close].clone());
        return head;
    }
    match fast {
        Some(fast) if template.library => decided(copy, fast),
        _ => copy,
    }
}

/// A number type's place among numpy's kinds (`bool` < whole numbers < floats < `complex`) and
/// its size in bytes; `None` if it isn't one.
fn number_kind(ty: &str) -> Option<(u8, u8, bool)> {
    // (kind, bytes, signed)
    Some(match ty {
        "bool" => (0, 1, false),
        "i8" => (1, 1, true),
        "u8" => (1, 1, false),
        "i16" => (1, 2, true),
        "u16" => (1, 2, false),
        "int" | "i32" => (1, 4, true),
        "u32" => (1, 4, false),
        "i64" => (1, 8, true),
        "u64" => (1, 8, false),
        "f32" => (2, 4, true),
        "float" | "f64" => (2, 8, true),
        "complex" => (3, 16, true),
        _ => return None,
    })
}

/// The type numpy gives an operator on numbers of types `a` and `b` (`promote<int, float>` is
/// `float`); `None` if either isn't a number type.
pub fn promote(a: &str, b: &str) -> Option<Name> {
    let ((ka, sa, ua), (kb, sb, ub)) = (number_kind(a)?, number_kind(b)?);
    let int = |bytes: u8, signed: bool| -> &'static str {
        match (bytes, signed) {
            (1, true) => "i8",
            (1, false) => "u8",
            (2, true) => "i16",
            (2, false) => "u16",
            (4, true) => "int",
            (4, false) => "u32",
            (8, true) => "i64",
            _ => "u64",
        }
    };
    let canonical = |t: &str| match t {
        "i32" => "int".to_string(),
        "f64" => "float".to_string(),
        t => t.to_string(),
    };
    if canonical(a) == canonical(b) {
        return Some(canonical(a).into());
    }
    Some(match (ka.max(kb), ka.min(kb)) {
        (3, _) => ("complex").into(),
        // a float and a whole number: a float big enough for the number (`f32` holds `i16`s)
        (2, 1) => {
            let (float, other) = if ka == 2 { (sa, sb) } else { (sb, sa) };
            if float == 4 && other <= 2 { ("f32").into() } else { ("float").into() }
        }
        (2, _) if ka == kb => ("float").into(),
        (2, _) => canonical(if ka == 2 { a } else { b }).into(),
        (1, 1) if ua == ub => int(sa.max(sb), ua).into(),
        // a signed and an unsigned whole number: a signed type that holds both, if there's one
        (1, 1) => {
            let (signed, unsigned) = if ua { (sa, sb) } else { (sb, sa) };
            if unsigned < signed {
                int(signed, true).into()
            } else if unsigned < 8 {
                int(unsigned * 2, true).into()
            } else {
                ("float").into()
            }
        }
        // a bool and something else: that
        _ => canonical(if ka == 0 { b } else { a }).into(),
    })
}

/// The type numpy gives work that needs fractions (an inverse, a square root) on numbers of type
/// `t`: `float` for a bool or a whole number, else `t` (`inexact<f32>` is `f32`).
pub fn inexact(t: &str) -> Option<Name> {
    let (kind, ..) = number_kind(t)?;
    Some(match kind {
        0 | 1 => ("float").into(),
        _ if t == "f64" => ("float").into(),
        _ => t.into(),
    })
}

/// `tokens` with numpy's type rules worked out where their types are known: `promote<int, float>`
/// is `float`, `inexact<int>` is `float` (see `promote` and `inexact`).
fn numpy_types(tokens: Vec<Tok>) -> Vec<Tok> {
    // (`inexact<promote<int, int>>`: the inner one first, then the outer)
    let mut tokens = tokens;
    loop {
        let before = tokens.len();
        tokens = numpy_types_once(tokens);
        if tokens.len() == before {
            return tokens;
        }
    }
}

fn numpy_types_once(tokens: Vec<Tok>) -> Vec<Tok> {
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let is = |k: usize, t: &Token| tokens.get(k).is_some_and(|(x, _)| x == t);
        let name = |k: usize| word(tokens.get(k));
        let span = tokens[i].1;
        // (the `>` that closes the list, or a `>>` that closes it and the one around it: that
        // one's `>` is left)
        let closes = |k: usize| is(k, &Token::Greater) || is(k, &Token::Shr);
        let rest = |k: usize, out: &mut Vec<Tok>| {
            if is(k, &Token::Shr) {
                out.push((Token::Greater, tokens[k].1));
            }
        };
        match name(i) {
            Some("promote") if is(i + 1, &Token::Less) && is(i + 3, &Token::Comma) && closes(i + 5) => {
                if let (Some(a), Some(b)) = (name(i + 2), name(i + 4))
                    && let Some(t) = promote(a, b)
                {
                    out.push((Token::Identifier(t), span));
                    rest(i + 5, &mut out);
                    i += 6;
                    continue;
                }
            }
            Some("inexact") if is(i + 1, &Token::Less) && closes(i + 3) => {
                if let Some(t) = name(i + 2).and_then(inexact) {
                    out.push((Token::Identifier(t), span));
                    rest(i + 3, &mut out);
                    i += 4;
                    continue;
                }
            }
            _ => {}
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    out
}

/// Whether `for` is at `at` (`impl Drop for Texts`).
fn next_is_for(tokens: &[Tok], at: usize) -> bool {
    matches!(tokens.get(at), Some((Token::Identifier(w), _)) if w == "for")
}

/// Whether method `method` of struct `name`, one of the libraries', is made ahead.
fn method_ahead(name: &str, method: &str) -> bool {
    let method = if method == "drop" { super::structs::DESTRUCTOR } else { method };
    crate::ready::library(&super::structs::method_function(name, method)).is_some()
}

/// `template` (the generic named `base`) written out as `name`, with `types` for its parameters; a library's methods
/// whose names aren't in `kept` without their bodies, and all if it's `idle`.
fn written(template: &Template, base: &str, name: &str, types: &[Name], kept: Option<&HashSet<Name>>, idle: bool) -> Vec<Tok> {
    let lexed = |text: &str| -> Vec<Token> {
        let mut lexer = super::lexer::Lexer::new(text);
        let mut out = Vec::new();
        loop {
            match lexer.next_token().0 {
                Token::EOF => break,
                token => out.push(token),
            }
        }
        out
    };
    let types: Vec<Vec<Token>> = types.iter().map(|t| lexed(t)).collect();
    let write = |tokens: &[Tok], names: &[Name], name_at: Option<usize>| -> Vec<Tok> {
        let mut out = Vec::with_capacity(tokens.len());
        for (k, (token, span)) in tokens.iter().enumerate() {
            match token {
                _ if Some(k) == name_at => out.push((Token::Identifier(name.into()), *span)),
                Token::Identifier(w) => match names.iter().position(|p| p == w) {
                    Some(n) => match types.get(n) {
                        Some(ty) => out.extend(ty.iter().map(|t| (t.clone(), *span))),
                        None => out.push((Token::Identifier(("int").into()), *span)),
                    },
                    // (its own name, alone: this copy)
                    None if w == base && !matches!(tokens.get(k + 1).map(|(t, _)| t), Some(Token::Less | Token::LBracket)) => out.push((Token::Identifier(name.into()), *span)),
                    None => out.push((token.clone(), *span)),
                },
                _ => out.push((token.clone(), *span)),
            }
        }
        out
    };
    let own: Vec<Name> = template.params.iter().map(|p| p.name.clone()).collect();
    let mut out = write(&template.item, &own, Some(template.name_at));
    for (names, item, bodies) in &template.impls {
        let mut from = 0;
        for (method, open, close, stub) in bodies {
            let stub = if !stub.is_empty() && kept.is_some_and(|kept| !kept.contains(method)) {
                stub.clone()
            } else if template.library && method_ahead(name, method) {
                format!("{UNWRITTEN}{AHEAD}").into()
            } else if template.library && idle {
                IDLE.into()
            } else {
                continue;
            };
            out.extend(write(&item[from..=*open], names, None));
            out.push((Token::Identifier(stub), item[*open].1));
            from = *close;
        }
        out.extend(write(&item[from..], names, None));
    }
    out
}

/// What a copy's own types, and whether the program is made for speed, `fast`, decide in it settled: each `if` in `tokens`, a
/// library's generic written out, whose condition they answer (`__sf_whole_kind(&a[0]) == 1` where `a` is a `*int`) without
/// the branch that's never taken, nor what follows one that always is and returns. So the copies only those ask for
/// aren't made, only to be dropped at the end: of a sort of ints, those for each other kind of number. (What's
/// answered here is answered the same later, for a program read whole: see `Lower::call` and `optimize::speed`.)
fn decided(tokens: Vec<Tok>, fast: bool) -> Vec<Tok> {
    let asks = |t: &Tok| t.0 == Token::Sizeof || matches!(word(Some(t)), Some("__sf_speed" | "__sf_held" | "__sf_whole_kind"));
    if !tokens.iter().any(asks) {
        return tokens;
    }
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len());
    settle(&tokens, 0..tokens.len(), fast, &mut out);
    out
}

/// `decided` for those of `tokens` in `at`, whole statements or definitions, added to `out`.
fn settle(tokens: &[Tok], at: std::ops::Range<usize>, fast: bool, out: &mut Vec<Tok>) {
    let mut i = at.start;
    while i < at.end {
        let is_if = word(tokens.get(i)) == Some("if") && !matches!(i.checked_sub(1).map(|b| &tokens[b].0), Some(Token::Dot));
        let Some((open, close)) = is_if.then(|| braces(tokens, i + 1, at.end)).flatten() else {
            out.push(tokens[i].clone());
            i += 1;
            continue;
        };
        let after_else = word(out.last()) == Some("else");
        let other = (word(tokens.get(close + 1)) == Some("else") && close + 1 < at.end).then_some(close + 2);
        match answer(tokens, i + 1..open, fast) {
            None => {
                out.extend_from_slice(&tokens[i..=open]);
                settle(tokens, open + 1..close, fast, out);
                i = close;
            }
            // (always taken: the others that hang on it aren't, nor what's after it if it returns)
            Some(true) => {
                let end = other.map_or(close + 1, |k| chain(tokens, k, at.end));
                if after_else {
                    settle(tokens, open..close + 1, fast, out);
                    i = end;
                    continue;
                }
                let last = statement_before(tokens, open + 1, close);
                if word(tokens.get(last)) == Some("return") && !names_again(tokens, open + 1..close, i) {
                    settle(tokens, open + 1..close, fast, out);
                    i = block_end(tokens, end, at.end);
                    continue;
                }
                out.extend_from_slice(&tokens[i..=open]);
                settle(tokens, open + 1..close, fast, out);
                out.push(tokens[close].clone());
                i = end;
            }
            Some(false) => match other {
                // `if no { ... } else if other { ... }`: the other's
                Some(k) if word(tokens.get(k)) == Some("if") || after_else => i = k,
                // `if no { ... } else { ... }`: always the other
                Some(k) => {
                    let (span, end) = (tokens[i].1, chain(tokens, k, at.end));
                    out.extend([Token::Identifier(("if").into()), Token::Identifier(("true").into())].map(|t| (t, span)));
                    settle(tokens, k..end, fast, out);
                    i = end;
                }
                None => {
                    if after_else {
                        out.pop();
                    }
                    i = close + 1;
                }
            },
        }
    }
}

/// Where in the text `tokens`, the program's own, have what never runs: the branches of an `if` that numbers written
/// there decide (`#define DEBUG 0`, `if (DEBUG == 1) { ... }`). They're read and looked through for errors as all else is;
/// what they ask of the libraries is made without what it does, and they're left empty before the program is lowered
/// (see `unreached::leave_never_run`). Not one with a lambda whose values' types aren't written: what's done with it says them.
pub fn never_run(tokens: &[Tok], library: &dyn Fn(usize) -> bool) -> Vec<std::ops::Range<usize>> {
    let mut off = Vec::new();
    for i in 0..tokens.len() {
        // (most have a number after the `if`, or none)
        if word(tokens.get(i)) != Some("if") || !tokens[i + 1..].iter().take(3).any(|(t, _)| matches!(t, Token::NumberLiteral(_))) || library(tokens[i].1.start) {
            continue;
        }
        let Some((open, close)) = braces(tokens, i + 1, tokens.len()) else { continue };
        let mut condition = i + 1..open;
        while tokens[condition.start].0 == Token::LParen && paren_end(tokens, condition.start) == Some(condition.end - 1) && condition.len() > 2 {
            condition = condition.start + 1..condition.end - 1;
        }
        let alone = || number(tokens, condition.clone(), false).map(|n| n != 0);
        let other = (word(tokens.get(close + 1)) == Some("else") && close + 2 < tokens.len()).then_some(close + 2);
        let never = match (answer(tokens, condition.clone(), false).or_else(alone), other) {
            (Some(false), _) => open..close,
            (Some(true), Some(from)) => from..chain(tokens, from, tokens.len()).saturating_sub(1),
            _ => continue,
        };
        let untyped = |t: &Tok| matches!(t.0, Token::Pipe | Token::OrOr | Token::Arrow) || matches!(word(Some(t)), Some("lambda" | "func" | "auto"));
        // (`x => x + 1`)
        let arrow = |t: &[Tok]| t[0].0 == Token::Assign && t[1].0 == Token::Greater;
        if never.start < never.end && never.end < tokens.len() && !tokens[never.clone()].iter().any(untyped) && !tokens[never.clone()].windows(2).any(arrow) {
            off.push(tokens[never.start].1.start..tokens[never.end].1.end);
        }
    }
    off
}

/// Where the `(` at `open` is closed.
fn paren_end(tokens: &[Tok], open: usize) -> Option<usize> {
    let mut depth = 0i32;
    (open..tokens.len()).find(|&k| {
        match tokens[k].0 {
            Token::LParen => depth += 1,
            Token::RParen => depth -= 1,
            _ => {}
        }
        depth == 0
    })
}

/// The `{` of the `if` whose condition starts at `from`, and its `}`.
fn braces(tokens: &[Tok], from: usize, end: usize) -> Option<(usize, usize)> {
    let open = (from..end).take_while(|&k| !matches!(tokens[k].0, Token::SemiColon | Token::RBrace)).find(|&k| tokens[k].0 == Token::LBrace)?;
    let close = block_end(tokens, open + 1, end);
    (close < end).then_some((open, close))
}

/// Where the block that `from` is in ends: its `}`, or `end`.
fn block_end(tokens: &[Tok], from: usize, end: usize) -> usize {
    let mut depth = 0i32;
    (from..end)
        .find(|&k| {
            match tokens[k].0 {
                Token::LBrace => depth += 1,
                Token::RBrace => depth -= 1,
                _ => {}
            }
            depth < 0
        })
        .unwrap_or(end)
}

/// The place after what an `else` has, which starts at `from`: a block, or another `if` with all that hangs on it.
fn chain(tokens: &[Tok], from: usize, end: usize) -> usize {
    let Some((_, close)) = braces(tokens, from, end) else { return end };
    if word(tokens.get(from)) == Some("if") && word(tokens.get(close + 1)) == Some("else") && close + 1 < end { chain(tokens, close + 2, end) } else { close + 1 }
}

/// Where the last statement of the block `from..close` starts.
fn statement_before(tokens: &[Tok], from: usize, close: usize) -> usize {
    let mut depth = 0i32;
    let mut start = from;
    for k in from..close {
        match tokens[k].0 {
            Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
            Token::RBrace | Token::RParen | Token::RBracket => depth -= 1,
            _ => {}
        }
        if depth == 0 && matches!(tokens[k].0, Token::SemiColon | Token::RBrace) && k + 1 < close {
            start = k + 1;
        }
    }
    start
}

/// Whether the statements in `at` declare a variable of a name there is already before `from`.
fn names_again(tokens: &[Tok], at: std::ops::Range<usize>, from: usize) -> bool {
    at.clone().any(|k| {
        word(tokens.get(k)) == Some("let") && {
            let name = word(tokens.get(k + 1)).filter(|w| *w != "mut").or_else(|| word(tokens.get(k + 2)));
            tokens[..from].iter().any(|t| word(Some(t)) == name)
        }
    })
}

/// Whether the condition in `at` always holds, or never does; `None` where that isn't known here.
fn answer(tokens: &[Tok], at: std::ops::Range<usize>, fast: bool) -> Option<bool> {
    // (`a || b`, `a && b`, as they're worked out: one after the other)
    let split = |is: &dyn Fn(&Token) -> bool| -> Vec<std::ops::Range<usize>> {
        let mut depth = 0i32;
        let (mut all, mut start) = (Vec::new(), at.start);
        for k in at.clone() {
            match &tokens[k].0 {
                Token::LParen | Token::LBracket => depth += 1,
                Token::RParen | Token::RBracket => depth -= 1,
                t if depth == 0 && is(t) => {
                    all.push(start..k);
                    start = k + 1;
                }
                _ => {}
            }
        }
        all.push(start..at.end);
        all
    };
    let named = |t: &Token, name: &str| matches!(t, Token::Identifier(w) if w == name);
    for (kind, name, stops) in [(Token::OrOr, "or", true), (Token::AndAnd, "and", false)] {
        let parts = split(&|t| *t == kind || named(t, name));
        if parts.len() > 1 {
            for part in parts {
                if answer(tokens, part, fast)? == stops {
                    return Some(stops);
                }
            }
            return Some(!stops);
        }
    }
    let compared = |t: &Token| matches!(t, Token::EqualEqual | Token::BangEqual | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual);
    let [left, right] = &split(&compared)[..] else { return None };
    let (a, b) = (number(tokens, left.clone(), fast)?, number(tokens, right.clone(), fast)?);
    match tokens[left.end].0 {
        Token::EqualEqual => Some(a == b),
        Token::BangEqual => Some(a != b),
        Token::Less => Some(a < b),
        Token::LessEqual => Some(a <= b),
        Token::Greater => Some(a > b),
        _ => Some(a >= b),
    }
}

/// The number in `at`, if it's one written, or a question answered by `fast` or a type's name.
fn number(tokens: &[Tok], at: std::ops::Range<usize>, fast: bool) -> Option<i64> {
    let start = at.start;
    match &tokens[at] {
        [(Token::NumberLiteral(n), _)] => n.parse().ok(),
        [name, (Token::LParen, _), (Token::RParen, _)] if word(Some(name)) == Some("__sf_speed") => Some(i64::from(fast)),
        [(Token::Sizeof, _), (Token::LParen, _), ty, (Token::RParen, _)] => number_kind(word(Some(ty))?).map(|(_, bytes, _)| i64::from(bytes)),
        // (the first value at a pointer: a parameter's or a field's, whose type is written where it's declared)
        [name, (Token::LParen, _), (Token::Ampersand, _), path @ .., (Token::LBracket, _), (Token::NumberLiteral(first), _), (Token::RBracket, _), (Token::RParen, _)] if first == "0" => {
            let held = held_at(&tokens[..start], path)?;
            match word(Some(name))? {
                "__sf_held" => match held.as_str() {
                    "string" => Some(1),
                    _ if held.starts_with('*') || held == "char" || number_kind(&held).is_some_and(|(kind, ..)| kind < 3) => Some(0),
                    _ => None,
                },
                "__sf_whole_kind" => match held.as_str() {
                    "u32" => Some(1),
                    "int" | "i32" => Some(2),
                    "u64" => Some(3),
                    "i64" => Some(4),
                    "string" | "char" => Some(0),
                    _ if held.starts_with('*') || number_kind(&held).is_some() => Some(0),
                    _ => None,
                },
                _ => None,
            }
        }
        _ => None,
    }
}

/// The type of what pointer `path` points to, as the last one declared of its name in `before` says: `a: *int`, or
/// the values of a list (`xs.items` of `xs: List<int>`).
fn held_at(before: &[Tok], path: &[Tok]) -> Option<Name> {
    let declared = |name: &str| (1..before.len()).rev().find(|&k| before[k].0 == Token::Colon && word(before.get(k - 1)) == Some(name)).map(|k| k + 1);
    let named = |from: usize, ends: &dyn Fn(&Token) -> bool| {
        let mut depth = 0i32;
        let mut name = String::new();
        for (t, _) in &before[from..] {
            match t {
                Token::Less | Token::LParen | Token::LBracket => depth += 1,
                Token::Greater if depth > 0 => depth -= 1,
                Token::Shr if depth > 1 => depth -= 2,
                Token::RParen | Token::RBracket if depth > 0 => depth -= 1,
                t if depth == 0 && ends(t) => return Some(name),
                _ => {}
            }
            name.push_str(&text(t));
        }
        None
    };
    let ends = |t: &Token| matches!(t, Token::Comma | Token::RParen | Token::SemiColon | Token::Assign | Token::RBrace | Token::Greater);
    match path {
        [name] => {
            let at = declared(word(Some(name))?)?;
            ((before.get(at)?.0 == Token::Star).then(|| named(at + 1, &ends)).flatten()).map(Name::from)
        }
        [name, (Token::Dot, _), items] if word(Some(items)) == Some("items") => {
            if word(Some(name)) == Some("self") {
                // (the struct's field, before any of its methods)
                let at = (1..before.len()).find(|&k| before[k].0 == Token::Colon && word(before.get(k - 1)) == Some("items"))? + 1;
                return ((before.get(at)?.0 == Token::Star).then(|| named(at + 1, &ends)).flatten()).map(Name::from);
            }
            let at = declared(word(Some(name))?)?;
            named(at, &ends)?.strip_prefix("List<")?.strip_suffix('>').map(str::to_string).map(Name::from)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    /// Each `if` a copy's own types answer is settled as it would be when the program runs, and no other is.
    #[test]
    fn what_a_copys_types_decide() {
        let settled = |source: &str, fast: bool| -> String {
            let mut lexer = crate::frontend::lexer::Lexer::new(source);
            let next = || Some(lexer.next_token()).filter(|(t, _)| *t != super::Token::EOF);
            super::decided(std::iter::from_fn(next).collect(), fast).iter().map(|(t, _)| super::text(t)).collect::<Vec<_>>().join(" ")
        };
        for (source, fast, expected) in [
            // the branch that's taken returns: nothing after it is left
            ("fn f(a: *int) { if __sf_whole_kind(&a[0]) == 2 { return one(a); } two(a); }", true, "fn f(a: *int) { return one(a); }"),
            // never taken
            ("fn f(a: *int) { if __sf_whole_kind(&a[0]) == 1 { return one(a); } two(a); }", true, "fn f(a: *int) { two(a); }"),
            ("fn f(a: *u32) { if __sf_whole_kind(&a[0]) == 1 { return one(a); } two(a); }", true, "fn f(a: *u32) { return one(a); }"),
            // one after another: the first that holds
            ("fn f(a: *u8) { if sizeof(u8) == 4 { one(); } else if sizeof(u8) == 1 { two(); } else { three(); } four(); }", true, "fn f(a: *u8) { if sizeof(u8) == 1 { two(); } four(); }"),
            // for speed or for size
            ("fn f() { if __sf_speed() == 1 { return one(); } two(); }", true, "fn f() { return one(); }"),
            ("fn f() { if __sf_speed() == 1 { return one(); } two(); }", false, "fn f() { two(); }"),
            // both, and either
            ("fn f(n: int) { if __sf_speed() == 0 && n > 3 { one(); } two(); }", true, "fn f(n: int) { two(); }"),
            ("fn f(a: List<string>) { if __sf_held(&a.items[0]) == 0 { one(); } two(); }", true, "fn f(a: List<string>) { two(); }"),
        ] {
            assert_eq!(settled(source, fast), source_as_read(expected), "{source}");
        }
        // what the types don't say stays as it's written
        for source in ["fn f(n: int) { if __sf_speed() == 1 && n > 3 { one(); } two(); }", "fn f(a: *Pair) { if __sf_held(&a[0]) == 0 { one(); } two(); }", "fn f(n: int) { if n == 1 { return one(); } two(__sf_speed()); }"] {
            assert_eq!(settled(source, true), source_as_read(source), "{source}");
        }
    }

    fn source_as_read(source: &str) -> String {
        let mut lexer = crate::frontend::lexer::Lexer::new(source);
        std::iter::from_fn(|| Some(lexer.next_token()).filter(|(t, _)| *t != super::Token::EOF)).map(|(t, _)| super::text(&t)).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn libraries_write_out_types() {
        let texts = [include_str!("texts.sf"), include_str!("bits.sf"), include_str!("random.sf"), include_str!("orders.sf"), include_str!("result.sf"), include_str!("search.sf"), include_str!("heap.sf"), include_str!("deque.sf"), include_str!("ranges.sf"), include_str!("vectors.sf"), include_str!("args.sf"), include_str!("lists.sf"), include_str!("arrays.sf"), include_str!("maps.sf"), include_str!("sets.sf"), include_str!("tuples.sf")];
        let lines = || texts.iter().flat_map(|text| text.lines()).map(|line| line.split("//").next().unwrap_or_default());
        // (a name in a message, `heappop()`, is no call)
        // (each generic function, and the short name of one of a list's, a map's, ...: `sorted(xs)`)
        let mut names: Vec<&str> = Vec::new();
        for line in lines() {
            if let Some((name, _)) = line.strip_prefix("fn ").and_then(|rest| rest.split_once('<'))
                && name.chars().all(|c| c.is_alphanumeric() || c == '_')
            {
                names.push(name);
                names.extend(["list_", "map_", "set_", "vector_", "matrix_"].iter().filter_map(|of| name.strip_prefix(of)));
            }
        }
        assert!(names.contains(&"list_sort") && names.contains(&"sorted"));
        for (file, text) in super::WRITTEN_OUT.iter().zip(texts) {
            for (i, line) in text.lines().enumerate() {
                let line = line.split("//").next().unwrap_or_default();
                for (at, _) in line.match_indices('(') {
                    let before = &line[..at];
                    let word = before.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default();
                    let ahead = before[..before.len() - word.len()].trim_end();
                    assert!(!names.contains(&word) || ahead.ends_with('.') || ahead.ends_with("fn") || ahead.ends_with("::") || ahead.ends_with('`'), "{file}:{}: `{word}` is called without its types", i + 1);
                }
            }
        }
    }
}
