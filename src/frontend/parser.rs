//! Parser: tokens -> IR, checking names, calls and `print` formats on the way.
//!
//! Every problem becomes a [`Diagnostic`] pointing at the source. After an error the parser skips
//! to the next statement (or function) and carries on, so one run reports every mistake it can.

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

/// Words that start definitions and statements; they can't name variables or functions.
const KEYWORDS: &[&str] = &["fn", "let", "if", "else", "while", "return", "print"];

/// Where statements start: after an error the parser skips ahead to one of these.
const STATEMENT_STARTS: &[&str] = &["fn", "let", "if", "while", "return", "print"];

/// A call, kept until every function is known so its argument count can be checked.
#[derive(Debug, Clone)]
struct CallSite {
    name: String,
    args: usize,
    span: Span,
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
    /// every variable (by scoped name) and where it was declared
    declared_at: HashMap<String, Span>,
    /// each function's variables as written, and where: for "a variable with a similar name exists"
    locals: HashMap<String, Vec<(String, Span)>>,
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
            declared_at: HashMap::new(),
            locals: HashMap::new(),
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
        Diagnostic::error(format!("expected {expected}, found {found}")).label(self.cur_span, label)
    }

    /// A missing `;` (or `,`): pointed at right after the previous token, where it goes.
    fn missing_separator(&self, expected: &str) -> Diagnostic {
        if self.cur_token == Token::Invalid {
            return Diagnostic::silent();
        }
        let here = if expected == "`;`" { "add `;` here".to_string() } else { format!("expected {expected}") };
        let error = Diagnostic::error(format!("expected {expected}, found {}", self.cur_token.describe())).label(Span::at(self.prev_end), here);
        if self.cur_token == Token::EOF { error } else { error.secondary(self.cur_span, "unexpected here") }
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

    // ---------------------------------------------------------------- names

    /// The IR name of a variable of the current function: `x` in `main` is `main_x_var`.
    fn scoped(&self, base: &str) -> String {
        match self.current_func {
            Some(ref func_name) => format!("{}_{}{}", func_name, base, VAR_NAME_EXTENSION),
            None => format!("{}{}", base, VAR_NAME_EXTENSION),
        }
    }

    fn declare(&mut self, source: &str, span: Span) {
        let name = self.scoped(source);
        self.declared_at.insert(name, span);
        let func = self.current_func.clone().unwrap_or_default();
        self.locals.entry(func).or_default().push((source.to_string(), span));
    }

    /// A use of variable `source` (as written): its IR name. Names that aren't declared (yet)
    /// are reported once the whole file is read, when it's known whether they come later, are
    /// functions or are typos (see `check_undeclared`); parsing goes on meanwhile.
    fn variable(&mut self, source: &str, span: Span) -> String {
        let name = self.scoped(source);
        if !self.declared_at.contains_key(&name) {
            self.undeclared.push((self.current_func.clone().unwrap_or_default(), source.to_string(), span));
        }
        name
    }

    fn check_undeclared(&mut self) {
        for (func, source, span) in std::mem::take(&mut self.undeclared) {
            let name = format!("{func}_{source}{VAR_NAME_EXTENSION}");
            let error = match self.declared_at.get(&name) {
                Some(&declared) if declared.start > span.start => Diagnostic::error(format!("`{source}` is used before it's declared"))
                    .label(span, "used here")
                    .secondary(declared, "declared here, later")
                    .help("move the `let` above the first use"),
                Some(&declared) => Diagnostic::error(format!("`{source}` can't be used in its own initial value"))
                    .label(span, "used here")
                    .secondary(declared, "while declaring it here")
                    .help(format!("give `{source}` a value that doesn't use it, then change it: `{source} = {source} + ...;`")),
                None => {
                    let error = Diagnostic::error(format!("cannot find variable `{source}` in this scope")).label(span, "not found in this scope");
                    // names declared before this use, in this function
                    let earlier: Vec<String> = self.locals.get(&func).into_iter().flatten()
                        .filter(|(_, at)| at.start < span.start)
                        .map(|(n, _)| n.clone())
                        .collect();
                    if self.functions.contains_key(&source) {
                        error.help(format!("`{source}` is a function; call it with `{source}(...)`"))
                    } else if let Some(similar) = closest(&source, &earlier) {
                        error.help(format!("a variable with a similar name exists: `{similar}`"))
                    } else {
                        error.help(format!("declare it first: `let {source} = ...;`"))
                    }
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
        let body = self.parse_block(open)?;
        self.current_func = None;
        Ok(IRNode::Function { name, params, return_type, body })
    }

    /// The statements of a block whose `{` (at `open`) was just read, up to and including its `}`.
    /// A statement with an error is reported and skipped, and the rest of the block still checked.
    fn parse_block(&mut self, open: Span) -> PResult<Vec<IRNode>> {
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
        Err(if self.cur_token == Token::Assign {
            error.help("to compare two values, use `==`")
        } else {
            error.help("a block needs braces, even for one statement: `if x > 0 { ... }`")
        })
    }

    // ---------------------------------------------------------------- statements

    fn parse_statement(&mut self) -> PResult<Vec<IRNode>> {
        let word = match &self.cur_token {
            Token::SemiColon => {
                self.advance(); // an empty statement
                return Ok(Vec::new());
            }
            Token::Identifier(id) => id.clone(),
            _ => String::new(),
        };
        match word.as_str() {
            "let" => self.parse_let(),
            "print" => Ok(vec![self.parse_print()?]),
            "while" => Ok(vec![self.parse_while()?]),
            "if" => Ok(vec![self.parse_if()?]),
            "return" => Ok(vec![self.parse_return()?]),
            "else" => Err(Diagnostic::error("`else` without an `if`").label(self.cur_span, "this `else` doesn't follow an `if` block")),
            "for" | "break" | "continue" if !self.peek_is_assignment() => Err(self.not_supported_yet(&word)),
            _ => self.parse_expression_statement(),
        }
    }

    fn peek_is_assignment(&mut self) -> bool {
        matches!(
            self.peek(),
            Token::Assign | Token::PlusAssign | Token::MinusAssign | Token::StarAssign | Token::SlashAssign | Token::PercentAssign
        )
    }

    fn not_supported_yet(&self, word: &str) -> Diagnostic {
        let (what, instead) = match word {
            "for" => ("`for` loops aren't", "use a `while` loop for now"),
            "break" => ("`break` isn't", "end the loop through its condition, or `return` from the function"),
            _ => ("`continue` isn't", "put the rest of the loop body in an `if`"),
        };
        Diagnostic::error(format!("{what} supported yet")).label(self.cur_span, "not supported yet").help(instead)
    }

    /// `x = ...`, `x += ...`, `*p = ...`, `a[i] = ...`, or a function call.
    fn parse_expression_statement(&mut self) -> PResult<Vec<IRNode>> {
        let start = self.cur_span.start;
        let target = self.parse_logic()?;
        let target_span = Span::new(start, self.prev_end);
        let operator = match self.cur_token {
            Token::Assign => None,
            Token::PlusAssign => Some(Token::Plus),
            Token::MinusAssign => Some(Token::Minus),
            Token::StarAssign => Some(Token::Star),
            Token::SlashAssign => Some(Token::Slash),
            Token::PercentAssign => Some(Token::Percent),
            _ => {
                return match target {
                    Expr::Call { name, args } => {
                        self.optional_semicolon();
                        Ok(vec![IRNode::Call { name, args }])
                    }
                    _ if matches!(self.cur_token, Token::SemiColon | Token::RBrace | Token::EOF) => Err(Diagnostic::error("this value isn't used")
                        .label(target_span, "computed, then thrown away")
                        .help("assign it (`x = ...;`), print it (`print(...);`) or remove it")),
                    _ => Err(self.unexpected("`=`")),
                };
            }
        };
        if !matches!(target, Expr::Variable(_) | Expr::Unary { op: Token::Star, .. }) {
            return Err(Diagnostic::error("can't assign to this expression")
                .label(target_span, "not a variable or a place in memory")
                .help("assign to a variable (`x = ...`), through a pointer (`*p = ...`) or to an element (`a[i] = ...`)"));
        }
        self.advance(); // the `=` or `+=`, ...
        let value = self.parse_logic()?;
        self.optional_semicolon();

        let plain = operator.is_none();
        let value = match operator {
            None => value,
            Some(op) => Expr::Binary { left: Box::new(target.clone()), op, right: Box::new(value) },
        };
        Ok(vec![match target {
            Expr::Variable(name) => {
                if plain {
                    self.maybe_mark_pointer(&name, &value);
                }
                IRNode::Assign { name, value }
            }
            _ => IRNode::Store { dst: target, value },
        }])
    }

    fn parse_let(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `let`
        let mut declarations = Vec::new();
        let mut init_stmts = Vec::new();

        loop {
            let (source, span) = self.identifier("a variable name")?;
            let name = self.scoped(&source);
            if let Some(&first) = self.declared_at.get(&name) {
                let func = self.current_func.clone().unwrap_or_default();
                return Err(Diagnostic::error(format!("`{source}` is already declared in `{func}`"))
                    .label(span, "declared again here")
                    .secondary(first, "first declared here")
                    .help(format!("to change its value, assign it: `{source} = ...;`")));
            }

            let mut value = None;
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
                self.maybe_mark_pointer(&name, &expr);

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
                    Some(Err(ConstError::NotConstant)) | None => {
                        init_stmts.push(IRNode::Assign { name: name.clone(), value: expr });
                    }
                }
            }
            self.declare(&source, span);
            declarations.push((name, value));

            match self.cur_token {
                Token::Comma => self.advance(),
                Token::SemiColon => {
                    self.advance();
                    break;
                }
                _ => return Err(self.missing_separator("`;`")),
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

    fn parse_while(&mut self) -> PResult<IRNode> {
        self.advance(); // `while`
        let cond = self.parse_logic()?;
        let open = self.block_start("the `while` condition")?;
        let body = self.parse_block(open)?;
        Ok(IRNode::While { cond, body })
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

    // ---------------------------------------------------------------- expressions

    fn parse_logic(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_bitwise()?;
        while matches!(self.cur_token, Token::AndAnd | Token::OrOr) {
            let op = self.cur_token.clone();
            self.advance();
            let rhs = self.parse_bitwise()?;
            expr = Expr::Binary { left: Box::new(expr), op, right: Box::new(rhs) };
        }
        Ok(expr)
    }

    fn parse_bitwise(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_comparison()?;
        while matches!(self.cur_token, Token::Ampersand | Token::Pipe) {
            let op = self.cur_token.clone();
            self.advance();
            let rhs = self.parse_comparison()?;
            expr = Expr::Binary { left: Box::new(expr), op, right: Box::new(rhs) };
        }
        Ok(expr)
    }

    fn parse_comparison(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_expression()?;
        while matches!(
            self.cur_token,
            Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual
        ) {
            let op = self.cur_token.clone();
            self.advance();
            let rhs = self.parse_expression()?;
            expr = Expr::Binary { left: Box::new(expr), op, right: Box::new(rhs) };
        }
        Ok(expr)
    }

    fn parse_expression(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_term()?;
        while matches!(self.cur_token, Token::Plus | Token::Minus) {
            let op = self.cur_token.clone();
            self.advance();
            let rhs = self.parse_term()?;
            expr = Expr::Binary { left: Box::new(expr), op, right: Box::new(rhs) };
        }
        Ok(expr)
    }

    fn parse_term(&mut self) -> PResult<Expr> {
        let mut expr = self.parse_factor()?;
        while matches!(self.cur_token, Token::Star | Token::Slash | Token::Percent) {
            let op = self.cur_token.clone();
            self.advance();
            let rhs = self.parse_factor()?;
            expr = Expr::Binary { left: Box::new(expr), op, right: Box::new(rhs) };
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
            Token::Minus => {
                self.advance(); // `-`
                Expr::Unary { op: Token::Minus, expr: Box::new(self.parse_factor()?) }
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
            Token::Identifier(id) if KEYWORDS.contains(&id.as_str()) => {
                let error = self.unexpected("an expression");
                return Err(if id == "print" { error.help("`print` is a statement; it can't be part of an expression") } else { error });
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
            expr = Expr::Unary {
                op: Token::Star,
                expr: Box::new(Expr::Binary { left: Box::new(expr), op: Token::Plus, right: Box::new(index) }),
            };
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
        Expr::Unary { op: Token::Minus, expr } => is_const_expr(expr),
        Expr::Binary { left, right, .. } => is_const_expr(left) && is_const_expr(right),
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
        Expr::Binary { left, op, right } => match (const_eval(left)?, const_eval(right)?) {
            (Literal::String(_), _) | (_, Literal::String(_)) => Err(ConstError::String),
            (Literal::Int(a), Literal::Int(b)) => int_op(a as i32, op, b as i32).map(|v| Literal::Int(v as i64)),
            (a, b) => float_op(as_f64(&a), op, as_f64(&b)),
        },
        _ => Err(ConstError::NotConstant),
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
        _ => return Err(ConstError::NotConstant),
    })
}
