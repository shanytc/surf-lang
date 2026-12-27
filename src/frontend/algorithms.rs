//! The other languages' algorithms made calls of Surf's own, written in Surf (`search.sf`, ...): Python's
//! `bisect.bisect_left(a, x)`, Go's `sort.SearchInts(a, x)`, Java's `Arrays.binarySearch(a, x)`, ...

use super::token::Token;
use crate::diagnostics::Span;

type Tok = (Token, Span);

/// What a program imports from Python's modules that are Surf's own.
#[derive(Default)]
pub struct Imports {
    /// `import bisect as b`: `b`, `bisect`
    pub modules: Vec<(String, String)>,
    /// `from bisect import insort as put`: `put`, `bisect`, `insort`
    pub names: Vec<(String, String, String)>,
}

impl Imports {
    /// The module and its function that the call at `i` is of (`bisect.insort(` or `insort(`), and where its `(` is.
    fn called<'t>(&'t self, tokens: &'t [Tok], i: usize) -> Option<(&'t str, &'t str, usize)> {
        if i > 0 && matches!(tokens[i - 1].0, Token::Dot | Token::ColonColon) {
            return None;
        }
        let name = word(tokens, i)?;
        if is(tokens, i + 1, &Token::Dot) && is(tokens, i + 3, &Token::LParen) {
            let (_, module) = self.modules.iter().find(|(alias, _)| alias == name)?;
            return Some((module, word(tokens, i + 2)?, i + 3));
        }
        if is(tokens, i + 1, &Token::LParen) && !(i > 0 && declares(&tokens[i - 1].0)) {
            let (_, module, function) = self.names.iter().find(|(alias, ..)| alias == name)?;
            return Some((module, function, i + 1));
        }
        None
    }
}

fn word(tokens: &[Tok], i: usize) -> Option<&str> {
    match tokens.get(i) {
        Some((Token::Identifier(w), _)) => Some(w),
        _ => None,
    }
}

fn is(tokens: &[Tok], i: usize, token: &Token) -> bool {
    tokens.get(i).is_some_and(|(t, _)| t == token)
}

/// Whether the name after `token` is a function being declared.
fn declares(token: &Token) -> bool {
    matches!(token, Token::Identifier(k) if matches!(k.as_str(), "fn" | "def" | "func" | "function"))
}

/// The values of the call whose `(` is at `open`, and where its `)` is.
fn values(tokens: &[Tok], open: usize) -> Option<(Vec<Vec<Tok>>, usize)> {
    let mut depth = 0i32;
    let mut parts: Vec<Vec<Tok>> = vec![Vec::new()];
    for (k, tok) in tokens.iter().enumerate().skip(open) {
        match tok.0 {
            Token::LParen | Token::LBracket | Token::LBrace => {
                depth += 1;
                if depth == 1 {
                    continue;
                }
            }
            Token::RParen | Token::RBracket | Token::RBrace => {
                depth -= 1;
                if depth == 0 {
                    if parts.last().is_some_and(Vec::is_empty) {
                        parts.pop();
                    }
                    return Some((parts, k));
                }
            }
            Token::Comma if depth == 1 => {
                parts.push(Vec::new());
                continue;
            }
            _ => {}
        }
        parts.last_mut()?.push(tok.clone());
    }
    None
}

/// `(receiver).name(rest)`, in place of the tokens from `from` to `to`.
fn method(tokens: &[Tok], from: usize, to: usize, name: &str, receiver: &[Tok], rest: &[Vec<Tok>]) -> Vec<Tok> {
    let (at, end) = (tokens[from].1, tokens[to].1);
    let mut out = Vec::new();
    // (a name alone goes without the `( )`)
    if receiver.len() == 1 {
        out.push(receiver[0].clone());
    } else {
        out.push((Token::LParen, at));
        out.extend(receiver.iter().cloned());
        out.push((Token::RParen, end));
    }
    out.push((Token::Dot, at));
    out.extend(call(name, rest, at, end));
    out
}

/// `name(given)`.
fn call(name: &str, given: &[Vec<Tok>], at: Span, end: Span) -> Vec<Tok> {
    let mut out = vec![(Token::Identifier(name.to_string()), at), (Token::LParen, at)];
    for (n, part) in given.iter().enumerate() {
        if n > 0 {
            out.push((Token::Comma, at));
        }
        out.extend(part.iter().cloned());
    }
    out.push((Token::RParen, end));
    out
}

/// The value named `name` among `given` (Python's `key=f`), taken out.
fn named(given: &mut Vec<Vec<Tok>>, name: &str) -> Option<Vec<Tok>> {
    let at = given.iter().position(|part| word(part, 0) == Some(name) && is(part, 1, &Token::Assign))?;
    Some(given.remove(at)[2..].to_vec())
}

