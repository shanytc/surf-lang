//! A tuple's values given out to names (see `tuples`): `let (a, b) = t;` (Rust), `var (a, b) =
//! t;` (C#), `auto [a, b] = t;` (C++), `a, b = t` (Python, Go), `(a, b) = (b, a);` (C#), and
//! Go's `a, b := f()`. A tuple written out is given out value by value, each worked out first
//! (so `a, b = b, a` swaps them); any other is kept, and each name given its value of it.

use crate::frontend::names::Name;
use super::*;

impl Parser {
    /// The names in brackets after a declaration's word (`let (a, b)`, `auto [a, b]`), the
    /// current token being the bracket: each name and where it's written (`_`: a value not kept).
    pub(super) fn unpack_names(&mut self) -> PResult<Vec<(Name, Span)>> {
        let open = self.cur_span;
        let close = if self.cur_token == Token::LBracket { Token::RBracket } else { Token::RParen };
        self.advance();
        let mut names = Vec::new();
        loop {
            // (Rust's `let (mut a, b)`)
            if self.at_keyword("mut") {
                self.advance();
            }
            names.push(self.identifier("a variable name")?);
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing(close, open, "`,` or the closing bracket")?;
        Ok(names)
    }

    /// `= value` after `names` (see the module's description): new variables if `declare`
    /// (read-only as `readonly` says), else the variables already there. Python's and Go's
    /// `a, b = b, a`: the values after the `=` are a tuple's.
    pub(super) fn unpacked(&mut self, names: Vec<(Name, Span)>, declare: bool, readonly: Option<(Span, Name)>) -> PResult<Vec<IRNode>> {
        if !matches!(self.cur_token, Token::Assign | Token::ColonAssign) {
            return Err(self.unexpected("`=` and the tuple whose values they're given"));
        }
        self.advance();
        let start = self.cur_span.start;
        let value = self.parse_logic()?;
        let value = if self.cur_token == Token::Comma {
            let mut values = vec![value];
            while self.cur_token == Token::Comma {
                self.advance();
                values.push(self.parse_logic()?);
            }
            self.tuple_of(values, Span::new(start, self.prev_end))?
        } else {
            value
        };
        let value_span = Span::new(start, self.prev_end);
        Ok(self.give_out(names, value, value_span, declare, readonly))
    }

    /// Tuple `value` (written at `value_span`) given out to `names`.
    pub(super) fn give_out(&mut self, names: Vec<(Name, Span)>, value: Expr, value_span: Span, declare: bool, readonly: Option<(Span, Name)>) -> Vec<IRNode> {
        let mut nodes = Vec::new();
        let parts: Vec<Expr> = match value {
            Expr::Call { name, args } if name == super::super::tuples::LITERAL && args.len() == names.len() => args
                .into_iter()
                .map(|part| {
                    let kept = self.hidden("part");
                    nodes.push(IRNode::VarDecl(vec![local(&kept, None)]));
                    nodes.push(assign(&kept, part));
                    Expr::Variable(kept.into())
                })
                .collect(),
            value => {
                let kept = self.hidden("tuple");
                nodes.push(IRNode::VarDecl(vec![local(&kept, None)]));
                nodes.push(assign(&kept, value));
                self.checks.push(Check::Unpacked { value: Expr::Variable(kept.as_str().into()), names: names.len(), span: value_span });
                (0..names.len()).map(|i| Expr::Field { base: Part::new(Expr::Variable(kept.as_str().into())), field: format!("_{i}").into() }).collect()
            }
        };
        for ((name, span), part) in names.into_iter().zip(parts) {
            if name == "_" {
                continue;
            }
            if declare {
                let var = self.declare(&name, span);
                self.defs.lent.insert(var.as_str().into());
                self.vars.insert(var.as_str().into(), VarInfo { source: name, declared: Declared::No, readonly: readonly.clone(), span });
                nodes.push(IRNode::VarDecl(vec![local(&var, None)]));
                nodes.push(assign(&var, part));
            } else {
                let var = self.variable(&name, span);
                nodes.push(self.assignment(Expr::Variable(var.into()), span, None, part, value_span));
            }
        }
        nodes
    }

    /// A tuple's values given out where a statement starts, if one is: C++'s `auto [a, b] = t;`
    /// (new names), Python's and Go's `a, b = t` and C#'s `(a, b) = t;` (names already there).
    pub(super) fn unpacking(&mut self) -> PResult<Option<Vec<IRNode>>> {
        let name = |t: &Token| matches!(t, Token::Identifier(w) if !KEYWORDS.contains(&w.as_str()));
        // `auto [a, b]`, `auto& [a, b]`, `const auto& [a, b]`
        if self.at_keyword("const") && matches!(self.peek(), Token::Identifier(w) if w == "auto") {
            let mut k = 1;
            while matches!(self.peek_nth(k), Token::Ampersand | Token::AndAnd) {
                k += 1;
            }
            if *self.peek_nth(k) == Token::LBracket {
                self.advance();
            }
        }
        if self.at_keyword("auto") && self.lookup("auto").is_none() {
            let mut k = 0;
            while matches!(self.peek_nth(k), Token::Ampersand | Token::AndAnd) {
                k += 1;
            }
            if *self.peek_nth(k) == Token::LBracket {
                for _ in 0..=k {
                    self.advance();
                }
                let names = self.unpack_names()?;
                return self.unpacked(names, true, None).map(Some);
            }
            return Ok(None);
        }
        // `a, b = ...`
        if name(&self.cur_token.clone()) && *self.peek() == Token::Comma {
            let mut k = 0;
            while name(&self.peek_nth(k + 1).clone()) && *self.peek_nth(k) == Token::Comma {
                k += 2;
            }
            if *self.peek_nth(k) == Token::Assign && k >= 2 {
                let mut names = vec![self.identifier("a variable name")?];
                while self.cur_token == Token::Comma {
                    self.advance();
                    names.push(self.identifier("a variable name")?);
                }
                return self.unpacked(names, false, None).map(Some);
            }
        }
        // `a[i], a[j] = a[j], a[i]` (Python, Go)
        if self.at_places() {
            return self.places_given().map(Some);
        }
        // `(a, b) = ...`
        if self.cur_token == Token::LParen && name(&self.peek().clone()) && *self.peek_nth(1) == Token::Comma {
            let mut k = 1;
            while *self.peek_nth(k) == Token::Comma && name(&self.peek_nth(k + 1).clone()) {
                k += 2;
            }
            if *self.peek_nth(k) == Token::RParen && *self.peek_nth(k + 1) == Token::Assign {
                let names = self.unpack_names()?;
                return self.unpacked(names, false, None).map(Some);
            }
        }
        Ok(None)
    }

    /// Whether places with `,` between them and an `=` after the last start here: `a[i], b.x = ...`, `*p, *q = ...`.
    fn at_places(&mut self) -> bool {
        let token = |parser: &mut Self, k: usize| if k == 0 { parser.cur_token.clone() } else { parser.peek_nth(k - 1).clone() };
        let name = |t: &Token| matches!(t, Token::Identifier(w) if !KEYWORDS.contains(&w.as_str()));
        let (mut k, mut places) = (0, 1);
        loop {
            while token(self, k) == Token::Star {
                k += 1;
            }
            if !name(&token(self, k)) {
                return false;
            }
            k += 1;
            loop {
                match token(self, k) {
                    Token::Dot | Token::Arrow if name(&token(self, k + 1)) => k += 2,
                    Token::LBracket => {
                        let mut depth = 0;
                        loop {
                            match token(self, k) {
                                Token::LBracket | Token::LParen => depth += 1,
                                Token::RBracket | Token::RParen => depth -= 1,
                                Token::SemiColon | Token::LBrace | Token::RBrace | Token::EOF => return false,
                                _ => {}
                            }
                            k += 1;
                            if depth == 0 {
                                break;
                            }
                        }
                    }
                    Token::Comma => break,
                    Token::Assign => return places > 1,
                    _ => return false,
                }
            }
            places += 1;
            k += 1;
        }
    }

    /// `a[i], a[j] = a[j], a[i]`: the values worked out first, then each put in its place.
    fn places_given(&mut self) -> PResult<Vec<IRNode>> {
        let mut places = Vec::new();
        loop {
            let start = self.cur_span.start;
            let place = self.nested(Self::parse_logic)?;
            places.push((place, Span::new(start, self.prev_end)));
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        let equals = self.cur_span;
        for (place, span) in &places {
            self.check_assignable(place, *span, equals)?;
        }
        self.expect(Token::Assign, "`=` and the places' values")?;
        let start = self.cur_span.start;
        let mut values = vec![self.parse_logic()?];
        while self.cur_token == Token::Comma {
            self.advance();
            values.push(self.parse_logic()?);
        }
        let span = Span::new(start, self.prev_end);
        let mut nodes = Vec::new();
        let mut kept = |parser: &mut Self, value: Expr| {
            let var = parser.hidden("part");
            nodes.push(IRNode::VarDecl(vec![local(&var, None)]));
            nodes.push(assign(&var, value));
            Expr::Variable(var.into())
        };
        let parts: Vec<Expr> = match values.len() {
            // (one that's a tuple: `a[0], a[1] = f()`)
            1 => {
                let whole = kept(self, values.remove(0));
                self.checks.push(Check::Unpacked { value: whole.clone(), names: places.len(), span });
                (0..places.len()).map(|i| Expr::Field { base: Part::new(whole.clone()), field: format!("_{i}").into() }).collect()
            }
            n if n == places.len() => values.into_iter().map(|value| kept(self, value)).collect(),
            n => {
                let first = places[0].1;
                return Err(Diagnostic::error(format!("{} places are given {n} values", places.len())).label(Span::new(first.start, self.prev_end), "each place needs a value of its own"));
            }
        };
        for ((place, at), part) in places.into_iter().zip(parts) {
            nodes.push(self.assignment(place, at, None, part, span));
        }
        Ok(nodes)
    }
}
