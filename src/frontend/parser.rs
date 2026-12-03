//! Parser: tokens -> IR, checking names, scopes, calls and `print` formats on the way.
//!
//! Every problem becomes a [`Diagnostic`] pointing at the source. After an error the parser skips
//! to the next statement (or function) and carries on, so one run reports every mistake it can.
//!
//! Loops are written the way C, Go, Rust or Python write them (`for (;;)`, `for x > 0 {}`,
//! `for i in 0..n`, `for i in range(n)`, `loop`, `do ... while`, ...); they all become one IR
//! [`IRNode::Loop`].

use std::collections::{HashMap, HashSet};

use crate::diagnostics::{Diagnostic, Span};
use crate::shared::VAR_NAME_EXTENSION;
use super::{
    token::Token,
    lexer::Lexer,
    ast::{Expr, PrintArg, Literal, Type},
    ir::IRNode,
};

type PResult<T> = Result<T, Diagnostic>;

/// Reserved words; they can't name variables or functions.
const KEYWORDS: &[&str] = &[
    "fn", "let", "if", "else", "while", "for", "in", "loop", "do", "break", "continue", "return", "print", "true", "false",
    "True", "False", "and", "or", "not",
];

/// Where statements start: after an error the parser skips ahead to one of these.
const STATEMENT_STARTS: &[&str] = &["fn", "let", "if", "while", "for", "loop", "do", "break", "continue", "return", "print"];

/// A call, kept until every function is known so its argument count can be checked.
#[derive(Debug, Clone)]
struct CallSite {
    name: String,
    args: usize,
    span: Span,
}

/// A variable in scope: its IR name and where it was declared.
#[derive(Debug, Clone)]
struct Var {
    ir: String,
    span: Span,
}

/// A `{ ... }` block (or a function's top level, or a `for` header): the variables declared in it.
#[derive(Debug, Clone, Default)]
struct Scope {
    vars: HashMap<String, Var>,
    /// indexes into `Parser::decls`
    decls: Vec<usize>,
}

/// A declaration in the current function, kept to explain uses that can't see it.
#[derive(Debug, Clone)]
struct Decl {
    name: String,
    span: Span,
    /// where its block ends (`usize::MAX` while the block is open)
    scope_end: usize,
    /// declared by a `for` loop's header: it ends with the loop
    for_loop: bool,
    /// declared by a statement that had an error: uses of it aren't reported again
    poisoned: bool,
}

/// An expression with what the `|`/`^`/`&`-next-to-a-comparison rule needs to know about it.
struct Operand {
    expr: Expr,
    span: Span,
    /// set if it's a comparison not in parentheses
    comparison: Option<Comparison>,
}

struct Comparison {
    /// the first comparison operator
    op: Token,
    /// where its first and last operands are
    first: Span,
    last: Span,
}

fn is_comparison(token: &Token) -> bool {
    matches!(token, Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual)
}

/// What a `for ... in` loop goes over.
enum Iterable {
    /// `a..b` or `a..=b`
    Range { start: Expr, end: Expr, inclusive: bool },
    /// Python's `range(stop)`, `range(start, stop)` and `range(start, stop, step)`
    PyRange { start: Expr, stop: Expr, step: Option<(Expr, Span)> },
    /// `.rev()` or `reversed(...)`
    Rev(Box<Iterable>),
    /// `.step_by(n)`
    StepBy(Box<Iterable>, Expr, Span),
}

#[derive(Debug, Clone)]
pub struct Parser {
    lexer: Lexer,
    cur_token: Token,
    cur_span: Span,
    /// one token of lookahead (see `peek`)
    peeked: Option<(Token, Span)>,
    /// where the previous token ended (a missing `;` goes there)
    prev_end: usize,
    pub functions: HashMap<String, (Vec<(String, Type)>, Type)>, // function name -> (params, return type)
    /// where each function's name is written in its definition
    function_spans: HashMap<String, Span>,
    current_func: Option<String>, // the current function being parsed
    /// the return type of the current function
    return_type: Type,
    /// the scopes open at this point of the current function, innermost last
    scopes: Vec<Scope>,
    /// every declaration in the current function
    decls: Vec<Decl>,
    /// each function's declarations, once it's parsed
    func_decls: HashMap<String, Vec<Decl>>,
    /// how many variables of the current function have each name (to give each its own IR name)
    name_counts: HashMap<String, usize>,
    /// hidden variables made for `for ... in` loops in the current function
    hidden_count: usize,
    /// `for ... in` loop variables (by IR name): their name as written and where; they can't be assigned
    loop_vars: HashMap<String, (String, Span)>,
    /// the loops around the current statement, innermost last, with their labels
    loops: Vec<Option<String>>,
    /// set while a `for` header's `let` is parsed
    in_for_header: bool,
    /// uses of names that weren't declared (yet): (function, name, where), checked at the end
    undeclared: Vec<(String, String, Span)>,
    calls: Vec<CallSite>,
    /// float literals in the current statement: floats only work as `let` constants so far
    floats: Vec<Span>,
    pub ptr_vars: HashSet<String>,
    errors: Vec<Diagnostic>,
    /// an unclosed `{` was reported; the blocks around it shouldn't report it again
    unclosed_reported: bool,
    /// the first block in this function whose `}` is indented differently from its `{`: if a `}`
    /// turns out to be missing, probably this block's
    misaligned: Option<(Span, Span)>,
}

impl Parser {
    pub fn new(mut lexer: Lexer) -> Self {
        let (cur_token, cur_span) = lexer.next_token();
        Parser {
            lexer,
            cur_token,
            cur_span,
            peeked: None,
            prev_end: 0,
            functions: HashMap::new(),
            function_spans: HashMap::new(),
            current_func: None,
            return_type: Type::Void,
            scopes: Vec::new(),
            decls: Vec::new(),
            func_decls: HashMap::new(),
            name_counts: HashMap::new(),
            hidden_count: 0,
            loop_vars: HashMap::new(),
            loops: Vec::new(),
            in_for_header: false,
            undeclared: Vec::new(),
            calls: Vec::new(),
            floats: Vec::new(),
            ptr_vars: HashSet::new(),
            errors: Vec::new(),
            unclosed_reported: false,
            misaligned: None,
        }
    }

    /// Parse a whole source file: the IR, or every error found, in source order.
    pub fn parse_program(&mut self) -> Result<Vec<IRNode>, Vec<Diagnostic>> {
        let mut nodes = Vec::new();
        while self.cur_token != Token::EOF {
            let function = if self.at_keyword("fn") { self.parse_function() } else { Err(self.top_level_error()) };
            if let Some(func) = self.current_func.take() {
                let decls = std::mem::take(&mut self.decls);
                self.func_decls.entry(func).or_default().extend(decls);
            }
            match function {
                Ok(function) => nodes.push(function),
                Err(error) => {
                    self.report(error);
                    self.skip_to_next_function();
                }
            }
        }
        self.check_undeclared();
        self.check_calls();

        let mut errors = std::mem::take(&mut self.lexer.errors);
        errors.append(&mut self.errors);
        errors.sort_by_key(|e| e.span().map_or(usize::MAX, |s| s.start));
        if errors.is_empty() { Ok(nodes) } else { Err(errors) }
    }

    // ---------------------------------------------------------------- tokens

    fn advance(&mut self) {
        self.prev_end = self.cur_span.end;
        let (token, span) = self.peeked.take().unwrap_or_else(|| self.lexer.next_token());
        self.cur_token = token;
        self.cur_span = span;
    }

    /// The token after the current one.
    fn peek(&mut self) -> &Token {
        if self.peeked.is_none() {
            self.peeked = Some(self.lexer.next_token());
        }
        &self.peeked.as_ref().unwrap().0
    }

    fn at_keyword(&self, keyword: &str) -> bool {
        matches!(&self.cur_token, Token::Identifier(id) if id == keyword)
    }

    fn report(&mut self, error: Diagnostic) {
        if !error.is_silent() {
            self.errors.push(error);
        }
    }

    /// "expected X, found Y" at the current token.
    fn unexpected(&self, expected: &str) -> Diagnostic {
        self.unexpected_labelled(expected, &format!("expected {expected}"))
    }

    /// "expected X, found Y", with `label` under the current token.
    fn unexpected_labelled(&self, expected: &str, label: &str) -> Diagnostic {
        if self.cur_token == Token::Invalid {
            return Diagnostic::silent(); // the lexer reported it
        }
        let found = match &self.cur_token {
            Token::Identifier(id) if KEYWORDS.contains(&id.as_str()) => format!("keyword `{id}`"),
            other => other.describe(),
        };
        let error = Diagnostic::error(format!("expected {expected}, found {found}")).label(self.cur_span, label);
        match self.cur_token {
            Token::PlusPlus | Token::MinusMinus => {
                error.help("`++` and `--` are statements of their own (`i++;`); inside an expression write `i + 1`")
            }
            _ => error,
        }
    }

    /// A missing `;` (or `,`): pointed at right after the previous token, where it goes.
    fn missing_separator(&self, expected: &str) -> Diagnostic {
        if self.cur_token == Token::Invalid {
            return Diagnostic::silent();
        }
        let here = if expected == "`;`" { "add `;` here".to_string() } else { format!("expected {expected}") };
        let error = Diagnostic::error(format!("expected {expected}, found {}", self.cur_token.describe())).label(Span::at(self.prev_end), here);
        if self.at_keyword("if") {
            // Python's `a if cond else b`
            return error.help("for a value that depends on a condition, use `cond ? a : b`");
        }
        match self.cur_token {
            Token::EOF => error,
            Token::PlusPlus | Token::MinusMinus => error
                .secondary(self.cur_span, "unexpected here")
                .help("`++` and `--` are statements of their own (`i++;`); inside an expression write `i + 1`"),
            _ => error.secondary(self.cur_span, "unexpected here"),
        }
    }

