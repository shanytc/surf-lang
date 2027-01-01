//! C's statements, and the bodies of its functions.

use super::lex::{w, K, P};
use super::types::*;
use super::value::*;
use super::{jumps, Body, Made, Reader, St, Sym, Target, R};
use crate::frontend::names::Name;
use crate::frontend::{Expr, IRNode, Literal, Local, Token, Type};

/// What a `switch` chooses among.
#[derive(Default)]
pub struct Cases {
    /// the first and last value of each `case`, and its label
    pub values: Vec<(i64, i64, u32)>,
    pub default: Option<u32>,
    pub ty: Option<Ty>,
}

impl Reader<'_> {
    /// The body of a function: what it's made of.
    pub fn body(&mut self, b: &Body) -> R<Made> {
        let Kind::Function { returns, params, variadic, .. } = self.types.kind(b.ty).clone() else {
            return Err(self.wrong(b.at, "this isn't a function"));
        };
        self.begin(b, returns);
        self.enter();
        let name = self.own_name(b.word);
        let (mut made, mut first) = (Vec::with_capacity(params.len() + 2), Vec::new());
        let mut structs: Vec<(Name, E)> = Vec::new();
        for (i, ty) in params.iter().enumerate() {
            let word = b.params.get(i).copied().unwrap_or(0);
            if self.types.in_memory(*ty) && self.types.size(*ty).is_none() {
                return Err(self.wrong(b.at, format!("how big a `{}` is isn't known here", self.type_name(*ty))));
            }
            // (a small struct comes as a number: put in a variable of its own)
            if let Some(number) = self.types.as_number(*ty) {
                let given = self.hidden("p");
                if word != 0 {
                    let (name, holds) = (self.local_name(word), self.types.ir(*ty));
                    self.vars.push(Local { name, ty: holds, init: None, data: None });
                    self.add(word, Sym::Var { name, ty: *ty, global: false });
                    structs.push((given, self.place(Addr { base: Base::Var(name, *ty, false), off: 0 }, number, b.at)));
                }
                made.push((given, self.types.ir(number)));
                continue;
            }
            let ir = if word == 0 { self.hidden("p") } else { self.local_name(word) };
            let record = self.types.in_memory(*ty);
            let holds = if record { pointer(self.types.pointee(*ty)) } else { self.types.ir(*ty) };
            if word != 0 {
                self.add(word, if record { Sym::Held { name: ir, ty: *ty } } else { Sym::Var { name: ir, ty: *ty, global: false } });
            }
            made.push((ir, holds));
        }
        if b.word == w::MAIN {
            // (what the program was started with: asked for by name, see `args.sf`)
            for (i, (ir, ty)) in std::mem::take(&mut made).into_iter().enumerate() {
                let asked = match i {
                    0 => Expr::Call { name: "__sf_argc".into(), args: Vec::new() },
                    1 => Expr::Call { name: "__sf_argv_c".into(), args: Vec::new() },
                    _ => cast(int(0), ty.clone()),
                };
                first.push(St::Node(IRNode::Assign { name: ir, value: asked }));
                self.vars.push(Local { name: ir, ty, init: None, data: None });
            }
        }
        if variadic {
            let ir = self.hidden("rest");
            self.rest = Some(ir);
            made.push((ir, bytes()));
        }
        let number = self.types.as_number(returns);
        if self.types.in_memory(returns) && number.is_none() {
            let ir = self.hidden("result");
            let to = pointer(self.types.pointee(returns));
            self.result = Some(ir);
            made.insert(0, (ir, to));
        }
        for (ir, _) in &mut made {
            *ir = self.param_name(ir);
        }
        self.out = first;
        for (given, to) in structs {
            let value = E { v: V::Val(var(given)), ..to };
            self.write(&to, &value);
        }
        self.i = b.start + 1;
        self.block()?;
        self.leave();
        if let Some((_, (_, _, at))) = self.labels.iter().find(|(_, (_, there, _))| !there).map(|(word, l)| (*word, *l)) {
            return Err(self.wrong(at, "there's no such label in this function"));
        }
        let mut out = std::mem::take(&mut self.out);
        if self.labelled {
            let mut ids = self.ids;
            let into = self.hidden("into");
            let state = self.hidden("state");
            let (used_into, used_state) = jumps::structured(&mut out, &mut ids, into, state);
            for (used, name) in [(used_into, into), (used_state, state)] {
                if used {
                    self.vars.push(Local { name, ty: Type::Int, init: None, data: None });
                }
            }
        }
        let (mut nodes, falls) = jumps::nodes(out);
        let gives = match self.result {
            Some(_) => bytes(),
            None => self.types.ir(number.unwrap_or(returns)),
        };
        if falls && gives != Type::Void {
            let nothing = self.nothing(b.at);
            nodes.push(IRNode::Return(nothing));
        }
        let vars = std::mem::take(&mut self.vars);
        if !vars.is_empty() {
            nodes.insert(0, IRNode::VarDecl(vars));
        }
        Ok(Made { node: IRNode::Function { name, params: made.clone(), return_type: gives.clone(), body: nodes }, name, params: made, gives })
    }

    /// Statements up to the `}` of the `{` before them.
    fn block(&mut self) -> R<()> {
        self.enter();
        while !self.eat(P::RBrace) {
            self.statement()?;
        }
        self.leave();
        Ok(())
    }

    /// The statements of `({ ... })`, and the value of the last.
    pub fn settled_block(&mut self) -> R<Option<E>> {
        self.flush();
        let (statement, depth) = (std::mem::replace(&mut self.statement, false), std::mem::take(&mut self.depth));
        self.enter();
        let mut last = None;
        while !self.eat(P::RBrace) {
            if let Some(e) = last.take() {
                self.unused(e);
            }
            let t = self.tok();
            let expression = t.k != K::Ident && !t.is(P::LBrace) && !t.is(P::Semi) || t.k == K::Ident && t.v >= w::LAST_KEYWORD && !self.starts_type(&t) && !self.toks[self.i + 1].is(P::Colon);
            if expression {
                let e = self.expression()?;
                self.want(P::Semi)?;
                let e = self.decayed(e);
                let e = self.settled(e);
                // (its names end here: what it's worth doesn't)
                last = Some(if e.ty == VOID { e } else { self.kept(e) });
            } else {
                self.statement()?;
            }
        }
        self.leave();
        (self.statement, self.depth) = (statement, depth);
        Ok(last)
    }

    /// What `read` puts out, by itself.
    fn apart<T>(&mut self, read: impl FnOnce(&mut Self) -> R<T>) -> R<(T, Vec<St>)> {
        let outer = std::mem::take(&mut self.out);
        let made = read(self);
        let out = std::mem::replace(&mut self.out, outer);
        Ok((made?, out))
    }

    /// An expression whose value isn't used: a statement.
    fn effect(&mut self) -> R<()> {
        self.statement = true;
        let e = self.expression();
        self.statement = false;
        self.unused(e?);
        Ok(())
    }

    fn within(&mut self, target: Target) -> R<()> {
        self.targets.push(target);
        self.statement()?;
        self.targets.pop();
        Ok(())
    }

    fn statement(&mut self) -> R<()> {
        let t = self.tok();
        if t.k == K::Punct {
            if t.is(P::LBrace) {
                self.i += 1;
                return self.block();
            }
            if t.is(P::Semi) {
                self.i += 1;
                return Ok(());
            }
        } else if t.k == K::Pack {
            self.pack = i64::from(t.v);
            self.i += 1;
            return Ok(());
        } else if t.k == K::End {
            return Err(self.unexpected("a `}`"));
        } else if t.k == K::Ident {
            if t.v < w::LAST_KEYWORD {
                self.i += 1;
                match t.v {
                    w::IF => return self.choose(),
                    w::WHILE => return self.while_loop(),
                    w::DO => return self.do_loop(),
                    w::FOR => return self.for_loop(),
                    w::SWITCH => return self.switch(),
                    w::CASE => {
                        let first = self.constant()?;
                        let last = if self.eat(P::Dots) { self.constant()? } else { first };
                        self.want(P::Colon)?;
                        let label = self.new_id();
                        let Some(cases) = self.switches.last_mut() else { return Err(self.wrong(t.at, "a `case` belongs in a `switch`")) };
                        let ty = cases.ty.unwrap_or(INT);
                        let (first, last) = (self.types.wrap(first, ty), self.types.wrap(last, ty));
                        let key = |n: i64| if self.types.is_unsigned(ty) { i128::from(n as u64) } else { i128::from(n) };
                        if cases.values.iter().any(|(a, b, _)| key(*a) <= key(last) && key(first) <= key(*b)) {
                            return Err(self.wrong(t.at, format!("there's a `case {first}` in this `switch` already")));
                        }
                        if key(first) <= key(last) {
                            cases.values.push((first, last, label));
                        }
                        self.out.push(St::Label(label));
                        return self.labelled_statement();
                    }
                    w::DEFAULT => {
                        self.want(P::Colon)?;
                        let label = self.new_id();
                        let Some(cases) = self.switches.last_mut() else { return Err(self.wrong(t.at, "a `default` belongs in a `switch`")) };
                        cases.default = Some(label);
                        self.out.push(St::Label(label));
                        return self.labelled_statement();
                    }
                    w::GOTO => {
                        let at = self.tok().at;
                        let name = self.name()?;
                        self.want(P::Semi)?;
                        let id = self.label(name, None, at);
                        self.labelled = true;
                        self.out.push(St::Goto(id));
                        return Ok(());
                    }
                    w::BREAK => {
                        self.want(P::Semi)?;
                        let st = match self.targets.last() {
                            Some(Target::Loop(id)) => St::Break(*id),
                            Some(Target::Switch(end)) => St::Goto(*end),
                            None => return Err(self.wrong(t.at, "a `break` belongs in a loop or a `switch`")),
                        };
                        self.out.push(st);
                        return Ok(());
                    }
                    w::CONTINUE => {
                        self.want(P::Semi)?;
                        let around = self.targets.iter().rev().find_map(|t| if let Target::Loop(id) = t { Some(*id) } else { None });
                        let Some(id) = around else { return Err(self.wrong(t.at, "a `continue` belongs in a loop")) };
                        self.out.push(St::Continue(id));
                        return Ok(());
                    }
                    w::RETURN => return self.give_back(t.at),
                    w::ELSE => return Err(self.wrong(t.at, "this `else` has no `if`")),
                    w::ASM | w::ASM_ => return Err(self.wrong(t.at, "assembly written in C isn't supported")),
                    _ => self.i -= 1,
                }
            } else if self.toks[self.i + 1].is(P::Colon) {
                self.i += 2;
                let id = self.label(t.v, Some(()), t.at);
                self.labelled = true;
                if let Some((at, word)) = self.twice.take() {
                    return Err(self.wrong(at, format!("the label `{}` is there twice", self.words.text(word))));
                }
                self.out.push(St::Label(id));
                return self.labelled_statement();
            }
            if self.starts_type(&t) || t.v == w::STATIC_ASSERT || t.v == w::EXTENSION && self.starts_type(&self.toks[self.i + 1]) {
                return self.local_declaration();
            }
        }
        self.effect()?;
        self.want(P::Semi)
    }

    /// What a label is before: a statement, a declaration, or the end of its block.
    fn labelled_statement(&mut self) -> R<()> {
        if self.tok().is(P::RBrace) { Ok(()) } else { self.statement() }
    }

    /// The number of label `word`, which is here if `here`.
    fn label(&mut self, word: u32, here: Option<()>, at: u32) -> u32 {
        let next = self.ids;
        let label = self.labels.entry(word).or_insert((next, false, at));
        if label.0 == next {
            self.ids += 1;
        }
        if here.is_some() {
            if label.1 {
                self.twice = Some((at, word));
            }
            label.1 = true;
        }
        label.0
    }

    pub fn new_id(&mut self) -> u32 {
        self.ids += 1;
        self.ids - 1
    }

    fn choose(&mut self) -> R<()> {
        self.want(P::LParen)?;
        let cond = self.condition()?;
        self.want(P::RParen)?;
        let ((), yes) = self.apart(|r| r.statement())?;
        let mut no = Vec::new();
        if self.tok().is_word(w::ELSE) {
            self.i += 1;
            ((), no) = self.apart(|r| r.statement())?;
        }
        let labels = |list: &[St]| list.iter().any(jumps::has_labels);
        match cond {
            // (known now: one side only, unless there's a way into the other)
            Expr::Literal(Literal::Int(n)) if !labels(if n != 0 { &no } else { &yes }) => {
                let side = if n != 0 { yes } else { no };
                self.out.extend(side);
            }
            cond => {
                if !yes.is_empty() || !no.is_empty() || calls(&cond) {
                    self.out.push(St::If(cond, yes, no));
                }
            }
        }
        Ok(())
    }

    /// `cond`, with what has to be done before it, as a loop's: the condition itself, or none, and what its body starts with.
    fn loop_condition(&mut self, id: u32, cond: Expr, before: Vec<St>) -> (Option<Expr>, Vec<St>) {
        if let Expr::Literal(Literal::Int(n)) = cond
            && n != 0
        {
            return (None, before);
        }
        if before.is_empty() {
            return (Some(cond), before);
        }
        let mut start = before;
        start.push(St::If(cond, Vec::new(), vec![St::Break(id)]));
        (None, start)
    }

    fn while_loop(&mut self) -> R<()> {
        self.want(P::LParen)?;
        let (cond, before) = self.apart(|r| r.condition())?;
        self.want(P::RParen)?;
        let id = self.new_id();
        let ((), body) = self.apart(|r| r.within(Target::Loop(id)))?;
        self.round(id, cond, before, body, Vec::new());
        Ok(())
    }

    fn round(&mut self, id: u32, cond: Expr, before: Vec<St>, body: Vec<St>, step: Vec<St>) {
        if let Expr::Literal(Literal::Int(0)) = cond
            && !body.iter().any(jumps::has_labels)
        {
            // (never)
            self.out.extend(before);
            return;
        }
        let (cond, mut start) = self.loop_condition(id, cond, before);
        start.extend(body);
        self.out.push(St::Loop(id, cond, start, step));
    }

    fn do_loop(&mut self) -> R<()> {
        let id = self.new_id();
        let ((), body) = self.apart(|r| r.within(Target::Loop(id)))?;
        if !self.tok().is_word(w::WHILE) {
            return Err(self.unexpected("`while`"));
        }
        self.i += 1;
        self.want(P::LParen)?;
        let (cond, mut step) = self.apart(|r| r.condition())?;
        self.want(P::RParen)?;
        self.want(P::Semi)?;
        match cond {
            // (once: `do { ... } while (0)`)
            Expr::Literal(Literal::Int(0)) if step.is_empty() => self.out.push(St::Block(id, body)),
            Expr::Literal(Literal::Int(n)) if n != 0 => self.out.push(St::Loop(id, None, body, step)),
            cond => {
                step.push(St::If(cond, Vec::new(), vec![St::Break(id)]));
                self.out.push(St::Loop(id, None, body, step));
            }
        }
        Ok(())
    }

    fn for_loop(&mut self) -> R<()> {
        self.want(P::LParen)?;
        self.enter();
        if self.starts_type(&self.tok()) {
            self.local_declaration()?;
        } else if !self.eat(P::Semi) {
            self.effect()?;
            self.want(P::Semi)?;
        }
        let (cond, before) = if self.tok().is(P::Semi) { (int(1), Vec::new()) } else { self.apart(|r| r.condition())? };
        self.want(P::Semi)?;
        let step = if self.tok().is(P::RParen) { Vec::new() } else { self.apart(|r| r.effect())?.1 };
        self.want(P::RParen)?;
        let id = self.new_id();
        let ((), body) = self.apart(|r| r.within(Target::Loop(id)))?;
        self.leave();
        self.round(id, cond, before, body, step);
        Ok(())
    }

    fn switch(&mut self) -> R<()> {
        self.want(P::LParen)?;
        let e = self.expression()?;
        self.want(P::RParen)?;
        if !self.types.is_integer(e.ty) {
            return Err(self.wrong(e.at, format!("a `switch` is on a whole number, not a `{}`", self.type_name(e.ty))));
        }
        let ty = self.types.promoted(e.ty);
        // (as it is: a `char`'s cases are ints, and so is what they're compared with)
        let e = self.converted(e, ty);
        let e = self.settled(e);
        let e = match &e.v {
            V::Int(_) => e,
            V::Var(name) if self.is_private(name) => e,
            _ => self.kept(e),
        };
        let on = self.value(&e);
        self.labelled = true;
        let end = self.new_id();
        self.switches.push(Cases { ty: Some(ty), ..Cases::default() });
        let ((), body) = self.apart(|r| r.within(Target::Switch(end)))?;
        let mut cases = self.switches.pop().unwrap_or_default();
        let other = cases.default.unwrap_or(end);
        if let V::Int(n) = e.v {
            let key = |n: i64| if self.types.is_unsigned(ty) { i128::from(n as u64) } else { i128::from(n) };
            let to = cases.values.iter().find(|(a, b, _)| (key(*a)..=key(*b)).contains(&key(n))).map_or(other, |c| c.2);
            self.out.push(St::Goto(to));
        } else {
            if self.types.is_unsigned(ty) {
                cases.values.sort_by_key(|c| c.0 as u64);
            } else {
                cases.values.sort_by_key(|c| c.0);
            }
            // (those one after another that go the same way: one. A `case` with nothing between it and the next is that one's)
            let mut same = crate::fast::HashMap::default();
            for pair in body.windows(2) {
                if let [St::Label(a), St::Label(b)] = pair {
                    same.insert(*a, *b);
                }
            }
            let to = |mut l: u32| {
                while let Some(next) = same.get(&l) {
                    l = *next;
                }
                l
            };
            let other = to(other);
            let mut ranges: Vec<(i64, i64, u32)> = Vec::with_capacity(cases.values.len());
            for (a, b, l) in cases.values {
                let l = to(l);
                match ranges.last_mut() {
                    Some(last) if last.2 == l && last.1.wrapping_add(1) == a => last.1 = b,
                    _ => ranges.push((a, b, l)),
                }
            }
            ranges.retain(|r| r.2 != other);
            self.chosen(&on, ty, &ranges, other);
        }
        self.out.extend(body);
        self.out.push(St::Label(end));
        Ok(())
    }

    /// Goes to the label of the one of `ranges`, in order, that `on` is in, or to `other`.
    fn chosen(&mut self, on: &Expr, ty: Ty, ranges: &[(i64, i64, u32)], other: u32) {
        let mut ways: Vec<u32> = Vec::new();
        for r in ranges {
            if !ways.contains(&r.2) {
                ways.push(r.2);
            }
        }
        if ranges.len() > 8 || ways.len() > 5 {
            // (half of them at a time)
            let (low, high) = ranges.split_at(ranges.len() / 2);
            let below = binary(on.clone(), Token::Less, self.number(high[0].0, ty));
            let outer = std::mem::take(&mut self.out);
            self.chosen(on, ty, low, other);
            let yes = std::mem::take(&mut self.out);
            self.chosen(on, ty, high, other);
            let no = std::mem::replace(&mut self.out, outer);
            self.out.push(St::If(below, yes, no));
            return;
        }
        let mut chain = vec![St::Goto(other)];
        for way in ways.into_iter().rev() {
            let mut cond: Option<Expr> = None;
            for (a, b, _) in ranges.iter().filter(|r| r.2 == way) {
                let first = self.number(*a, ty);
                let is = if a == b {
                    binary(on.clone(), Token::EqualEqual, first)
                } else {
                    let last = self.number(*b, ty);
                    binary(binary(on.clone(), Token::GreaterEqual, first), Token::AndAnd, binary(on.clone(), Token::LessEqual, last))
                };
                cond = Some(match cond {
                    Some(all) => binary(all, Token::OrOr, is),
                    None => is,
                });
            }
            if let Some(cond) = cond {
                chain = vec![St::If(cond, vec![St::Goto(way)], chain)];
            }
        }
        self.out.extend(chain);
    }

    /// What a function gives where nothing says what.
    fn nothing(&mut self, at: u32) -> Option<Expr> {
        let returns = self.returns;
        if returns == VOID {
            return None;
        }
        if let Some(result) = self.result {
            return Some(cast(var(result), bytes()));
        }
        let ty = self.types.as_number(returns).unwrap_or(returns);
        let zero = self.e(V::Int(0), ty, at);
        Some(self.value(&zero))
    }

    fn give_back(&mut self, at: u32) -> R<()> {
        let returns = self.returns;
        if self.eat(P::Semi) {
            let value = self.nothing(at);
            self.out.push(St::Node(IRNode::Return(value)));
            return Ok(());
        }
        let e = self.expression()?;
        self.want(P::Semi)?;
        if returns == VOID {
            // (`return f();` of a function that gives nothing)
            if e.ty != VOID {
                return Err(self.wrong(at, "this function gives nothing back: it's `void`"));
            }
            self.unused(e);
            self.out.push(St::Node(IRNode::Return(None)));
            return Ok(());
        }
        let e = self.given(e, returns, "returned")?;
        if self.types.in_memory(returns) {
            let e = self.settled(e);
            if let Some(result) = self.result {
                let of = self.types.pointee(returns);
                let there = self.e(V::Mem(Addr { base: Base::At(var(result), of), off: 0 }), returns, at);
                self.write(&there, &e);
            }
            // (a small one as a number, and of a big one where it is)
            let value = if self.result.is_some() { self.nothing(at) } else { Some(self.passed(&e)) };
            self.out.push(St::Node(IRNode::Return(value)));
            return Ok(());
        }
        // (`return p++`: nobody sees the function's own p after it)
        self.after.clear();
        let value = self.value(&e);
        self.out.push(St::Node(IRNode::Return(Some(value))));
        Ok(())
    }

    /// All that's to be done after what's been read, done.
    pub fn flush(&mut self) {
        let from = self.after_from.min(self.after.len());
        for node in self.after.split_off(from) {
            self.put(node);
        }
    }

    /// What `read` reads, a part of an expression: what's to be done after a part of it, where a `,`, `&&`, `||` or `?` says it's
    /// done by then, is only what's written in it (`text[n++] = a ? b : c`: n is one more only after all of this).
    pub fn within_own<T>(&mut self, read: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let from = std::mem::replace(&mut self.after_from, self.after.len());
        let made = read(self);
        self.after_from = from;
        made
    }

    /// What's been put out so far, kept while something else is read; `take_back` it then.
    pub fn put_aside(&mut self) -> (Vec<St>, Vec<IRNode>, usize) {
        (std::mem::take(&mut self.out), std::mem::take(&mut self.after), std::mem::take(&mut self.after_from))
    }

    pub fn take_back(&mut self, aside: (Vec<St>, Vec<IRNode>, usize)) {
        (self.out, self.after, self.after_from) = aside;
    }

    /// The name of a new hidden variable of this function.
    pub fn hidden(&mut self, what: &str) -> Name {
        self.temps += 1;
        // (`lower` has names like these for its own: `_.t1`)
        format!("{}_.c_{what}{}_var", self.function_name, self.temps).into()
    }
}
