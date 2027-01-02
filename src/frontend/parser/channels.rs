//! Go's channels, as the parser reads them (the channels themselves are `threads.sf`'s):
//!
//! - `ch <- v` sends `v` (`ch.send(v)`), `<-ch` is a value received (`ch.receive()`)
//! - `v, ok := <-ch`: `ok` is false once the channel is closed and empty
//! - `select { case v := <-a: ... case b <- x: ... default: ... }`: the first case that can go
//!   on, waiting until one can (unless there's a `default`)
//! - Go's `x := value` (a new variable) and `for v := range ch`, `for i, x := range xs`, which
//!   go with them
//!
//! (`<-` is a token of its own only in a program that uses Go's channels: see `preprocess`.)

use crate::frontend::names::Name;
use super::matching::SWITCH;
use super::*;

/// The name of the marker `for v := range x` gives `v`: each value of a channel, or the index
/// of an array, list or string, whichever `x` turns out to be (see `threads::channel_loops`).
pub const GO_RANGE: &str = "#go_range";

/// The name of the marker `for k, v := range x` gives `v` (`k` is `GO_RANGE`'s): each value of
/// a map `x` (and `k` its key), or of an array, list or string (and `k` the index).
pub const GO_VALUE: &str = "#go_value";

/// A case of a `select`, as read.
enum Case {
    /// `case v := <-ch:`, `case v, ok := <-ch:`, `case <-ch:`: the channel, and the names given
    /// the value and whether there was one
    Receive { channel: Expr, value: Option<(Name, Span)>, ok: Option<(Name, Span)> },
    /// `case ch <- x:`
    Send { channel: Expr, value: Expr },
    Default,
}

impl Parser {
    /// `receiver.method(args)`, checked as such a call written out is (`ch <- v` is `ch.send(v)`).
    pub(super) fn channel_call(&mut self, receiver: Expr, receiver_span: Span, method: &str, args: Vec<(Expr, Span)>, span: Span) -> Expr {
        self.checks.push(Check::Method { receiver: Part::new(receiver.clone()), method: method.to_string(), args: args.clone(), span, call: span, receiver_span });
        self.method_sites.push((self.current_func.clone().unwrap_or_default(), self.checks.len() - 1));
        Expr::Method { receiver: Part::new(receiver), method: method.into(), args: args.into_iter().map(|(a, _)| a).collect() }
    }

    /// Whether Go's `x := value` (or `v, ok := <-ch`) starts here.
    pub(super) fn at_short_declaration(&mut self) -> bool {
        let name = |t: &Token| matches!(t, Token::Identifier(w) if !KEYWORDS.contains(&w.as_str()));
        if !name(&self.cur_token.clone()) {
            return false;
        }
        let mut k = 0;
        while *self.peek_nth(k) == Token::Comma && name(&self.peek_nth(k + 1).clone()) {
            k += 2;
        }
        *self.peek_nth(k) == Token::ColonAssign
    }

