//! Lambdas: a function written where it's used, as a value.
//!
//! - Rust: `|x| x + 1`, `|a: int, b: int| -> int { a + b }`, `|| 5`, `move |x| x + n`
//! - JavaScript, TypeScript, C#: `x => x + 1`, `(a, b) => a + b`, `(a: int) => { return a; }`
//! - Java, Kotlin: `(a, b) -> a + b`, `x -> x + 1`
//! - Python: `lambda a, b: a + b`
//! - C++: `[=](int x) { return x + n; }`, `[&]`, `[n]`, `[](int a) -> int { ... }`
//! - Go: `func(x int) int { return x + n }`
//!
//! A lambda can use the variables of the function it's written in: it's a closure. The parser
//! makes a function of it (`__sf_lambda3`), which the rest of the compiler sees as any other,
//! and leaves `#closure("__sf_lambda3", n, total)` where the lambda is written: the function's
//! name, then the variables of the function around it that its body uses. How those reach the
//! body is `lower`'s work (see "functions as values" there).

use crate::frontend::names::Name;
use super::*;
use crate::frontend::structs;

/// A lambda's parameter: its name, where it's written, and its type if one is.
pub(super) struct LambdaParam {
    name: Name,
    span: Span,
    ty: Option<(Type, Span)>,
    /// the names a tuple given is unpacked to, `|(k, v)|` (the parameter's name is then hidden)
    parts: Vec<(Name, Span)>,
}

impl Parser {
    /// Whether `(` here starts an arrow lambda: `(a, b) => ...`, `(a: int) -> ...`, `() => ...`.
    /// (`(p)->x` with a variable `p` is C's member access, and `(p)` isn't a lambda's list.)
    pub(super) fn at_arrow_lambda(&mut self) -> bool {
        if self.cur_token != Token::LParen {
            return false;
        }
        // the tokens up to the matching `)`: names, types, `,` and `:` only
        let mut n = 0;
        let mut names = Vec::new();
        loop {
            match self.peek_nth(n).clone() {
                Token::RParen => break,
                Token::Identifier(w) => names.push(w),
                Token::Comma | Token::Colon | Token::Star | Token::Question => {}
                _ => return false,
            }
            n += 1;
        }
        let fat = *self.peek_nth(n + 1) == Token::Assign && *self.peek_nth(n + 2) == Token::Greater;
        let thin = *self.peek_nth(n + 1) == Token::Arrow;
        fat || (thin && !(names.len() == 1 && self.lookup(&names[0]).is_some()))
    }

    /// Whether the name here starts a lambda with one parameter: `x => ...`, `x -> ...`.
    pub(super) fn at_name_lambda(&mut self, name: &str) -> bool {
        if self.case_value || KEYWORDS.contains(&name) {
            return false;
        }
        let fat = *self.peek() == Token::Assign && *self.peek_nth(1) == Token::Greater && self.peek_span_adjacent();
        let thin = *self.peek() == Token::Arrow && self.lookup(name).is_none() && !self.global_names.contains(name) && !self.in_arm;
        fat || thin
    }

    /// Whether the `=` and `>` ahead are written together (`=>`).
    fn peek_span_adjacent(&mut self) -> bool {
        self.peek_nth(1);
        match (self.peeked.front(), self.peeked.get(1)) {
            (Some((_, a)), Some((_, b))) => a.end == b.start,
            _ => false,
        }
    }

    /// Whether `[` here starts a C++ lambda: `[=](...)`, `[&](...)`, `[a, &b](...)`, `[]{ ... }`.
    pub(super) fn at_cpp_lambda(&mut self) -> bool {
        if self.cur_token != Token::LBracket {
            return false;
        }
        let mut n = 0;
        loop {
            match self.peek_nth(n) {
                Token::RBracket => break,
                Token::Identifier(_) | Token::Comma | Token::Ampersand | Token::Assign => {}
                _ => return false,
            }
            n += 1;
        }
        // (`[a](...)`: an array of one value isn't called)
        *self.peek_nth(n + 1) == Token::LParen && self.cpp_list_then_body(n + 1)
    }

