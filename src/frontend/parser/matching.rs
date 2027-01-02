//! `match` and `switch`: one of several blocks runs, chosen by a value.
//!
//! - Rust: `match x { 1 => a(), 2 | 3 => b(), n if n > 9 => c(n), _ => d() }`
//! - Python: `match x:` with indented `case 1:`, `case 2 | 3:`, `case n if n > 9:`, `case _:`
//! - C, C++, Java, JavaScript: `switch (x) { case 1: ...; break; case 2: case 3: ...; default: ... }`,
//!   where a case without `break` falls into the next one; Java's `case A, B -> ...;` doesn't
//! - Go: `switch x { case 1, 2: ... default: ... }` (no parentheses, no falling through)
//! - Kotlin: `when (x) { 1 -> ...; 2, 3 -> ...; in 4..9 -> ...; else -> ... }`
//!
//! A case's pattern is a value (`1`, `'a'`, `"yes"`, `Color::Red`), a range (`1..=9`, C's
//! `1 ... 9`), several of those (`1 | 2`), `_` for anything, a name for whatever the value is
//! (`n`, `n @ 1..=9`, Python's `1 | 2 as n`), an enum's value with its data (`Circle(r)`,
//! `Rect { w, h }`), a struct (`Point { x: 0, y }`, `Point(x=0, y=y)`) or an array
//! (`[first, _, last]`), each part of which is a pattern again; and a case can have a condition
//! (`n if n > 9`).
//!
//! All of it becomes what the rest of the compiler knows already: the value is kept in a hidden
//! variable, each pattern is a condition on it (and assignments to the names it binds), and the
//! cases are an `if` chain. C's `switch` is a loop that runs once, so that `break` leaves it: its
//! cases are a chain too when each ends by leaving; when one falls into the next, the case to
//! start at is found first (a number), and each case runs if it's at or after that one.

use crate::frontend::names::Name;
use super::*;
use crate::frontend::structs;

/// The label of the loop a C `switch` is made of: `break` leaves it, `continue` looks past it.
pub(super) const SWITCH: &str = "#switch";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Style {
    Rust,
    Python,
    /// C's: values after `case`, bodies that fall through
    C,
    Go,
    Kotlin,
}

impl Style {
    /// Whether a name in a pattern stands for the value (Rust, Python), not for a variable's own.
    fn binds(self) -> bool {
        matches!(self, Style::Rust | Style::Python)
    }
}

/// A pattern, as conditions and assignments: `cond` is whether the value fits (always, if
/// none), `binds` what gives the names in it their values, `covers` the enum values it takes
/// whole (for checking that a `match` leaves none out), and `all` whether it takes anything.
#[derive(Debug, Default)]
struct Pat {
    cond: Option<Expr>,
    binds: Vec<(Name, Expr)>,
    covers: Vec<Name>,
    all: bool,
}

impl Pat {
    fn anything() -> Pat {
        Pat { all: true, ..Pat::default() }
    }

    fn when(cond: Expr) -> Pat {
        Pat { cond: Some(cond), ..Pat::default() }
    }

    /// This pattern and `other`, both fitting (a pattern's parts).
    fn and(mut self, other: Pat) -> Pat {
        self.cond = match (self.cond, other.cond) {
            (Some(a), Some(b)) => Some(bin(a, Token::AndAnd, b)),
            (a, b) => a.or(b),
        };
        self.binds.extend(other.binds);
        self
    }
}

/// One case: when it's taken, what it binds, its own condition, and what it runs.
struct Arm {
    cond: Option<Expr>,
    binds: Vec<IRNode>,
    guard: Option<Expr>,
    body: Vec<IRNode>,
}

fn not(e: Expr) -> Expr {
    bin(e, Token::EqualEqual, int(0))
}

/// The statements giving a pattern's names their values.
fn bound(binds: Vec<(Name, Expr)>) -> Vec<IRNode> {
    binds.into_iter().flat_map(|(var, value)| [IRNode::VarDecl(vec![local(&var, None)]), assign(&var, value)]).collect()
}

/// `e` with a pattern's names standing for their values in it.
fn binding(binds: &[(Name, Expr)], e: Expr) -> Expr {
    binds.iter().rev().fold(e, |body, (var, value)| Expr::Bind { name: var.clone(), value: Part::new(value.clone()), body: Part::new(body) })
}

/// One case of a `match` used as a value: when it's taken, its names, its own condition, the
/// statements before its value (a block's), and its value.
struct ValueArm {
    cond: Option<Expr>,
    binds: Vec<(Name, Expr)>,
    guard: Option<Expr>,
    before: Vec<IRNode>,
    value: Expr,
}

/// Whether `body` ends by leaving: `break`, `continue` or `return`.
fn leaves(body: &[IRNode]) -> bool {
    matches!(body.last(), Some(IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(_)))
}

impl Parser {
    /// The pattern of `if let`, `while let` or `let ... else`, for the value kept in `subject`:
    /// Rust's (`Some(x)`, `Circle(r)`, any pattern), or Swift's `x` alone, which takes what an
    /// optional holds.
    fn let_pattern(&mut self, subject: &Expr) -> PResult<Pat> {
        if let Token::Identifier(name) = self.cur_token.clone()
            && *self.peek() == Token::Assign
            && self.bare_variant(&name).is_none()
            && !matches!(name.as_str(), "None" | "null" | "nil" | "_")
        {
            let span = self.cur_span;
            self.advance();
            let mut pat = Pat::when(Expr::Field { base: Part::new(subject.clone()), field: structs::variant_test(structs::SOME).into() });
            pat.binds = self.bind(&name, span, Expr::Field { base: Part::new(subject.clone()), field: structs::VALUE.into() });
            return Ok(pat);
        }
        self.patterns(subject, Style::Rust)
    }

    /// Whether `if let` / `while let` follows the keyword here (Swift's `if var` too).
    pub(super) fn let_follows(&mut self) -> bool {
        matches!(self.peek(), Token::Identifier(w) if matches!(w.as_str(), "let" | "var")) && !matches!(self.peek_nth(1), Token::Assign | Token::SemiColon)
    }

    /// `if let Some(x) = opt { ... } else { ... }` (Rust), `if let x = opt { ... }` (Swift): the
    /// block runs if the value fits the pattern, with the pattern's names. The current token is `if`.
    pub(super) fn parse_if_let(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `if`
        self.advance(); // `let`
        self.push_scope();
        let parsed = self.if_let_in_scope();
        self.pop_scope(self.prev_end);
        parsed
    }

    fn if_let_in_scope(&mut self) -> PResult<Vec<IRNode>> {
        let last = std::mem::take(&mut self.last);
        let kept = self.hidden("on");
        let subject = Expr::Variable(kept.as_str().into());
        let pat = self.let_pattern(&subject)?;
        self.expect(Token::Assign, "`=` and the value to look at")?;
        let value = self.parse_logic()?;
        let open = self.block_start("the value")?;
        self.flows.push(Flow::If);
        self.last = last;
        let then_branch = self.parse_block(open);
        let else_branch = if then_branch.is_ok() && (self.at_keyword("else") || self.at_keyword("elif")) {
            if self.at_keyword("else") {
                self.advance();
            }
            self.flows.push(Flow::Else);
            self.last = last;
            if self.at_keyword("if") && self.let_follows() {
                self.parse_if_let().map(Some)
            } else if self.at_keyword("if") || self.at_keyword("elif") {
                self.parse_if().map(Some)
            } else {
                self.block_start("`else`").and_then(|open| self.parse_block(open)).map(Some)
            }
        } else {
            Ok(None)
        };
        self.flows.push(Flow::EndIf);
        let mut body = bound(pat.binds);
        body.extend(then_branch?);
        let taken = match pat.cond {
            Some(cond) => IRNode::If { cond, then_branch: body, else_branch: else_branch? },
            None => IRNode::If { cond: int(1), then_branch: body, else_branch: else_branch? },
        };
        Ok(vec![IRNode::VarDecl(vec![local(&kept, None)]), assign(&kept, value), taken])
    }

