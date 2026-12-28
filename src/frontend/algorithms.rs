//! The other languages' algorithms made calls of Surf's own, written in Surf (`search.sf`, ...): Python's
//! `bisect.bisect_left(a, x)`, Go's `sort.SearchInts(a, x)`, Java's `Arrays.binarySearch(a, x)`, ...

use super::token::Token;
use crate::diagnostics::Span;

pub(super) type Tok = (Token, Span);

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
    pub(super) fn called<'t>(&'t self, tokens: &'t [Tok], i: usize) -> Option<(&'t str, &'t str, usize)> {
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

pub(super) fn word(tokens: &[Tok], i: usize) -> Option<&str> {
    match tokens.get(i) {
        Some((Token::Identifier(w), _)) => Some(w),
        _ => None,
    }
}

pub(super) fn is(tokens: &[Tok], i: usize, token: &Token) -> bool {
    tokens.get(i).is_some_and(|(t, _)| t == token)
}

/// Whether the name after `token` is a function being declared.
pub(super) fn declares(token: &Token) -> bool {
    matches!(token, Token::Identifier(k) if matches!(k.as_str(), "fn" | "def" | "func" | "function"))
}

/// The values of the call whose `(` is at `open`, and where its `)` is.
pub(super) fn values(tokens: &[Tok], open: usize) -> Option<(Vec<Vec<Tok>>, usize)> {
    let mut depth = 0i32;
    let mut parts: Vec<Vec<Tok>> = vec![Vec::new()];
    // (between the bars of `|a, b| ...`, and before the colon of Python's `lambda a, b: ...`)
    let mut bars = false;
    let mut python = false;
    for (k, tok) in tokens.iter().enumerate().skip(open) {
        match tok.0 {
            Token::Pipe if depth == 1 => {
                let first = parts.last().is_some_and(|p| p.iter().all(|(t, _)| matches!(t, Token::Identifier(w) if w == "move")));
                bars = first && !bars;
            }
            Token::Identifier(ref w) if w == "lambda" && depth == 1 => python = true,
            Token::Colon if depth == 1 => python = false,
            Token::Comma if (bars || python) && depth == 1 => {}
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
pub(super) fn method(tokens: &[Tok], from: usize, to: usize, name: &str, receiver: &[Tok], rest: &[Vec<Tok>]) -> Vec<Tok> {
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
pub(super) fn call(name: &str, given: &[Vec<Tok>], at: Span, end: Span) -> Vec<Tok> {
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

/// C#'s `Queue<int> q = new();`: the type written before the name, after the `new` too.
pub fn new_of_type(tokens: &mut Vec<Tok>) {
    let mut i = 3;
    while i + 1 < tokens.len() {
        if tokens[i + 1].0 != Token::LParen || word(tokens, i) != Some("new") || tokens[i - 1].0 != Token::Assign || word(tokens, i - 2).is_none() {
            i += 1;
            continue;
        }
        let end = i - 2;
        // (a type and a name: not Go's `var r *big.Rat = new(big.Rat)`)
        if !matches!(tokens[end - 1].0, Token::Identifier(_) | Token::Greater | Token::Shr) {
            i += 1;
            continue;
        }
        let (mut from, mut depth) = (end - 1, 0i32);
        loop {
            match tokens[from].0 {
                Token::Greater => depth += 1,
                Token::Shr => depth += 2,
                Token::Less => depth -= 1,
                Token::SemiColon | Token::LBrace | Token::RBrace => break,
                _ => {}
            }
            // (`Queue<int>`: its name is before the `<`)
            if from == 0 || (depth == 0 && matches!(tokens[from].0, Token::Identifier(_))) {
                break;
            }
            from -= 1;
        }
        if depth == 0 && word(tokens, from).is_some_and(|w| !matches!(w, "let" | "var" | "auto" | "mut" | "const" | "dim" | "in" | "return")) {
            let ty = tokens[from..end].to_vec();
            let many = ty.len();
            tokens.splice(i + 1..i + 1, ty);
            i += many;
        }
        i += 1;
    }
}

/// The types between the `<` at `open` and its `>`, and where what's after that is. (`>>`, two closed, is made two.)
fn types_written(tokens: &mut Vec<Tok>, open: usize) -> Option<(Vec<Vec<Tok>>, usize)> {
    let (mut depth, mut k, mut types) = (1i32, open + 1, vec![Vec::<Tok>::new()]);
    // (a tuple's type, `(int, string)`, has commas of its own)
    let mut brackets = 0i32;
    while k < tokens.len() && depth > 0 {
        let span = tokens[k].1;
        match tokens[k].0 {
            Token::Less => depth += 1,
            Token::Greater => depth -= 1,
            Token::Shr => {
                tokens[k].0 = Token::Greater;
                tokens.insert(k + 1, (Token::Greater, span));
                depth -= 1;
            }
            Token::SemiColon | Token::LBrace | Token::EOF => return None,
            Token::LParen | Token::LBracket => brackets += 1,
            Token::RParen | Token::RBracket => brackets -= 1,
            Token::Comma if depth == 1 && brackets == 0 => {
                types.push(Vec::new());
                k += 1;
                continue;
            }
            _ => {}
        }
        if depth > 0 {
            types.last_mut().expect("one at least").push(tokens[k].clone());
        }
        k += 1;
    }
    (depth == 0).then_some((types, k))
}

/// Whether the program declares a struct, a class, ... called `name`.
fn declared(tokens: &[Tok], name: &str) -> bool {
    tokens.windows(2).any(|w| matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union" | "interface" | "trait")) && word(w, 1) == Some(name))
}

/// The structs of `deque.sf` that are gone through and indexed as lists are.
pub const QUEUES: [&str; 6] = ["deque", "VecDeque", "__sf_cpp_deque", "ArrayDeque", "Stack", "__sf_net_stack"];

/// Whether struct `name` is a queue's of `deque.sf`, which a program holds the address of, as it does a list's (`VecDeque<int>`).
pub fn counted_queue(name: &str) -> bool {
    name.split_once('<').is_some_and(|(of, _)| matches!(of, "deque" | "VecDeque" | "ArrayDeque" | "__sf_cpp_deque" | "__sf_cpp_queue"))
}

/// Queues and stacks made Surf's (see `deque.sf`): Python's `collections.deque(xs, maxlen=n)`, C++'s `std::queue<T>`,
/// `std::stack<T>` and `std::deque<T>`, Java's `Deque`, `Queue` and `LinkedList` (`ArrayDeque` there, or
/// `PriorityQueue` where it's one), C#'s `Queue` and `Stack`. Rust's `VecDeque` has its own name. Whether the
/// program uses any.
pub fn queues(tokens: &mut Vec<Tok>, imports: &Imports) -> bool {
    let own = ["deque", "Deque", "VecDeque", "ArrayDeque", "Queue", "Stack", "queue", "stack", "LinkedList"].map(|name| (name, declared(tokens, name)));
    let own = |name: &str| own.iter().any(|(n, mine)| *n == name && *mine);
    let std_names = tokens.windows(3).any(|w| word(w, 0) == Some("using") && word(w, 1) == Some("namespace") && word(w, 2) == Some("std"));
    let calls = |tokens: &[Tok], names: &[&str]| tokens.windows(3).any(|w| w[0].0 == Token::Dot && w[2].0 == Token::LParen && word(w, 1).is_some_and(|name| names.contains(&name)));
    let net_stack = calls(tokens, &["Push", "Pop", "TryPop"]);
    // (Java's `LinkedList` is a list, unless it's used as a queue)
    let linked = calls(tokens, &["addFirst", "addLast", "removeFirst", "removeLast", "offer", "offerFirst", "offerLast", "poll", "pollFirst", "pollLast", "peek", "peekFirst", "peekLast", "getFirst", "getLast", "push"]);
    let mut any = false;
    // (Python's `q.rotate()`: one place)
    if imports.names.iter().any(|(_, module, name)| module == "collections" && name == "deque") || tokens.iter().any(|t| t.0 == Token::Identifier("collections".to_string())) {
        let mut k = 0;
        while k + 3 < tokens.len() {
            if tokens[k].0 == Token::Dot && word(tokens, k + 1) == Some("rotate") && tokens[k + 2].0 == Token::LParen && tokens[k + 3].0 == Token::RParen {
                let span = tokens[k + 3].1;
                tokens.insert(k + 3, (Token::NumberLiteral("1".to_string()), span));
            }
            k += 1;
        }
    }
    // (whether each `{` open is a struct's or a class's, whose fields are given no value here)
    let (mut braces, mut declares): (Vec<bool>, bool) = (Vec::new(), false);
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i].0 {
            Token::Identifier(w) if matches!(w.as_str(), "struct" | "class" | "union") => declares = true,
            Token::LBrace => braces.push(std::mem::take(&mut declares)),
            Token::RBrace => {
                braces.pop();
            }
            Token::SemiColon => declares = false,
            _ => {}
        }
        // Python's `deque()`, `deque(xs)`, `deque(xs, maxlen=3)`
        if let Some(("collections", "deque", open)) = imports.called(tokens, i) {
            let Some((mut given, close)) = values(tokens, open) else { break };
            let (at, end) = (tokens[i].1, tokens[close].1);
            let most = named(&mut given, "maxlen").filter(|most| word(most, 0) != Some("None"));
            let function = match (given.len(), &most) {
                (0, None) => "new",
                (0, Some(_)) => "bounded",
                (_, None) => "from",
                (_, Some(_)) => "from_bounded",
            };
            given.extend(most);
            let mut made = vec![(Token::Identifier("deque".to_string()), at), (Token::ColonColon, at)];
            made.extend(call(function, &given, at, end));
            tokens.splice(i..=close, made);
            any = true;
            i += 3;
            continue;
        }
        let Some(name) = word(tokens, i).map(str::to_string) else {
            i += 1;
            continue;
        };
        let at = tokens[i].1;
        let named = |w: &str| (Token::Identifier(w.to_string()), at);
        // its type, `deque[int]`, `collections.deque[int]`, `Deque[int]`
        if matches!(name.as_str(), "deque" | "Deque") && !own(&name) && is(tokens, i + 1, &Token::LBracket) {
            if let Some((_, close)) = values(tokens, i + 1) {
                tokens[i].0 = Token::Identifier("deque".to_string());
                tokens[i + 1].0 = Token::Less;
                tokens[close].0 = Token::Greater;
                if i >= 2 && tokens[i - 1].0 == Token::Dot && word(tokens, i - 2) == Some("collections") {
                    tokens.drain(i - 2..i);
                    i -= 2;
                }
                any = true;
            }
            i += 1;
            continue;
        }
        let qualified = i >= 2 && tokens[i - 1].0 == Token::ColonColon && word(tokens, i - 2) == Some("std");
        if matches!(name.as_str(), "queue" | "stack" | "deque") && (qualified || std_names) && !own(&name) && is(tokens, i + 1, &Token::Less) {
            let Some((types, k)) = types_written(tokens, i + 1) else {
                i += 1;
                continue;
            };
            let mut ty = vec![named(&format!("__sf_cpp_{name}")), (Token::Less, at)];
            ty.extend(types[0].iter().cloned());
            ty.push((Token::Greater, at));
            let start = if qualified { i - 2 } else { i };
            let (mut made, mut end) = (ty.clone(), k);
            let of = |function: &str| {
                let mut out = ty.clone();
                out.extend([(Token::ColonColon, at), named(function)]);
                out
            };
            if !braces.last().copied().unwrap_or(false) && word(tokens, k).is_some() {
                // `std::queue<int> q;`: an empty one; `std::deque<int> d = {1, 2};`, `d{1, 2};`: of those values
                let written = if is(tokens, k + 1, &Token::Assign) { k + 2 } else { k + 1 };
                if is(tokens, k + 1, &Token::SemiColon) {
                    made.extend([tokens[k].clone(), (Token::Assign, at)]);
                    made.extend(of("new"));
                    made.extend([(Token::LParen, at), (Token::RParen, at)]);
                    end = k + 1;
                } else if is(tokens, written, &Token::LBrace)
                    && let Some((given, close)) = values(tokens, written)
                {
                    made.extend([tokens[k].clone(), (Token::Assign, at)]);
                    if given.is_empty() {
                        made.extend(of("new"));
                        made.extend([(Token::LParen, at), (Token::RParen, at)]);
                    } else {
                        made.extend(of("from"));
                        made.extend([(Token::LParen, at), (Token::LBracket, at)]);
                        made.extend(tokens[written + 1..close].iter().cloned());
                        made.extend([(Token::RBracket, at), (Token::RParen, at)]);
                    }
                    end = close + 1;
                }
            }
            i = start + made.len();
            tokens.splice(start..end, made);
            any = true;
            continue;
        }
        let generic = is(tokens, i + 1, &Token::Less);
        let made = match name.as_str() {
            "VecDeque" if !own(&name) => "VecDeque",
            "ArrayDeque" | "Deque" if generic && !own(&name) => "ArrayDeque",
            "LinkedList" if generic && linked && !own(&name) => "ArrayDeque",
            "Stack" if generic && !own(&name) => {
                if net_stack {
                    "__sf_net_stack"
                } else {
                    "Stack"
                }
            }
            // (Java's `Queue<Integer> q = new PriorityQueue<>();` too)
            "Queue" if generic && !own(&name) => {
                let line = tokens[i..].iter().take_while(|t| !matches!(t.0, Token::SemiColon | Token::LBrace | Token::EOF));
                if line.clone().any(|t| t.0 == Token::Identifier("PriorityQueue".to_string())) {
                    "PriorityQueue"
                } else {
                    // (`= new LinkedList<>()`)
                    let many = line.count();
                    for t in &mut tokens[i..i + many] {
                        if t.0 == Token::Identifier("LinkedList".to_string()) {
                            t.0 = Token::Identifier("ArrayDeque".to_string());
                        }
                    }
                    "ArrayDeque"
                }
            }
            _ => {
                i += 1;
                continue;
            }
        };
        any |= made != "PriorityQueue";
        tokens[i].0 = Token::Identifier(made.to_string());
        // `new ArrayDeque<Integer>(xs)`, `new Queue<int>(xs)`: of a list's values; `(100)`: room for so many
        if i > 0
            && word(tokens, i - 1) == Some("new")
            && generic
            && let Some((_, k)) = types_written(tokens, i + 1)
            && is(tokens, k, &Token::LParen)
            && let Some((mut given, close)) = values(tokens, k)
        {
            if let [size] = &given[..]
                && let [(Token::NumberLiteral(_), _)] = &size[..]
            {
                tokens.drain(k + 1..close);
                given.clear();
            }
            // (`new ArrayDeque<>()` stays: its type is found where it's used)
            let empty = k == i + 3;
            if !given.is_empty() || !empty {
                let function = if given.is_empty() { "new" } else { "from" };
                tokens.splice(k..k, [(Token::ColonColon, at), (Token::Identifier(function.to_string()), at)]);
                if empty {
                    tokens.drain(i + 1..i + 3);
                }
                tokens.remove(i - 1);
                i -= 1;
            }
        }
        i += 1;
    }
    any
}

/// Heaps made Surf's (see `heap.sf`): Python's `heapq` functions, methods of the list they're given; C++'s
/// `std::priority_queue<T>`, `__sf_PriorityQueue<T, ...>` with its order as a type, one declared with no value made an
/// empty one. Rust's `BinaryHeap` and Java's `PriorityQueue` have their own names there. Whether the program uses any.
pub fn heaps(tokens: &mut Vec<Tok>, imports: &Imports) -> bool {
    let own = |name: &str| tokens.windows(2).any(|w| matches!(&w[0].0, Token::Identifier(k) if matches!(k.as_str(), "struct" | "class" | "enum" | "type" | "union")) && word(w, 1) == Some(name));
    let mine = ["BinaryHeap", "PriorityQueue", "priority_queue"].map(|name| !own(name));
    let std_names = tokens.windows(3).any(|w| word(w, 0) == Some("using") && word(w, 1) == Some("namespace") && word(w, 2) == Some("std"));
    let mut any = false;
    if mine[0] && !own("Reverse") && tokens.iter().any(|t| t.0 == Token::Identifier("BinaryHeap".to_string())) {
        reverses(tokens);
    }
    // (whether each `{` open is a struct's or a class's, whose fields are given no value here)
    let (mut braces, mut declares): (Vec<bool>, bool) = (Vec::new(), false);
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i].0 {
            Token::Identifier(w) if matches!(w.as_str(), "struct" | "class" | "union") => declares = true,
            Token::LBrace => braces.push(std::mem::take(&mut declares)),
            Token::RBrace => {
                braces.pop();
            }
            Token::SemiColon => declares = false,
            _ => {}
        }
        if let Some(("heapq", function, open)) = imports.called(tokens, i) {
            let function = function.to_string();
            let Some((given, close)) = values(tokens, open) else { break };
            let made = match (function.as_str(), &given[..]) {
                ("heapify" | "heappop" | "heappush" | "heapreplace" | "heappushpop", [xs, rest @ ..]) => method(tokens, i, close, &function, xs, rest),
                ("nsmallest" | "nlargest", [n, xs]) => method(tokens, i, close, &function, xs, std::slice::from_ref(n)),
                _ => {
                    i += 1;
                    continue;
                }
            };
            tokens.splice(i..=close, made);
            any = true;
            i += 1;
            continue;
        }
        let Some(name) = word(tokens, i) else {
            i += 1;
            continue;
        };
        any |= (name == "BinaryHeap" && mine[0]) || (name == "PriorityQueue" && mine[1]);
        // (C#'s: a value's type and its priority's)
        let java = name == "PriorityQueue" && mine[1];
        let cpp = name == "priority_queue" && mine[2] && is(tokens, i + 1, &Token::Less);
        if java && types_written(tokens, i + 1).is_some_and(|(types, _)| types.len() == 2) {
            tokens[i].0 = Token::Identifier("PriorityQueue2".to_string());
            i += 1;
            continue;
        }
        if !cpp {
            i += 1;
            continue;
        }
        let qualified = i >= 2 && tokens[i - 1].0 == Token::ColonColon && word(tokens, i - 2) == Some("std");
        if !qualified && !std_names {
            i += 1;
            continue;
        }
        // (its types: the values', what holds them, and their order)
        let Some((types, k)) = types_written(tokens, i + 1) else {
            i += 1;
            continue;
        };
        let least = types.get(2).is_some_and(|order| (0..order.len()).any(|n| word(order, n) == Some("greater")));
        let known = least || types.get(2).is_none_or(|order| (0..order.len()).any(|n| word(order, n) == Some("less")));
        if !known {
            i += 1;
            continue;
        }
        let at = tokens[i].1;
        let named = |w: &str| (Token::Identifier(w.to_string()), at);
        let mut ty = vec![named("__sf_PriorityQueue"), (Token::Less, at)];
        ty.extend(types[0].iter().cloned());
        ty.extend([(Token::Comma, at), named(if least { "__sf_Least" } else { "__sf_Most" }), (Token::Less, at)]);
        ty.extend(types[0].iter().cloned());
        ty.extend([(Token::Greater, at), (Token::Greater, at)]);
        let start = if qualified { i - 2 } else { i };
        let (mut made, mut end) = (ty.clone(), k);
        // `std::priority_queue<int> q;`: an empty one
        if !braces.last().copied().unwrap_or(false) && word(tokens, k).is_some() && is(tokens, k + 1, &Token::SemiColon) {
            made.extend([tokens[k].clone(), (Token::Assign, at)]);
            made.extend(ty);
            made.extend([(Token::ColonColon, at), named("new"), (Token::LParen, at), (Token::RParen, at)]);
            end = k + 1;
        }
        i = start + made.len();
        tokens.splice(start..end, made);
        any = true;
    }
    any
}

/// Rust's `Reverse(x)`: `__sf_reverse(x)` where it's a value, and `Reverse { _0: x }` where it's a pattern, which is what
/// comes before a `=` or a `=>`, by itself or in another's brackets (`while let Some(Reverse(x)) = heap.pop()`).
fn reverses(tokens: &mut Vec<Tok>) {
    let mut i = 0;
    while i < tokens.len() {
        let named = word(tokens, i) == Some("Reverse") && is(tokens, i + 1, &Token::LParen) && (i == 0 || tokens[i - 1].0 != Token::Dot);
        let close = if named { values(tokens, i + 1).map(|(_, close)| close) } else { None };
        let Some(close) = close else {
            i += 1;
            continue;
        };
        let mut after = close + 1;
        let pattern = loop {
            match tokens.get(after).map(|t| &t.0) {
                // (`=>` is read as `=` and `>`)
                Some(Token::Assign) => break true,
                Some(Token::RParen) => after += 1,
                // (another value beside it in the same brackets: where those close)
                Some(Token::Comma) => {
                    let mut depth = 0;
                    while let Some((t, _)) = tokens.get(after) {
                        match t {
                            Token::LParen | Token::LBracket => depth += 1,
                            Token::RParen | Token::RBracket if depth == 0 => break,
                            Token::RParen | Token::RBracket => depth -= 1,
                            Token::SemiColon | Token::LBrace | Token::RBrace | Token::EOF => break,
                            _ => {}
                        }
                        after += 1;
                    }
                    if !is(tokens, after, &Token::RParen) {
                        break false;
                    }
                }
                _ => break false,
            }
        };
        let at = tokens[i].1;
        if pattern {
            tokens[close].0 = Token::RBrace;
            tokens[i + 1].0 = Token::LBrace;
            tokens.splice(i + 2..i + 2, [(Token::Identifier("_0".to_string()), at), (Token::Colon, at)]);
        } else {
            tokens[i].0 = Token::Identifier("__sf_reverse".to_string());
        }
        i += 2;
    }
}

/// `using namespace std;` gone, and the names it's for written in full: `vector<int>` is `std::vector<int>`, `sort(a, b)`
/// `std::sort(a, b)`, but for what the program has by that name itself.
pub fn std_written(tokens: &mut Vec<Tok>) {
    let using = |k: usize, tokens: &[Tok]| word(tokens, k) == Some("using") && word(tokens, k + 1) == Some("namespace") && word(tokens, k + 2) == Some("std") && is(tokens, k + 3, &Token::SemiColon);
    let mut any = false;
    let mut k = 0;
    while k + 3 < tokens.len() {
        if using(k, tokens) {
            tokens.drain(k..k + 4);
            any = true;
        } else {
            k += 1;
        }
    }
    if !any {
        return;
    }
    // (a function, a struct or a variable of the program's: its name after a type or another word)
    let own: std::collections::HashSet<String> = tokens
        .windows(3)
        .filter(|w| match (&w[0].0, &w[2].0) {
            (Token::Identifier(before), after) => !matches!(before.as_str(), "return" | "else" | "do" | "const" | "constexpr" | "static" | "inline" | "extern" | "new" | "case" | "not" | "and" | "or" | "in" | "print") && matches!(after, Token::LParen | Token::Assign | Token::SemiColon | Token::Comma | Token::LBracket | Token::LBrace | Token::Colon | Token::RParen | Token::Less),
            (Token::Greater, after) => matches!(after, Token::Assign | Token::SemiColon | Token::Comma | Token::LBracket),
            _ => false,
        })
        .filter_map(|w| word(w, 1).map(str::to_string))
        .collect();
    let mut out: Vec<Tok> = Vec::with_capacity(tokens.len() + 64);
    for (k, tok) in tokens.iter().enumerate() {
        if let Token::Identifier(name) = &tok.0
            && !matches!(out.last(), Some((Token::Dot | Token::Arrow | Token::ColonColon, _)))
            && match tokens.get(k + 1).map(|t| &t.0) {
                Some(Token::Less) => matches!(name.as_str(), "vector" | "map" | "unordered_map" | "multimap" | "set" | "unordered_set" | "multiset" | "queue" | "stack" | "deque" | "priority_queue" | "pair" | "tuple" | "optional" | "array" | "function" | "greater" | "less" | "plus" | "minus" | "multiplies" | "unique_ptr" | "shared_ptr" | "atomic"),
                Some(Token::LParen) => {
                    matches!(name.as_str(), "make_pair" | "make_tuple" | "tie" | "move" | "swap" | "begin" | "end" | "next" | "prev" | "advance" | "distance" | "back_inserter" | "to_string" | "stoi" | "min" | "max" | "abs" | "gcd" | "lcm" | "getline")
                        || RANGE_NAMES.get_or_init(range_names).contains(name.as_str())
                }
                _ => false,
            }
            && !own.contains(name)
        {
            out.extend([(Token::Identifier("std".to_string()), tok.1), (Token::ColonColon, tok.1)]);
        }
        out.push(tok.clone());
    }
    *tokens = out;
}

/// C++'s names for `ranges.sf`'s functions, and those with how many values each is given.
static RANGE_NAMES: std::sync::OnceLock<std::collections::HashSet<&'static str>> = std::sync::OnceLock::new();
fn range_names() -> std::collections::HashSet<&'static str> {
    let functions = super::preprocess::RANGES.lines().filter_map(|line| line.strip_prefix("fn std_")?.split('<').next());
    // (`transform_into_4`, for a list's end: `transform`)
    functions
        .flat_map(|name| {
            let plain = name.rsplit_once('_').map_or(name, |(name, _)| name);
            [name, plain, ["_into", "_down", "_ref"].iter().find_map(|end| plain.strip_suffix(end)).unwrap_or(plain)]
        })
        .collect()
}

/// `ranges.sf`'s functions, by C++'s name for each and how many values it's given: `nth_element` and 3 is `std_nth_element_3`.
fn range_function(name: &str, given: usize) -> bool {
    let names = RANGE_NAMES.get_or_init(range_names);
    names.contains(&format!("{name}_{given}")[..])
}

/// Which order `std::greater<int>()` (true) or `std::less<>{}` (false) is, if `part` is one of those.
fn standard_order(part: &[Tok]) -> Option<bool> {
    let from = if word(part, 0) == Some("std") && is(part, 1, &Token::ColonColon) { 2 } else { 0 };
    let greater = match word(part, from)? {
        "greater" => true,
        "less" => false,
        _ => return None,
    };
    (is(part, from + 1, &Token::Less) && part.last().is_some_and(|(t, _)| matches!(t, Token::RParen | Token::RBrace))).then_some(greater)
}

/// C++'s `<algorithm>` and `<numeric>` made calls of `ranges.sf`'s functions, each named by how many values it's given
/// (`std::nth_element(a, b, c)`: `std_nth_element_3(a, b, c)`), a
/// place in a list or an array being a pointer to it. `std::greater<T>()` turns the order round, from `v.rbegin()` to
/// `v.rend()` too; `std::back_inserter(v)` is the list itself, given to a function that adds to it (`std_copy_if_into_4`).
/// And what's done with places: `std::next(p, n)`, `std::distance(a, b)`, `v.erase(a, b)`, `v.insert(p, x)`. Whether the
/// program has any.
pub fn ranges(tokens: &mut Vec<Tok>) -> bool {
    let mut any = false;
    let mut i = 0;
    while i < tokens.len() {
        let Some(name) = word(tokens, i) else {
            i += 1;
            continue;
        };
        let at = tokens[i].1;
        let member = i > 0 && matches!(tokens[i - 1].0, Token::Dot | Token::Arrow | Token::ColonColon);
        // `v.erase(a, b)`, `v.insert(v.begin() + 1, x)`: places, not values
        if member {
            if matches!(name, "erase" | "insert") && matches!(tokens[i - 1].0, Token::Dot | Token::Arrow) && is(tokens, i + 1, &Token::LParen) {
                let Some((given, _)) = values(tokens, i + 1) else { break };
                let place = |part: &[Tok]| part.windows(3).any(|w| w[0].0 == Token::Dot && matches!(word(w, 1), Some("begin" | "end" | "cbegin" | "cend")) && w[2].0 == Token::LParen);
                let made = match (name, given.len()) {
                    ("erase", 2) => Some("erase_range"),
                    ("erase", 1) if place(&given[0]) => Some("erase_at"),
                    ("insert", 2) if place(&given[0]) => Some("insert_at"),
                    ("insert", 3) if place(&given[0]) => Some("insert_range"),
                    _ => None,
                };
                if let Some(made) = made {
                    tokens[i].0 = Token::Identifier(made.to_string());
                    any = true;
                }
            }
            i += 1;
            continue;
        }
        let start = i;
        let called = (name == "std" && is(tokens, i + 1, &Token::ColonColon) && is(tokens, i + 3, &Token::LParen)).then(|| word(tokens, i + 2)).flatten();
        let Some(name) = called.map(str::to_string) else {
            i += 1;
            continue;
        };
        let Some((mut given, close)) = values(tokens, i + 3) else { break };
        let end = tokens[close].1;
        // (`std::execution::par` first: in parallel, see `parallel_spellings`)
        if given.first().is_some_and(|part| part.iter().any(|(t, _)| matches!(t, Token::Identifier(w) if w == "execution"))) {
            i += 1;
            continue;
        }
        let one = |parts: &[&[Tok]]| -> Vec<Tok> {
            let mut out = vec![(Token::LParen, at)];
            parts.iter().for_each(|p| out.extend(p.iter().cloned()));
            out.push((Token::RParen, end));
            out
        };
        let number = |n: &str| vec![(Token::NumberLiteral(n.to_string()), at)];
        let made: Option<Vec<Tok>> = match (name.as_str(), given.len()) {
            ("begin" | "end" | "cbegin" | "cend", 1) => Some(method(tokens, start, close, name.trim_start_matches('c'), &given[0], &[])),
            ("distance", 2) => Some(one(&[&one(&[&given[1]]), &[(Token::Minus, at)], &one(&[&given[0]])])),
            ("next" | "prev", 1 | 2) => {
                let by = given.get(1).map_or_else(|| number("1"), |n| one(&[n]));
                Some(one(&[&given[0], &[(if name == "next" { Token::Plus } else { Token::Minus }, at)], &by]))
            }
            ("advance", 2) => Some([given[0].clone(), vec![(Token::PlusAssign, at)], one(&[&given[1]])].concat()),
            // `std::swap(a, b)`: `a, b = b, a`
            ("swap", 2) => Some([given[0].clone(), vec![(Token::Comma, at)], given[1].clone(), vec![(Token::Assign, at)], given[1].clone(), vec![(Token::Comma, at)], given[0].clone()].concat()),
            // (`std::max({a, b, c})`)
            ("max" | "min", 1) if is(&given[0], 0, &Token::LBrace) => values(&given[0], 0).map(|(given, _)| call(&name, &given, at, end)),
            ("max" | "min" | "abs" | "gcd" | "lcm" | "sqrt" | "cbrt" | "pow" | "exp" | "log" | "log2" | "log10" | "sin" | "cos" | "tan" | "atan2" | "floor" | "ceil" | "round" | "hypot" | "printf" | "puts" | "putchar" | "memcpy" | "memset" | "strlen" | "strcmp" | "malloc" | "free" | "exit" | "getenv", _) => Some(call(&name, &given, at, end)),
            ("to_string", 1) => Some(call("str", &given, at, end)),
            ("make_pair" | "make_tuple", _) => Some(call("", &given, at, end).split_off(1)),
            _ => None,
        };
        if let Some(made) = made {
            any |= matches!(name.as_str(), "begin" | "end" | "cbegin" | "cend");
            tokens.splice(start..=close, made);
            i += 1;
            continue;
        }
        let mut called = name.clone();
        // (a lambda's `const P& a` is the value itself, and so is the `P& a` of one that only looks at it)
        if let Some(at) = given.last().filter(|part| is(part, 0, &Token::LBracket)).and_then(|part| part.iter().position(|(t, _)| *t == Token::RBracket))
            && let Some(lambda) = given.last_mut()
            && is(lambda, at + 1, &Token::LParen)
        {
            let close = lambda.iter().position(|(t, _)| *t == Token::RParen).unwrap_or(at + 1);
            let changed = name == "for_each" && lambda[at..close].iter().any(|(t, _)| *t == Token::Ampersand) && !lambda[at..close].iter().any(|(t, _)| matches!(t, Token::Identifier(w) if w == "const"));
            if changed {
                called += "_ref";
            } else {
                let mut k = at + 1;
                while !is(lambda, k, &Token::RParen) && k < lambda.len() {
                    if lambda[k].0 == Token::Ampersand || word(lambda, k) == Some("const") {
                        lambda.remove(k);
                    } else {
                        k += 1;
                    }
                }
            }
        }
        // from the last to the first (`v.rbegin(), v.rend()`): the order turned round
        let turned = |part: &[Tok], what: &str| part.len() >= 4 && word(part, part.len() - 3) == Some(what) && is(part, part.len() - 4, &Token::Dot);
        let mut down = false;
        if matches!(name.as_str(), "sort" | "stable_sort") && given.len() >= 2 && turned(&given[0], "rbegin") && turned(&given[1], "rend") {
            for (part, what) in given.iter_mut().zip(["begin", "end"]) {
                let k = part.len() - 3;
                part[k].0 = Token::Identifier(what.to_string());
            }
            down = true;
        }
        if let Some(greater) = given.last().and_then(|part| standard_order(part)) {
            if matches!(name.as_str(), "sort" | "stable_sort") {
                down ^= greater;
                given.pop();
            } else if greater {
                *given.last_mut().unwrap() = words("|__less_a, __less_b| __less_b < __less_a", at);
            } else {
                given.pop();
            }
        }
        if down {
            called += "_down";
        }
        // (`std::plus<int>()` and its kin)
        for part in given.iter_mut().skip(2) {
            let from = if word(part, 0) == Some("std") { 2 } else { 0 };
            if is(part, from + 1, &Token::Less) && part.last().is_some_and(|(t, _)| matches!(t, Token::RParen | Token::RBrace)) {
                let op = match word(part, from) {
                    Some("plus") => "+",
                    Some("minus") => "-",
                    Some("multiplies") => "*",
                    _ => continue,
                };
                *part = words(&format!("|__op_a, __op_b| __op_a {op} __op_b"), at);
            }
        }
        // (where what's made goes to a list's end)
        for part in given.iter_mut().skip(2) {
            let from = if word(part, 0) == Some("std") { 2 } else { 0 };
            if word(part, from) == Some("back_inserter")
                && is(part, from + 1, &Token::LParen)
                && let Some((list, last)) = values(part, from + 1)
                && last + 1 == part.len()
                && let [list] = &list[..]
            {
                *part = list.clone();
                called += "_into";
            }
        }
        if range_function(&called, given.len()) {
            any = true;
            let count = given.len();
            tokens.splice(start..=close, call(&format!("std_{called}_{count}"), &given, at, end));
        }
        i += 1;
    }
    any
}

/// `text` as tokens, all at `at`.
pub(super) fn words(text: &str, at: Span) -> Vec<Tok> {
    super::preprocess::words(text, at)
}

/// What makes a vector of `ty`s given `given`: `std::vector<int>(n)`, `(n, x)`, `(from, to)`, `(another)`, `({1, 2})`.
/// `lists`: the names of the program's vectors declared so far.
fn vector_made(ty: &[Tok], given: &[Vec<Tok>], lists: &[String], at: Span, end: Span) -> Vec<Tok> {
    let sign = |t: Token| (t, at);
    let name = |w: &str| (Token::Identifier(w.to_string()), at);
    let of = |function: &str| [vec![name("std"), sign(Token::ColonColon), name("vector"), sign(Token::Less)], ty.to_vec(), vec![sign(Token::Greater), sign(Token::ColonColon), name(function)]].concat();
    let with = |function: &str| [vec![name(function), sign(Token::Less)], ty.to_vec(), vec![sign(Token::Greater)]].concat();
    let given_to = |mut head: Vec<Tok>, parts: &[Vec<Tok>]| {
        head.push(sign(Token::LParen));
        for (n, part) in parts.iter().enumerate() {
            if n > 0 {
                head.push(sign(Token::Comma));
            }
            head.extend(part.iter().cloned());
        }
        head.push((Token::RParen, end));
        head
    };
    let lambda = |body: Vec<Tok>| [vec![sign(Token::OrOr)], body].concat();
    let vector = |part: &[Tok]| {
        let from = if word(part, 0) == Some("std") { 2 } else { 0 };
        (word(part, from) == Some("vector") && is(part, from + 1, &Token::Less)).then_some(from + 1)
    };
    let place = |part: &[Tok], names: &[&str]| part.windows(3).any(|w| w[0].0 == Token::Dot && word(w, 1).is_some_and(|w| names.contains(&w)) && w[2].0 == Token::LParen);
    match given {
        [] => given_to(of("new"), &[]),
        [written] if is(written, 0, &Token::LBrace) => {
            let written = braces_written(ty, written);
            if written.len() == 2 { given_to(of("new"), &[]) } else { given_to(with("list_collect"), &[written]) }
        }
        // (another vector, by the name it was declared with)
        [other] if vector(other).is_some() || matches!(&other[..], [(Token::Identifier(w), _)] if lists.contains(w)) => [vec![sign(Token::LParen)], other.clone(), vec![sign(Token::RParen), sign(Token::Dot), name("copy"), sign(Token::LParen), (Token::RParen, end)]].concat(),
        [n] => given_to(with("list_sized"), std::slice::from_ref(n)),
        [from, to] if place(from, &["rbegin"]) => {
            let turned = |part: &[Tok]| part.iter().map(|(t, s)| (if let Token::Identifier(w) = t { Token::Identifier(if w == "rbegin" { "begin".to_string() } else if w == "rend" { "end".to_string() } else { w.clone() }) } else { t.clone() }, *s)).collect::<Vec<_>>();
            given_to(vec![name("list_reversed")], &[given_to(with("list_between"), &[turned(from), turned(to)])])
        }
        [from, to] if place(from, &["begin", "end", "cbegin", "data"]) || to.len() > from.len() && to[..from.len()].iter().zip(from).all(|(a, b)| a.0 == b.0) && matches!(to[from.len()].0, Token::Plus) => given_to(with("list_between"), given),
        [n, value] if vector(ty).is_some() => {
            // (rows of numbers, all made at once)
            if let Some(less) = vector(value)
                && let mut value = value.clone()
                && let Some((inner, open)) = types_written(&mut value, less)
                && vector(&inner[0]).is_none()
                && is(&value, open, &Token::LParen)
                && let Some((row, close)) = values(&value, open)
                && close + 1 == value.len()
                && let [columns, x] = &row[..]
                && !place(columns, &["begin", "rbegin", "end", "data"])
            {
                return given_to([vec![name("list_rows"), sign(Token::Less)], inner[0].clone(), vec![sign(Token::Greater)]].concat(), &[x.clone(), columns.clone(), n.clone()]);
            }
            let made = if vector(value).is_some() { value.clone() } else { [vec![sign(Token::LParen)], value.clone(), vec![sign(Token::RParen), sign(Token::Dot), name("copy"), sign(Token::LParen), sign(Token::RParen)]].concat() };
            given_to(with("list_each"), &[n.clone(), lambda(made)])
        }
        [n, value] => given_to(of("filled"), &[value.clone(), n.clone()]),
        _ => given_to(of("from"), given),
    }
}

/// The values of a vector of `ty`s, `{a, b}`, as a list's, `[a, b]`; each that's in braces itself as what it's of: a vector's
/// too, a pair's or a tuple's `(a, b)`, a struct's `P{a, b}`.
fn braces_written(ty: &[Tok], written: &[Tok]) -> Vec<Tok> {
    let Some((parts, close)) = values(written, 0) else { return written.to_vec() };
    let from = if word(ty, 0) == Some("std") { 2 } else { 0 };
    let mut out = vec![(Token::LBracket, written[0].1)];
    for (n, part) in parts.iter().enumerate() {
        if n > 0 {
            out.push((Token::Comma, part.first().map_or(written[0].1, |t| t.1)));
        }
        if !is(part, 0, &Token::LBrace) {
            out.extend(part.iter().cloned());
            continue;
        }
        let last = part.len() - 1;
        match word(ty, from) {
            Some("vector") => {
                let mut ty = ty.to_vec();
                match types_written(&mut ty, from + 1) {
                    Some((inner, _)) if last == 1 => out.extend(vector_made(&inner[0], &[], &[], part[0].1, part[last].1)),
                    Some((inner, _)) => {
                        let at = part[0].1;
                        out.extend([(Token::Identifier("list_collect".to_string()), at), (Token::Less, at)]);
                        out.extend(inner[0].iter().cloned());
                        out.extend([(Token::Greater, at), (Token::LParen, at)]);
                        out.extend(braces_written(&inner[0], part));
                        out.push((Token::RParen, part[last].1));
                    }
                    None => out.extend(part.iter().cloned()),
                }
            }
            Some("pair" | "tuple") => {
                out.push((Token::LParen, part[0].1));
                out.extend(part[1..last].iter().cloned());
                out.push((Token::RParen, part[last].1));
            }
            _ => {
                out.extend(ty.iter().cloned());
                out.extend(part.iter().cloned());
            }
        }
    }
    out.push((Token::RBracket, written[close].1));
    out
}

/// C++'s vectors made as they're declared: `std::vector<int> v(n, 0), w(v.begin(), v.end());` is a declaration of each with
/// `=` and what makes it (see `vector_made`), `std::vector<int> rows[10];` a vector of ten; and one in the middle of
/// something, `std::vector<int>(n, 0)`. `v.back() = x` is `v[-1] = x`, and `v.resize(n, x)` has a name of its own. Whether
/// the program has any vectors.
pub fn vectors(tokens: &mut Vec<Tok>) -> bool {
    if !tokens.windows(4).any(|w| word(w, 0) == Some("std") && word(w, 2) == Some("vector") && w[3].0 == Token::Less) {
        return false;
    }
    let mut lists: Vec<String> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let Some(name) = word(tokens, i) else {
            i += 1;
            continue;
        };
        let at = tokens[i].1;
        // `v.back() = x`, `v.at(i) += 1`: a place; `v.resize(n, x)`, `v.assign(from, to)`
        if i > 0 && tokens[i - 1].0 == Token::Dot && is(tokens, i + 1, &Token::LParen) {
            if matches!(name, "back" | "front" | "at" | "resize" | "assign")
                && let Some((given, close)) = values(tokens, i + 1)
            {
                let assigned = matches!(tokens.get(close + 1), Some((Token::Assign | Token::PlusAssign | Token::MinusAssign | Token::PlusPlus | Token::MinusMinus | Token::Dot, _)));
                let index = match (name, &given[..]) {
                    ("back", []) => Some(vec![(Token::Minus, at), (Token::NumberLiteral("1".to_string()), at)]),
                    ("front", []) => Some(vec![(Token::NumberLiteral("0".to_string()), at)]),
                    ("at", [i]) => Some(i.clone()),
                    _ => None,
                };
                match (name, given.len()) {
                    ("resize", 2) => tokens[i].0 = Token::Identifier("resize_with".to_string()),
                    ("assign", 2) if given[0].windows(2).any(|w| w[0].0 == Token::Dot && matches!(word(w, 1), Some("begin" | "end" | "data"))) => tokens[i].0 = Token::Identifier("assign_range".to_string()),
                    _ => {}
                }
                if let Some(index) = index.filter(|_| assigned) {
                    tokens.splice(i - 1..=close, [vec![(Token::LBracket, at)], index, vec![(Token::RBracket, at)]].concat());
                }
            }
            i += 1;
            continue;
        }
        let qualified = i >= 2 && tokens[i - 1].0 == Token::ColonColon && word(tokens, i - 2) == Some("std");
        if name != "vector" || !qualified || !is(tokens, i + 1, &Token::Less) {
            i += 1;
            continue;
        }
        let Some((types, k)) = types_written(tokens, i + 1) else {
            i += 1;
            continue;
        };
        let ty = types[0].clone();
        let start = i - 2;
        // in the middle of something
        if matches!(tokens.get(k), Some((Token::LParen | Token::LBrace, _)))
            && let Some((mut given, close)) = values(tokens, k)
        {
            if tokens[k].0 == Token::LBrace {
                given = if given.is_empty() { given } else { vec![tokens[k..=close].to_vec()] };
            }
            let end = tokens[close].1;
            let made = vector_made(&ty, &given, &lists, at, end);
            // (what's in it is looked at too, past the type it starts with)
            tokens.splice(start..=close, made);
            i = start + 4;
            continue;
        }
        // (`const std::vector<int>& v`, a parameter's or a variable's name)
        let mut named = k;
        while matches!(tokens.get(named), Some((Token::Ampersand | Token::AndAnd, _))) {
            named += 1;
        }
        if let Some(name) = word(tokens, named) {
            lists.push(name.to_string());
        }
        let before = (0..start).rev().find(|&b| !matches!(word(tokens, b), Some("const" | "static")));
        let statement = before.is_none_or(|b| matches!(tokens[b].0, Token::SemiColon | Token::LBrace | Token::RBrace | Token::RParen | Token::Colon));
        if named != k || !statement || word(tokens, k).is_none() {
            i = k;
            continue;
        }
        // each declared, up to the `;`: its name and what follows that
        let Some((parts, end)) = declared_there(tokens, k) else {
            i = k;
            continue;
        };
        let of_vectors = |inner: &[Tok]| [vec![(Token::Identifier("std".to_string()), at), (Token::ColonColon, at), (Token::Identifier("vector".to_string()), at), (Token::Less, at)], inner.to_vec(), vec![(Token::Greater, at)]].concat();
        let mut made = Vec::new();
        let mut changed = parts.len() > 1;
        for part in &parts {
            lists.push(word(part, 0).unwrap_or_default().to_string());
            let braces = if is(part, 1, &Token::Assign) { 2 } else { 1 };
            let value = match part.get(1).map(|(t, _)| t) {
                // (the type's written before the name: brackets are enough)
                Some(_) if is(part, braces, &Token::LBrace) && !is(part, braces + 1, &Token::RBrace) => Some(braces_written(&ty, &part[braces..])),
                Some(Token::LParen) => values(part, 1).map(|(given, close)| vector_made(&ty, &given, &lists, at, part[close].1)),
                Some(Token::LBrace) => values(part, 1).map(|(_, close)| vector_made(&ty, &[], &lists, at, part[close].1)),
                Some(Token::LBracket) => values(part, 1).map(|(n, close)| vector_made(&of_vectors(&ty), &n, &[], at, part[close].1)),
                _ => None,
            };
            made.extend(if is(part, 1, &Token::LBracket) { of_vectors(&of_vectors(&ty)) } else { of_vectors(&ty) });
            made.push(part[0].clone());
            match value {
                Some(value) => {
                    changed = true;
                    made.push((Token::Assign, at));
                    made.extend(value);
                }
                None => made.extend(part[1..].iter().cloned()),
            }
            made.push((Token::SemiColon, tokens[end].1));
        }
        if changed {
            tokens.splice(start..=end, made);
            // (past the first one's type: what makes it is looked at)
            i = start + 4;
            continue;
        }
        i = k;
    }
    true
}