/// Searches by halves made Surf's (see `search.sf`): Python's `bisect` module, Go's `sort.SearchInts`, `sort.Search` and
/// `slices.BinarySearch`, Java's `Arrays.binarySearch` and `Collections.binarySearch`, C#'s `Array.BinarySearch`
/// and `xs.BinarySearch`. Rust's `xs.binary_search(&x)` and `xs.partition_point(f)`, and Surf's `xs.lower_bound(x)`
/// and `xs.upper_bound(x)`, are methods already. Whether the program uses any, and whether one gives a
/// `Result`.
pub fn searches(tokens: &mut Vec<Tok>, imports: &Imports) -> (bool, bool) {
    // (a program's own function of the name is what it calls)
    let own: Vec<String> = tokens.windows(2).filter(|w| declares(&w[0].0)).filter_map(|w| word(w, 1).map(str::to_string)).collect();
    let (mut any, mut result) = (false, false);
    let mut i = 0;
    while i < tokens.len() {
        let after_dot = i > 0 && matches!(tokens[i - 1].0, Token::Dot | Token::ColonColon);
        let Some(name) = word(tokens, i) else {
            i += 1;
            continue;
        };
        // a method: `xs.binary_search(&x)`
        if after_dot {
            if is(tokens, i + 1, &Token::LParen) && !own.iter().any(|o| o == name) {
                match name {
                    "binary_search" => (any, result) = (true, true),
                    "partition_point" | "lower_bound" | "upper_bound" | "bisect_left" | "bisect_right" | "insort" => any = true,
                    "BinarySearch" => {
                        any = true;
                        tokens[i].0 = Token::Identifier("binary_search_turned".to_string());
                    }
                    _ => {}
                }
            }
            i += 1;
            continue;
        }
        let made = if let Some(("bisect", function, open)) = imports.called(tokens, i) {
            let function = function.to_string();
            let Some((mut given, close)) = values(tokens, open) else { break };
            let (lo, hi, key) = (named(&mut given, "lo"), named(&mut given, "hi"), named(&mut given, "key"));
            let at = tokens[i].1;
            if let Some(lo) = lo {
                given.push(lo);
            }
            if let Some(hi) = hi {
                if given.len() == 2 {
                    given.push(vec![(Token::NumberLiteral("0".to_string()), at)]);
                }
                given.push(hi);
            }
            let left = function.ends_with("_left");
            let by = key.is_some();
            given.extend(key);
            let name = match (function.as_str(), given.len()) {
                ("bisect_left" | "bisect_right" | "bisect", 3) if by => if left { "lower_bound_by" } else { "upper_bound_by" },
                _ if by => {
                    i += 1;
                    continue;
                }
                ("bisect_left" | "bisect_right" | "bisect", 2) => if left { "lower_bound" } else { "upper_bound" },
                ("bisect_left" | "bisect_right" | "bisect", 3 | 4) => if left { "lower_bound_in" } else { "upper_bound_in" },
                ("insort_left", 2) => "insort_left",
                ("insort_right" | "insort", 2) => "insort",
                _ => {
                    i += 1;
                    continue;
                }
            };
            // (`lo` alone: up to the end, `len(a)`)
            if given.len() == 3 && !by {
                given.push(call("len", &given[..1], at, tokens[close].1));
            }
            Some((method(tokens, i, close, name, &given[0], &given[1..]), close))
        } else if matches!(name, "sort" | "slices" | "Arrays" | "Collections" | "Array") && is(tokens, i + 1, &Token::Dot) && is(tokens, i + 3, &Token::LParen) {
            let Some((given, close)) = values(tokens, i + 3) else { break };
            let name = match (name, word(tokens, i + 2).unwrap_or_default(), given.len()) {
                ("sort", "SearchInts" | "SearchStrings" | "SearchFloat64s", 2) => "lower_bound",
                ("sort", "Search", 2) => "__sf_search",
                ("slices", "BinarySearch", 2) => "go_binary_search",
                ("Arrays" | "Collections", "binarySearch", 2) | ("Array", "BinarySearch", 2) => "binary_search_turned",
                _ => {
                    i += 1;
                    continue;
                }
            };
            let made = if name == "__sf_search" { call(name, &given, tokens[i].1, tokens[close].1) } else { method(tokens, i, close, name, &given[0], &given[1..]) };
            Some((made, close))
        } else {
            None
        };
        if let Some((made, close)) = made {
            tokens.splice(i..=close, made);
            any = true;
        }
        i += 1;
    }
    (any, result)
}

/// Whether the program names Rust's `Result` and has none of its own (see `result.sf`).
pub fn uses_result(tokens: &[Tok]) -> bool {
    let own = tokens.windows(2).any(|w| matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union")) && word(w, 1) == Some("Result"));
    !own && (0..tokens.len()).any(|i| word(tokens, i) == Some("Result") && is(tokens, i + 1, &Token::Less))
}
