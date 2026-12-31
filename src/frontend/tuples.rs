//! Tuples (see `tuples.sf`): a few values of any types together. Each is a copy of a library
//! struct, `Tuple2<int,string>` for `(1, "a")`, whose fields are `_0`, `_1`, ...
//!
//! - written out, `(a, b)` (and Python's `(a,)`, and `return a, b`) is `#tuple(a, b)` until its
//!   values' types are known: then it's its struct written out (see `maps::brackets`)
//! - its type, `(int, str)` (Rust, C#), `tuple[int, str]` (Python), `std::pair<int, str>` and
//!   `std::tuple<...>` (C++), is the struct's copy for those types
//! - its values are its fields, by any language's name for them (see `field`)

use crate::frontend::names::Name;
use super::token::Token;
use super::types::Ty;
use crate::Span;

type Tok = (Token, Span);

/// A tuple written out: `#tuple(a, b)`.
pub const LITERAL: &str = "#tuple";

/// A loop's pair of values, `for a, b in xs` (and Rust's `for (a, b) in &xs`): a map's key and
/// value, or a tuple's first and second values, as the type of what's gone through says:
/// `#each_part(xs, at, 0)` and `#each_part(xs, at, 1)` (see `maps::brackets`).
pub const EACH_PART: &str = "#each_part";

/// The most values a tuple holds (`Tuple8`, see `tuples.sf`).
pub const MOST: usize = 8;

/// The name of the copy of `TupleN` for types `types` (as the generics name their copies:
/// `Tuple2<int,string>`).
pub fn struct_name(types: &[Name]) -> String {
    format!("Tuple{}<{}>", types.len(), types.join(","))
}

/// Type name `name` as messages show it: a tuple's as written, `(int, string)` (its struct's
/// name is `Tuple2<int,string>`), inside other names too (`List<(int, int)>`).
pub fn shown(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some(at) = rest.find("Tuple") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 5..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 || !after[digits..].starts_with('<') {
            out.push_str("Tuple");
            rest = after;
            continue;
        }
        // (its types: up to the `>` that closes its `<`)
        let inner = &after[digits + 1..];
        let mut depth = 0;
        let mut end = inner.len();
        for (i, c) in inner.char_indices() {
            match c {
                '<' | '[' | '(' => depth += 1,
                '>' | ']' | ')' if depth == 0 => {
                    end = i;
                    break;
                }
                '>' | ']' | ')' => depth -= 1,
                _ => {}
            }
        }
        let mut parts = Vec::new();
        let (mut depth, mut start) = (0, 0);
        for (i, c) in inner[..end].char_indices() {
            match c {
                '<' | '[' | '(' => depth += 1,
                '>' | ']' | ')' => depth -= 1,
                ',' if depth == 0 => {
                    parts.push(shown(&inner[start..i]));
                    start = i + 1;
                }
                _ => {}
            }
        }
        parts.push(shown(&inner[start..end]));
        out.push('(');
        out.push_str(&parts.join(", "));
        out.push_str(if parts.len() == 1 { ",)" } else { ")" });
        rest = inner.get(end + 1..).unwrap_or("");
    }
    out.push_str(rest);
    // (an array's type as written, `[int; 3]`: see `types::generic_arg`)
    out.replace(';', "; ").replace(";  ", "; ")
}

/// The struct of a tuple of values of types `types`.
pub fn of(types: &[Ty]) -> String {
    let names: Vec<Name> = types.iter().map(super::types::generic_arg).map(Name::from).collect();
    struct_name(&names)
}

/// How many values a tuple of struct `name` holds, if it's a tuple's (a copy of `TupleN`).
pub fn size(name: &str) -> Option<usize> {
    let rest = name.strip_prefix("Tuple")?;
    let (n, _) = rest.split_once('<')?;
    let n: usize = n.parse().ok()?;
    ((1..=MOST).contains(&n) && super::preprocess::library_struct(&format!("Tuple{n}"))).then_some(n)
}

/// Whether `ty` is a tuple's type, and how many values it holds.
pub fn size_of(ty: &Ty) -> Option<usize> {
    match ty {
        Ty::Struct(name) => size(name),
        _ => None,
    }
}

/// How many values the fields of struct `name` are numbered for: a tuple's, and the one of Rust's `Reverse` (see `heap.sf`).
pub fn numbered(name: &str) -> Option<usize> {
    if name.starts_with("Reverse<") { Some(1) } else { size(name) }
}