/// What's declared from `tokens[from]`, a name, up to the `;` (where that is): each name with what follows it. `None` for a
/// function (`std::vector<int> f(int n);`).
fn declared_there(tokens: &[Tok], from: usize) -> Option<(Vec<Vec<Tok>>, usize)> {
    let mut depth = 0i32;
    let mut parts: Vec<Vec<Tok>> = vec![Vec::new()];
    let mut end = from;
    loop {
        let (token, _) = tokens.get(end)?;
        match token {
            Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
            Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
            Token::SemiColon if depth == 0 => break,
            Token::Comma if depth == 0 => {
                parts.push(Vec::new());
                end += 1;
                continue;
            }
            Token::EOF => return None,
            _ => {}
        }
        if depth < 0 {
            return None;
        }
        parts.last_mut()?.push(tokens[end].clone());
        end += 1;
    }
    let function = |part: &[Tok]| {
        is(part, 1, &Token::LParen)
            && values(part, 1).is_none_or(|(given, close)| {
                close + 1 != part.len() || given.is_empty() || given.iter().any(|value| value.windows(2).any(|w| matches!(w[0].0, Token::Identifier(_) | Token::Greater | Token::Ampersand) && matches!(w[1].0, Token::Identifier(_)) && word(w, 0) != Some("new")) && !is(value, 1, &Token::Dot))
            })
    };
    let named = parts.iter().all(|part| matches!(part.first(), Some((Token::Identifier(_), _))) && matches!(part.get(1), None | Some((Token::LParen | Token::LBrace | Token::LBracket | Token::Assign, _))));
    (named && !parts.iter().any(|part| function(part))).then_some((parts, end))
}