    /// `while let Some(x) = next() { ... }`: around again for as long as the value fits the
    /// pattern. The current token is `while`.
    pub(super) fn parse_while_let(&mut self, label: Option<Name>) -> PResult<Vec<IRNode>> {
        self.advance(); // `while`
        self.advance(); // `let`
        self.push_scope();
        let parsed = self.while_let_in_scope(label);
        self.pop_scope(self.prev_end);
        parsed
    }

    fn while_let_in_scope(&mut self, label: Option<Name>) -> PResult<Vec<IRNode>> {
        let kept = self.hidden("on");
        let subject = Expr::Variable(kept.as_str().into());
        let pat = self.let_pattern(&subject)?;
        self.expect(Token::Assign, "`=` and the value to look at")?;
        let value = self.parse_logic()?;
        let body = self.loop_body("the value", label)?;
        let mut taken = bound(pat.binds);
        taken.extend(body);
        let round = vec![
            IRNode::VarDecl(vec![local(&kept, None)]),
            assign(&kept, value),
            IRNode::If { cond: pat.cond.unwrap_or(int(1)), then_branch: taken, else_branch: Some(vec![IRNode::Break(0)]) },
        ];
        Ok(vec![IRNode::Loop { cond: None, body: round, step: Vec::new() }])
    }

    /// Whether Rust's `let Some(x) = opt else { ... };` starts here (a pattern that may not fit,
    /// after `let`), or Swift's `guard let x = opt else { ... }`.
    pub(super) fn at_let_else(&mut self) -> bool {
        if self.at_keyword("guard") {
            return matches!(self.peek(), Token::Identifier(w) if matches!(w.as_str(), "let" | "var"));
        }
        if !self.at_keyword("let") {
            return false;
        }
        match self.peek().clone() {
            Token::Identifier(name) if name == "Some" => *self.peek_nth(1) == Token::LParen,
            Token::Identifier(name) if self.enum_type(&name).is_some() && self.lookup(&name).is_none() => matches!(self.peek_nth(1), Token::ColonColon | Token::Dot),
            // (`let Point { x, y } = p;`: a struct's, which always fits)
            Token::Identifier(name) if *self.peek_nth(1) == Token::LBrace && self.struct_named(&name) => true,
            Token::Identifier(name) => self.bare_variant(&name).is_some() && matches!(self.peek_nth(1), Token::LParen | Token::LBrace),
            _ => false,
        }
    }

    /// `let Some(x) = opt else { return; };`, `guard let x = opt else { return }`: the names
    /// are the value's from here on; if it doesn't fit, the `else` block runs, and must leave.
    pub(super) fn parse_let_else(&mut self) -> PResult<Vec<IRNode>> {
        let start = self.cur_span;
        if self.at_keyword("guard") {
            self.advance();
        }
        self.advance(); // `let`
        let kept = self.hidden("on");
        let subject = Expr::Variable(kept.as_str().into());
        let pat = self.let_pattern(&subject)?;
        self.expect(Token::Assign, "`=` and the value to look at")?;
        let value = self.parse_logic()?;
        if !self.at_keyword("else") && pat.cond.is_none() {
            self.optional_semicolon();
            let mut out = vec![IRNode::VarDecl(vec![local(&kept, None)]), assign(&kept, value)];
            out.extend(bound(pat.binds));
            return Ok(out);
        }
        if !self.at_keyword("else") {
            return Err(self.unexpected("`else`").help("say what to do when the value doesn't fit: `let Some(x) = opt else { return; };`"));
        }
        self.advance();
        let open = self.block_start("`else`")?;
        self.flows.push(Flow::If);
        let otherwise = self.parse_block(open);
        self.flows.push(Flow::EndIf);
        let otherwise = otherwise?;
        self.optional_semicolon();
        if !leaves(&otherwise) {
            return Err(Diagnostic::error("this `else` has to leave")
                .label(Span::new(start.start, self.prev_end), "the names after it need a value that fits")
                .help("end the block with `return`, `break` or `continue`"));
        }
        let mut out = vec![IRNode::VarDecl(vec![local(&kept, None)]), assign(&kept, value)];
        if let Some(cond) = pat.cond {
            out.push(IRNode::If { cond: not(cond), then_branch: otherwise, else_branch: None });
        }
        out.extend(bound(pat.binds));
        Ok(out)
    }

    /// Whether a `match`, `switch` or `when` starts here (and isn't a variable of that name).
    pub(super) fn at_match(&mut self) -> bool {
        let Token::Identifier(word) = self.cur_token.clone() else { return false };
        if !matches!(word.as_str(), "match" | "switch" | "when") || self.lookup(&word).is_some() {
            return false;
        }
        !matches!(self.peek(), Token::Assign | Token::Dot | Token::SemiColon | Token::Comma | Token::RParen | Token::PlusAssign | Token::LBracket)
    }

    /// `match x { ... }`, `switch (x) { ... }` and the rest (see the top of this file), as a
    /// statement; the current token is the keyword.
    pub(super) fn parse_match(&mut self) -> PResult<Vec<IRNode>> {
        let last = std::mem::take(&mut self.last);
        let (style, subject, kept, span) = self.match_head()?;
        // the value is worked out once
        let mut out = Vec::new();
        if let Some((kept, value)) = kept {
            out.push(IRNode::VarDecl(vec![local(&kept, None)]));
            out.push(assign(&kept, value));
        }
        match style {
            Style::C | Style::Go => out.extend(self.switch_body(&subject, style)?),
            _ => {
                let (arms, covers, all) = self.match_arms(&subject, style, last)?;
                if style != Style::Kotlin {
                    self.checks.push(Check::Covers { subject: subject.clone(), span, variants: covers, all });
                }
                out.extend(self.arms_chain(arms, style != Style::Kotlin));
            }
        }
        Ok(out)
    }

    /// The start of a `match`, `switch` or `when`: which kind it is, the value it chooses by (a
    /// variable: the hidden one that keeps it, with what to keep there, unless it's one
    /// already), and where the keyword and the value are written.
    fn match_head(&mut self) -> PResult<(Style, Expr, Option<(Name, Expr)>, Span)> {
        let keyword = match &self.cur_token {
            Token::Identifier(w) => w.clone(),
            _ => unreachable!("at_match checked"),
        };
        let keyword_span = self.cur_span;
        self.advance();
        let parens = self.cur_token == Token::LParen;
        let subject = self.parse_logic()?;
        let span = Span::new(keyword_span.start, self.prev_end);
        let style = match keyword.as_str() {
            "match" if self.cur_token == Token::Colon => Style::Python,
            "match" => Style::Rust,
            "switch" if parens => Style::C,
            "switch" => Style::Go,
            _ => Style::Kotlin,
        };
        Ok(match subject {
            Expr::Variable(_) => (style, subject, None, span),
            other => {
                let kept = self.hidden("on");
                (style, Expr::Variable(kept.as_str().into()), Some((kept.into(), other)), span)
            }
        })
    }