/// The field of a tuple of `n` values that `field` names, by any language's name for it: Rust's
/// `t.0` (`"0"`), C#'s `t.Item1`, C++'s `p.first` and `p.second`, and its own `_0`.
pub fn field(field: &str, n: usize) -> Option<Name> {
    let index = match field {
        "first" => 0,
        "second" => 1,
        _ => match field.strip_prefix("Item") {
            Some(k) => k.parse::<usize>().ok()?.checked_sub(1)?,
            None => field.strip_prefix('_').unwrap_or(field).parse::<usize>().ok()?,
        },
    };
    ((index < n).then(|| format!("_{index}"))).map(Name::from)
}

/// Whether a program's tokens may write a tuple, which it then needs a copy of `TupleN` for
/// (see `Generics::may_grow`): values or types in parentheses with a comma between them,
/// `(1, "a")`, `(int, str)`, but not a call's, a condition's or a cast's (after a name or a
/// closing bracket); Python's `return a, b` and `a, b = ...`; `t.0`; or a tuple's name.
pub fn may_tuple(tokens: &[Tok]) -> bool {
    let word = |k: usize| match tokens.get(k) {
        Some((Token::Identifier(w), _)) => Some(w.as_str()),
        _ => None,
    };
    crate::fast::any_at(tokens.len(), |i| {
        let before = i.checked_sub(1).map(|k| &tokens[k].0);
        match &tokens[i].0 {
            Token::LParen => {
                let opens = match before {
                    Some(Token::Identifier(w)) => matches!(w.as_str(), "return" | "in" | "yield" | "and" | "or" | "not"),
                    Some(Token::RParen | Token::RBracket | Token::Greater | Token::Shr) => false,
                    _ => true,
                };
                if opens && comma_inside(tokens, i) {
                    return true;
                }
            }
            // `return a, b`
            Token::Identifier(w) if w == "return" => {
                let mut depth = 0i32;
                for (t, _) in &tokens[i + 1..] {
                    match t {
                        Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                        Token::RParen | Token::RBracket | Token::RBrace if depth == 0 => break,
                        Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                        Token::SemiColon => break,
                        Token::Comma if depth == 0 => return true,
                        _ => {}
                    }
                }
            }
            // `a, b = ...` where a statement starts
            Token::Identifier(_) if matches!(before, None | Some(Token::SemiColon | Token::LBrace | Token::RBrace)) && tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::Comma) => {
                let mut k = i;
                while word(k).is_some() && tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::Comma) {
                    k += 2;
                }
                if word(k).is_some() && tokens.get(k + 1).is_some_and(|(t, _)| *t == Token::Assign) {
                    return true;
                }
            }
            // `t.0`, `t.Item1`, `tuple[int, str]`, `std::pair<...>`, `std::make_tuple(...)`
            Token::NumberLiteral(n) if matches!(before, Some(Token::Dot)) || n.starts_with('.') => return true,
            Token::Identifier(w) if w.starts_with("Item") && matches!(before, Some(Token::Dot)) => return true,
            Token::Identifier(w) if matches!(w.as_str(), "tuple" | "Tuple") && tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::LBracket) => return true,
            Token::Identifier(w) if matches!(w.as_str(), "pair" | "tuple" | "make_pair" | "make_tuple" | "tie") && matches!(before, Some(Token::ColonColon)) => return true,
            // `zip(a, b)`, `enumerate(xs)` and `m.items()` as values: lists of pairs
            Token::Identifier(w) if matches!(w.as_str(), "zip" | "enumerate" | "items" | "product") && tokens.get(i + 1).is_some_and(|(t, _)| *t == Token::LParen) => return true,
            _ => {}
        }
        false
    })
}

/// Whether the parentheses opened at `tokens[open]` hold a comma of their own (not one of
/// brackets inside them), and no `;` (a C `for`'s).
fn comma_inside(tokens: &[Tok], open: usize) -> bool {
    let mut depth = 0i32;
    for (t, _) in &tokens[open..] {
        match t {
            Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
            Token::RParen | Token::RBracket | Token::RBrace => {
                depth -= 1;
                if depth == 0 {
                    return false;
                }
            }
            Token::Comma if depth == 1 => return true,
            Token::SemiColon => return false,
            _ => {}
        }
    }
    false
}