    fn expect(&mut self, token: Token, expected: &str) -> PResult<Span> {
        if self.cur_token == token {
            let span = self.cur_span;
            self.advance();
            Ok(span)
        } else {
            Err(self.unexpected(expected))
        }
    }

    /// The `)` or `]` matching the one at `open`.
    fn expect_closing(&mut self, close: Token, open: Span, expected: &str) -> PResult<()> {
        if self.cur_token == close {
            self.advance();
            return Ok(());
        }
        let opener = if close == Token::RBracket { "[" } else { "(" };
        let error = self.unexpected(expected);
        // point at the `(` too when it's on an earlier line
        let lines_apart = self.lexer.input.get(open.start..self.cur_span.start).is_some_and(|between| between.contains(&'\n'));
        Err(if lines_apart { error.secondary(open, format!("this `{opener}` isn't closed")) } else { error })
    }

    fn optional_semicolon(&mut self) {
        if self.cur_token == Token::SemiColon {
            self.advance();
        }
    }

    /// A name (not a keyword); `what` describes it in the error.
    fn identifier(&mut self, what: &str) -> PResult<(String, Span)> {
        match &self.cur_token {
            Token::Identifier(id) if !KEYWORDS.contains(&id.as_str()) => {
                let found = (id.clone(), self.cur_span);
                self.advance();
                Ok(found)
            }
            Token::Identifier(id) => {
                let error = Diagnostic::error(format!("expected {what}, found keyword `{id}`"))
                    .label(self.cur_span, "this is a keyword, so it can't be used as a name");
                self.advance(); // it was meant as a name: recover after it
                Err(error)
            }
            _ => Err(self.unexpected(what)),
        }
    }

    // ---------------------------------------------------------------- recovery