    /// A `match` (Rust), `when` (Kotlin) or `switch` with `->` cases (Java) used as a value:
    /// `let name = match c { Red => "red", _ => "other" };`. A case's value is an expression, or
    /// a block whose last line (without a `;`) is its value. When every case is an expression,
    /// so is the whole (a chain of `? :`, each pattern's names standing for their values); a case
    /// that's a block makes it statements, which run before the statement the `match` is in and
    /// leave the value in a hidden variable.
    pub(super) fn match_value(&mut self) -> PResult<Expr> {
        let (style, subject, kept, span) = self.match_head()?;
        if matches!(style, Style::Python | Style::Go) {
            return Err(Diagnostic::error("this kind of `match` is a statement, not a value")
                .label(span, "used as a value")
                .help("as a value, write it Rust's way: `match x { 1 => \"one\", _ => \"many\" }`"));
        }
        let open = self.expect(Token::LBrace, "`{` after the value to match")?;
        let mut arms: Vec<ValueArm> = Vec::new();
        let (mut covers, mut all) = (Vec::new(), false);
        let mut failed = false;
        loop {
            match self.cur_token {
                Token::RBrace => {
                    self.advance();
                    break;
                }
                Token::Comma | Token::SemiColon => {
                    self.advance();
                    continue;
                }
                Token::EOF => return Err(Diagnostic::error("unclosed `{`").label(open, "this `{` is never closed")),
                _ => {}
            }
            self.push_scope();
            let arm = self.value_arm(&subject, style);
            self.pop_scope(self.prev_end);
            let (arm, pat_covers, pat_all) = match arm {
                Ok(arm) => arm,
                Err(error) => {
                    self.report(error);
                    self.skip_case(None);
                    all = true;
                    failed = true;
                    continue;
                }
            };
            if arm.guard.is_none() {
                covers.extend(pat_covers);
                all |= pat_all;
            }
            arms.push(arm);
        }
        if arms.is_empty() {
            // (cases with mistakes were reported: the value is whatever, so that the rest is still checked)
            if failed {
                return Ok(int(0));
            }
            return Err(Diagnostic::error("a `match` used as a value needs a case").label(span, "no cases"));
        }
        self.checks.push(Check::Covers { subject: subject.clone(), span, variants: covers, all });
        Ok(self.arms_value(arms, kept))
    }

    /// The value the cases `arms` choose, the last of which is taken if no other is; `kept` is the variable they look
    /// at and its value, if it's not one already.
    fn arms_value(&mut self, arms: Vec<ValueArm>, kept: Option<(Name, Expr)>) -> Expr {
        if arms.iter().all(|a| a.before.is_empty()) {
            // (the last case is what's left when no other is taken)
            let mut chain: Option<Expr> = None;
            for arm in arms.into_iter().rev() {
                let value = binding(&arm.binds, arm.value);
                let cond = match (arm.cond, arm.guard) {
                    (Some(cond), Some(guard)) => Some(bin(cond, Token::AndAnd, binding(&arm.binds, guard))),
                    (None, Some(guard)) => Some(binding(&arm.binds, guard)),
                    (cond, None) => cond,
                };
                chain = Some(match (cond, chain) {
                    (Some(cond), Some(rest)) => Expr::Ternary { cond: Part::new(cond), then: Part::new(value), otherwise: Part::new(rest) },
                    _ => value,
                });
            }
            let chain = chain.unwrap();
            return match kept {
                Some((kept, value)) => Expr::Bind { name: kept, value: Part::new(value), body: Part::new(chain) },
                None => chain,
            };
        }
        let result = self.hidden("value");
        let mut out = vec![IRNode::VarDecl(vec![local(&result, None)])];
        if let Some((kept, value)) = kept {
            out.push(IRNode::VarDecl(vec![local(&kept, None)]));
            out.push(assign(&kept, value));
        }
        let arms = arms
            .into_iter()
            .map(|arm| {
                let mut body = arm.before;
                body.push(assign(&result, arm.value));
                Arm { cond: arm.cond, binds: bound(arm.binds), guard: arm.guard, body }
            })
            .collect();
        out.extend(self.arms_chain(arms, true));
        self.hoisted.extend(out);
        Expr::Variable(result.into())
    }

    /// One case of a `match` used as a value.
    fn value_arm(&mut self, subject: &Expr, style: Style) -> PResult<(ValueArm, Vec<Name>, bool)> {
        let pat = match style {
            Style::Kotlin if self.at_keyword("else") => {
                self.advance();
                Pat::anything()
            }
            Style::C if self.at_keyword("default") => {
                self.advance();
                Pat::anything()
            }
            Style::C => {
                if !self.at_keyword("case") {
                    return Err(self.unexpected("`case` or `default`").help("as a value, a `switch`'s cases are `case A, B -> value;` and `default -> value;`"));
                }
                self.advance();
                self.patterns(subject, style)?
            }
            _ => self.patterns(subject, style)?,
        };
        let guard = if style.binds() && self.at_keyword("if") {
            self.advance();
            // (the `=>` after it is the case's, not a lambda's: `n if n == m => ...`)
            let outer = std::mem::replace(&mut self.case_value, true);
            let condition = self.condition();
            self.case_value = outer;
            Some(condition?)
        } else {
            None
        };
        if style == Style::Rust {
            if self.cur_token != Token::Assign || *self.peek() != Token::Greater {
                return Err(self.unexpected("`=>` after the pattern").help("a case is `pattern => value`, such as `1 => \"one\",`"));
            }
            self.advance();
            self.advance();
        } else {
            self.expect(Token::Arrow, "`->` after the case's value")?;
        }
        let (before, value) = self.case_worth()?;
        Ok((ValueArm { cond: pat.cond, binds: pat.binds, guard, before, value }, pat.covers, pat.all))
    }

    /// A case's value, or a branch's: an expression, or a block that ends with one; with what's done before it.
    fn case_worth(&mut self) -> PResult<(Vec<IRNode>, Expr)> {
        let outer = std::mem::take(&mut self.hoisted);
        let worth = if self.cur_token == Token::LBrace {
            let open = self.cur_span;
            self.advance();
            self.value_block(open)
        } else {
            self.parse_logic().map(|value| (Vec::new(), value))
        };
        let own = std::mem::replace(&mut self.hoisted, outer);
        let (mut before, value) = worth?;
        before.extend(own);
        Ok((before, value))
    }

    /// `if a > b { a } else { b }` as a value (Rust; Kotlin's `if (a > b) a else b`): a `match` of two cases. The
    /// current token is the `if`.
    pub(super) fn if_value(&mut self) -> PResult<Expr> {
        let start = self.cur_span;
        self.push_scope();
        let outside = self.narrowed.len();
        let read = self.if_value_in_scope(start);
        self.narrowed.truncate(outside);
        self.pop_scope(self.prev_end);
        read
    }