    /// Whether the `(` at `peek_nth(at)` closes before a `{` or a `->`: a lambda's parameters.
    fn cpp_list_then_body(&mut self, at: usize) -> bool {
        let mut depth = 0usize;
        let mut n = at;
        loop {
            match self.peek_nth(n) {
                Token::LParen => depth += 1,
                Token::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                Token::EOF | Token::SemiColon | Token::LBrace => return false,
                _ => {}
            }
            n += 1;
        }
        matches!(self.peek_nth(n + 1), Token::LBrace | Token::Arrow)
    }

    /// Rust's `|a, b| body`; the current token is `|` or `||`.
    pub(super) fn rust_lambda(&mut self, start: usize) -> PResult<Expr> {
        let mut params = Vec::new();
        if self.cur_token == Token::OrOr {
            self.advance();
        } else {
            let open = self.cur_span;
            self.advance(); // `|`
            while self.cur_token != Token::Pipe {
                // (`|&x|`, `|&&x|`: what's referred to, the value itself)
                while matches!(self.cur_token, Token::Ampersand | Token::AndAnd) {
                    self.advance();
                }
                params.push(self.lambda_param(false)?);
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing(Token::Pipe, open, "`|` after the lambda's parameters")?;
        }
        let result = self.lambda_result()?;
        self.lambda(start, params, result)
    }

    /// `(a, b) => body`, `(a, b) -> body`; the current token is `(`.
    pub(super) fn arrow_lambda(&mut self, start: usize) -> PResult<Expr> {
        let open = self.cur_span;
        self.advance(); // `(`
        let mut params = Vec::new();
        while self.cur_token != Token::RParen {
            params.push(self.lambda_param(true)?);
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing(Token::RParen, open, "`)` after the lambda's parameters")?;
        self.lambda_arrow();
        self.lambda(start, params, None)
    }

    /// `x => body`, `x -> body`; the current token is the name.
    pub(super) fn name_lambda(&mut self, start: usize) -> PResult<Expr> {
        let (name, span) = self.identifier("a parameter name")?;
        self.lambda_arrow();
        self.lambda(start, vec![LambdaParam { name, span, ty: None, parts: Vec::new() }], None)
    }

    /// The `=>` or `->` of an arrow lambda, read.
    fn lambda_arrow(&mut self) {
        if self.cur_token == Token::Assign {
            self.advance();
        }
        self.advance();
    }

    /// Python's `lambda a, b: body`; the current token is `lambda`.
    pub(super) fn python_lambda(&mut self, start: usize) -> PResult<Expr> {
        self.advance(); // `lambda`
        let mut params = Vec::new();
        // (a `:` ends the parameters: none has a type)
        while self.cur_token != Token::Colon {
            let (name, span) = self.identifier("a parameter name")?;
            params.push(LambdaParam { name, span, ty: None, parts: Vec::new() });
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect(Token::Colon, "`:` and the lambda's value")?;
        self.lambda(start, params, None)
    }

    /// C++'s `[=](int x) -> int { ... }`; the current token is `[`. What's between the brackets
    /// says how variables are captured in C++: here they're shared, whatever it says.
    pub(super) fn cpp_lambda(&mut self, start: usize) -> PResult<Expr> {
        while self.cur_token != Token::RBracket {
            self.advance();
        }
        self.advance(); // `]`
        let open = self.cur_span;
        self.advance(); // `(`
        let mut params = Vec::new();
        while self.cur_token != Token::RParen {
            params.push(self.lambda_param(true)?);
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing(Token::RParen, open, "`)` after the lambda's parameters")?;
        let result = self.lambda_result()?;
        self.lambda(start, params, result)
    }

    /// Go's `func(x int, y int) int { ... }`; the current token is `func`.
    pub(super) fn go_lambda(&mut self, start: usize) -> PResult<Expr> {
        self.advance(); // `func`
        let open = self.cur_span;
        self.advance(); // `(`
        let mut params: Vec<LambdaParam> = Vec::new();
        while self.cur_token != Token::RParen {
            let (name, span) = self.identifier("a parameter name")?;
            // `a, b int`: the type after the last name is every name's before it
            let ty = if matches!(self.cur_token, Token::Comma | Token::RParen) { None } else { Some(self.parse_type()?) };
            if let Some(ty) = &ty {
                for earlier in params.iter_mut().rev().take_while(|p| p.ty.is_none()) {
                    earlier.ty = Some(ty.clone());
                }
            }
            params.push(LambdaParam { name, span, ty, parts: Vec::new() });
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing(Token::RParen, open, "`)` after the function's parameters")?;
        let result = if self.cur_token == Token::LBrace { None } else { Some(self.parse_type()?) };
        self.lambda(start, params, result)
    }

    /// One parameter of a lambda: `x`, `x: int`, (`c_style`) `int x`, and a tuple unpacked,
    /// `(k, v)` (Rust's, for each of a map's pairs: `m.iter().filter(|(k, v)| ...)`).
    fn lambda_param(&mut self, c_style: bool) -> PResult<LambdaParam> {
        if self.cur_token == Token::LParen {
            let open = self.cur_span;
            self.advance();
            let mut parts = Vec::new();
            while self.cur_token != Token::RParen {
                // (Rust's `|(&k, v)|`: the key itself)
                if self.cur_token == Token::Ampersand {
                    self.advance();
                }
                parts.push(self.identifier("a name for one of the tuple's values")?);
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing(Token::RParen, open, "`)` after the tuple's names")?;
            let ty = if self.cur_token == Token::Colon {
                self.advance();
                Some(self.parse_type()?)
            } else {
                None
            };
            let span = Span::new(open.start, self.prev_end);
            return Ok(LambdaParam { name: format!("tuple_{}_", open.start).into(), span, ty, parts });
        }
        if c_style && self.at_type_name() && matches!(self.peek(), Token::Identifier(_) | Token::Star) {
            let (ty, at) = self.parse_type()?;
            let (name, span) = self.identifier("a parameter name")?;
            return Ok(LambdaParam { name, span, ty: Some((ty, at)), parts: Vec::new() });
        }
        let (name, span) = self.identifier("a parameter name")?;
        let ty = if self.cur_token == Token::Colon {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };
        Ok(LambdaParam { name, span, ty, parts: Vec::new() })
    }

    /// `-> int` after a lambda's parameters, if it's written.
    fn lambda_result(&mut self) -> PResult<Option<(Type, Span)>> {
        if self.cur_token != Token::Arrow {
            return Ok(None);
        }
        self.advance();
        Ok(Some(self.parse_type()?))
    }

    /// A lambda whose parameters (and result, if written) were just read: its body, a value or
    /// a block, is read here, and a function is made of it. `start` is where the lambda starts.
    fn lambda(&mut self, start: usize, params: Vec<LambdaParam>, result: Option<(Type, Span)>) -> PResult<Expr> {
        self.lambda_count += 1;
        let name = format!("__sf_lambda{}", self.lambda_count);
        // the function around it waits: what's known of it comes back when the lambda ends
        let outer_func = self.current_func.replace(name.as_str().into());
        let outer_flows = std::mem::take(&mut self.flows);
        let outer_decls = std::mem::take(&mut self.decls);
        let outer_counts = std::mem::take(&mut self.name_counts);
        let outer_hidden = std::mem::replace(&mut self.hidden_count, 0);
        let outer_loops = std::mem::take(&mut self.loops);
        let outer_narrowed = std::mem::take(&mut self.narrowed);
        let outer_return = std::mem::replace(&mut self.return_type, result.as_ref().map_or(Type::Void, |(ty, _)| ty.clone()));
        let outer_unwritten = std::mem::replace(&mut self.return_unwritten, result.is_none());
        let outer_arm = std::mem::take(&mut self.in_arm);
        let outer_want = std::mem::take(&mut self.want_value);
        let outer_hoisted = std::mem::take(&mut self.hoisted);
        // (a lambda in a global's value: its variables are its own, not globals)
        let outer_top = std::mem::replace(&mut self.at_top_level, false);
        self.flows.push(Flow::Function);
        // (the lambda's own scope, inside those of the function around it: its variables are seen)
        self.push_scope();
        let made = self.lambda_function(&name, params, result);
        self.pop_scope(self.prev_end);
        self.at_top_level = outer_top;
        self.hoisted = outer_hoisted;
        self.want_value = outer_want;
        self.in_arm = outer_arm;
        self.return_unwritten = outer_unwritten;
        self.return_type = outer_return;
        self.narrowed = outer_narrowed;
        self.loops = outer_loops;
        self.hidden_count = outer_hidden;
        self.name_counts = outer_counts;
        let decls = std::mem::replace(&mut self.decls, outer_decls);
        self.func_decls.entry(name.as_str().into()).or_default().extend(decls);
        let flows = std::mem::replace(&mut self.flows, outer_flows);
        self.lifted_flows.append(flows);
        self.current_func = outer_func;
        let node = made?;
        let _ = start;
        Ok(self.closure_of(name, node))
    }

    /// A lambda where it's written, once the function made of it (`node`, named `name`) is:
    /// the function is kept for the end of the program, and what's left is its name with the
    /// variables of the function around it that its body uses.
    fn closure_of(&mut self, name: String, node: IRNode) -> Expr {
        // the variables of the function around it that the body uses: not its own (which start
        // with its name), not globals
        let mut captured = Vec::new();
        if let IRNode::Function { body, .. } = &node {
            let own = format!("{name}_");
            // (a variable is also named where it's given a value, and where it's printed alone)
            let named = std::cell::RefCell::new(Vec::new());
            let outer = |v: &Name| !v.starts_with(&own) && !v.starts_with(GLOBAL_PREFIX);
            crate::frontend::optimize::visit(
                body,
                &mut |node| match node {
                    IRNode::Assign { name: v, .. } if outer(v) => named.borrow_mut().push(v.clone()),
                    IRNode::Print { args, .. } => {
                        for a in args {
                            if let PrintArg::Variable(v) = a
                                && outer(v)
                            {
                                named.borrow_mut().push(v.clone());
                            }
                        }
                    }
                    _ => {}
                },
                &mut |e| {
                    if let Expr::Variable(v) = e
                        && outer(v)
                    {
                        named.borrow_mut().push(v.clone());
                    }
                },
            );
            for v in named.into_inner() {
                if !captured.contains(&v) {
                    captured.push(v);
                }
            }
            crate::frontend::optimize::visit(body, &mut |_| {}, &mut |e| {
                // (a lambda inside this one: what it takes from further out comes through here)
                if let Expr::Call { name: marker, args } = e
                    && marker == structs::CLOSURE
                {
                    for a in args.iter().skip(1) {
                        if let Expr::Variable(v) = a
                            && !v.starts_with(&own)
                            && !captured.contains(v)
                        {
                            captured.push(v.clone());
                        }
                    }
                }
            });
        }
        self.lifted.push(node);
        let mut args = vec![Expr::Literal(Literal::String(name.into()))];
        args.extend(captured.into_iter().map(Expr::Variable));
        Expr::Call { name: structs::CLOSURE.into(), args }
    }

    /// A function written inside another (`fn helper(x) { ... }`, Python's `def helper(x):`): a
    /// variable of that name, which holds a lambda. It sees the variables of the function around
    /// it, and itself (so it can call itself). The current token is `fn`.
    pub(super) fn nested_function(&mut self) -> PResult<Vec<IRNode>> {
        let start = self.cur_span.start;
        self.advance(); // `fn`
        let (name, span) = self.identifier("a function name")?;
        let var = self.declare(&name, span);
        self.vars.insert(var.as_str().into(), VarInfo { source: name, declared: Declared::No, readonly: None, span });
        let open = self.cur_span;
        self.advance(); // `(`
        let mut params = Vec::new();
        while self.cur_token != Token::RParen {
            params.push(self.lambda_param(true)?);
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing(Token::RParen, open, "`)` after the function's parameters")?;
        let result = self.lambda_result()?;
        self.def_block = self.cur_token == Token::Colon;
        let made = self.lambda(start, params, result);
        self.def_block = false;
        let value = made?;
        Ok(vec![IRNode::VarDecl(vec![Local { name: var.as_str().into(), ty: Type::Infer, init: None, data: None }]), IRNode::Assign { name: var.into(), value }])
    }

    /// Whether a lambda starts here, in any of its forms.
    pub(super) fn at_lambda(&mut self) -> bool {
        match self.cur_token.clone() {
            Token::Pipe | Token::OrOr => true,
            // (one in parentheses: `x |> (v => v + 1)`)
            Token::LParen
                if matches!(self.peek(), Token::Pipe | Token::OrOr)
                    || matches!(self.peek(), Token::Identifier(w) if w == "lambda")
                    || (matches!(self.peek(), Token::Identifier(_)) && *self.peek_nth(1) == Token::Assign && *self.peek_nth(2) == Token::Greater) =>
            {
                true
            }
            Token::LParen => self.at_arrow_lambda(),
            Token::LBracket => self.at_cpp_lambda(),
            Token::Identifier(id) => {
                (id == "lambda" && self.lookup("lambda").is_none())
                    || (id == "move" && matches!(self.peek(), Token::Pipe | Token::OrOr))
                    || (id == "func" && *self.peek() == Token::LParen)
                    || self.at_name_lambda(&id)
            }
            _ => false,
        }
    }

    /// `call` (a call with `_` for some of its arguments: `add(5, _)`) as a function of the
    /// arguments left out: a lambda that takes them, in order, and makes the call. `holes` are
    /// the names standing for them in `call`, each with where its `_` is written.
    pub(super) fn partial(&mut self, mut call: Expr, holes: Vec<(Name, Span)>) -> Expr {
        self.lambda_count += 1;
        let name = format!("__sf_lambda{}", self.lambda_count);
        let mut params = vec![(Name::from(structs::ENV), Type::Pointer(Box::new(Type::U8)))];
        let mut vars = vec![format!("{name}_{}{VAR_NAME_EXTENSION}", structs::ENV)];
        for (i, (hole, span)) in holes.iter().enumerate() {
            let param = format!("hole{i}");
            let var = format!("{name}_{param}{VAR_NAME_EXTENSION}");
            replace_variable(&mut call, hole, &var);
            self.vars.insert(var.as_str().into(), VarInfo { source: ("_").into(), declared: Declared::No, readonly: None, span: *span });
            vars.push(var);
            params.push((param.into(), Type::Infer));
        }
        self.functions.insert(name.as_str().into(), (params.clone(), Type::Infer));
        self.function_info.insert(name.as_str().into(), FuncInfo { params: vars.into_iter().map(Name::from).collect(), returns_span: None, runs_out: None });
        self.lifted_flows.push(Flow::Function);
        let node = IRNode::Function { name: name.as_str().into(), params, return_type: Type::Infer, body: vec![IRNode::Return(Some(call))] };
        self.closure_of(name, node)
    }

    /// `call` as a function that takes nothing and gives nothing: the work of a thread started
    /// by Go's `go f(x)`, C++'s `std::thread t(f, x)` or Python's `threading.Thread(target=f,
    /// args=(x,))`. Each value it's given (and the function, if it's a value) is worked out now,
    /// before the statement, into a variable of its own, as those languages do; the call is
    /// made when the lambda is.
    pub(super) fn thread_work(&mut self, call: Expr) -> Expr {
        let now = |parser: &mut Self, arg: Expr| -> Expr {
            if matches!(arg, Expr::Literal(_) | Expr::Sizeof(_)) {
                return arg;
            }
            let v = parser.hidden("given");
            parser.hoisted.push(IRNode::VarDecl(vec![Local { name: v.as_str().into(), ty: Type::Infer, init: None, data: None }]));
            parser.hoisted.push(IRNode::Assign { name: v.as_str().into(), value: arg });
            Expr::Variable(v.into())
        };
        let call = match call {
            Expr::Call { name, args } => Expr::Call { name, args: args.into_iter().map(|a| now(self, a)).collect() },
            Expr::Method { receiver, method, args } => {
                let receiver = if method == structs::CALL_VALUE { Part::new(now(self, receiver.take())) } else { receiver };
                Expr::Method { receiver, method, args: args.into_iter().map(|a| now(self, a)).collect() }
            }
            other => other,
        };
        self.lambda_count += 1;
        let name = format!("__sf_lambda{}", self.lambda_count);
        let params = vec![(Name::from(structs::ENV), Type::Pointer(Box::new(Type::U8)))];
        let vars = vec![format!("{name}_{}{VAR_NAME_EXTENSION}", structs::ENV)];
        self.functions.insert(name.as_str().into(), (params.clone(), Type::Void));
        self.function_info.insert(name.as_str().into(), FuncInfo { params: vars.into_iter().map(Name::from).collect(), returns_span: None, runs_out: None });
        self.lifted_flows.push(Flow::Function);
        let stmt = match call {
            Expr::Call { name, args } => IRNode::Call { name, args },
            other => IRNode::Eval(other),
        };
        let node = IRNode::Function { name: name.as_str().into(), params, return_type: Type::Void, body: vec![stmt] };
        self.closure_of(name, node)
    }

    /// The function made of a lambda (named `name`): its parameters declared, its body read.
    fn lambda_function(&mut self, name: &str, params: Vec<LambdaParam>, result: Option<(Type, Span)>) -> PResult<IRNode> {
        // (it takes the lambda's own value first, as every function called through a value does)
        let mut all = vec![(Name::from(structs::ENV), Type::Pointer(Box::new(Type::U8)))];
        let mut vars = vec![format!("{name}_{}{VAR_NAME_EXTENSION}", structs::ENV)];
        // (a tuple's values given names: each a variable, the value at its place)
        let mut unpacked = Vec::new();
        for p in params {
            if all.iter().any(|(known, _)| *known == p.name) {
                return Err(Diagnostic::error(format!("this lambda has two parameters named `{}`", p.name)).label(p.span, "used again here"));
            }
            let var = self.declare(&p.name, p.span);
            let declared = match &p.ty {
                Some((ty, at)) => Declared::Type(ty.clone(), *at),
                None => Declared::No,
            };
            self.vars.insert(var.as_str().into(), VarInfo { source: p.name.clone(), declared, readonly: None, span: p.span });
            for (k, (part, span)) in p.parts.iter().enumerate() {
                if part == "_" {
                    continue;
                }
                let named = self.declare(part, *span);
                self.vars.insert(named.as_str().into(), VarInfo { source: part.clone(), declared: Declared::No, readonly: None, span: *span });
                unpacked.push(IRNode::VarDecl(vec![super::local(&named, None)]));
                unpacked.push(super::assign(&named, Expr::Field { base: Part::new(Expr::Variable(var.as_str().into())), field: format!("_{k}").into() }));
            }
            vars.push(var);
            all.push((p.name, p.ty.map_or(Type::Infer, |(ty, _)| ty)));
        }
        let return_type = result.as_ref().map_or(Type::Void, |(ty, _)| ty.clone());
        self.functions.insert(name.into(), (all.clone(), return_type));
        self.function_info.insert(name.into(), FuncInfo { params: vars.into_iter().map(Name::from).collect(), returns_span: result.map(|(_, at)| at), runs_out: None });
        let body = if self.cur_token == Token::LBrace {
            let open = self.cur_span;
            self.advance();
            self.lambda_block(open)?
        } else if std::mem::take(&mut self.def_block) {
            // Python: the lines indented under the `:`
            let open = self.indented_start();
            self.parse_block_in_scope(open)?
        } else {
            let at = self.cur_span.start;
            // (a lambda that a value is piped into ends where the next `|>` starts)
            let value = if std::mem::take(&mut self.stage_lambda) { self.parse_shift()? } else { self.nested(Self::parse_logic)? };
            let assigns = matches!(
                self.cur_token,
                Token::Assign | Token::PlusAssign | Token::MinusAssign | Token::StarAssign | Token::SlashAssign | Token::PercentAssign | Token::AmpersandAssign | Token::PipeAssign | Token::CaretAssign | Token::ShlAssign | Token::ShrAssign
            );
            if assigns {
                // Rust's `|x| *x *= 10`, `|x| total += x`: an assignment, and the lambda gives nothing
                vec![self.parse_simple_from(value, Span::new(at, self.prev_end))?]
            } else {
                vec![self.lambda_return(value, Span::new(at, self.prev_end))]
            }
        };
        let return_type = self.return_type.clone();
        unpacked.extend(body);
        Ok(IRNode::Function { name: name.into(), params: all, return_type, body: unpacked })
    }

    /// `return value`, for a lambda's value: what the lambda gives is what its value is, unless
    /// it's written.
    fn lambda_return(&mut self, value: Expr, span: Span) -> IRNode {
        let func = self.current_func.clone().unwrap_or_default();
        if self.return_unwritten && self.return_type == Type::Void {
            self.return_type = Type::Infer;
            if let Some(entry) = self.functions.get_mut(&func) {
                entry.1 = Type::Infer;
            }
        }
        // (a call that's the lambda's value: if it gives nothing, so does the lambda, see `check_calls`)
        if matches!(value, Expr::Call { .. }) && !self.calls.is_empty() {
            self.lambda_values.push((self.calls.len() - 1, func.clone()));
        }
        self.checks.push(Check::Return { func: func.to_string(), value: value.clone(), span });
        self.flows.push(Flow::Exit { next_round: false });
        IRNode::Return(Some(value))
    }

    /// A lambda's body in braces, whose `{` (at `open`) was just read: statements, and maybe a
    /// last line without a `;`, which is its value (Rust).
    fn lambda_block(&mut self, open: Span) -> PResult<Vec<IRNode>> {
        let mut stmts = Vec::new();
        loop {
            let word = match &self.cur_token {
                Token::Identifier(w) => w.clone(),
                Token::RBrace => {
                    self.advance();
                    return Ok(stmts);
                }
                Token::EOF => return Err(Diagnostic::error("unclosed `{` in a lambda").label(open, "this `{` is never closed")),
                _ => String::new().into(),
            };
            let statement = self.at_declaration_start()
                || self.at_match()
                || matches!(word.as_str(), "print" | "if" | "return" | "while" | "for" | "loop" | "do" | "break" | "continue" | "delete" | "pass")
                || (matches!(word.as_str(), "defer" | "go") && self.lookup(&word).is_none() && matches!(self.peek(), Token::Identifier(_) | Token::LBrace))
                || matches!(self.cur_token, Token::SemiColon | Token::PlusPlus | Token::MinusMinus | Token::Label(_));
            if statement {
                stmts.extend(self.parse_statement()?);
                continue;
            }
            // an expression: the lambda's value if the `}` follows, else a statement
            let at = self.cur_span.start;
            let outer = std::mem::replace(&mut self.want_value, true);
            let node = self.parse_simple();
            self.want_value = outer;
            let node = node?;
            if let Some(value) = self.block_value.take() {
                let span = Span::new(at, self.prev_end);
                self.advance(); // `}`
                stmts.push(self.lambda_return(value, span));
                return Ok(stmts);
            }
            self.optional_semicolon();
            stmts.push(node);
        }
    }
}

/// `e` with variable `from` named `to` wherever it's read.
fn replace_variable(e: &mut Expr, from: &str, to: &str) {
    if let Expr::Variable(v) = e
        && v == from
    {
        *v = to.into();
    }
    for inner in crate::frontend::optimize::children_mut(e) {
        replace_variable(inner, from, to);
    }
}