    /// After an error outside a function body: skip to the next `fn` that isn't inside braces.
    fn skip_to_next_function(&mut self) {
        let mut depth = 0usize;
        loop {
            match &self.cur_token {
                Token::EOF => return,
                Token::Identifier(id) if id == "fn" && depth == 0 => return,
                Token::LBrace => depth += 1,
                Token::RBrace => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.advance();
        }
    }

    /// After an error in a statement: skip to where the next statement probably starts (past the
    /// next `;` or `{...}` block, or to a statement keyword or the `}` ending this block).
    fn synchronize(&mut self) {
        let mut depth = 0usize;
        loop {
            match &self.cur_token {
                Token::EOF => return,
                Token::SemiColon if depth == 0 => {
                    self.advance();
                    return;
                }
                Token::RBrace if depth == 0 => return,
                Token::Identifier(id) if depth == 0 && STATEMENT_STARTS.contains(&id.as_str()) => return,
                Token::Label(_) if depth == 0 => return,
                Token::LBrace => depth += 1,
                Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        self.advance();
                        if self.at_keyword("else") {
                            continue; // skip the `else` part too
                        }
                        return;
                    }
                }
                _ => {}
            }
            self.advance();
        }
    }

    fn top_level_error(&self) -> Diagnostic {
        if self.cur_token == Token::Invalid {
            return Diagnostic::silent();
        }
        Diagnostic::error(format!("expected `fn`, found {}", self.cur_token.describe()))
            .label(self.cur_span, "expected a function definition")
            .help("statements go inside functions; the program starts in `fn main() { ... }`")
    }

    /// The `{` at `open` is never closed: the file ends first, or (at `next_fn`) another
    /// function starts inside it.
    fn unclosed(&mut self, open: Span, next_fn: Option<Span>) -> Diagnostic {
        if self.unclosed_reported || self.lexer.hit_unterminated_string {
            return Diagnostic::silent();
        }
        self.unclosed_reported = true;
        let func = self.current_func.clone().unwrap_or_default();
        let mut error = Diagnostic::error(format!("unclosed `{{` in `{func}`")).label(open, "this `{` is never closed");
        if let Some((inner_open, inner_close)) = self.misaligned {
            error = error
                .secondary(inner_open, "this `{` might be the one missing its `}`...")
                .secondary(inner_close, "...since this `}` is indented differently");
        }
        // where the file ends, unless that's right after the misaligned `}` just shown
        let ends_after_misaligned = self.misaligned.is_some_and(|(_, close)| {
            self.lexer.input.get(close.end..self.cur_span.start).is_some_and(|gap| gap.iter().all(|c| c.is_whitespace()))
        });
        match next_fn {
            None if ends_after_misaligned => error.help("add a `}` where the block should end"),
            None => error.secondary(self.cur_span, "the file ends here").help("add a `}` where the block should end"),
            Some(at) => error
                .secondary(at, format!("the next function starts here, inside `{func}`"))
                .help("add a `}` where the block should end; functions can't be defined inside other functions"),
        }
    }

    // ---------------------------------------------------------------- scopes and names

    fn push_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    /// Close the innermost scope; its block ends at `end`.
    fn pop_scope(&mut self, end: usize) {
        if let Some(scope) = self.scopes.pop() {
            for i in scope.decls {
                self.decls[i].scope_end = end;
            }
        }
    }

    /// Declare `source` (as written) in the innermost scope; returns its IR name. The first
    /// variable of a function with a name is `<function>_<name>_var` (parameters always are);
    /// later ones in inner blocks get `.1`, `.2`, ... so each has its own place on the stack.
    fn declare(&mut self, source: &str, span: Span) -> String {
        let func = self.current_func.clone().unwrap_or_default();
        let base = format!("{func}_{source}{VAR_NAME_EXTENSION}");
        let count = self.name_counts.entry(source.to_string()).or_insert(0);
        let ir = if *count == 0 { base } else { format!("{base}.{count}") };
        *count += 1;

        self.decls.push(Decl { name: source.to_string(), span, scope_end: usize::MAX, for_loop: self.in_for_header, poisoned: false });
        let index = self.decls.len() - 1;
        if self.scopes.is_empty() {
            self.push_scope();
        }
        let scope = self.scopes.last_mut().unwrap();
        scope.vars.insert(source.to_string(), Var { ir: ir.clone(), span });
        scope.decls.push(index);
        ir
    }

    /// A variable for the compiler's own use (`for ... in` bookkeeping): a name no program can write.
    fn hidden(&mut self, what: &str) -> String {
        self.hidden_count += 1;
        let func = self.current_func.clone().unwrap_or_default();
        format!("{func}_.{what}{}{VAR_NAME_EXTENSION}", self.hidden_count)
    }

    fn lookup(&self, source: &str) -> Option<&Var> {
        self.scopes.iter().rev().find_map(|scope| scope.vars.get(source))
    }

    /// A use of variable `source` (as written): its IR name. Names that can't be seen here are
    /// reported once the whole file is read, when it's known whether they're declared later, in
    /// a block that has ended, are functions or are typos (see `check_undeclared`).
    fn variable(&mut self, source: &str, span: Span) -> String {
        if let Some(var) = self.lookup(source) {
            return var.ir.clone();
        }
        let func = self.current_func.clone().unwrap_or_default();
        self.undeclared.push((func.clone(), source.to_string(), span));
        format!("{func}_{source}{VAR_NAME_EXTENSION}")
    }

    fn check_undeclared(&mut self) {
        for (func, source, span) in std::mem::take(&mut self.undeclared) {
            let decls = self.func_decls.get(&func).map(Vec::as_slice).unwrap_or(&[]);
            let same_name: Vec<&Decl> = decls.iter().filter(|d| d.name == source).collect();
            // declared before the use, and its block still open: the use is in its own initial value
            let unfinished = same_name.iter().find(|d| d.span.start < span.start && d.scope_end > span.start);
            let later = same_name.iter().filter(|d| d.span.start > span.start).min_by_key(|d| d.span.start);
            let ended = same_name.iter().filter(|d| d.scope_end <= span.start).max_by_key(|d| d.span.start);

            if same_name.iter().any(|d| d.poisoned) {
                continue; // the statement declaring it already has an error
            }
            let error = if let Some(decl) = unfinished {
                Diagnostic::error(format!("`{source}` can't be used in its own initial value"))
                    .label(span, "used here")
                    .secondary(decl.span, "while declaring it here")
                    .help(format!("give `{source}` a value that doesn't use it, then change it: `{source} = {source} + ...;`"))
            } else if let Some(decl) = later {
                Diagnostic::error(format!("`{source}` is used before it's declared"))
                    .label(span, "used here")
                    .secondary(decl.span, "declared here, later")
                    .help("move the `let` above the first use")
            } else if let Some(decl) = ended {
                let error = Diagnostic::error(format!("cannot find variable `{source}` in this scope")).label(span, "not found in this scope");
                if decl.for_loop {
                    error
                        .secondary(decl.span, format!("`{source}` belongs to this loop, and ends with it"))
                        .help(format!("to keep a value after the loop, declare a variable before the loop and assign `{source}` to it"))
                } else {
                    error
                        .secondary(decl.span, format!("`{source}` is declared here, but only exists until the end of its block"))
                        .help(format!("to use `{source}` after the block, declare it before the block"))
                }
            } else {
                let error = Diagnostic::error(format!("cannot find variable `{source}` in this scope")).label(span, "not found in this scope");
                // names visible at the use
                let visible: Vec<String> = decls
                    .iter()
                    .filter(|d| d.span.start < span.start && d.scope_end > span.start)
                    .map(|d| d.name.clone())
                    .collect();
                if self.functions.contains_key(&source) {
                    error.help(format!("`{source}` is a function; call it with `{source}(...)`"))
                } else if let Some(similar) = closest(&source, &visible) {
                    error.help(format!("a variable with a similar name exists: `{similar}`"))
                } else {
                    error.help(format!("declare it first: `let {source} = ...;`"))
                }
            };
            self.errors.push(error);
        }
    }

    fn mark_pointer(&mut self, name: &str) {
        self.ptr_vars.insert(name.to_string());
    }

    fn maybe_mark_pointer(&mut self, lhs: &str, rhs: &Expr) {
        match rhs {
            Expr::Call { name, .. } if name == "malloc" => self.mark_pointer(lhs),
            Expr::Unary { op: Token::Ampersand, .. }    => self.mark_pointer(lhs),
            Expr::Variable(src) if self.ptr_vars.contains(src) => self.mark_pointer(lhs),
            _ => {}
        }
    }

    /// Calls to Sulfur functions must pass as many arguments as the function has parameters.
    /// (Other names are C library functions, which aren't checked.)
    fn check_calls(&mut self) {
        for call in std::mem::take(&mut self.calls) {
            let Some((params, _)) = self.functions.get(&call.name) else { continue };
            if params.len() != call.args {
                let expected = count(params.len(), "argument");
                let error = Diagnostic::error(format!(
                    "`{}` takes {expected} but {} {} given",
                    call.name,
                    call.args,
                    if call.args == 1 { "was" } else { "were" }
                ))
                .label(call.span, format!("expected {expected}"))
                .secondary(self.function_spans[&call.name], format!("`{}` is defined here", call.name));
                self.errors.push(error);
            }
        }
    }

    // ---------------------------------------------------------------- functions and blocks

    fn parse_function(&mut self) -> PResult<IRNode> {
        self.advance(); // `fn`
        let (name, name_span) = self.identifier("a function name after `fn`")?;
        let first = self.function_spans.get(&name).copied();
        if let Some(first) = first {
            self.report(
                Diagnostic::error(format!("the function `{name}` is defined twice"))
                    .label(name_span, "defined again here")
                    .secondary(first, "first defined here"),
            );
        }
        self.current_func = Some(name.clone());
        self.scopes = vec![Scope::default()]; // parameters and the body's top level
        self.name_counts.clear();
        self.hidden_count = 0;
        self.loops.clear();
        self.unclosed_reported = false;
        self.misaligned = None;

        let open = self.expect(Token::LParen, &format!("`(` after `fn {name}`"))?;
        let mut params: Vec<(String, Type)> = Vec::new();
        let mut param_spans: Vec<Span> = Vec::new();
        if self.cur_token != Token::RParen {
            loop {
                // `*p` is a pointer, `**pp` a pointer to a pointer; `&` is accepted and ignored
                let mut ty = Type::Int;
                while matches!(self.cur_token, Token::Star | Token::Ampersand) {
                    if self.cur_token == Token::Star {
                        ty = Type::Pointer(Box::new(ty));
                    }
                    self.advance();
                }
                let (param, span) = self.identifier("a parameter name")?;
                if let Some(i) = params.iter().position(|(p, _)| *p == param) {
                    self.report(
                        Diagnostic::error(format!("`{name}` has two parameters named `{param}`"))
                            .label(span, "used again here")
                            .secondary(param_spans[i], "first used here"),
                    );
                } else {
                    self.declare(&param, span);
                }
                params.push((param, ty));
                param_spans.push(span);
                if self.cur_token == Token::Comma {
                    self.advance();
                    continue;
                }
                break;
            }
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;

        let return_type = if self.cur_token == Token::Arrow {
            self.advance();
            let ty = match &self.cur_token {
                Token::Identifier(t) => match t.as_str() {
                    "int" => Type::Int,
                    "float" => Type::Float,
                    "string" => Type::String,
                    "void" => Type::Void,
                    other => {
                        return Err(Diagnostic::error(format!("unknown type `{other}`"))
                            .label(self.cur_span, "not a type")
                            .help("the types are `int`, `float`, `string` and `void`"));
                    }
                },
                _ => return Err(self.unexpected("a return type after `->`").help("for example `fn add(a, b) -> int { ... }`")),
            };
            self.advance();
            ty
        } else {
            Type::Void
        };

        if first.is_none() {
            self.functions.insert(name.clone(), (params.clone(), return_type.clone()));
            self.function_spans.insert(name.clone(), name_span);
        }
        self.return_type = return_type.clone();

        let open = self.cur_span;
        if self.cur_token != Token::LBrace {
            return Err(self.unexpected_labelled(&format!("`{{` to start the body of `{name}`"), "expected `{`"));
        }
        self.advance();
        // the body's top level shares the parameters' scope: `let x` can't hide parameter `x`
        let body = self.parse_block_in_scope(open)?;
        self.pop_scope(self.prev_end);
        Ok(IRNode::Function { name, params, return_type, body })
    }

    /// A block whose `{` (at `open`) was just read, in a scope of its own.
    fn parse_block(&mut self, open: Span) -> PResult<Vec<IRNode>> {
        self.push_scope();
        let block = self.parse_block_in_scope(open);
        self.pop_scope(self.prev_end);
        block
    }

    /// The statements of a block whose `{` (at `open`) was just read, up to and including its `}`.
    /// A statement with an error is reported and skipped, and the rest of the block still checked.
    fn parse_block_in_scope(&mut self, open: Span) -> PResult<Vec<IRNode>> {
        let mut stmts = Vec::new();
        loop {
            match &self.cur_token {
                Token::RBrace => {
                    if self.misaligned.is_none() && !self.same_indentation(open, self.cur_span) {
                        self.misaligned = Some((open, self.cur_span));
                    }
                    self.advance();
                    return Ok(stmts);
                }
                Token::EOF => return Err(self.unclosed(open, None)),
                Token::Identifier(id) if id == "fn" => {
                    // most likely a missing `}`: end the function here and go on with the next one
                    let error = self.unclosed(open, Some(self.cur_span));
                    self.report(error);
                    return Ok(stmts);
                }
                _ => {}
            }
            match self.parse_statement() {
                Ok(mut nodes) => {
                    stmts.append(&mut nodes);
                    if let Some(&span) = self.floats.first() {
                        self.report(float_error(span));
                    }
                }
                Err(error) => {
                    self.report(error);
                    self.synchronize();
                }
            }
            self.floats.clear();
        }
    }

    /// Whether the `}` at `close` is indented like the line its `{` (at `open`) is on. A `}` after
    /// other code on its line (`{ x = 1; }`) counts as matching.
    fn same_indentation(&self, open: Span, close: Span) -> bool {
        let input = &self.lexer.input;
        let line_start = |pos: usize| input[..pos].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
        let indent = |from: usize| -> usize {
            input[from..].iter().take_while(|c| **c == ' ' || **c == '\t').map(|&c| if c == '\t' { 4 } else { 1 }).sum()
        };
        let close_line = line_start(close.start);
        if input[close_line..close.start].iter().any(|c| !c.is_whitespace()) {
            return true;
        }
        indent(line_start(open.start)) == indent(close_line)
    }

    /// The `{` that starts a block after `after` (e.g. "the `if` condition").
    fn block_start(&mut self, after: &str) -> PResult<Span> {
        let span = self.cur_span;
        if self.cur_token == Token::LBrace {
            self.advance();
            return Ok(span);
        }
        let error = self.unexpected_labelled(&format!("`{{` after {after}"), "expected `{`");
        if self.at_keyword("else") {
            // `x = a if cond else b` (Python) reads as `x = a` and then an `if` statement
            return Err(error.help("for a value that depends on a condition, use `cond ? a : b` (Python's `a if cond else b` isn't supported)"));
        }
        Err(match self.cur_token {
            Token::Assign => error.help("to compare two values, use `==`"),
            Token::Colon => error.help("blocks go in braces, not after a `:`: `for i in range(3) { ... }`"),
            _ => error.help("a block needs braces, even for one statement: `if x > 0 { ... }`"),
        })
    }

    // ---------------------------------------------------------------- statements

    fn parse_statement(&mut self) -> PResult<Vec<IRNode>> {
        let java_label = matches!(&self.cur_token, Token::Identifier(id) if !KEYWORDS.contains(&id.as_str())) && *self.peek() == Token::Colon;
        match &self.cur_token {
            Token::SemiColon => {
                self.advance(); // an empty statement
                return Ok(Vec::new());
            }
            Token::Label(_) => return self.parse_labelled(),
            Token::Identifier(_) if java_label => return self.parse_labelled(),
            _ => {}
        }
        let word = match &self.cur_token {
            Token::Identifier(id) => id.clone(),
            _ => String::new(),
        };
        match word.as_str() {
            "let" => self.parse_let(),
            "print" => Ok(vec![self.parse_print()?]),
            "if" => Ok(vec![self.parse_if()?]),
            "return" => Ok(vec![self.parse_return()?]),
            "while" | "for" | "loop" | "do" => self.parse_loop(None),
            "break" | "continue" => Ok(vec![self.parse_break()?]),
            "else" => Err(Diagnostic::error("`else` without an `if`").label(self.cur_span, "this `else` doesn't follow an `if` block")),
            _ => {
                let node = self.parse_simple()?;
                self.optional_semicolon();
                Ok(vec![node])
            }
        }
    }

    /// An assignment (`x = 1`, `x += 1`, `*p = 1`, `a[i] = 1`), an increment (`i++`, `--i`) or a
    /// call, without a `;` after it.
    fn parse_simple(&mut self) -> PResult<IRNode> {
        if matches!(self.cur_token, Token::PlusPlus | Token::MinusMinus) {
            // ++x, --x
            let op_span = self.cur_span;
            let op = if self.cur_token == Token::PlusPlus { Token::Plus } else { Token::Minus };
            self.advance();
            let start = self.cur_span.start;
            let target = self.parse_factor()?;
            self.check_assignable(&target, Span::new(start, self.prev_end), op_span)?;
            return Ok(self.assignment(target, Some(op), int(1)));
        }
        let start = self.cur_span.start;
        let target = self.parse_logic()?;
        self.parse_simple_from(target, Span::new(start, self.prev_end))
    }

    /// The rest of a simple statement whose first expression, `target`, has been read.
    fn parse_simple_from(&mut self, target: Expr, target_span: Span) -> PResult<IRNode> {
        let op_span = self.cur_span;
        let operator = match self.cur_token {
            Token::Assign => None,
            Token::PlusAssign => Some(Token::Plus),
            Token::MinusAssign => Some(Token::Minus),
            Token::StarAssign => Some(Token::Star),
            Token::SlashAssign => Some(Token::Slash),
            Token::PercentAssign => Some(Token::Percent),
            Token::AmpersandAssign => Some(Token::Ampersand),
            Token::PipeAssign => Some(Token::Pipe),
            Token::CaretAssign => Some(Token::Caret),
            Token::ShlAssign => Some(Token::Shl),
            Token::ShrAssign => Some(Token::Shr),
            Token::PlusPlus | Token::MinusMinus => {
                // x++, x--. In C `*p++` moves the pointer (it's `*(p++)`); make the meaning explicit
                if matches!(target, Expr::Unary { op: Token::Star, .. }) && self.lexer.input.get(target_span.start) == Some(&'*') {
                    let op = self.cur_token.symbol();
                    let pointer: String = self.lexer.input[target_span.start + 1..target_span.end].iter().collect();
                    return Err(Diagnostic::error(format!("`*{pointer}{op}` is ambiguous"))
                        .label(Span::new(target_span.start, op_span.end), "change the value, or move the pointer?")
                        .help(format!("write `(*{pointer}){op}` to change the value it points to, or `{pointer}{op}` to move the pointer")));
                }
                self.check_assignable(&target, target_span, op_span)?;
                let op = if self.cur_token == Token::PlusPlus { Token::Plus } else { Token::Minus };
                self.advance();
                return Ok(self.assignment(target, Some(op), int(1)));
            }
            _ => {
                return match target {
                    Expr::Call { name, args } => Ok(IRNode::Call { name, args }),
                    _ if matches!(self.cur_token, Token::SemiColon | Token::RBrace | Token::EOF) => Err(Diagnostic::error("this value isn't used")
                        .label(target_span, "computed, then thrown away")
                        .help("assign it (`x = ...;`), print it (`print(...);`) or remove it")),
                    _ => Err(self.unexpected("`=`")),
                };
            }
        };
        self.check_assignable(&target, target_span, op_span)?;
        self.advance(); // the `=` or `+=`, ...
        let value = self.parse_logic()?;
        Ok(self.assignment(target, operator, value))
    }

    /// `target op= value` (or `target = value` without `op`) as IR.
    fn assignment(&mut self, target: Expr, operator: Option<Token>, value: Expr) -> IRNode {
        let plain = operator.is_none();
        let value = match operator {
            None => value,
            Some(op) => bin(target.clone(), op, value),
        };
        match target {
            Expr::Variable(name) => {
                if plain {
                    self.maybe_mark_pointer(&name, &value);
                }
                IRNode::Assign { name, value }
            }
            _ => IRNode::Store { dst: target, value },
        }
    }

    /// Only variables, `*pointer` and `a[i]` can be assigned, and not `for ... in` loop variables.
    fn check_assignable(&self, target: &Expr, span: Span, op_span: Span) -> PResult<()> {
        match target {
            Expr::Variable(name) => match self.loop_vars.get(name) {
                Some((source, declared)) => Err(Diagnostic::error(format!("can't assign to `{source}`, the variable of a `for ... in` loop"))
                    .label(Span::new(span.start.min(op_span.start), span.end.max(op_span.end)), "assigned here")
                    .secondary(*declared, "the loop sets it each time round")
                    .help(format!("to change `{source}` yourself, use a C-style loop: `for (let {source} = 0; {source} < n; {source}++) {{ ... }}`"))),
                None => Ok(()),
            },
            Expr::Unary { op: Token::Star, .. } => Ok(()),
            _ => Err(Diagnostic::error("can't assign to this expression")
                .label(span, "not a variable or a place in memory")
                .help("assign to a variable (`x = ...`), through a pointer (`*p = ...`) or to an element (`a[i] = ...`)")),
        }
    }

    fn parse_let(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `let`
        let mut declarations = Vec::new();
        let mut init_stmts = Vec::new();

        loop {
            let (source, span) = self.identifier("a variable name")?;
            if let Some(first) = self.scopes.last().and_then(|scope| scope.vars.get(&source)) {
                let place = if self.scopes.len() == 1 {
                    format!("`{}`", self.current_func.clone().unwrap_or_default())
                } else {
                    "this block".to_string()
                };
                return Err(Diagnostic::error(format!("`{source}` is already declared in {place}"))
                    .label(span, "declared again here")
                    .secondary(first.span, "first declared here")
                    .help(format!("to change its value, assign it: `{source} = ...;`")));
            }

            // the initial value is read before the new variable exists: `let x = x + 1` in an inner
            // block uses the outer `x`
            let mut value = None;
            let mut runtime = None;
            if self.cur_token == Token::Assign {
                self.advance(); // `=`
                let floats_before = self.floats.len();
                let start = self.cur_span.start;
                let expr = match self.parse_logic() {
                    Ok(expr) => expr,
                    Err(error) => {
                        self.declare(&source, span); // so later uses aren't reported too
                        return Err(error);
                    }
                };
                let expr_span = Span::new(start, self.prev_end);

                // a constant initialiser is computed now; anything else at run time
                match is_const_expr(&expr).then(|| const_eval(&expr)) {
                    Some(Ok(literal)) => {
                        self.floats.truncate(floats_before);
                        value = Some(literal);
                    }
                    Some(Err(ConstError::DivideByZero)) => {
                        self.declare(&source, span);
                        return Err(Diagnostic::error("division by zero").label(expr_span, "this divides by zero"));
                    }
                    Some(Err(ConstError::String)) => {
                        self.declare(&source, span);
                        return Err(Diagnostic::error("strings can't be used in arithmetic").label(expr_span, "arithmetic on a string"));
                    }
                    Some(Err(ConstError::NotConstant)) | None => runtime = Some(expr),
                }
            }
            let name = self.declare(&source, span);
            if let Some(expr) = runtime {
                self.maybe_mark_pointer(&name, &expr);
                init_stmts.push(IRNode::Assign { name: name.clone(), value: expr });
            }
            declarations.push((name, value));

            match self.cur_token {
                Token::Comma => self.advance(),
                Token::SemiColon => {
                    self.advance();
                    break;
                }
                _ => {
                    let error = self.missing_separator("`;`");
                    if self.at_keyword("if") {
                        // Python's `a if cond else b`: one error is enough
                        while !matches!(self.cur_token, Token::SemiColon | Token::RBrace | Token::EOF) {
                            self.advance();
                        }
                    }
                    return Err(error);
                }
            }
        }

        let mut nodes = vec![IRNode::VarDecl(declarations)];
        nodes.extend(init_stmts);
        Ok(nodes)
    }

    fn parse_return(&mut self) -> PResult<IRNode> {
        let start = self.cur_span.start;
        self.advance(); // `return`
        let value = if matches!(self.cur_token, Token::SemiColon | Token::RBrace) { None } else { Some(self.parse_logic()?) };
        let span = Span::new(start, self.prev_end);
        let func = self.current_func.clone().unwrap_or_default();
        match (&value, &self.return_type) {
            (Some(_), Type::Void) => {
                return Err(Diagnostic::error(format!("`{func}` doesn't return a value, but this `return` has one"))
                    .label(span, "returns a value")
                    .help(format!("declare what `{func}` returns: `fn {func}(...) -> int`")));
            }
            (None, ty) if *ty != Type::Void => {
                return Err(Diagnostic::error(format!("`{func}` returns `{}`, but this `return` has no value", type_name(ty)))
                    .label(span, "needs a value"));
            }
            _ => {}
        }
        if self.cur_token != Token::SemiColon {
            return Err(self.missing_separator("`;`"));
        }
        self.advance();
        Ok(IRNode::Return(value))
    }

    fn parse_if(&mut self) -> PResult<IRNode> {
        self.advance(); // `if`
        let cond = self.parse_logic()?;
        let open = self.block_start("the `if` condition")?;
        let then_branch = self.parse_block(open)?;

        let else_branch = if self.at_keyword("else") {
            self.advance(); // `else`
            if self.at_keyword("if") {
                Some(vec![self.parse_if()?])
            } else {
                let open = self.block_start("`else`")?;
                Some(self.parse_block(open)?)
            }
        } else {
            None
        };
        Ok(IRNode::If { cond, then_branch, else_branch })
    }

    /// `print(...)`: a format string and values, or just values.
    fn parse_print(&mut self) -> PResult<IRNode> {
        let start = self.cur_span.start;
        self.advance(); // `print`
        let open = self.expect(Token::LParen, "`(` after `print`")?;
        if self.cur_token == Token::RParen {
            return Err(Diagnostic::error("`print` needs something to print")
                .label(Span::new(start, self.cur_span.end), "nothing to print")
                .help("for example `print(\"hello\\n\");` or `print(\"x is {}\\n\", x);`"));
        }

        // the first argument: a format string, a variable, or any expression
        let mut args = Vec::new();
        let mut template = None;
        let alone = matches!(self.peek(), Token::Comma | Token::RParen);
        match self.cur_token.clone() {
            Token::StringLiteral(text) if alone => {
                template = Some((text.clone(), self.cur_span));
                args.push(PrintArg::Literal(Literal::String(text)));
                self.advance();
            }
            Token::Identifier(id) if alone && !KEYWORDS.contains(&id.as_str()) => {
                let name = self.variable(&id, self.cur_span);
                args.push(PrintArg::Variable(name));
                self.advance();
            }
            _ => args.push(PrintArg::Expr(self.parse_logic()?)),
        }
        let mut values = 0;
        while self.cur_token == Token::Comma {
            self.advance();
            args.push(PrintArg::Expr(self.parse_logic()?));
            values += 1;
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        self.optional_semicolon();

        if let Some((text, span)) = template {
            check_format(&text, span, values)?;
        }
        Ok(IRNode::Print { args })
    }

    // ---------------------------------------------------------------- loops

    /// `'outer: for ...` (Rust) or `outer: for ...` (C, Java, Go): a loop with a name that
    /// `break` and `continue` can use.
    fn parse_labelled(&mut self) -> PResult<Vec<IRNode>> {
        let span = self.cur_span;
        let (name, written) = match &self.cur_token {
            Token::Label(name) => (name.clone(), format!("'{name}")),
            Token::Identifier(name) => (name.clone(), name.clone()),
            _ => unreachable!("parse_labelled is called at a label"),
        };
        self.advance(); // the label
        self.expect(Token::Colon, "`:` after the label")?;
        if !matches!(&self.cur_token, Token::Identifier(id) if matches!(id.as_str(), "while" | "for" | "loop" | "do")) {
            return Err(Diagnostic::error(format!("the label `{written}` isn't on a loop"))
                .label(span, "label")
                .help(format!("a label names a loop for `break` and `continue`: `{written}: for i in 0..n {{ ... break {written}; ... }}`")));
        }
        self.parse_loop(Some(name))
    }

    fn parse_loop(&mut self, label: Option<String>) -> PResult<Vec<IRNode>> {
        if self.at_keyword("while") {
            // while cond { ... }
            self.advance();
            let cond = self.parse_logic()?;
            let body = self.loop_body("the `while` condition", label)?;
            Ok(vec![IRNode::Loop { cond: Some(cond), body, step: Vec::new() }])
        } else if self.at_keyword("loop") {
            // loop { ... } (Rust): forever, until `break` or `return`
            self.advance();
            let body = self.loop_body("`loop`", label)?;
            Ok(vec![IRNode::Loop { cond: None, body, step: Vec::new() }])
        } else if self.at_keyword("do") {
            self.parse_do_while(label)
        } else {
            self.advance(); // `for`
            self.push_scope(); // for the variables the header declares
            let first_decl = self.decls.len();
            let result = self.parse_for(label);
            self.pop_scope(self.prev_end);
            if result.is_err() {
                for decl in &mut self.decls[first_decl..] {
                    decl.poisoned = true;
                }
            }
            result
        }
    }

    /// A loop's `{ body }`, in which `break` and `continue` refer to this loop (or, by `label`, to it).
    fn loop_body(&mut self, after: &str, label: Option<String>) -> PResult<Vec<IRNode>> {
        let open = self.block_start(after)?;
        self.loops.push(label);
        let body = self.parse_block(open);
        self.loops.pop();
        body
    }

    /// `do { ... } while (cond);` (C): the body runs once before the condition is checked.
    fn parse_do_while(&mut self, label: Option<String>) -> PResult<Vec<IRNode>> {
        self.advance(); // `do`
        let body = self.loop_body("`do`", label)?;
        if !self.at_keyword("while") {
            return Err(self
                .unexpected_labelled("`while` after the `do` block", "expected `while`")
                .help("a `do` loop ends with its condition: `do { ... } while (x < 10);`"));
        }
        self.advance(); // `while`
        let cond = self.parse_logic()?;
        self.optional_semicolon();
        // the condition is checked where `continue` goes, after the body
        let stop = IRNode::If { cond: bin(cond, Token::EqualEqual, int(0)), then_branch: vec![IRNode::Break(0)], else_branch: None };
        Ok(vec![IRNode::Loop { cond: None, body, step: vec![stop] }])
    }

    /// Everything after `for`:
    ///
    /// - `for { ... }`: forever (Go)
    /// - `for cond { ... }` and `for (cond) { ... }`: a `while` (Go)
    /// - `for (init; cond; step) { ... }` (C) and `for init; cond; step { ... }` (Go); each part
    ///   can be empty
    /// - `for x in ... { ... }` and `for (x in ...) { ... }`: see `parse_for_in`
    fn parse_for(&mut self, label: Option<String>) -> PResult<Vec<IRNode>> {
        if self.cur_token == Token::LBrace {
            let body = self.loop_body("`for`", label)?;
            return Ok(vec![IRNode::Loop { cond: None, body, step: Vec::new() }]);
        }
        let paren = if self.cur_token == Token::LParen {
            let span = self.cur_span;
            self.advance();
            Some(span)
        } else {
            None
        };
        let in_loop = matches!(&self.cur_token, Token::Identifier(id) if !KEYWORDS.contains(&id.as_str()))
            && matches!(self.peek(), Token::Identifier(word) if word == "in");
        if in_loop {
            return self.parse_for_in(label, paren);
        }
        // the header ends with `)` in C, `{` in Go
        let header_end = if paren.is_some() { Token::RParen } else { Token::LBrace };

        let mut init = Vec::new();
        let mut cond = None;
        let mut step = Vec::new();
        let three_parts = if self.cur_token == Token::SemiColon {
            self.advance();
            true
        } else if self.at_keyword("let") {
            self.in_for_header = true;
            let decls = self.parse_let(); // reads the `;` too
            self.in_for_header = false;
            init = decls?;
            true
        } else {
            let first_start = self.cur_span.start;
            let first = self.parse_logic()?;
            if self.cur_token == header_end {
                cond = Some(first); // `for cond {`: a while loop
                false
            } else {
                init.push(self.parse_simple_from(first, Span::new(first_start, self.prev_end))?);
                while self.cur_token == Token::Comma {
                    self.advance();
                    init.push(self.parse_simple()?);
                }
                self.expect(Token::SemiColon, "`;` after the loop's first part")?;
                true
            }
        };
        if three_parts {
            if self.cur_token != Token::SemiColon {
                cond = Some(self.parse_logic()?);
            }
            self.expect(Token::SemiColon, "`;` after the loop condition")?;
            if self.cur_token != header_end {
                loop {
                    step.push(self.parse_simple()?);
                    if self.cur_token != Token::Comma {
                        break;
                    }
                    self.advance();
                }
            }
        }
        if let Some(open) = paren {
            self.expect_closing(Token::RParen, open, "`)` after the loop header")?;
        }
        let body = self.loop_body("the `for` header", label)?;
        init.push(IRNode::Loop { cond, body, step });
        Ok(init)
    }

    /// `for x in <iterable> { ... }` (Rust, Python), `for (x in <iterable>) { ... }`. The iterable is
    /// a range (`a..b`, `a..=b`, `range(...)`) with any `.rev()`/`.step_by(n)`, or `reversed(...)`.
    ///
    /// It becomes a counted loop: the start, step and number of rounds are worked out once, before
    /// the loop, and `x` is set from them each round, so `x` can't be assigned in the body.
    fn parse_for_in(&mut self, label: Option<String>, paren: Option<Span>) -> PResult<Vec<IRNode>> {
        let (name, name_span) = self.identifier("a loop variable")?;
        self.advance(); // `in`
        let iterable = self.parse_iterable()?;
        if let Some(open) = paren {
            self.expect_closing(Token::RParen, open, "`)` after the loop header")?;
        }

        let mut nodes = Vec::new();
        let (start, step, rounds) = self.lower_iterable(iterable, &mut nodes)?;

        // the loop variable belongs to the loop; the iterable was read before it existed
        self.in_for_header = true;
        let var = self.declare(&name, name_span);
        self.in_for_header = false;
        self.loop_vars.insert(var.clone(), (name, name_span));
        nodes.push(IRNode::VarDecl(vec![(var.clone(), None)]));
        nodes.push(assign(&var, Expr::Variable(start)));

        let body = self.loop_body("the `for` header", label)?;
        nodes.push(IRNode::Loop {
            cond: Some(bin(Expr::Variable(rounds.clone()), Token::Greater, int(0))),
            body,
            step: vec![
                assign(&rounds, bin(Expr::Variable(rounds.clone()), Token::Minus, int(1))),
                assign(&var, bin(Expr::Variable(var.clone()), Token::Plus, Expr::Variable(step))),
            ],
        });
        Ok(nodes)
    }

    fn parse_iterable(&mut self) -> PResult<Iterable> {
        let peek_is_paren = *self.peek() == Token::LParen;
        let mut iterable = match &self.cur_token {
            Token::Identifier(id) if id == "range" && peek_is_paren => self.parse_py_range()?,
            Token::Identifier(id) if id == "reversed" && peek_is_paren => {
                self.advance(); // `reversed`
                let open = self.cur_span;
                self.advance(); // `(`
                let inner = self.parse_iterable()?;
                self.expect_closing(Token::RParen, open, "`)`")?;
                Iterable::Rev(Box::new(inner))
            }
            Token::LParen if self.parenthesized_range() => {
                let open = self.cur_span;
                self.advance();
                let inner = self.parse_iterable()?;
                self.expect_closing(Token::RParen, open, "`)`")?;
                inner
            }
            _ => {
                let start = self.parse_logic()?;
                let inclusive = match self.cur_token {
                    Token::DotDot => false,
                    Token::DotDotEq => true,
                    _ => return Err(self.not_a_range()),
                };
                self.advance();
                let end = self.parse_logic()?;
                Iterable::Range { start, end, inclusive }
            }
        };

        // .rev() and .step_by(n), any number, in any order
        while self.cur_token == Token::Dot {
            self.advance();
            let span = self.cur_span;
            let method = match &self.cur_token {
                Token::Identifier(name) => name.clone(),
                _ => return Err(self.unexpected("a method name after `.`")),
            };
            self.advance();
            let open = self.expect(Token::LParen, &format!("`(` after `.{method}`"))?;
            iterable = match method.as_str() {
                "rev" => {
                    self.expect_closing(Token::RParen, open, "`)`")?;
                    Iterable::Rev(Box::new(iterable))
                }
                "step_by" => {
                    let start = self.cur_span.start;
                    let by = self.parse_logic()?;
                    let by_span = Span::new(start, self.prev_end);
                    self.expect_closing(Token::RParen, open, "`)`")?;
                    Iterable::StepBy(Box::new(iterable), by, by_span)
                }
                other => {
                    return Err(Diagnostic::error(format!("a range has no `.{other}()`"))
                        .label(span, "unknown method")
                        .help("ranges have `.rev()` and `.step_by(n)`"));
                }
            };
        }
        Ok(iterable)
    }

    /// `range(stop)`, `range(start, stop)`, `range(start, stop, step)` (Python).
    fn parse_py_range(&mut self) -> PResult<Iterable> {
        let start = self.cur_span.start;
        self.advance(); // `range`
        let open = self.cur_span;
        self.advance(); // `(`
        let mut args = Vec::new();
        if self.cur_token != Token::RParen {
            loop {
                let arg_start = self.cur_span.start;
                let arg = self.parse_logic()?;
                args.push((arg, Span::new(arg_start, self.prev_end)));
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        let mut args = args.into_iter();
        Ok(match (args.next(), args.next(), args.next(), args.next()) {
            (Some((stop, _)), None, None, None) => Iterable::PyRange { start: int(0), stop, step: None },
            (Some((start, _)), Some((stop, _)), None, None) => Iterable::PyRange { start, stop, step: None },
            (Some((start, _)), Some((stop, _)), Some(step), None) => Iterable::PyRange { start, stop, step: Some(step) },
            _ => {
                return Err(Diagnostic::error("`range()` takes 1 to 3 values")
                    .label(Span::new(start, self.prev_end), "wrong number of values")
                    .help("`range(stop)`, `range(start, stop)` or `range(start, stop, step)`"));
            }
        })
    }

    fn not_a_range(&self) -> Diagnostic {
        if self.cur_token == Token::Invalid {
            return Diagnostic::silent();
        }
        Diagnostic::error(format!("expected a range, found {}", self.cur_token.describe()))
            .label(self.cur_span, "expected `..` or `..=`")
            .help("loop over a range: `for i in 0..n`, `for i in 0..=n` or `for i in range(n)`")
            .note("arrays don't know their length, so loop over the indexes: `for i in 0..len { ... a[i] ... }`")
    }

    /// Whether the `(` here holds a range (`(0..n).rev()`) rather than starting an expression
    /// (`(a + b)..c`).
    fn parenthesized_range(&self) -> bool {
        let input = &self.lexer.input;
        let mut depth = 0usize;
        let mut in_string = false;
        let mut i = self.cur_span.start;
        while i < input.len() {
            let c = input[i];
            if in_string {
                match c {
                    '\\' => i += 1,
                    '"' => in_string = false,
                    _ => {}
                }
            } else {
                match c {
                    '"' => in_string = true,
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            return false;
                        }
                    }
                    '.' if depth == 1 && input.get(i + 1) == Some(&'.') => return true,
                    '{' | ';' => return false,
                    _ => {}
                }
            }
            i += 1;
        }
        false
    }

    /// Statements (appended to `out`) that work out where a `for ... in` loop starts, its step and
    /// how many rounds it makes; returns the hidden variables holding them: (start, step, rounds).
    fn lower_iterable(&mut self, iterable: Iterable, out: &mut Vec<IRNode>) -> PResult<(String, String, String)> {
        let v = |name: &str| Expr::Variable(name.to_string());
        match iterable {
            Iterable::Range { start, end, inclusive } => {
                let (s, e, step, n) = (self.hidden("start"), self.hidden("end"), self.hidden("step"), self.hidden("rounds"));
                out.push(IRNode::VarDecl(vec![(s.clone(), None), (e.clone(), None), (step.clone(), Some(Literal::Int(1))), (n.clone(), None)]));
                out.push(assign(&s, start));
                out.push(assign(&e, end));
                // a..b: b - a rounds; a..=b: one more
                let (nonempty, rounds) = if inclusive {
                    (bin(v(&e), Token::GreaterEqual, v(&s)), bin(bin(v(&e), Token::Minus, v(&s)), Token::Plus, int(1)))
                } else {
                    (bin(v(&e), Token::Greater, v(&s)), bin(v(&e), Token::Minus, v(&s)))
                };
                out.push(if_then(nonempty, vec![assign(&n, rounds)]));
                Ok((s, step, n))
            }
            Iterable::PyRange { start, stop, step } => {
                let (s, e, st, n) = (self.hidden("start"), self.hidden("stop"), self.hidden("step"), self.hidden("rounds"));
                out.push(IRNode::VarDecl(vec![(s.clone(), None), (e.clone(), None), (st.clone(), Some(Literal::Int(1))), (n.clone(), None)]));
                out.push(assign(&s, start));
                out.push(assign(&e, stop));
                // counting up: (stop - start - 1) / step + 1 rounds, if start < stop; down: the mirror
                let up = if_then(
                    bin(v(&e), Token::Greater, v(&s)),
                    vec![assign(&n, bin(bin(bin(bin(v(&e), Token::Minus, v(&s)), Token::Minus, int(1)), Token::Slash, v(&st)), Token::Plus, int(1)))],
                );
                let down = if_then(
                    bin(v(&s), Token::Greater, v(&e)),
                    vec![assign(&n, bin(bin(bin(bin(v(&s), Token::Minus, v(&e)), Token::Minus, int(1)), Token::Slash, bin(int(0), Token::Minus, v(&st))), Token::Plus, int(1)))],
                );
                match step {
                    None => out.push(up),
                    Some((step, span)) => match is_const_expr(&step).then(|| const_eval(&step)) {
                        Some(Ok(Literal::Int(0))) => {
                            return Err(Diagnostic::error("`range()` can't have a step of 0").label(span, "this is 0").help("count up with a positive step, down with a negative one"));
                        }
                        Some(Ok(Literal::Int(c))) => {
                            out.push(assign(&st, int(c)));
                            out.push(if c > 0 { up } else { down });
                        }
                        _ => {
                            // known only when the program runs: a step of 0 makes no rounds
                            out.push(assign(&st, step));
                            out.push(if_then(bin(v(&st), Token::Greater, int(0)), vec![up]));
                            out.push(if_then(bin(v(&st), Token::Less, int(0)), vec![down]));
                        }
                    },
                }
                Ok((s, st, n))
            }
            Iterable::Rev(inner) => {
                let (s, step, n) = self.lower_iterable(*inner, out)?;
                // start at the last value and go the other way
                out.push(assign(&s, bin(v(&s), Token::Plus, bin(bin(v(&n), Token::Minus, int(1)), Token::Star, v(&step)))));
                out.push(assign(&step, bin(int(0), Token::Minus, v(&step))));
                Ok((s, step, n))
            }
            Iterable::StepBy(inner, by, span) => {
                if let Some(Ok(Literal::Int(c))) = is_const_expr(&by).then(|| const_eval(&by))
                    && c < 1
                {
                    return Err(Diagnostic::error("`step_by()` needs a step of 1 or more").label(span, format!("this is {c}")).help("to count down, use `.rev()`"));
                }
                let (s, step, n) = self.lower_iterable(*inner, out)?;
                let k = self.hidden("by");
                out.push(IRNode::VarDecl(vec![(k.clone(), None)]));
                out.push(assign(&k, by));
                // every k-th value: (rounds - 1) / k + 1 of them; a step below 1 makes no rounds
                out.push(IRNode::If {
                    cond: bin(v(&k), Token::Greater, int(0)),
                    then_branch: vec![
                        if_then(bin(v(&n), Token::Greater, int(0)), vec![assign(&n, bin(bin(bin(v(&n), Token::Minus, int(1)), Token::Slash, v(&k)), Token::Plus, int(1)))]),
                        assign(&step, bin(v(&step), Token::Star, v(&k))),
                    ],
                    else_branch: Some(vec![assign(&n, int(0))]),
                });
                Ok((s, step, n))
            }
        }
    }

    /// `break` / `continue`, optionally with a label: `break 'outer;` or `break outer;`.
    fn parse_break(&mut self) -> PResult<IRNode> {
        let is_break = self.at_keyword("break");
        let word = if is_break { "break" } else { "continue" };
        let span = self.cur_span;
        self.advance();

        let label = match &self.cur_token {
            Token::Label(name) => Some((name.clone(), format!("'{name}"), self.cur_span)),
            // `break outer`: only if a loop around has that label (otherwise it's the next statement)
            Token::Identifier(name) if self.loops.iter().any(|l| l.as_deref() == Some(name.as_str())) => {
                Some((name.clone(), name.clone(), self.cur_span))
            }
            _ => None,
        };
        if label.is_some() {
            self.advance();
        }
        if self.loops.is_empty() {
            return Err(Diagnostic::error(format!("`{word}` outside of a loop")).label(span, format!("can't `{word}` here")));
        }
        let depth = match label {
            None => 0,
            Some((name, written, label_span)) => match self.loops.iter().rev().position(|l| l.as_deref() == Some(name.as_str())) {
                Some(depth) => depth,
                None => {
                    return Err(Diagnostic::error(format!("no loop labelled `{written}` around this `{word}`"))
                        .label(label_span, "unknown label")
                        .help(format!("label the loop to {word}: `{written}: for ... {{ ... }}`")));
                }
            },
        };
        self.optional_semicolon();
        Ok(if is_break { IRNode::Break(depth) } else { IRNode::Continue(depth) })
    }

    // ---------------------------------------------------------------- expressions

    // Precedence, loosest first (C's order; Python's `and`/`or`/`not` and chained comparisons):
    //
    //   ?:          cond ? a : b               right to left
    //   || or
    //   && and
    //   not         Python's: `not a == b` is `not (a == b)`
    //   |  ^  &     can't be mixed with comparisons without parentheses (see `parse_bits`)
    //   == != < <= > >=                        chained like Python: `a < b < c`
    //   << >>
    //   + -
    //   * / %
    //   - ! ~ * &   prefix, and `[i]` after

    /// A whole expression.
    fn parse_logic(&mut self) -> PResult<Expr> {
        let cond = self.parse_or()?;
        if self.cur_token != Token::Question {
            return Ok(cond);
        }
        let question = self.cur_span;
        self.advance(); // `?`
        let then = self.parse_logic()?;
        if self.cur_token != Token::Colon {
            return Err(self.unexpected("`:`").secondary(question, "this `?` needs a `:` and a value for when the condition is false"));
        }
        self.advance(); // `:`
        let otherwise = self.parse_logic()?;
        Ok(Expr::Ternary { cond: Box::new(cond), then: Box::new(then), otherwise: Box::new(otherwise) })
    }

    fn parse_or(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_and()?;
        while self.cur_token == Token::OrOr || self.at_keyword("or") {
            self.advance();
            let rhs = self.parse_and()?;
            expr = bin(expr, Token::OrOr, rhs);
        }
        Ok(expr)
    }

    fn parse_and(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_not()?;
        while self.cur_token == Token::AndAnd || self.at_keyword("and") {
            self.advance();
            let rhs = self.parse_not()?;
            expr = bin(expr, Token::AndAnd, rhs);
        }
        Ok(expr)
    }

    /// Python's `not`, which covers a whole comparison (`!` binds tightly, like in C).
    fn parse_not(&mut self) -> PResult<Expr> {
        if self.at_keyword("not") {
            self.advance();
            let inner = self.parse_not()?;
            return Ok(Expr::Unary { op: Token::Bang, expr: Box::new(inner) });
        }
        Ok(self.parse_bits(0)?.expr)
    }

    /// `|` (level 0), `^` (1) and `&` (2), each binding tighter than the one before.
    ///
    /// Their operands can't be comparisons without parentheses: C reads `a & b == c` as
    /// `a & (b == c)`, Rust and Python as `(a & b) == c`, so Sulfur asks which one is meant.
    fn parse_bits(&mut self, level: usize) -> PResult<Operand> {
        if level == 3 {
            return self.parse_comparison();
        }
        let op = [Token::Pipe, Token::Caret, Token::Ampersand][level].clone();
        let mut left = self.parse_bits(level + 1)?;
        while self.cur_token == op {
            self.advance();
            let right = self.parse_bits(level + 1)?;
            if left.comparison.is_some() || right.comparison.is_some() {
                return Err(self.mixed_bits_and_comparison(&left, &op, &right));
            }
            let span = Span::new(left.span.start, right.span.end);
            left = Operand { expr: bin(left.expr, op.clone(), right.expr), span, comparison: None };
        }
        Ok(left)
    }

    fn mixed_bits_and_comparison(&self, left: &Operand, op: &Token, right: &Operand) -> Diagnostic {
        let text = |from: usize, to: usize| -> String { self.lexer.input[from..to].iter().collect() };
        let whole = Span::new(left.span.start, right.span.end);
        let (cmp, c_reading, other_reading) = match (&left.comparison, &right.comparison) {
            // `x == y & r`: C groups `(x == y) & r`, Rust and Python `x == (y & r)`
            (Some(cmp), _) => (
                cmp,
                format!("({}){}", text(left.span.start, left.span.end), text(left.span.end, whole.end)),
                format!("{}({})", text(whole.start, cmp.last.start), text(cmp.last.start, whole.end)),
            ),
            // `l & x == y`: C groups `l & (x == y)`, Rust and Python `(l & x) == y`
            (None, Some(cmp)) => (
                cmp,
                format!("{}({})", text(whole.start, right.span.start), text(right.span.start, right.span.end)),
                format!("({}){}", text(whole.start, cmp.first.end), text(cmp.first.end, whole.end)),
            ),
            (None, None) => unreachable!("only called when an operand is a comparison"),
        };
        Diagnostic::error(format!("`{}` next to `{}` needs parentheses", op.symbol(), cmp.op.symbol()))
            .label(whole, "C and Rust/Python group this differently")
            .help(format!("write `{other_reading}` (as Rust and Python read it) or `{c_reading}` (as C does)"))
    }

    /// Comparisons. Several in a row are chained, as in Python: `a < b <= c` means `a < b` and
    /// `b <= c`, with `b` evaluated once.
    fn parse_comparison(&mut self) -> PResult<Operand> {
        let start = self.cur_span.start;
        let first = self.parse_shift()?;
        let first_span = Span::new(start, self.prev_end);
        if !is_comparison(&self.cur_token) {
            return Ok(Operand { expr: first, span: first_span, comparison: None });
        }
        let op = self.cur_token.clone();
        let mut operands = vec![first];
        let mut ops = Vec::new();
        let mut last = first_span;
        while is_comparison(&self.cur_token) {
            ops.push(self.cur_token.clone());
            self.advance();
            let operand_start = self.cur_span.start;
            operands.push(self.parse_shift()?);
            last = Span::new(operand_start, self.prev_end);
        }
        let expr = if ops.len() == 1 {
            let right = operands.pop().unwrap();
            bin(operands.pop().unwrap(), ops.pop().unwrap(), right)
        } else {
            Expr::Chain { operands, ops }
        };
        Ok(Operand { expr, span: Span::new(start, self.prev_end), comparison: Some(Comparison { op, first: first_span, last }) })
    }

    fn parse_shift(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_expression()?;
        while matches!(self.cur_token, Token::Shl | Token::Shr) {
            let op = self.cur_token.clone();
            self.advance();
            let rhs = self.parse_expression()?;
            expr = bin(expr, op, rhs);
        }
        Ok(expr)
    }

    fn parse_expression(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_term()?;
        while matches!(self.cur_token, Token::Plus | Token::Minus) {
            let op = self.cur_token.clone();
            self.advance();
            let rhs = self.parse_term()?;
            expr = bin(expr, op, rhs);
        }
        Ok(expr)
    }

    fn parse_term(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_factor()?;
        while matches!(self.cur_token, Token::Star | Token::Slash | Token::Percent) {
            let op = self.cur_token.clone();
            self.advance();
            let rhs = self.parse_factor()?;
            expr = bin(expr, op, rhs);
        }
        Ok(expr)
    }

    /// One operand: a literal, variable, call, `(...)`, `sizeof(...)`, or `&`/`*`/`-` applied to
    /// one, followed by any `[index]`es.
    fn parse_factor(&mut self) -> PResult<Expr> {
        let mut expr = match self.cur_token.clone() {
            Token::Ampersand => {
                self.advance(); // `&`
                let start = self.cur_span.start;
                let inner = self.parse_factor()?;
                if !matches!(inner, Expr::Variable(_) | Expr::Unary { op: Token::Star, .. }) {
                    return Err(Diagnostic::error("can't take the address of this expression")
                        .label(Span::new(start, self.prev_end), "a value, not a place in memory")
                        .help("`&` works on variables (`&x`), elements (`&a[i]`) and dereferences (`&*p`)"));
                }
                Expr::Unary { op: Token::Ampersand, expr: Box::new(inner) }
            }
            Token::Star => {
                self.advance(); // `*`
                let inner = self.parse_factor()?;
                // `*p` or `*(p + ...)`: p is a pointer
                if let Expr::Variable(name) = &inner {
                    self.mark_pointer(name);
                }
                Expr::Unary { op: Token::Star, expr: Box::new(inner) }
            }
            Token::Minus | Token::Bang | Token::Tilde => {
                // -x, !x (logical not), ~x (bitwise not)
                let op = self.cur_token.clone();
                self.advance();
                Expr::Unary { op, expr: Box::new(self.parse_factor()?) }
            }
            Token::NumberLiteral(text) => {
                let span = self.cur_span;
                self.advance();
                Expr::Literal(self.number(&text, span)?)
            }
            Token::StringLiteral(text) => {
                self.advance();
                Expr::Literal(Literal::String(text))
            }
            Token::Identifier(id) if matches!(id.as_str(), "true" | "false" | "True" | "False") => {
                self.advance();
                int(i64::from(id.eq_ignore_ascii_case("true")))
            }
            Token::Identifier(id) if KEYWORDS.contains(&id.as_str()) => {
                let error = self.unexpected("an expression");
                return Err(match id.as_str() {
                    "print" => error.help("`print` is a statement; it can't be part of an expression"),
                    "not" => error.help("`not` applies to a whole condition; inside arithmetic use `!`, e.g. `1 + !x`"),
                    _ => error,
                });
            }
            Token::Identifier(id) => {
                let span = self.cur_span;
                if *self.peek() == Token::LParen {
                    self.parse_call(id, span)?
                } else {
                    let name = self.variable(&id, span);
                    self.advance();
                    Expr::Variable(name)
                }
            }
            Token::LParen => {
                let open = self.cur_span;
                self.advance(); // `(`
                let inner = self.parse_logic()?;
                self.expect_closing(Token::RParen, open, "`)`")?;
                inner
            }
            Token::Sizeof => {
                self.advance(); // `sizeof`
                let open = self.expect(Token::LParen, "`(` after `sizeof`")?;
                let ty = match &self.cur_token {
                    Token::Identifier(id) if id == "int" => Type::Int,
                    Token::Identifier(id) if id == "float" => Type::Float,
                    Token::Identifier(id) if id == "string" => Type::String,
                    _ => {
                        return Err(self.unexpected("a type").help("`sizeof` takes `int`, `float` or `string`"));
                    }
                };
                self.advance(); // the type
                self.expect_closing(Token::RParen, open, "`)`")?;
                Expr::Sizeof(ty)
            }
            _ => return Err(self.unexpected("an expression")),
        };

        // zero or more `[index]`s: a[i] is *(a + i)
        while self.cur_token == Token::LBracket {
            let open = self.cur_span;
            self.advance(); // `[`
            let index = self.parse_logic()?;
            self.expect_closing(Token::RBracket, open, "`]`")?;
            expr = Expr::Unary { op: Token::Star, expr: Box::new(bin(expr, Token::Plus, index)) };
        }
        Ok(expr)
    }

    /// `name(args)`; the current token is the name and the next one `(`.
    fn parse_call(&mut self, name: String, name_span: Span) -> PResult<Expr> {
        self.advance(); // the name
        let open = self.cur_span;
        self.advance(); // `(`
        let mut args = Vec::new();
        if self.cur_token != Token::RParen {
            loop {
                args.push(self.parse_logic()?);
                if self.cur_token == Token::Comma {
                    self.advance();
                    continue;
                }
                break;
            }
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        self.calls.push(CallSite { name: name.clone(), args: args.len(), span: Span::new(name_span.start, self.prev_end) });
        Ok(Expr::Call { name, args })
    }

    /// A number literal. Ints are 32-bit (`2147483648` is allowed so `-2147483648` can be written).
    fn number(&mut self, text: &str, span: Span) -> PResult<Literal> {
        if text.contains('.') {
            self.floats.push(span);
            return Ok(Literal::Float(text.parse().unwrap_or(0.0)));
        }
        match text.parse::<u64>() {
            Ok(n) if n <= 2_147_483_648 => Ok(Literal::Int(n as i64)),
            _ => Err(Diagnostic::error(format!("the number `{text}` is too big for an `int`"))
                .label(span, "doesn't fit in 32 bits")
                .note("an `int` holds -2147483648 to 2147483647")),
        }
    }
}

fn int(value: i64) -> Expr {
    Expr::Literal(Literal::Int(value))
}

fn bin(left: Expr, op: Token, right: Expr) -> Expr {
    Expr::Binary { left: Box::new(left), op, right: Box::new(right) }
}

fn assign(name: &str, value: Expr) -> IRNode {
    IRNode::Assign { name: name.to_string(), value }
}

fn if_then(cond: Expr, then_branch: Vec<IRNode>) -> IRNode {
    IRNode::If { cond, then_branch, else_branch: None }
}

/// `print`'s format string must have a value for each `{}` (or `%d`/`%f`/`%s`).
fn check_format(text: &str, span: Span, values: usize) -> PResult<()> {
    let braces = text.matches("{}").count();
    let (placeholders, kind) = if braces > 0 {
        (braces, "`{}`")
    } else if text.contains('%') {
        (text.matches("%d").count() + text.matches("%f").count() + text.matches("%s").count(), "`%`")
    } else {
        return Ok(()); // plain text: any values are printed after it
    };
    if placeholders == values {
        return Ok(());
    }
    let error = Diagnostic::error(format!(
        "`print` has {} {kind} placeholder{} but {} {}",
        placeholders,
        if placeholders == 1 { "" } else { "s" },
        if values == 0 { "no".to_string() } else { values.to_string() },
        if values == 1 { "value" } else { "values" },
    ))
    .label(span, format!("{} placeholder{}", placeholders, if placeholders == 1 { "" } else { "s" }));
    Err(if values > placeholders {
        error.help(format!("add a {kind} for each value, or remove the extra values"))
    } else {
        error.help(format!("give a value for each {kind}"))
    })
}

fn float_error(span: Span) -> Diagnostic {
    Diagnostic::error("floating-point arithmetic isn't supported yet")
        .label(span, "a float can't be used here yet")
        .help("for now a float can be stored with `let` (`let f = 1.5;`) and printed (`print(f);`)")
}

fn type_name(ty: &Type) -> String {
    match ty {
        Type::Int => "int".to_string(),
        Type::Float => "float".to_string(),
        Type::String => "string".to_string(),
        Type::Void => "void".to_string(),
        Type::Pointer(inner) => format!("*{}", type_name(inner)),
    }
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// The candidate closest to `name` (a likely typo), if any is close enough.
fn closest<'a>(name: &str, candidates: &'a [String]) -> Option<&'a str> {
    let limit = (name.chars().count() / 3).max(1);
    candidates
        .iter()
        .filter(|c| c.as_str() != name)
        .map(|c| (edit_distance(&name.to_lowercase(), &c.to_lowercase()), c))
        .filter(|(distance, _)| *distance <= limit)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, c)| c.as_str())
}