    fn if_value_in_scope(&mut self, start: Span) -> PResult<Expr> {
        let outside = self.narrowed.len();
        let mut kept = None;
        let (cond, binds, after) = if self.let_follows() {
            self.advance(); // `if`
            self.advance(); // `let`
            let on = self.hidden("on");
            let pat = self.let_pattern(&Expr::Variable(on.as_str().into()))?;
            self.expect(Token::Assign, "`=` and the value to look at")?;
            let value = self.parse_logic()?;
            kept = Some((on.into(), value));
            (pat.cond, pat.binds, Vec::new())
        } else {
            self.advance(); // `if`
            let cond = self.condition_before_body()?;
            self.single_body = false;
            let (inside, after) = (self.narrows(&cond, true), self.narrows(&cond, false));
            self.narrowed.extend(inside);
            (Some(cond), Vec::new(), after)
        };
        if self.cur_token == Token::Colon {
            return Err(Diagnostic::error("this kind of `if` is a statement, not a value")
                .label(start, "used as a value")
                .help("as a value, write it Python's way, `a if a > b else b`, or Rust's: `if a > b { a } else { b }`"));
        }
        let read = |parser: &mut Self| {
            let (before, value) = parser.case_worth()?;
            parser.narrowed.truncate(outside);
            parser.narrowed.extend(after.iter().cloned());
            if !parser.at_keyword("else") {
                return Err(Diagnostic::error("an `if` used as a value needs an `else`")
                    .label(start, "gives nothing when its condition is false")
                    .help("say what it is then: `if a > b { a } else { b }`"));
            }
            parser.advance();
            parser.flows.push(Flow::Else);
            Ok((before, value, parser.case_worth()?))
        };
        self.flows.push(Flow::If);
        let both = read(self);
        self.flows.push(Flow::EndIf);
        let (before, value, (else_before, otherwise)) = both?;
        let arms = vec![
            ValueArm { cond, binds, guard: None, before, value },
            ValueArm { cond: None, binds: Vec::new(), guard: None, before: else_before, value: otherwise },
        ];
        Ok(self.arms_value(arms, kept))
    }

    /// A block that's a value, whose `{` (at `open`) was just read: its statements, and its last
    /// line without a `;` (or Java's `yield value;`), which is its value.
    fn value_block(&mut self, open: Span) -> PResult<(Vec<IRNode>, Expr)> {
        self.push_scope();
        let block = self.value_block_in_scope(open);
        self.pop_scope(self.prev_end);
        block
    }

