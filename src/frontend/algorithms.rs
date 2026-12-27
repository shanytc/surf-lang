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