    /// Go's `x := value`: a new variable `x`, as `let x = value`; and `v, ok := <-ch`. The `;`
    /// after it is left to whoever reads on.
    pub(super) fn parse_short_declaration(&mut self) -> PResult<Vec<IRNode>> {
        // `a, b, c := f()`: a tuple's values given out (see `parser::tuples`)
        if *self.peek() == Token::Comma && *self.peek_nth(2) == Token::Comma {
            let mut names = vec![self.identifier("a variable name")?];
            while self.cur_token == Token::Comma {
                self.advance();
                names.push(self.identifier("a variable name")?);
            }
            return self.unpacked(names, true, None);
        }
        let (name, span) = self.identifier("a variable name")?;
        if self.cur_token == Token::Comma {
            self.advance();
            let (ok, ok_span) = self.identifier("a variable name")?;
            self.advance(); // `:=`
            if self.cur_token != Token::ChanArrow {
                // `v, ok := m[k]`: the key's value (a value of zeros if it isn't there) and
                // whether it's there (see `maps.sf`)
                let names = Span::new(span.start, self.prev_end);
                let start = self.cur_span.start;
                let value = self.parse_logic()?;
                let value_span = Span::new(start, self.prev_end);
                let looked_up = match super::super::maps::unmarked(&value) {
                    Expr::Unary { op: Token::Star, expr } => match super::super::maps::unmarked(expr) {
                        Expr::Binary { left, op: Token::Plus, right } => match &**right {
                            Expr::Bounds { index, .. } => Some(((**left).clone(), (**index).clone())),
                            _ => None,
                        },
                        _ => None,
                    },
                    _ => None,
                };
                // (anything else: a tuple's values, `a, b := f()`, see `parser::tuples`)
                let Some((map, key)) = looked_up else {
                    let _ = names;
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
                    return Ok(self.give_out(vec![(name, span), (ok, ok_span)], value, Span::new(start, self.prev_end), true, None));
                };
                let ok_var = self.declare(&ok, ok_span);
                self.vars.insert(ok_var.as_str().into(), VarInfo { source: ok, declared: Declared::No, readonly: None, span: ok_span });
                let address = Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(ok_var.as_str().into())) };
                let got = self.channel_call(map, value_span, "get_ok", vec![(key, value_span), (address, value_span)], Span::new(span.start, self.prev_end));
                let var = self.declare(&name, span);
                self.vars.insert(var.as_str().into(), VarInfo { source: name, declared: Declared::No, readonly: None, span });
                return Ok(vec![
                    IRNode::VarDecl(vec![local(&ok_var, None)]),
                    assign(&ok_var, Expr::Cast { expr: Part::new(int(0)), ty: Type::Bool }),
                    IRNode::VarDecl(vec![local(&var, None)]),
                    assign(&var, got),
                ]);
            }
            self.advance(); // `<-`
            let start = self.cur_span.start;
            let channel = self.parse_factor()?;
            let channel_span = Span::new(start, self.prev_end);
            let ok_var = self.declare(&ok, ok_span);
            self.vars.insert(ok_var.as_str().into(), VarInfo { source: ok, declared: Declared::No, readonly: None, span: ok_span });
            let address = Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(ok_var.as_str().into())) };
            let received = self.channel_call(channel, channel_span, "receive_ok", vec![(address, channel_span)], Span::new(span.start, self.prev_end));
            let var = self.declare(&name, span);
            self.vars.insert(var.as_str().into(), VarInfo { source: name, declared: Declared::No, readonly: None, span });
            return Ok(vec![
                IRNode::VarDecl(vec![local(&ok_var, None)]),
                assign(&ok_var, Expr::Cast { expr: Part::new(int(0)), ty: Type::Bool }),
                IRNode::VarDecl(vec![local(&var, None)]),
                assign(&var, received),
            ]);
        }
        // (read as `let x = value`)
        self.cur_token = Token::Assign;
        let (local, init) = self.declarator(name.to_string(), span, None, Mutability::default())?;
        let mut nodes = vec![IRNode::VarDecl(vec![local])];
        nodes.extend(init);
        Ok(nodes)
    }

    /// Whether Go's `for v := range x`, `for i, v := range x` or `for range x` starts here (after
    /// `for`).
    pub(super) fn at_go_range(&mut self) -> bool {
        let name = |t: &Token| matches!(t, Token::Identifier(w) if !KEYWORDS.contains(&w.as_str()));
        let range = |t: &Token| matches!(t, Token::Identifier(w) if w == "range");
        (name(&self.cur_token.clone()) && *self.peek() == Token::ColonAssign && range(&self.peek_nth(1).clone()))
            || (name(&self.cur_token.clone()) && *self.peek() == Token::Comma && name(&self.peek_nth(1).clone()) && *self.peek_nth(2) == Token::ColonAssign && range(&self.peek_nth(3).clone()))
            || (self.at_keyword("range") && self.lookup("range").is_none() && !matches!(self.peek(), Token::LParen))
    }

    /// Go's `for v := range x { ... }`: each value of channel `x`, or each index of array (list,
    /// string) `x`; `for i, v := range x`, each index and value; `for range x`, as many rounds.
    pub(super) fn parse_go_range(&mut self, label: Option<Name>) -> PResult<Vec<IRNode>> {
        let mut names = Vec::new();
        while !self.at_keyword("range") {
            names.push(self.identifier("a loop variable")?);
            if self.cur_token == Token::Comma {
                self.advance();
            }
            if self.cur_token == Token::ColonAssign {
                self.advance();
            }
        }
        self.advance(); // `range`
        let start = self.cur_span.start;
        let items = self.nested(Self::parse_logic)?;
        let span = Span::new(start, self.prev_end);
        let mut names = names.into_iter();
        // (each index or key, and value: `GO_RANGE` and `GO_VALUE`)
        self.go_range_each = true;
        let made = match (names.next(), names.next()) {
            (Some(index), Some(value)) => self.for_each(label, index, Some(value), items, span, true),
            (one, _) => {
                let first = one.unwrap_or_else(|| (("_").into(), span));
                self.for_each(label, first, None, items, span, false)
            }
        };
        self.go_range_each = false;
        made
    }

    /// Go's `select { case ...: ... }` (the current token is `select`).
    pub(super) fn parse_select(&mut self) -> PResult<Vec<IRNode>> {
        let start = self.cur_span;
        self.advance(); // `select`
        let open = self.expect(Token::LBrace, "`{` after `select`")?;
        let mut nodes = Vec::new();
        // what each case works with, worked out once, before anything waits: its channel (and the
        // value it sends)
        let mut cases: Vec<(Case, Vec<IRNode>)> = Vec::new();
        self.loops.push(Some(SWITCH.into()));
        self.flows.push(Flow::Loop);
        let read = self.select_cases(open, &mut cases);
        self.flows.push(Flow::EndLoop);
        self.loops.pop();
        read?;
        if cases.iter().filter(|(c, _)| matches!(c, Case::Default)).count() > 1 {
            return Err(Diagnostic::error("a `select` has one `default`").label(start, "this `select` has more"));
        }
        let default = cases.iter().position(|(c, _)| matches!(c, Case::Default));
        let chosen = self.hidden("chosen");
        let (ready, ok, seen) = (self.hidden("ready"), self.hidden("ok"), self.hidden("seen"));
        nodes.push(IRNode::VarDecl(vec![local(&chosen, Some(-1)), local(&ready, None), local(&ok, None), local(&seen, Some(0))]));
        nodes.push(assign(&ready, Expr::Cast { expr: Part::new(int(0)), ty: Type::Bool }));
        nodes.push(assign(&ok, Expr::Cast { expr: Part::new(int(0)), ty: Type::Bool }));
        let address = |v: &str| Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(v.into())) };
        let method = |receiver: &str, name: &str, args: Vec<Expr>| Expr::Method { receiver: Part::new(Expr::Variable(receiver.into())), method: name.into(), args: args.into() };
        let choose = |i: usize| vec![assign(&chosen, int(i as i64))];
        // what tries each case (but the default): it's chosen if it can go on (a nil channel never can)
        let mut tries: Vec<Vec<IRNode>> = Vec::new();
        let mut arms = Vec::new();
        for (i, (case, body)) in cases.into_iter().enumerate() {
            let mut binds = Vec::new();
            match case {
                Case::Receive { channel, value, ok: ok_name } => {
                    let held = self.hidden("channel");
                    let got = self.hidden("received");
                    nodes.push(IRNode::VarDecl(vec![local(&held, None), local(&got, None)]));
                    nodes.push(assign(&held, channel));
                    let attempt = vec![
                        assign(&got, method(&held, "try_receive", vec![address(&ready), address(&ok)])),
                        if_then(Expr::Variable(ready.as_str().into()), choose(i)),
                    ];
                    tries.push(vec![if_then(bin(Expr::Variable(held.as_str().into()), Token::BangEqual, nothing()), attempt)]);
                    for (name, given) in [(value, Expr::Variable(got.into())), (ok_name, Expr::Variable(ok.as_str().into()))] {
                        if let Some((name, _)) = name {
                            binds.push(IRNode::VarDecl(vec![local(&name, None)]));
                            binds.push(assign(&name, given));
                        }
                    }
                }
                Case::Send { channel, value } => {
                    let (held, sent) = (self.hidden("channel"), self.hidden("sent"));
                    nodes.push(IRNode::VarDecl(vec![local(&held, None), local(&sent, None)]));
                    nodes.push(assign(&held, channel));
                    nodes.push(assign(&sent, value));
                    let attempt = vec![if_then(method(&held, "try_send", vec![Expr::Variable(sent.into())]), choose(i))];
                    tries.push(vec![if_then(bin(Expr::Variable(held.as_str().into()), Token::BangEqual, nothing()), attempt)]);
                }
                Case::Default => {}
            }
            arms.push((i, binds, body));
        }
        // each round: every case tried, from the next one each time the `select` runs (so that one
        // that's always ready, a closed channel, doesn't keep the others from their turns); the
        // first that goes on is chosen, else the default, else it waits for a channel to change
        let (first, k, at) = (self.hidden("first"), self.hidden("k"), self.hidden("at"));
        nodes.push(IRNode::VarDecl(vec![local(&first, None), local(&k, Some(0)), local(&at, Some(0))]));
        nodes.push(assign(&first, Expr::Call { name: ("__sf_select_first").into(), args: Vec::new() }));
        let n = tries.len() as i64;
        let mut which: Option<Vec<IRNode>> = None;
        for (t, attempt) in tries.into_iter().enumerate().rev() {
            let cond = bin(Expr::Variable(at.as_str().into()), Token::EqualEqual, int(t as i64));
            which = Some(vec![IRNode::If { cond, then_branch: attempt, else_branch: which }]);
        }
        let mut round = vec![assign(&seen, Expr::Call { name: ("__sf_select_seen").into(), args: Vec::new() }), assign(&k, int(0))];
        if n > 0 {
            let mut each = vec![assign(&at, bin(bin(Expr::Variable(first.as_str().into()), Token::Plus, Expr::Variable(k.as_str().into())), Token::Percent, int(n)))];
            each.extend(which.unwrap_or_default());
            let more = bin(bin(Expr::Variable(k.as_str().into()), Token::Less, int(n)), Token::AndAnd, bin(Expr::Variable(chosen.as_str().into()), Token::Less, int(0)));
            round.push(IRNode::Loop { cond: Some(more), body: each, step: vec![assign(&k, bin(Expr::Variable(k.as_str().into()), Token::Plus, int(1)))] });
            round.push(if_then(bin(Expr::Variable(chosen.as_str().into()), Token::GreaterEqual, int(0)), vec![IRNode::Break(0)]));
        }
        // (the default is chosen when no other case can go on)
        if let Some(d) = default {
            round.extend(choose(d));
            round.push(IRNode::Break(0));
        }
        round.push(IRNode::Call { name: ("__sf_select_wait").into(), args: vec![Expr::Variable(seen.as_str().into())] });
        nodes.push(IRNode::Call { name: ("__sf_select_begin").into(), args: Vec::new() });
        nodes.push(IRNode::Loop { cond: None, body: round, step: Vec::new() });
        nodes.push(IRNode::Call { name: ("__sf_select_end").into(), args: Vec::new() });
        // the chosen case's statements, in a loop that runs once, which `break` leaves
        let mut chain: Option<Vec<IRNode>> = None;
        for (i, binds, body) in arms.into_iter().rev() {
            let mut run = binds;
            run.extend(body);
            let cond = bin(Expr::Variable(chosen.as_str().into()), Token::EqualEqual, int(i as i64));
            chain = Some(vec![IRNode::If { cond, then_branch: run, else_branch: chain }]);
        }
        let mut inside = chain.unwrap_or_default();
        inside.push(IRNode::Break(0));
        nodes.push(IRNode::Loop { cond: None, body: inside, step: Vec::new() });
        Ok(nodes)
    }

    /// The cases between a `select`'s braces, up to and including its `}`: each with its
    /// statements, and the names it gives values declared (their IR names, in `Case`).
    fn select_cases(&mut self, open: Span, cases: &mut Vec<(Case, Vec<IRNode>)>) -> PResult<()> {
        loop {
            match self.cur_token {
                Token::RBrace => {
                    self.advance();
                    return Ok(());
                }
                Token::EOF => return Err(Diagnostic::error("unclosed `{` in a `select`").label(open, "this `{` is never closed")),
                _ => {}
            }
            let case_start = self.cur_span;
            let case = if self.at_keyword("default") {
                self.advance();
                Case::Default
            } else if self.at_keyword("case") {
                self.advance();
                self.select_case(case_start)?
            } else {
                return Err(self.unexpected("`case` or `default`").help("a `select`'s cases receive (`case v := <-ch:`) or send (`case ch <- v:`)"));
            };
            self.expect(Token::Colon, "`:` after the case")?;
            self.push_scope();
            self.flows.push(Flow::If);
            // (the names it gives values, declared in the case's own block: their IR names)
            let case = match case {
                Case::Receive { channel, value, ok } => {
                    let name = |parser: &mut Self, given: Option<(Name, Span)>| {
                        given.filter(|(n, _)| n != "_").map(|(n, span)| {
                            let var = parser.declare(&n, span);
                            parser.vars.insert(var.as_str().into(), VarInfo { source: n, declared: Declared::No, readonly: None, span });
                            (Name::from(var), span)
                        })
                    };
                    let value = name(self, value);
                    let ok = name(self, ok);
                    Case::Receive { channel, value, ok }
                }
                other => other,
            };
            let body = self.case_statements();
            self.flows.push(Flow::EndIf);
            self.pop_scope(self.prev_end);
            cases.push((case, body?));
        }
    }

    /// What follows `case` in a `select`, up to its `:`.
    fn select_case(&mut self, case_start: Span) -> PResult<Case> {
        let receive = |parser: &mut Self| -> PResult<Expr> {
            parser.expect(Token::ChanArrow, "`<-` and the channel to receive from")?;
            parser.parse_factor()
        };
        // `<-ch`
        if self.cur_token == Token::ChanArrow {
            return Ok(Case::Receive { channel: receive(self)?, value: None, ok: None });
        }
        // `v := <-ch`, `v, ok := <-ch`
        if self.at_short_declaration() {
            let value = self.identifier("a variable name")?;
            let ok = if self.cur_token == Token::Comma {
                self.advance();
                Some(self.identifier("a variable name")?)
            } else {
                None
            };
            self.advance(); // `:=`
            return Ok(Case::Receive { channel: receive(self)?, value: Some(value), ok });
        }
        // `ch <- x`
        let channel = self.nested(Self::parse_logic)?;
        if self.cur_token != Token::ChanArrow {
            return Err(Diagnostic::error("a `select`'s case receives or sends")
                .label(Span::new(case_start.start, self.prev_end), "neither")
                .help("`case v := <-ch:` receives from `ch`, `case ch <- v:` sends `v` on it"));
        }
        self.advance();
        let value = self.nested(Self::parse_logic)?;
        Ok(Case::Send { channel, value })
    }
}