    /// Whether the `if` or `match` that starts here, with all its branches, is the last thing in its block.
    fn ends_block(&mut self) -> bool {
        let (mut depth, mut n) = (0usize, 0usize);
        loop {
            match self.peek_nth(n) {
                Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
                Token::RBrace | Token::RParen | Token::RBracket => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 && *self.peek_nth(n) == Token::RBrace {
                        match self.peek_nth(n + 1) {
                            Token::RBrace => return true,
                            Token::Identifier(word) if word == "else" => {}
                            _ => return false,
                        }
                    }
                }
                Token::SemiColon if depth == 0 => return false,
                Token::EOF => return false,
                _ => {}
            }
            n += 1;
        }
    }

    fn value_block_in_scope(&mut self, open: Span) -> PResult<(Vec<IRNode>, Expr)> {
        let mut stmts = Vec::new();
        loop {
            let word = match &self.cur_token {
                Token::Identifier(w) => w.clone(),
                Token::RBrace | Token::EOF => {
                    let whole = Span::new(open.start, self.cur_span.end);
                    if self.cur_token == Token::RBrace {
                        self.advance();
                    }
                    return Err(Diagnostic::error("this block gives no value")
                        .label(whole, "ends without a value")
                        .help("end it with the value, without a `;`: `{ let n = f(); n * 2 }`"));
                }
                _ => String::new().into(),
            };
            // Java's `yield value;`
            if word == "yield" && self.lookup("yield").is_none() {
                self.advance();
                let value = self.parse_logic()?;
                self.optional_semicolon();
                self.expect_closing(Token::RBrace, open, "`}` after the block's value")?;
                return Ok((stmts, value));
            }
            let statement = self.at_declaration_start()
                || self.at_match()
                || matches!(word.as_str(), "print" | "if" | "return" | "while" | "for" | "loop" | "do" | "break" | "continue" | "delete" | "pass")
                || matches!(self.cur_token, Token::SemiColon | Token::PlusPlus | Token::MinusMinus | Token::Label(_));
            if statement && !((word == "if" || self.at_match()) && self.ends_block()) {
                stmts.extend(self.parse_statement()?);
                continue;
            }
            // an expression: the block's value if the `}` follows, else a statement
            let outer = std::mem::replace(&mut self.want_value, true);
            let node = self.parse_simple();
            self.want_value = outer;
            let node = node?;
            if self.block_value.is_none() {
                stmts.append(&mut self.hoisted);
            }
            if let Some(value) = self.block_value.take() {
                self.advance(); // `}`
                return Ok((stmts, value));
            }
            self.optional_semicolon();
            stmts.push(node);
        }
    }

    /// The cases of a `match` (Rust's, Python's) or a `when` on `subject`: each one's pattern,
    /// condition and body; with the enum values they cover between them, and whether one takes
    /// anything.
    fn match_arms(&mut self, subject: &Expr, style: Style, last: bool) -> PResult<(Vec<Arm>, Vec<Name>, bool)> {
        let open = self.cur_span;
        // Python: the cases are the lines indented under `match x:`
        let indent = if style == Style::Python {
            self.indented_start();
            self.pending_indent.take()
        } else {
            self.expect(Token::LBrace, &format!("`{{` after the value to {}", if style == Style::Kotlin { "choose by" } else { "match" }))?;
            None
        };
        let mut arms = Vec::new();
        let mut covers = Vec::new();
        let mut all = false;
        loop {
            match indent {
                Some(indent) if self.indented_block_ends(indent) => break,
                Some(_) => {}
                None => match self.cur_token {
                    Token::RBrace => {
                        self.advance();
                        break;
                    }
                    Token::Comma | Token::SemiColon => {
                        self.advance();
                        continue;
                    }
                    Token::EOF => return Err(Diagnostic::error("unclosed `{`").label(open, "this `{` is never closed")),
                    _ => {}
                },
            }
            if style == Style::Python {
                if !self.at_keyword("case") {
                    return Err(self.unexpected("`case`").help("each case of a `match` starts with `case`: `case 1:`, `case _:`"));
                }
                self.advance();
            }
            self.push_scope();
            self.flows.push(Flow::If);
            let arm = self.match_arm(subject, style, last);
            self.flows.push(Flow::EndIf);
            self.pop_scope(self.prev_end);
            let (arm, pat_covers, pat_all) = match arm {
                Ok(arm) => arm,
                Err(error) => {
                    self.report(error);
                    self.skip_case(indent);
                    all = true; // (what it would have taken isn't known: nothing is reported as left out)
                    continue;
                }
            };
            if arm.guard.is_none() {
                covers.extend(pat_covers);
                all |= pat_all;
            }
            arms.push(arm);
        }
        Ok((arms, covers, all))
    }

    /// One case of a `match` or `when`: its pattern, maybe a condition, and its body.
    fn match_arm(&mut self, subject: &Expr, style: Style, last: bool) -> PResult<(Arm, Vec<Name>, bool)> {
        let pat = if style == Style::Kotlin && self.at_keyword("else") {
            self.advance();
            Pat::anything()
        } else {
            self.patterns(subject, style)?
        };
        // the names it binds are set before its condition is looked at
        let guard = if style.binds() && self.at_keyword("if") {
            self.advance();
            // (the `=>` after it is the case's, not a lambda's: `n if n == m => ...`)
            let outer = std::mem::replace(&mut self.case_value, true);
            let condition = self.condition();
            self.case_value = outer;
            Some(condition?)
        } else {
            None
        };
        let body = match style {
            Style::Python => {
                let open = self.block_start("the case")?;
                self.parse_block(open)?
            }
            Style::Kotlin => {
                self.expect(Token::Arrow, "`->` after the pattern")?;
                self.arm_body(last)?
            }
            _ => {
                // `=>` (read as `=` and `>`: `macro_rules!` has it too)
                if self.cur_token != Token::Assign || *self.peek() != Token::Greater {
                    return Err(self.unexpected("`=>` after the pattern").help("a case is `pattern => what to do`, such as `1 => print(\"one\"),`"));
                }
                self.advance();
                self.advance();
                self.arm_body(last)?
            }
        };
        Ok((Arm { cond: pat.cond, binds: bound(pat.binds), guard, body }, pat.covers, pat.all))
    }

    /// After a mistake in a case: skip to where the next one starts (past the `,` or the block
    /// that ends this one; for Python's, to the next `case` line), or to the end of the cases.
    fn skip_case(&mut self, indent: Option<usize>) {
        let mut depth = 0usize;
        loop {
            if let Some(indent) = indent
                && (self.indented_block_ends(indent) || (depth == 0 && self.on_new_line() && self.at_keyword("case")))
            {
                return;
            }
            match self.cur_token {
                Token::EOF => return,
                Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
                Token::RBrace if depth == 0 => return,
                Token::RBrace if depth == 1 && indent.is_none() => {
                    self.advance();
                    if self.cur_token == Token::Comma {
                        self.advance();
                    }
                    return;
                }
                Token::RBrace | Token::RParen | Token::RBracket => depth = depth.saturating_sub(1),
                Token::Comma if depth == 0 && indent.is_none() => {
                    self.advance();
                    return;
                }
                _ => {}
            }
            self.advance();
        }
    }

    /// What a case runs, after its `=>` or `->`: a block, or one statement (ended by a `,`, a
    /// `;` or the next case). It may be the `last` its function does (see `Parser::last_value`).
    fn arm_body(&mut self, last: bool) -> PResult<Vec<IRNode>> {
        let nested = self.at_match();
        self.last = last;
        if self.cur_token == Token::LBrace {
            let open = self.cur_span;
            self.advance();
            let body = self.parse_block(open)?;
            if matches!(self.cur_token, Token::Comma | Token::SemiColon) {
                self.advance();
            }
            return Ok(body);
        }
        let outer = std::mem::replace(&mut self.in_arm, true);
        let outer_hoisted = std::mem::take(&mut self.hoisted);
        let body = match self.cur_token.clone() {
            Token::Identifier(w) if w == "print" => self.parse_print().map(|n| vec![n]),
            Token::Identifier(w) if w == "return" => self.parse_return().map(|n| vec![n]),
            Token::Identifier(w) if matches!(w.as_str(), "break" | "continue") => self.parse_break().map(|n| vec![n]),
            Token::Identifier(_) if nested => self.parse_match(),
            _ => {
                let start = self.cur_span.start;
                let outer = std::mem::replace(&mut self.want_value, last);
                let node = self.parse_simple();
                self.want_value = outer;
                match (node, self.block_value.take()) {
                    (Ok(_), Some(value)) => self.last_value(value, Span::new(start, self.prev_end)),
                    (node, _) => node.map(|n| vec![n]),
                }
            }
        };
        self.last = false;
        self.in_arm = outer;
        let mut before = std::mem::replace(&mut self.hoisted, outer_hoisted);
        before.extend(body?);
        let body = before;
        if matches!(self.cur_token, Token::Comma | Token::SemiColon) {
            self.advance();
        }
        Ok(body)
    }

    /// The cases as an `if` chain. If a case has a condition of its own, the next ones are tried
    /// when it fails: a hidden variable says whether a case has run. If one of them is always taken (`covered`),
    /// it's the last when no other is.
    fn arms_chain(&mut self, mut arms: Vec<Arm>, covered: bool) -> Vec<IRNode> {
        if covered
            && let Some(last) = arms.last_mut()
            && last.guard.is_none()
        {
            last.cond = None;
        }
        // (cases that leave: the next ones are only come to when they aren't taken)
        if arms.iter().any(|a| a.guard.is_some()) && arms.split_last().is_some_and(|(_, before)| before.iter().all(|a| leaves(&a.body))) {
            let mut out = Vec::new();
            for arm in arms {
                let mut body = arm.binds;
                match arm.guard {
                    Some(guard) => body.push(IRNode::If { cond: guard, then_branch: arm.body, else_branch: None }),
                    None => body.extend(arm.body),
                }
                match arm.cond {
                    Some(cond) => out.push(IRNode::If { cond, then_branch: body, else_branch: None }),
                    None => out.extend(body),
                }
            }
            return out;
        }
        if arms.iter().all(|a| a.guard.is_none()) {
            let mut chain: Option<Vec<IRNode>> = None;
            for arm in arms.into_iter().rev() {
                let mut body = arm.binds;
                body.extend(arm.body);
                chain = Some(match arm.cond {
                    Some(cond) => vec![IRNode::If { cond, then_branch: body, else_branch: chain }],
                    None => body,
                });
            }
            return chain.unwrap_or_default();
        }
        let done = self.hidden(CASE_TAKEN);
        let mut out = vec![IRNode::VarDecl(vec![local(&done, Some(0))])];
        for (i, arm) in arms.into_iter().enumerate() {
            let mut run = vec![assign(&done, int(1))];
            run.extend(arm.body);
            let mut body = arm.binds;
            match arm.guard {
                Some(guard) => body.push(IRNode::If { cond: guard, then_branch: run, else_branch: None }),
                None => body.extend(run),
            }
            let untaken = not(Expr::Variable(done.as_str().into()));
            let cond = match (arm.cond, i) {
                (Some(cond), 0) => cond,
                (Some(cond), _) => bin(untaken, Token::AndAnd, cond),
                (None, _) => untaken,
            };
            out.push(IRNode::If { cond, then_branch: body, else_branch: None });
        }
        out
    }

    /// The body of C's or Go's `switch` on `subject`: a loop that runs once, which `break` leaves.
    fn switch_body(&mut self, subject: &Expr, style: Style) -> PResult<Vec<IRNode>> {
        let open = self.expect(Token::LBrace, "`{` after the value to switch on")?;
        // each case: the conditions that lead to it (none: `default`), and its statements
        let mut cases: Vec<(Option<Expr>, Vec<IRNode>, bool)> = Vec::new();
        self.loops.push(Some(SWITCH.into()));
        self.flows.push(Flow::Loop);
        let read = self.switch_cases(subject, style, open, &mut cases);
        self.flows.push(Flow::EndLoop);
        self.loops.pop();
        read?;
        // (Go's cases and Java's `->` ones never fall into the next)
        let falls = cases.iter().enumerate().any(|(i, (_, body, arrow))| style == Style::C && !arrow && i + 1 < cases.len() && !leaves(body));
        let mut inside = Vec::new();
        let mut before = Vec::new();
        if falls {
            // which case to start at: its number (the default's if no value fits, or past the last)
            let start = self.hidden("case");
            let last = cases.len() as i64;
            let default = cases.iter().position(|(cond, ..)| cond.is_none()).map_or(last, |i| i as i64);
            let has_default = default < last;
            before.push(IRNode::VarDecl(vec![local(&start, Some(default))]));
            let mut chain: Option<Vec<IRNode>> = None;
            for (i, (cond, ..)) in cases.iter().enumerate().rev() {
                if let Some(cond) = cond {
                    chain = Some(vec![IRNode::If { cond: cond.clone(), then_branch: vec![assign(&start, int(i as i64))], else_branch: chain }]);
                }
            }
            before.extend(chain.unwrap_or_default());
            for (i, (_, body, _)) in cases.into_iter().enumerate() {
                // (the last one is run by every value, if there's a `default`)
                if has_default && i as i64 == last - 1 {
                    inside.extend(body);
                    break;
                }
                let from_here = bin(Expr::Variable(start.as_str().into()), Token::LessEqual, int(i as i64));
                inside.push(IRNode::If { cond: from_here, then_branch: body, else_branch: None });
            }
        } else {
            // (wherever `default` is written, it's what runs when no case fits)
            let mut chain: Option<Vec<IRNode>> = None;
            let mut with_values = Vec::new();
            for (cond, body, _) in cases {
                match cond {
                    Some(cond) => with_values.push((cond, body)),
                    None => chain = Some(body),
                }
            }
            for (cond, body) in with_values.into_iter().rev() {
                chain = Some(vec![IRNode::If { cond, then_branch: body, else_branch: chain }]);
            }
            inside.extend(chain.unwrap_or_default());
        }
        inside.push(IRNode::Break(0));
        before.push(IRNode::Loop { cond: None, body: inside, step: Vec::new() });
        Ok(before)
    }

    /// The cases between a `switch`'s braces, up to and including its `}`.
    fn switch_cases(&mut self, subject: &Expr, style: Style, open: Span, cases: &mut Vec<(Option<Expr>, Vec<IRNode>, bool)>) -> PResult<()> {
        'cases: loop {
            match self.cur_token {
                Token::RBrace => {
                    self.advance();
                    return Ok(());
                }
                Token::EOF => return Err(Diagnostic::error("unclosed `{` in a `switch`").label(open, "this `{` is never closed")),
                _ => {}
            }
            // `case 1:`, `case 2: case 3:` (the same statements for both), `case 4, 5:`, `default:`
            let mut cond: Option<Expr> = None;
            let mut is_default = false;
            let mut arrow = false;
            loop {
                if self.at_keyword("default") {
                    self.advance();
                    is_default = true;
                } else if self.at_keyword("case") {
                    self.advance();
                    let pat = self.patterns(subject, style)?;
                    let fits = pat.cond.unwrap_or(int(1));
                    cond = Some(match cond {
                        Some(so_far) => bin(so_far, Token::OrOr, fits),
                        None => fits,
                    });
                } else {
                    let error = self.unexpected("`case` or `default`").help("a `switch` holds cases: `case 1: ...; break;` and `default: ...`");
                    self.report(error);
                    let mut depth = 0usize;
                    while !(depth == 0 && (self.at_keyword("case") || self.at_keyword("default") || self.cur_token == Token::RBrace)) && self.cur_token != Token::EOF {
                        match self.cur_token {
                            Token::LBrace => depth += 1,
                            Token::RBrace => depth -= 1,
                            _ => {}
                        }
                        self.advance();
                    }
                    continue 'cases;
                }
                match self.cur_token {
                    Token::Colon => self.advance(),
                    // Java: `case A, B -> statement;`
                    Token::Arrow => {
                        self.advance();
                        arrow = true;
                        break;
                    }
                    _ => return Err(self.unexpected("`:` after the case's value")),
                }
                if !(self.at_keyword("case") || self.at_keyword("default")) {
                    break;
                }
            }
            self.push_scope();
            self.flows.push(Flow::If);
            let body = if arrow { self.arm_body(false) } else { self.case_statements() };
            self.flows.push(Flow::EndIf);
            self.pop_scope(self.prev_end);
            let mut body = body?;
            // (leaving the switch at a case's end is what a chain does anyway; so does Go, and Java's `->`)
            let breaks = matches!(body.last(), Some(IRNode::Break(0)));
            let chained = style == Style::Go || arrow;
            if chained && !breaks {
                body.push(IRNode::Break(0));
            }
            cases.push((if is_default { None } else { cond }, body, arrow));
        }
    }

    /// A case's statements: up to the next `case`, `default` or the `}`.
    pub(super) fn case_statements(&mut self) -> PResult<Vec<IRNode>> {
        let mut body = Vec::new();
        while !(self.at_keyword("case") || self.at_keyword("default") || matches!(self.cur_token, Token::RBrace | Token::EOF)) {
            match self.parse_statement() {
                Ok(mut nodes) => body.append(&mut nodes),
                Err(error) => {
                    self.report(error);
                    self.synchronize();
                }
            }
        }
        Ok(body)
    }

    // ---------------------------------------------------------------- patterns

    /// One or more patterns for `subject`, any of which may fit: `1 | 2` (Rust, Python), `1, 2`
    /// (Go, Kotlin, Java); and Python's `... as name`.
    fn patterns(&mut self, subject: &Expr, style: Style) -> PResult<Pat> {
        let start = self.cur_span;
        let mut pat = self.pattern(subject, style)?;
        let between = |p: &Self| if style.binds() { p.cur_token == Token::Pipe } else { p.cur_token == Token::Comma };
        let mut several = false;
        while between(self) {
            self.advance();
            let other = self.pattern(subject, style)?;
            several = true;
            pat.all |= other.all;
            pat.cond = match (pat.cond, other.cond) {
                (Some(a), Some(b)) if !pat.all => Some(bin(a, Token::OrOr, b)),
                _ => None,
            };
            pat.covers.extend(other.covers);
            pat.binds.extend(other.binds);
        }
        if several && !pat.binds.is_empty() {
            return Err(Diagnostic::error("a name can't stand for part of one of several patterns")
                .label(Span::new(start.start, self.prev_end), "several patterns, with a name in one")
                .help("give each its own case, or name the whole value: `n @ (1 | 2)` (Rust), `1 | 2 as n` (Python)"));
        }
        // Python's `case 1 | 2 as n:`
        if style == Style::Python && self.at_keyword("as") {
            self.advance();
            let (name, span) = self.identifier("a name after `as`")?;
            pat.binds.extend(self.bind(&name, span, subject.clone()));
        }
        Ok(pat)
    }

    /// A new variable `name` holding `value`: what a pattern's name is.
    fn bind(&mut self, name: &str, span: Span, value: Expr) -> Vec<(Name, Expr)> {
        let var = self.declare(name, span);
        self.defs.lent.insert(var.as_str().into());
        self.vars.insert(var.as_str().into(), VarInfo { source: name.into(), declared: Declared::No, readonly: None, span });
        vec![(var.into(), value)]
    }

    /// Whether `name` is a struct's, or a generic one's without its types.
    fn struct_named(&self, name: &str) -> bool {
        self.lookup(name).is_none() && (self.struct_here(name).is_some() || self.lexer.generics.as_ref().is_some_and(|g| g.says(name).is_some()))
    }

    /// Whether the `(` here is a tuple's: there's a `,` in it that's in no other brackets.
    fn tuple_ahead(&mut self) -> bool {
        let (mut depth, mut k) = (1, 0);
        loop {
            match self.peek_nth(k) {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                Token::Comma if depth == 1 => return true,
                Token::EOF | Token::SemiColon => return false,
                _ => {}
            }
            if depth == 0 {
                return false;
            }
            k += 1;
        }
    }

    /// One pattern for `subject`.
    fn pattern(&mut self, subject: &Expr, style: Style) -> PResult<Pat> {
        let start = self.cur_span;
        match self.cur_token.clone() {
            Token::Identifier(name) if name == "_" && style.binds() => {
                self.advance();
                Ok(Pat::anything())
            }
            // Kotlin's `in 1..9`
            Token::Identifier(name) if name == "in" && style == Style::Kotlin => {
                self.advance();
                self.value_pattern(subject)
            }
            // `[first, _, last]`: an array's values
            Token::LBracket if style.binds() => {
                let open = self.cur_span;
                self.advance();
                let mut pat = Pat::default();
                let mut i = 0;
                let mut rest = false;
                while self.cur_token != Token::RBracket {
                    // `[first, ..]`: whatever the rest are
                    if self.cur_token == Token::DotDot {
                        self.advance();
                        rest = true;
                        break;
                    }
                    let item = Expr::Unary { op: Token::Star, expr: Part::new(bin(subject.clone(), Token::Plus, int(i))) };
                    pat = pat.and(self.pattern(&item, style)?);
                    i += 1;
                    if self.cur_token != Token::Comma {
                        break;
                    }
                    self.advance();
                }
                self.expect_closing(Token::RBracket, open, "`,` or `]`")?;
                self.checks.push(Check::ArrayPattern { subject: subject.clone(), count: i as usize, rest, span: Span::new(open.start, self.prev_end) });
                pat.all = pat.cond.is_none();
                Ok(pat)
            }
            // `(first, _)`: a tuple's values
            Token::LParen if style.binds() && self.tuple_ahead() => {
                let open = self.cur_span;
                self.advance();
                let mut pat = Pat::default();
                let mut names = 0;
                while self.cur_token != Token::RParen {
                    let item = Expr::Field { base: Part::new(subject.clone()), field: format!("_{names}").into() };
                    pat = pat.and(self.patterns(&item, style)?);
                    names += 1;
                    if self.cur_token != Token::Comma {
                        break;
                    }
                    self.advance();
                }
                self.expect_closing(Token::RParen, open, "`,` or `)`")?;
                self.checks.push(Check::Unpacked { value: subject.clone(), names, span: Span::new(open.start, self.prev_end) });
                pat.all = pat.cond.is_none();
                Ok(pat)
            }
            Token::LParen if style.binds() => {
                let open = self.cur_span;
                self.advance();
                let pat = self.patterns(subject, style)?;
                self.expect_closing(Token::RParen, open, "`)`")?;
                Ok(pat)
            }
            // `Some(x)`: an optional that holds something, with a pattern for it; `None`, `null`: nothing
            Token::Identifier(name) if name == "Some" && style.binds() && *self.peek() == Token::LParen && self.bare_variant(&name).is_none() => {
                self.advance();
                let open = self.cur_span;
                self.advance();
                let holds = Expr::Field { base: Part::new(subject.clone()), field: structs::VALUE.into() };
                let inner = self.patterns(&holds, style)?;
                self.expect_closing(Token::RParen, open, "`)`")?;
                let mut pat = Pat::when(Expr::Field { base: Part::new(subject.clone()), field: structs::variant_test(structs::SOME).into() });
                if inner.cond.is_none() {
                    pat.covers.push(structs::SOME.into());
                }
                Ok(pat.and(inner))
            }
            Token::Identifier(name) if matches!(name.as_str(), "None" | "null" | "nil" | "nullptr") && style.binds() && self.bare_variant(&name).is_none() && self.lookup(&name).is_none() => {
                self.advance();
                let mut pat = Pat::when(Expr::Field { base: Part::new(subject.clone()), field: structs::variant_test(structs::NONE).into() });
                pat.covers.push(structs::NONE.into());
                Ok(pat)
            }
            Token::Identifier(name) if style.binds() => {
                // `Color::Red`, `Shape.Circle(r)`
                if matches!(self.peek(), Token::ColonColon | Token::Dot) && self.lookup(&name).is_none() && self.enum_type(&name).is_some() {
                    let owner = self.struct_aliases.get(&name).cloned().unwrap_or(name);
                    self.advance();
                    self.advance();
                    let (variant, span) = self.identifier("one of the enum's values")?;
                    return self.variant_pattern(owner.to_string(), variant.to_string(), span, subject, style);
                }
                // `Red`, `Circle(r)`
                match self.bare_variant(&name) {
                    Some(Ok(owner)) => {
                        self.advance();
                        return self.variant_pattern(owner, name.to_string(), start, subject, style);
                    }
                    Some(Err(owners)) => {
                        // (of several enums, as the copies of a generic one are: the one the
                        // value looked at is declared as)
                        let declared = match subject {
                            Expr::Variable(v) => match self.vars.get(v).map(|info| &info.declared) {
                                Some(Declared::Type(Type::Struct(owner) | Type::Enum(owner), _)) => Some(owner.clone()),
                                _ => None,
                            },
                            _ => None,
                        };
                        if let Some(owner) = declared.filter(|owner| owners.contains(owner)) {
                            self.advance();
                            return self.variant_pattern(owner.to_string(), name.to_string(), start, subject, style);
                        }
                        return Err(Diagnostic::error(format!("`{name}` is a value of {}", enums::list_names(&owners)))
                            .label(start, "which one?")
                            .help(format!("say which enum: `{}::{name}`", owners[0])));
                    }
                    None => {}
                }
                // `Point { x: 0, y }`, `Point(x=0, y=y)`: a struct's fields
                if let Some(strukt) = self.struct_here(&name).filter(|_| matches!(self.peek(), Token::LBrace | Token::LParen)) {
                    self.advance();
                    return self.struct_pattern(&strukt, subject, style);
                }
                // `Pair { a, b }`: a generic struct's, of whichever types the value's are
                if *self.peek() == Token::LBrace && self.struct_named(&name) {
                    self.advance();
                    return self.struct_pattern(&name, subject, style);
                }
                // `true`, a constant, or a name for the value
                let constant = matches!(name.as_str(), "true" | "false" | "True" | "False")
                    || self.enum_constants.contains_key(&name)
                    || self.lookup(&name).is_some_and(|v| self.vars.get(&v.ir).is_some_and(|info| info.readonly.is_some()));
                if constant || matches!(self.peek(), Token::LParen | Token::Dot | Token::ColonColon) {
                    return self.value_pattern(subject);
                }
                self.advance();
                let mut pat = Pat::anything();
                pat.binds = self.bind(&name, start, subject.clone());
                // Rust's `n @ 1..=9`: a name for the value, which must also fit the pattern after it
                if self.cur_token == Token::AtSign {
                    self.advance();
                    let rest = self.pattern(subject, style)?;
                    pat.all = rest.all;
                    pat.covers = rest.covers;
                    pat.cond = rest.cond;
                    pat.binds.extend(rest.binds);
                }
                Ok(pat)
            }
            _ => self.value_pattern(subject),
        }
    }

    /// A value `subject` must equal, or a range it must be in: `1`, `'a'..='z'`, `10..20`, C's
    /// `1 ... 5`.
    fn value_pattern(&mut self, subject: &Expr) -> PResult<Pat> {
        let start = self.cur_span.start;
        let outer = std::mem::replace(&mut self.case_value, true);
        let low = self.parse_shift();
        self.case_value = outer;
        let low = low?;
        let low_span = Span::new(start, self.prev_end);
        // C's `...` (read as `..` and `.`)
        let three_dots = self.cur_token == Token::DotDot && *self.peek() == Token::Dot;
        if three_dots {
            self.advance();
        }
        let (inclusive, ranged) = match self.cur_token {
            Token::DotDotEq => (true, true),
            Token::Dot if three_dots => (true, true),
            Token::DotDot => (false, true),
            _ => (false, false),
        };
        if !ranged {
            self.checks.push(Check::Operator { op: Token::EqualEqual, left: (Part::new(subject.clone()), low_span), right: (Part::new(low.clone()), low_span) });
            // (an enum's value written as an expression is covered whole; so is one written as its string)
            let covers = match &low {
                Expr::Variant { variant, args, .. } if args.is_empty() => vec![variant.clone()],
                Expr::Literal(Literal::String(text)) => vec![text.clone()],
                // (`true` and `false` between them are every bool)
                Expr::Cast { expr, ty: Type::Bool } => (match **expr {
                    Expr::Literal(Literal::Int(n)) => vec![if n != 0 { "true" } else { "false" }.to_string()],
                    _ => Vec::new(),
                }).into_iter().map(Name::from).collect(),
                _ => Vec::new(),
            };
            return Ok(Pat { cond: Some(bin(subject.clone(), Token::EqualEqual, low)), covers, ..Pat::default() });
        }
        self.advance();
        let at = self.cur_span.start;
        let outer = std::mem::replace(&mut self.case_value, true);
        let high = self.parse_shift();
        self.case_value = outer;
        let high = high?;
        let high_span = Span::new(at, self.prev_end);
        let below = if inclusive { Token::LessEqual } else { Token::Less };
        self.checks.push(Check::Operator { op: Token::GreaterEqual, left: (Part::new(subject.clone()), low_span), right: (Part::new(low.clone()), low_span) });
        self.checks.push(Check::Operator { op: below.clone(), left: (Part::new(subject.clone()), high_span), right: (Part::new(high.clone()), high_span) });
        Ok(Pat::when(bin(bin(subject.clone(), Token::GreaterEqual, low), Token::AndAnd, bin(subject.clone(), below, high))))
    }

    /// An enum's value as a pattern, after its name: `Red`; `Circle(r)`, `Rect { w, h: 3 }` with
    /// a pattern for each part of its data (`..` for the rest).
    fn variant_pattern(&mut self, owner: String, variant: String, span: Span, subject: &Expr, style: Style) -> PResult<Pat> {
        let Some(info) = self.enum_infos.get(owner.as_str()).cloned() else { unreachable!("an enum's name") };
        let Some((_, data)) = info.variants.iter().find(|(v, _)| *v == variant).cloned() else {
            let names: Vec<Name> = info.variants.iter().map(|(v, _)| v.clone()).collect();
            let error = Diagnostic::error(format!("`{owner}` has no value `{variant}`")).label(span, "not one of its values");
            return Err(match closest(&variant, &names) {
                Some(similar) => error.help(format!("a value with a similar name exists: `{similar}`")),
                None => error.note(format!("its values are {}", enums::list_names(&names))),
            });
        };
        let is = if info.has_data() {
            Expr::Field { base: Part::new(subject.clone()), field: structs::variant_test(&variant).into() }
        } else {
            bin(subject.clone(), Token::EqualEqual, Expr::Variant { enum_name: owner.as_str().into(), variant: variant.as_str().into(), args: Vec::new().into() })
        };
        self.checks.push(Check::VariantPattern { subject: subject.clone(), enum_name: owner.clone(), span });
        let mut pat = Pat::when(is);
        let field = |name: &str| Expr::Field { base: Part::new(subject.clone()), field: structs::variant_field(&variant, name).into() };
        let mut parts = Pat::default();
        let mut taken: Vec<(Name, Span)> = Vec::new();
        let mut rest = false;
        if data && self.cur_token == Token::LParen {
            let open = self.cur_span;
            self.advance();
            let mut i = 0;
            while self.cur_token != Token::RParen {
                if self.cur_token == Token::DotDot {
                    self.advance();
                    rest = true;
                    break;
                }
                let at = self.cur_span.start;
                parts = parts.and(self.patterns(&field(&i.to_string()), style)?);
                taken.push((i.to_string().into(), Span::new(at, self.prev_end)));
                i += 1;
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        } else if data && self.cur_token == Token::LBrace {
            let open = self.cur_span;
            self.advance();
            while self.cur_token != Token::RBrace {
                if self.cur_token == Token::DotDot {
                    self.advance();
                    rest = true;
                    break;
                }
                let (name, name_span) = self.identifier("a field's name")?;
                if self.cur_token == Token::Colon {
                    self.advance();
                    parts = parts.and(self.patterns(&field(&name), style)?);
                } else {
                    // `Rect { w, h }`: names for the fields
                    parts.binds.extend(self.bind(&name, name_span, field(&name)));
                }
                taken.push((name, name_span));
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing(Token::RBrace, open, "`,` or `}`")?;
        } else if data {
            rest = true; // (`Circle` alone: whatever it carries)
        } else if matches!(self.cur_token, Token::LParen | Token::LBrace) {
            return Err(Diagnostic::error(format!("`{variant}` carries nothing")).label(self.cur_span, "nothing to take apart").help(format!("write `{variant}` alone")));
        }
        self.checks.push(Check::VariantParts { enum_name: owner, variant: variant.clone(), parts: taken, rest, span: Span::new(span.start, self.prev_end) });
        if parts.cond.is_none() {
            pat.covers.push(variant.into());
        }
        pat = pat.and(parts);
        Ok(pat)
    }

    /// A struct's fields as a pattern, after its name: `Point { x: 0, y }` (Rust),
    /// `Point(x=0, y=y)` (Python).
    fn struct_pattern(&mut self, strukt: &str, subject: &Expr, style: Style) -> PResult<Pat> {
        let open = self.cur_span;
        let (close, sets) = if self.cur_token == Token::LBrace { (Token::RBrace, Token::Colon) } else { (Token::RParen, Token::Assign) };
        self.advance();
        let mut pat = Pat::default();
        while self.cur_token != close {
            if self.cur_token == Token::DotDot {
                self.advance();
                break;
            }
            let (name, span) = self.identifier("a field's name")?;
            let field = Expr::Field { base: Part::new(subject.clone()), field: name.clone() };
            self.checks.push(Check::Field { base: Part::new(subject.clone()), field: name.to_string(), span, base_span: span });
            if self.cur_token == sets {
                self.advance();
                pat = pat.and(self.patterns(&field, style)?);
            } else {
                pat.binds.extend(self.bind(&name, span, field));
            }
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing(close, open, "`,` or the closing bracket")?;
        self.checks.push(Check::StructPattern { subject: subject.clone(), strukt: strukt.to_string(), span: Span::new(open.start, self.prev_end) });
        pat.all = pat.cond.is_none();
        Ok(pat)
    }
}