/// Levenshtein distance: single-character insertions, deletions and substitutions.
fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut current = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let substitution = previous[j - 1] + usize::from(a[i - 1] != b[j - 1]);
            current[j] = substitution.min(previous[j] + 1).min(current[j - 1] + 1);
        }
        previous = current;
    }
    previous[b.len()]
}

// ---------------------------------------------------------------- constant folding

enum ConstError {
    /// can't be computed now (e.g. it reads a variable): computed at run time instead
    NotConstant,
    DivideByZero,
    String,
}

/// `let` initialisers made only of literals are computed by the compiler.
fn is_const_expr(expr: &Expr) -> bool {
    match expr {
        Expr::Literal(_) => true,
        Expr::Unary { op: Token::Minus | Token::Bang | Token::Tilde, expr } => is_const_expr(expr),
        Expr::Binary { left, right, .. } => is_const_expr(left) && is_const_expr(right),
        Expr::Ternary { cond, then, otherwise } => is_const_expr(cond) && is_const_expr(then) && is_const_expr(otherwise),
        Expr::Chain { operands, .. } => operands.iter().all(is_const_expr),
        _ => false,
    }
}

/// Compute a constant expression the way the generated code would: ints are 32-bit and wrap.
fn const_eval(expr: &Expr) -> Result<Literal, ConstError> {
    match expr {
        Expr::Literal(lit) => Ok(lit.clone()),
        Expr::Unary { op: Token::Minus, expr } => match const_eval(expr)? {
            Literal::Int(i) => Ok(Literal::Int((i as i32).wrapping_neg() as i64)),
            Literal::Float(f) => Ok(Literal::Float(-f)),
            Literal::String(_) => Err(ConstError::String),
        },
        Expr::Unary { op: Token::Bang, expr } => match const_eval(expr)? {
            Literal::Int(i) => Ok(Literal::Int(i64::from(i as i32 == 0))),
            Literal::Float(f) => Ok(Literal::Int(i64::from(f == 0.0))),
            Literal::String(_) => Err(ConstError::String),
        },
        Expr::Unary { op: Token::Tilde, expr } => match const_eval(expr)? {
            Literal::Int(i) => Ok(Literal::Int(!(i as i32) as i64)),
            Literal::Float(_) => Err(ConstError::NotConstant),
            Literal::String(_) => Err(ConstError::String),
        },
        Expr::Ternary { cond, then, otherwise } => {
            if is_true(&const_eval(cond)?)? { const_eval(then) } else { const_eval(otherwise) }
        }
        Expr::Chain { operands, ops } => {
            let mut left = const_eval(&operands[0])?;
            for (op, operand) in ops.iter().zip(&operands[1..]) {
                let right = const_eval(operand)?;
                if !is_true(&compare(&left, op, &right)?)? {
                    return Ok(Literal::Int(0));
                }
                left = right;
            }
            Ok(Literal::Int(1))
        }
        Expr::Binary { left, op, right } => compare(&const_eval(left)?, op, &const_eval(right)?),
        _ => Err(ConstError::NotConstant),
    }
}

/// `left op right` for two constants.
fn compare(left: &Literal, op: &Token, right: &Literal) -> Result<Literal, ConstError> {
    match (left, right) {
        (Literal::String(_), _) | (_, Literal::String(_)) => Err(ConstError::String),
        (Literal::Int(a), Literal::Int(b)) => int_op(*a as i32, op, *b as i32).map(|v| Literal::Int(v as i64)),
        (a, b) => float_op(as_f64(a), op, as_f64(b)),
    }
}

fn is_true(lit: &Literal) -> Result<bool, ConstError> {
    match lit {
        Literal::Int(i) => Ok(*i as i32 != 0),
        Literal::Float(f) => Ok(*f != 0.0),
        Literal::String(_) => Err(ConstError::String),
    }
}

fn as_f64(lit: &Literal) -> f64 {
    match lit {
        Literal::Int(i) => *i as f64,
        Literal::Float(f) => *f,
        Literal::String(_) => 0.0,
    }
}

fn int_op(a: i32, op: &Token, b: i32) -> Result<i32, ConstError> {
    Ok(match op {
        Token::Plus => a.wrapping_add(b),
        Token::Minus => a.wrapping_sub(b),
        Token::Star => a.wrapping_mul(b),
        Token::Slash | Token::Percent if b == 0 => return Err(ConstError::DivideByZero),
        Token::Slash => a.wrapping_div(b),
        Token::Percent => a.wrapping_rem(b),
        Token::Ampersand => a & b,
        Token::Pipe => a | b,
        Token::Caret => a ^ b,
        // like x86, the count is taken modulo 32
        Token::Shl => a.wrapping_shl(b as u32),
        Token::Shr => a.wrapping_shr(b as u32),
        Token::AndAnd => (a != 0 && b != 0) as i32,
        Token::OrOr => (a != 0 || b != 0) as i32,
        Token::Less => (a < b) as i32,
        Token::LessEqual => (a <= b) as i32,
        Token::Greater => (a > b) as i32,
        Token::GreaterEqual => (a >= b) as i32,
        Token::EqualEqual => (a == b) as i32,
        Token::BangEqual => (a != b) as i32,
        _ => return Err(ConstError::NotConstant),
    })
}

fn float_op(a: f64, op: &Token, b: f64) -> Result<Literal, ConstError> {
    Ok(match op {
        Token::Plus => Literal::Float(a + b),
        Token::Minus => Literal::Float(a - b),
        Token::Star => Literal::Float(a * b),
        Token::Slash | Token::Percent if b == 0.0 => return Err(ConstError::DivideByZero),
        Token::Slash => Literal::Float(a / b),
        Token::Percent => Literal::Float(a % b),
        Token::Ampersand => Literal::Int((a as i64) & (b as i64)),
        Token::Pipe => Literal::Int((a as i64) | (b as i64)),
        Token::AndAnd => Literal::Int((a != 0.0 && b != 0.0) as i64),
        Token::OrOr => Literal::Int((a != 0.0 || b != 0.0) as i64),
        Token::Less => Literal::Int((a < b) as i64),
        Token::LessEqual => Literal::Int((a <= b) as i64),
        Token::Greater => Literal::Int((a > b) as i64),
        Token::GreaterEqual => Literal::Int((a >= b) as i64),
        Token::EqualEqual => Literal::Int((a == b) as i64),
        Token::BangEqual => Literal::Int((a != b) as i64),
        _ => return Err(ConstError::NotConstant),
    })
}
