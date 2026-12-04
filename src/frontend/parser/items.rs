//! Structs, classes, traits, interfaces and `impl` blocks (see `frontend::structs`).
//!
//! - structs: `struct P { int x; int y; }` (C), `struct P { x: int, y: int }` (Rust),
//!   `type P = { x: int; y: int };` (TypeScript), `class P { ... }`, and C's
//!   `typedef struct [Tag] { ... } P;`
//! - traits: `trait Shape { fn area(&self) -> float; }` (Rust) and
//!   `interface Shape { area(): float; }` (TypeScript), with fields and default methods, and the
//!   traits they include (`trait A: B`, `interface A extends B`)
//! - methods: in `impl P { ... }` and `impl Shape for P { ... }` (Rust), or inside the struct
//!   (`fn len(self)`, TypeScript's `len(): float { ... }`, C++'s `float len() { ... }`), with
//!   `static` ones, and constructors (`constructor(...)`, `fn __init__(self, ...)`, `P(...)`)
//! - which traits a struct implements: `impl Shape for P`, `struct P: Shape`,
//!   `class P implements Shape`, `class P(Shape)` (Python)

use super::*;
use crate::frontend::structs::{Field, Method, MethodSig, StructDef, TraitDef, CONSTRUCTOR};

/// A method being read: what `function_def` needs to know.
#[derive(Debug, Clone)]
pub(super) struct MethodCtx {
    /// the struct (or trait) it belongs to
    pub owner: String,
    /// its name as written
    pub method: String,
    /// a trait's method: a signature, or a default body, which gets the trait view as `self`
    pub in_trait: bool,
    /// TypeScript's and C++'s style: `this` without a parameter for it (unless `static`)
    pub implicit: bool,
    pub is_static: bool,
}

impl MethodCtx {
    /// The type of `self`: the struct, or a view of the trait.
    pub fn self_type(&self) -> Type {
        if self.in_trait { Type::Trait(self.owner.clone()) } else { Type::Struct(self.owner.clone()) }
    }
}

/// What `function_def` read: the function (none for a trait's method without a body), the
/// parameters after the struct, the result, and whether it takes the struct.
pub(super) struct FnDef {
    pub node: Option<IRNode>,
    pub params: Vec<(String, Type)>,
    pub returns: Type,
    pub receiver: bool,
}

/// Which kind of body members are read in.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Body {
    Struct,
    Trait,
    /// `impl P { ... }`, or `impl Shape for P { ... }` (with the trait)
    Impl,
}

/// What a body holds.
#[derive(Default)]
struct Members {
    fields: Vec<Field>,
    /// a trait's methods
    sigs: Vec<MethodSig>,
    /// the methods' IR functions
    nodes: Vec<IRNode>,
}

impl Parser {
    /// Find the names of the program's structs, traits and methods before reading it, so that a
    /// struct can be used above its declaration (`Point p;` in `main`, `struct Point` below).
    pub(super) fn prescan(&mut self, source: &str) {
        let mut lexer = Lexer::new(source);
        let mut tokens = Vec::new();
        loop {
            let (token, _) = lexer.next_token();
            if token == Token::EOF {
                break;
            }
            tokens.push(token);
        }
        let word = |i: usize| match tokens.get(i) {
            Some(Token::Identifier(w)) => Some(w.as_str()),
            _ => None,
        };
        // aliases, with the tokens of their types
        let mut raw_aliases: Vec<(String, Vec<Token>)> = Vec::new();
        let until_semicolon = |from: usize| -> Vec<Token> {
            tokens[from.min(tokens.len())..].iter().take_while(|t| !matches!(t, Token::SemiColon | Token::LBrace | Token::RBrace)).cloned().collect()
        };
        let mut depth = 0usize;
        // the item whose body is open at depth 1 (`struct`, `impl`, ...)
        let mut item: Option<&str> = None;
        let mut last_word: Option<&str> = None;
        let mut i = 0;
        while i < tokens.len() {
            match &tokens[i] {
                Token::LBrace => {
                    if depth == 0 {
                        item = last_word;
                    }
                    depth += 1;
                }
                Token::RBrace => depth = depth.saturating_sub(1),
                Token::Identifier(w) => {
                    let w = w.as_str();
                    if w == "fn" && let Some(name) = word(i + 1) {
                        self.method_names.insert(name.to_string());
                    }
                    if depth == 1
                        && matches!(item, Some("struct" | "class" | "trait" | "interface" | "impl" | "type"))
                        && tokens.get(i + 1) == Some(&Token::LParen)
                    {
                        self.method_names.insert(w.to_string()); // `area(): float { ... }`
                    }
                    if depth == 0 {
                        if matches!(w, "struct" | "class" | "trait" | "interface" | "impl" | "type" | "typedef") {
                            last_word = Some(w);
                        }
                        let declares = matches!(tokens.get(i + 2), Some(Token::LBrace | Token::Colon | Token::LParen))
                            || matches!(word(i + 2), Some("implements" | "extends"));
                        match w {
                            "struct" | "class" if declares => {
                                if let Some(name) = word(i + 1) {
                                    self.struct_names.insert(name.to_string());
                                }
                            }
                            "trait" | "interface" if declares => {
                                if let Some(name) = word(i + 1) {
                                    self.trait_names.insert(name.to_string());
                                }
                            }
                            "type" if tokens.get(i + 2) == Some(&Token::Assign) && tokens.get(i + 3) == Some(&Token::LBrace) => {
                                if let Some(name) = word(i + 1) {
                                    self.struct_names.insert(name.to_string());
                                }
                            }
                            // `type Meters = float;` (Rust, TypeScript), `using Meters = float;` (C++)
                            "type" | "using" if tokens.get(i + 2) == Some(&Token::Assign) => {
                                if let Some(name) = word(i + 1) {
                                    raw_aliases.push((name.to_string(), until_semicolon(i + 3)));
                                }
                            }
                            // `type Meters float` (Go): a new type
                            "type" if word(i + 2).is_some() || tokens.get(i + 2).is_some_and(|t| matches!(t, Token::Star)) => {
                                if let Some(name) = word(i + 1) {
                                    self.struct_names.insert(name.to_string());
                                    self.newtype_names.insert(name.to_string());
                                }
                            }
                            // `typedef float Meters;` (C): the name is last
                            "typedef" if !(word(i + 1) == Some("struct") && (tokens.get(i + 2) == Some(&Token::LBrace) || tokens.get(i + 3) == Some(&Token::LBrace))) => {
                                let mut written = until_semicolon(i + 1);
                                if let Some(Token::Identifier(name)) = written.pop() {
                                    raw_aliases.push((name, written));
                                }
                            }
                            "typedef" if word(i + 1) == Some("struct") => {
                                // typedef struct [Tag] { ... } Name;
                                let mut j = i + 2;
                                let tag = word(j).map(str::to_string);
                                if tag.is_some() {
                                    j += 1;
                                }
                                if tokens.get(j) == Some(&Token::LBrace) {
                                    let mut d = 0usize;
                                    while j < tokens.len() {
                                        match tokens[j] {
                                            Token::LBrace => d += 1,
                                            Token::RBrace => {
                                                d -= 1;
                                                if d == 0 {
                                                    break;
                                                }
                                            }
                                            _ => {}
                                        }
                                        j += 1;
                                    }
                                    if let Some(name) = word(j + 1) {
                                        self.struct_names.insert(name.to_string());
                                        if let Some(tag) = tag.filter(|t| t != name) {
                                            self.struct_aliases.insert(tag, name.to_string());
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }
        self.prescan_globals(&tokens);
        // aliases' types, which can name structs, traits and other aliases
        // (a name declared twice is reported where it's declared again; the first one counts)
        let mut raw: HashMap<String, Vec<Token>> = HashMap::new();
        for (name, written) in raw_aliases {
            raw.entry(name).or_insert(written);
        }
        let names: Vec<String> = raw.keys().cloned().collect();
        for name in names {
            let mut visiting = Vec::new();
            if let Some(ty) = self.resolve_alias(&name, &raw, &mut visiting) {
                self.aliases.insert(name, ty);
            }
        }
    }

    /// The names of global variables declared anywhere: after `let`, `const`, `static`, ... at the
    /// top level, or after a type there (`int count = 0;`).
    fn prescan_globals(&mut self, tokens: &[Token]) {
        let (mut braces, mut parens) = (0usize, 0usize);
        // the first word of the current top-level item
        let mut first: Option<String> = None;
        let mut i = 0;
        while i < tokens.len() {
            let at_top = braces == 0 && parens == 0;
            match &tokens[i] {
                Token::LBrace => braces += 1,
                Token::RBrace => {
                    braces = braces.saturating_sub(1);
                    if braces == 0 {
                        first = None;
                    }
                }
                Token::LParen => parens += 1,
                Token::RParen => parens = parens.saturating_sub(1),
                Token::SemiColon if at_top => first = None,
                Token::Identifier(w) if at_top => {
                    let starts = first.is_none();
                    if starts {
                        first = Some(w.clone());
                    }
                    let typed = !matches!(first.as_deref(), Some("typedef" | "type" | "using" | "fn" | "struct" | "class" | "trait" | "interface" | "impl"));
                    if starts && DECLARATION_KEYWORDS.contains(&w.as_str()) {
                        // `let`, `static mut`, `const`, ...: the name after them
                        let mut j = i;
                        while matches!(tokens.get(j), Some(Token::Identifier(k)) if DECLARATION_KEYWORDS.contains(&k.as_str())) {
                            j += 1;
                        }
                        if let Some(Token::Identifier(name)) = tokens.get(j)
                            && !matches!(tokens.get(j + 1), Some(Token::LBrace | Token::LParen))
                        {
                            self.global_names.insert(name.clone());
                        }
                    } else if typed && (type_named(w).is_some() || self.struct_names.contains(w) || self.aliases.contains_key(w)) {
                        // `int count = 0;`, `Point *origin;`
                        let mut j = i + 1;
                        while tokens.get(j) == Some(&Token::Star) {
                            j += 1;
                        }
                        if let Some(Token::Identifier(name)) = tokens.get(j)
                            && matches!(tokens.get(j + 1), Some(Token::Assign | Token::SemiColon | Token::Comma | Token::LBracket))
                        {
                            self.global_names.insert(name.clone());
                        }
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    /// A global variable, declared at the top level the way a local is (`int count = 0;`,
    /// `let count = 0;`, `const MAX = 10;`, Rust's `static mut COUNT: int = 0;`). Its value is
    /// set where the program starts, top to bottom (see `GLOBALS_FUNCTION`).
    pub(super) fn parse_global(&mut self) -> PResult<Vec<IRNode>> {
        self.at_top_level = true;
        self.current_func = None;
        let parsed = self.parse_declaration();
        self.at_top_level = false;
        let mut nodes = parsed?.into_iter();
        let Some(IRNode::VarDecl(locals)) = nodes.next() else { return Ok(Vec::new()) };
        let mut computed: Vec<IRNode> = nodes.collect();
        for local in &locals {
            match &local.init {
                Some(value) => self.global_inits.push(IRNode::Assign { name: local.name.clone(), value: Expr::Literal(value.clone()) }),
                None => {
                    if let Some(i) = computed.iter().position(|n| matches!(n, IRNode::Assign { name, .. } if *name == local.name)) {
                        self.global_inits.push(computed.remove(i));
                    }
                }
            }
        }
        Ok(vec![IRNode::VarDecl(locals)])
    }

    /// The type alias `name` stands for (its type's tokens in `raw`), or `None` if it can't be
    /// worked out from the tokens alone (the declaration reports why) or is defined through itself.
    fn resolve_alias(&mut self, name: &str, raw: &HashMap<String, Vec<Token>>, visiting: &mut Vec<String>) -> Option<Type> {
        if let Some(ty) = self.aliases.get(name) {
            return Some(ty.clone());
        }
        if visiting.iter().any(|v| v == name) {
            self.alias_cycles.extend(visiting.iter().cloned());
            return None;
        }
        visiting.push(name.to_string());
        let ty = self.tokens_type(&raw[name], raw, visiting);
        visiting.pop();
        if let Some(ty) = &ty {
            self.aliases.insert(name.to_string(), ty.clone());
        }
        ty
    }

    /// A type written as `tokens`: `*`s or `&`/`&mut` before it, maybe `struct`/`dyn`/`impl`, a
    /// name, `*`s after it.
    fn tokens_type(&mut self, tokens: &[Token], raw: &HashMap<String, Vec<Token>>, visiting: &mut Vec<String>) -> Option<Type> {
        let mut rest = tokens;
        if let Some((first, after)) = rest.split_first()
            && matches!(first, Token::Ampersand | Token::AndAnd)
        {
            let after = match after.split_first() {
                Some((Token::Identifier(w), more)) if w == "mut" => more,
                _ => after,
            };
            let inner = self.tokens_type(after, raw, visiting)?;
            let pointer = |t: Type| if matches!(t, Type::Trait(_)) { t } else { Type::Pointer(Box::new(t)) };
            let once = pointer(inner);
            return Some(if *first == Token::AndAnd { pointer(once) } else { once });
        }
        let mut stars = 0;
        while let Some((Token::Star, after)) = rest.split_first() {
            stars += 1;
            rest = after;
        }
        if let Some((Token::Identifier(w), after)) = rest.split_first()
            && matches!(w.as_str(), "struct" | "dyn" | "impl")
        {
            rest = after;
        }
        let (Token::Identifier(base), after) = rest.split_first()? else { return None };
        rest = after;
        while let Some((Token::Star, after)) = rest.split_first() {
            stars += 1;
            rest = after;
        }
        if !rest.is_empty() {
            return None;
        }
        let base_name = self.struct_aliases.get(base).cloned().unwrap_or_else(|| base.clone());
        let ty = if let Some(ty) = type_named(base) {
            ty
        } else if raw.contains_key(base.as_str()) {
            self.resolve_alias(base, raw, visiting)?
        } else if self.struct_names.contains(&base_name) {
            Type::Struct(base_name)
        } else if self.trait_names.contains(base) {
            Type::Trait(base.clone())
        } else {
            return None;
        };
        Some((0..stars).fold(ty, |t, _| Type::Pointer(Box::new(t))))
    }

    /// The current token's text, if it's a name (keywords included).
    fn word(&self) -> String {
        match &self.cur_token {
            Token::Identifier(w) => w.clone(),
            other => other.symbol().to_string(),
        }
    }

    /// Whether a struct, class, trait, interface, `impl` block, `typedef struct` or TypeScript
    /// `type P = { ... }` starts here.
    pub(super) fn at_type_item(&mut self) -> bool {
        let Token::Identifier(word) = self.cur_token.clone() else { return false };
        let next = self.peek().clone();
        match word.as_str() {
            "struct" | "class" | "trait" | "interface" | "impl" | "typedef" | "type" => matches!(next, Token::Identifier(_)),
            "using" => matches!(next, Token::Identifier(_)) && *self.peek_nth(1) == Token::Assign,
            _ => false,
        }
    }

    /// A struct, class, trait, interface, `impl` block or `typedef struct`: the IR functions of
    /// its methods.
    pub(super) fn parse_type_item(&mut self) -> PResult<Vec<IRNode>> {
        let Token::Identifier(word) = self.cur_token.clone() else { unreachable!("at_type_item checked") };
        match word.as_str() {
            "struct" | "class" => self.parse_struct(),
            // `type P = { ... }` (a struct), `type Meters = float` (an alias), `type Meters float` (Go)
            "type" if *self.peek_nth(1) == Token::Assign && *self.peek_nth(2) == Token::LBrace => self.parse_type_alias(),
            "type" if *self.peek_nth(1) == Token::Assign => self.parse_alias(),
            "type" => self.parse_newtype(),
            "using" => self.parse_alias(),
            // `typedef struct [Tag] { ... } Name;`, or `typedef T Name;`
            "typedef"
                if matches!(self.peek(), Token::Identifier(w) if w == "struct")
                    && (*self.peek_nth(1) == Token::LBrace || *self.peek_nth(2) == Token::LBrace) =>
            {
                self.parse_typedef()
            }
            "typedef" => self.parse_alias(),
            "trait" | "interface" => self.parse_trait(),
            _ => self.parse_impl(),
        }
    }

    /// `struct P { ... }` or `class P { ... }`, maybe saying which traits it implements:
    /// `struct P: Shape`, `class P implements Shape, Named`, `class P(Shape)` (Python).
    fn parse_struct(&mut self) -> PResult<Vec<IRNode>> {
        let keyword = self.word();
        self.advance();
        let (name, span) = self.identifier(&format!("a name after `{keyword}`"))?;
        let mut traits = Vec::new();
        if self.cur_token == Token::Colon || self.at_keyword("implements") || self.at_keyword("extends") {
            self.advance();
            traits = self.trait_list()?;
        } else if self.cur_token == Token::LParen {
            let open = self.cur_span;
            self.advance();
            traits = self.trait_list()?;
            self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        }
        let nodes = self.struct_body(&name, span)?;
        for (interface, at) in traits {
            self.defs.impls.push((name.clone(), interface, at));
        }
        self.optional_semicolon();
        Ok(nodes)
    }

    /// Trait names separated by `,` or `+`.
    fn trait_list(&mut self) -> PResult<Vec<(String, Span)>> {
        let mut traits = Vec::new();
        loop {
            traits.push(self.identifier("a trait name")?);
            if matches!(self.cur_token, Token::Comma | Token::Plus) {
                self.advance();
                continue;
            }
            return Ok(traits);
        }
    }

    /// The `{ ... }` of struct `name` (declared at `span`): its fields and methods.
    fn struct_body(&mut self, name: &str, span: Span) -> PResult<Vec<IRNode>> {
        self.check_type_name(name, span);
        let open = self.cur_span;
        if self.cur_token != Token::LBrace {
            return Err(self.unexpected_labelled(&format!("`{{` after `{name}`"), "expected `{`"));
        }
        self.advance();
        self.self_type = Some(Type::Struct(name.to_string()));
        let members = self.members(name, Body::Struct, None, open);
        self.self_type = None;
        let members = members?;
        if self.defs.strukt(name).is_none() {
            self.defs.structs.push(StructDef { name: name.to_string(), fields: members.fields, span, newtype: None });
        }
        Ok(members.nodes)
    }

    /// TypeScript's `type P = { x: int; y: int };`.
    fn parse_type_alias(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `type`
        let (name, span) = self.identifier("a name after `type`")?;
        self.advance(); // `=`
        if self.cur_token != Token::LBrace {
            return Err(Diagnostic::error("type aliases aren't supported yet")
                .label(self.cur_span, "only `{ ... }`, a struct, can follow here")
                .help(format!("for a struct, write `type {name} = {{ x: int, y: int }};`")));
        }
        let nodes = self.struct_body(&name, span)?;
        self.optional_semicolon();
        Ok(nodes)
    }

    /// Another name for a type: `typedef float Meters;` (C), `type Meters = float;` (Rust,
    /// TypeScript), `using Meters = float;` (C++). It's the same type, by another name.
    fn parse_alias(&mut self) -> PResult<Vec<IRNode>> {
        let keyword = self.word();
        self.advance();
        let (name, span, ty, ty_span) = if keyword == "typedef" {
            let (ty, ty_span) = self.parse_type()?;
            let (name, span) = self.identifier("the new name of the type")?;
            (name, span, ty, ty_span)
        } else {
            let (name, span) = self.identifier(&format!("a name after `{keyword}`"))?;
            if self.alias_cycles.contains(&name) {
                while !matches!(self.cur_token, Token::SemiColon | Token::EOF) {
                    self.advance();
                }
                self.optional_semicolon();
                return Err(Diagnostic::error(format!("`{name}` is defined through itself"))
                    .label(span, "this alias leads back to itself")
                    .help("an alias names a type such as `float`, `*int` or a struct"));
            }
            self.advance(); // `=`
            let (ty, ty_span) = self.parse_type()?;
            (name, span, ty, ty_span)
        };
        if matches!(ty, Type::Infer | Type::Auto) {
            return Err(Diagnostic::error(format!("`{}` can't be given another name", ty.name()))
                .label(ty_span, "not a type of its own")
                .help("name a type such as `float`, `*int` or a struct"));
        }
        if let Some(first) = self.alias_spans.get(&name) {
            self.report(Diagnostic::error(format!("`{name}` is declared twice")).label(span, "declared again here").secondary(*first, "first declared here"));
        } else {
            self.check_type_name(&name, span);
            self.alias_spans.insert(name.clone(), span);
            self.aliases.entry(name).or_insert(ty);
        }
        if self.cur_token != Token::SemiColon {
            return Err(self.missing_separator("`;`"));
        }
        self.advance();
        Ok(Vec::new())
    }

    /// Go's `type Meters float`: a new type, made from another but not mixing with it (`Meters`
    /// and `float` need a conversion: `Meters(2.5)`, `float(m)`). It can have methods, in
    /// `impl Meters { ... }`. It's kept as a struct with one field.
    fn parse_newtype(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `type`
        let (name, span) = self.identifier("a name after `type`")?;
        let (ty, ty_span) = self.parse_type()?;
        let problem = match &ty {
            Type::Struct(_) => Some("to make a new type of a struct, write a struct holding it: `struct Name { inner: Point }`"),
            Type::Trait(_) => Some("a trait isn't a type of its own: a new type can't be made from it"),
            Type::Void | Type::Infer | Type::Auto => Some("a new type is made from a type with values, such as `float`"),
            _ => None,
        };
        if let Some(help) = problem {
            return Err(Diagnostic::error(format!("can't make a new type from `{}`", ty.name())).label(ty_span, "this type").help(help));
        }
        self.check_type_name(&name, span);
        if self.defs.strukt(&name).is_none() {
            let field = Field { name: structs::NEWTYPE_FIELD.to_string(), ty: ty.clone(), span: ty_span };
            self.defs.structs.push(StructDef { name, fields: vec![field], span, newtype: Some(ty) });
        }
        self.optional_semicolon();
        Ok(Vec::new())
    }

    /// C's `typedef struct [Tag] { ... } Name;`.
    fn parse_typedef(&mut self) -> PResult<Vec<IRNode>> {
        let start = self.cur_span;
        self.advance(); // `typedef`
        if !self.at_keyword("struct") {
            return Err(Diagnostic::error("only `typedef struct` is supported")
                .label(start, "a `typedef` of something else")
                .help("Sulfur's types are written as they are: `int`, `*int`, `float`, ..."));
        }
        self.advance(); // `struct`
        let tag = match &self.cur_token {
            Token::Identifier(_) => Some(self.identifier("a struct name")?),
            _ => None,
        };
        // the body is read under the typedef's name, which comes after it: find it first
        let mut n = 0;
        let mut depth = 0usize;
        loop {
            match self.peek_nth(n) {
                Token::LBrace => depth += 1,
                Token::RBrace => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                Token::EOF => break,
                _ => {}
            }
            n += 1;
        }
        let name = match self.peek_nth(n + 1).clone() {
            Token::Identifier(name) => name,
            _ => match &tag {
                Some((tag, _)) => tag.clone(),
                None => return Err(self.unexpected("`{`")),
            },
        };
        let span = tag.as_ref().map_or(start, |(_, at)| *at);
        let nodes = self.struct_body(&name, span)?;
        if let Token::Identifier(_) = &self.cur_token {
            self.advance(); // the name
        }
        if self.cur_token != Token::SemiColon {
            return Err(self.missing_separator("`;`"));
        }
        self.advance();
        Ok(nodes)
    }

    /// `trait Shape { ... }` (Rust) or `interface Shape { ... }` (TypeScript), maybe including
    /// others: `trait Shape: Named + Sized`, `interface Shape extends Named, Sized`.
    fn parse_trait(&mut self) -> PResult<Vec<IRNode>> {
        let keyword = self.word();
        self.advance();
        let (name, span) = self.identifier(&format!("a name after `{keyword}`"))?;
        self.check_type_name(&name, span);
        let mut parents = Vec::new();
        if self.cur_token == Token::Colon || self.at_keyword("extends") {
            self.advance();
            parents = self.trait_list()?;
        }
        let open = self.cur_span;
        if self.cur_token != Token::LBrace {
            return Err(self.unexpected_labelled(&format!("`{{` after `{name}`"), "expected `{`"));
        }
        self.advance();
        self.self_type = Some(Type::Trait(name.clone()));
        let members = self.members(&name, Body::Trait, None, open);
        self.self_type = None;
        let members = members?;
        if self.defs.trait_def(&name).is_none() {
            self.defs.traits.push(TraitDef { name, fields: members.fields, methods: members.sigs, span, parents });
        }
        self.optional_semicolon();
        Ok(members.nodes)
    }

    /// `impl P { ... }` (P's methods) or `impl Shape for P { ... }` (P implements Shape).
    fn parse_impl(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `impl`
        let (first, first_span) = self.identifier("a struct name after `impl`")?;
        let (strukt, span, interface) = if self.at_keyword("for") {
            self.advance();
            let (strukt, span) = self.identifier("a struct name after `for`")?;
            (strukt, span, Some((first, first_span)))
        } else {
            (first, first_span, None)
        };
        let strukt = self.struct_aliases.get(&strukt).cloned().unwrap_or(strukt);
        if !self.struct_names.contains(&strukt) {
            let error = if self.trait_names.contains(&strukt) {
                Diagnostic::error(format!("`{strukt}` is a trait, not a struct"))
                    .label(span, "a trait")
                    .help("methods are written for structs: `impl Circle { ... }`, or `impl Shape for Circle { ... }` to implement a trait")
            } else {
                Diagnostic::error(format!("cannot find struct `{strukt}`")).label(span, "not a struct").help("declare it: `struct Name { ... }`")
            };
            return Err(error);
        }
        if let Some((interface, at)) = &interface {
            self.defs.impls.push((strukt.clone(), interface.clone(), *at));
        }
        let open = self.cur_span;
        if self.cur_token != Token::LBrace {
            return Err(self.unexpected_labelled(&format!("`{{` after `{strukt}`"), "expected `{`"));
        }
        self.advance();
        self.self_type = Some(Type::Struct(strukt.clone()));
        let members = self.members(&strukt, Body::Impl, interface.as_ref().map(|(t, _)| t.as_str()), open);
        self.self_type = None;
        Ok(members?.nodes)
    }

    /// A struct or trait named `name` (at `span`) mustn't take a name already used.
    fn check_type_name(&mut self, name: &str, span: Span) {
        let other = |p: &Self| (p.struct_names.contains(name) || p.trait_names.contains(name)) && p.aliases.contains_key(name);
        let error = if type_named(name).is_some() || missing_type(name).is_some() {
            Some(Diagnostic::error(format!("`{name}` is a type already")).label(span, "a built-in type").help("give it another name"))
        } else if other(self) {
            Some(Diagnostic::error(format!("`{name}` names two types")).label(span, "declared here").help("a struct, trait or alias each need a name of their own"))
        } else if let Some(first) = self.defs.strukt(name).map(|s| s.span).or_else(|| self.defs.trait_def(name).map(|t| t.span)) {
            Some(Diagnostic::error(format!("`{name}` is declared twice")).label(span, "declared again here").secondary(first, "first declared here"))
        } else {
            None
        };
        if let Some(error) = error {
            self.report(error);
        }
        self.check_reserved(name, span);
    }

    /// The members of a struct, trait or `impl` body whose `{` (at `open`) was just read, up to
    /// and including its `}`. A member with an error is reported and skipped.
    fn members(&mut self, owner: &str, body: Body, implementing: Option<&str>, open: Span) -> PResult<Members> {
        let mut members = Members::default();
        loop {
            match self.cur_token {
                Token::RBrace => {
                    self.advance();
                    return Ok(members);
                }
                Token::EOF => {
                    return Err(Diagnostic::error(format!("unclosed `{{` in `{owner}`")).label(open, "this `{` is never closed"));
                }
                Token::SemiColon | Token::Comma => {
                    self.advance();
                    continue;
                }
                _ => {}
            }
            let member = self.member(owner, body, implementing, &mut members);
            self.finish_function();
            if let Err(error) = member {
                self.report(error);
                self.skip_member();
            }
        }
    }

    /// After an error in a member: skip to the next one (past a `;` or a `{ ... }` block), or to
    /// the `}` ending the body.
    fn skip_member(&mut self) {
        let mut depth = 0usize;
        loop {
            match self.cur_token {
                Token::EOF => return,
                Token::SemiColon | Token::Comma if depth == 0 => {
                    self.advance();
                    return;
                }
                Token::RBrace if depth == 0 => return,
                Token::LBrace => depth += 1,
                Token::RBrace => {
                    depth -= 1;
                    if depth == 0 {
                        self.advance();
                        return;
                    }
                }
                _ => {}
            }
            self.advance();
        }
    }

    /// One field or method.
    fn member(&mut self, owner: &str, body: Body, implementing: Option<&str>, members: &mut Members) -> PResult<()> {
        let mut is_static = false;
        loop {
            if self.at_keyword("pub") || self.at_keyword("public") {
                self.advance();
            } else if self.at_keyword("static") {
                is_static = true;
                self.advance();
            } else {
                break;
            }
        }
        // `fn len(self) -> float { ... }` (Rust)
        if self.at_keyword("fn") {
            self.advance();
            let (method, span) = self.identifier("a method name after `fn`")?;
            return self.method(owner, body, implementing, method, span, false, is_static, None, members);
        }
        // `len(): float { ... }` (TypeScript), `constructor(...)`, `Point(...)` (C++)
        if let Token::Identifier(id) = self.cur_token.clone()
            && !KEYWORDS.contains(&id.as_str())
            && *self.peek() == Token::LParen
        {
            let span = self.cur_span;
            self.advance();
            return self.method(owner, body, implementing, id, span, true, is_static, None, members);
        }
        // C: `int x, y;`, `Point *next;`, or C++'s `float area() { ... }`
        if self.at_type_name() && matches!(self.peek(), Token::Identifier(_) | Token::Star) {
            let start = self.cur_span.start;
            let (base, base_span) = self.base_type()?;
            let mut first = true;
            loop {
                let mut ty = base.clone();
                while self.cur_token == Token::Star {
                    ty = Type::Pointer(Box::new(ty));
                    self.advance();
                }
                let ty_span = if ty == base { base_span } else { Span::new(start, self.prev_end) };
                let (name, span) = self.identifier("a field name")?;
                if first && self.cur_token == Token::LParen {
                    return self.method(owner, body, implementing, name, span, true, is_static, Some((ty, ty_span)), members);
                }
                first = false;
                // C's `int cells[9];`
                let (ty, ty_span) = if self.cur_token == Token::LBracket {
                    let ty = self.c_array(ty)?;
                    if matches!(&ty, Type::Array(_, 0)) {
                        return Err(Diagnostic::error("a field's array needs a size").label(Span::new(ty_span.start, self.prev_end), "`[]` here"));
                    }
                    (ty, Span::new(ty_span.start, self.prev_end))
                } else {
                    (ty, ty_span)
                };
                self.field(owner, body, name, span, ty, ty_span, members)?;
                if self.cur_token == Token::Comma {
                    self.advance();
                    continue;
                }
                break;
            }
            return match self.cur_token {
                Token::SemiColon => {
                    self.advance();
                    Ok(())
                }
                Token::RBrace => Ok(()),
                _ => Err(self.missing_separator("`;`")),
            };
        }
        // Rust, TypeScript: `x: int`
        let (name, span) = self.identifier("a field or method")?;
        if self.cur_token == Token::Question {
            return Err(Diagnostic::error("optional fields aren't supported").label(self.cur_span, "TypeScript's optional field").help("every field is there; a pointer can be 0 (null)"));
        }
        if self.cur_token != Token::Colon {
            return Err(self.unexpected("`:` and the field's type").help(format!("for example `{name}: int`")));
        }
        self.advance();
        let (ty, ty_span) = self.parse_type()?;
        if self.cur_token == Token::Assign {
            return Err(Diagnostic::error("fields can't have initial values yet")
                .label(self.cur_span, "an initial value")
                .help("fields start as 0; to set them, give the struct a constructor or a `new` function"));
        }
        self.field(owner, body, name, span, ty, ty_span, members)?;
        match self.cur_token {
            Token::SemiColon | Token::Comma | Token::RBrace => Ok(()),
            _ if self.on_new_line() => Ok(()),
            _ => Err(self.missing_separator("`,`")),
        }
    }

    /// Field `name` (at `span`) of type `ty` (written at `ty_span`).
    #[allow(clippy::too_many_arguments)]
    fn field(&mut self, owner: &str, body: Body, name: String, span: Span, ty: Type, ty_span: Span, members: &mut Members) -> PResult<()> {
        if body == Body::Impl {
            return Err(Diagnostic::error("fields go in the struct, not in `impl`").label(span, "a field").help(format!("move it into `struct {owner} {{ ... }}`")));
        }
        let problem = match &ty {
            Type::Void => Some("a field can't be `void`"),
            Type::Infer | Type::Auto => Some("a field's type must be written"),
            _ => None,
        };
        if let Some(problem) = problem {
            return Err(Diagnostic::error(problem).label(ty_span, "this type"));
        }
        self.check_reserved(&name, span);
        if let Some(first) = members.fields.iter().find(|f| f.name == name) {
            return Err(Diagnostic::error(format!("`{owner}` has two fields named `{name}`"))
                .label(span, "declared again here")
                .secondary(first.span, "first declared here"));
        }
        members.fields.push(Field { name, ty, span });
        Ok(())
    }

    /// Method `method` (at `span`) of `owner`, after its name: written with `fn` (its receiver
    /// is a parameter) or without (`implicit`: TypeScript and C++, unless `is_static`).
    #[allow(clippy::too_many_arguments)]
    fn method(
        &mut self,
        owner: &str,
        body: Body,
        implementing: Option<&str>,
        method: String,
        span: Span,
        implicit: bool,
        is_static: bool,
        c_returns: Option<(Type, Span)>,
        members: &mut Members,
    ) -> PResult<()> {
        let constructor = method == "constructor" || method == "__init__" || (method == owner && body != Body::Trait);
        let name = if constructor { CONSTRUCTOR.to_string() } else { method.clone() };
        if constructor && body == Body::Trait {
            return Err(Diagnostic::error("a trait can't have a constructor").label(span, "a constructor"));
        }
        let in_trait = body == Body::Trait;
        let function = if in_trait { structs::default_function(owner, &name) } else { structs::method_function(owner, &name) };
        let ctx = MethodCtx { owner: owner.to_string(), method: name.clone(), in_trait, implicit: implicit || method == owner, is_static };
        let def = self.function_def(function.clone(), span, c_returns, Some(&ctx))?;
        if constructor && def.returns != Type::Void {
            return Err(Diagnostic::error("a constructor doesn't return a value").label(span, "a constructor").help("it sets the fields of `this` (or `self`)"));
        }
        if constructor && !def.receiver {
            return Err(Diagnostic::error("a constructor takes `self`").label(span, "a constructor").help("write `fn __init__(self, ...)`"));
        }
        if in_trait {
            if !def.receiver {
                return Err(Diagnostic::error("a trait's methods take `self`")
                    .label(span, "no `self`")
                    .help(format!("write `fn {method}(&self) ...`; functions without one go in `impl Struct {{ ... }}`")));
            }
            if members.sigs.iter().any(|m| m.name == name) {
                return Err(Diagnostic::error(format!("`{owner}` has two methods named `{name}`")).label(span, "declared again here"));
            }
            let default = def.node.as_ref().map(|_| function.clone());
            members.sigs.push(MethodSig { name, params: def.params, returns: def.returns, span, default });
        } else {
            if let Some(interface) = implementing {
                self.impl_methods.push((owner.to_string(), interface.to_string(), name.clone(), span));
            }
            self.defs.methods.entry((owner.to_string(), name)).or_insert(Method { function, receiver: def.receiver, span });
        }
        members.nodes.extend(def.node);
        Ok(())
    }

    /// At a method's receiver: `self`, `&self`, `&mut self`, `mut self`, `this` (maybe with Rust's
    /// `: Self`/`: &Self`/`: &mut Self`)? Reads it, and returns where it's written.
    pub(super) fn at_receiver(&mut self) -> PResult<Option<Span>> {
        let start = self.cur_span.start;
        let mut n = 0;
        if self.cur_token == Token::Ampersand {
            n += 1;
            if matches!(self.peek_nth(0), Token::Identifier(w) if w == "mut") {
                n += 1;
            }
        } else if self.at_keyword("mut") {
            n += 1;
        }
        let name = if n == 0 { self.cur_token.clone() } else { self.peek_nth(n - 1).clone() };
        if !matches!(&name, Token::Identifier(w) if w == "self" || w == "this") {
            return Ok(None);
        }
        for _ in 0..=n {
            self.advance();
        }
        let span = Span::new(start, self.prev_end);
        if self.cur_token == Token::Colon {
            // `self: Self`, `self: &mut Self`
            self.advance();
            let (ty, at) = self.parse_type()?;
            let fine = match (&ty, &self.self_type) {
                (Type::Pointer(inner), Some(own)) => **inner == *own,
                (t, Some(own)) => t == own,
                _ => false,
            };
            if !fine {
                return Err(Diagnostic::error("`self` is the struct the method is called on").label(at, "a different type").help("write `self`, `&self` or `&mut self`"));
            }
        }
        Ok(Some(span))
    }

    /// Declare the receiver of method `m` (at `span`) as `self`, also seen as `this`; returns its
    /// IR name.
    pub(super) fn receiver(&mut self, m: &MethodCtx, span: Span) -> String {
        let var = self.declare("self", span);
        if let Some(scope) = self.scopes.last_mut() {
            scope.vars.insert("this".to_string(), Var { ir: var.clone(), span });
        }
        self.vars.insert(var.clone(), VarInfo { source: "self".to_string(), declared: Declared::Type(m.self_type(), span), readonly: None, span });
        var
    }

    /// Once every struct and trait is read: traits take in the members of those they include,
    /// and what `impl` and `implements` name is checked.
    pub(super) fn resolve_defs(&mut self) {
        // traits including others: parents first, then the trait's own members
        let mut done: HashSet<String> = HashSet::new();
        let names: Vec<String> = self.defs.traits.iter().map(|t| t.name.clone()).collect();
        for name in &names {
            self.flatten_trait(name, &mut done, &mut Vec::new());
        }
        for (strukt, interface, at) in self.defs.impls.clone() {
            if self.defs.trait_def(&interface).is_some() {
                continue;
            }
            let error = if self.defs.strukt(&interface).is_some() {
                Diagnostic::error(format!("`{interface}` is a struct, not a trait"))
                    .label(at, "a struct")
                    .note("a struct can't take in another struct's fields and methods")
                    .help(format!("to have one in `{strukt}`, give it a field: `inner: {interface}`"))
            } else {
                let traits: Vec<String> = self.defs.traits.iter().map(|t| t.name.clone()).collect();
                let error = Diagnostic::error(format!("cannot find trait `{interface}`")).label(at, "not a trait");
                match closest(&interface, &traits) {
                    Some(similar) => error.help(format!("a trait with a similar name exists: `{similar}`")),
                    None => error.help(format!("declare it: `trait {interface} {{ ... }}` or `interface {interface} {{ ... }}`")),
                }
            };
            self.errors.push(error);
        }
        let traits: HashSet<String> = self.defs.traits.iter().map(|t| t.name.clone()).collect();
        self.defs.impls.retain(|(_, t, _)| traits.contains(t));
        for (strukt, interface, method, at) in std::mem::take(&mut self.impl_methods) {
            let Some(t) = self.defs.trait_def(&interface) else { continue };
            if !t.methods.iter().any(|m| m.name == method) {
                self.errors.push(
                    Diagnostic::error(format!("`{method}` isn't a method of `{interface}`"))
                        .label(at, format!("not in `{interface}`"))
                        .secondary(t.span, format!("`{interface}` is declared here"))
                        .help(format!("methods of `{strukt}` that aren't `{interface}`'s go in `impl {strukt} {{ ... }}`")),
                );
            }
        }
        // a struct can't hold itself (only a pointer to itself)
        for s in self.defs.structs.clone() {
            if let Some(path) = self.holds(&s.name, &s.name, &mut Vec::new()) {
                let field = s.fields.iter().find(|f| f.name == path[0]).map_or(s.span, |f| f.span);
                self.errors.push(
                    Diagnostic::error(format!("`{}` holds itself", s.name))
                        .label(field, format!("`{}.{}` would hold another `{}`, forever", s.name, path.join("."), s.name))
                        .help(format!("to point to another `{}`, make the field a pointer: `*{}`", s.name, s.name)),
                );
            }
        }
    }

    /// The fields leading from struct `from` to a `target` it holds (not through a pointer).
    fn holds(&self, from: &str, target: &str, seen: &mut Vec<String>) -> Option<Vec<String>> {
        if seen.iter().any(|s| s == from) {
            return None;
        }
        seen.push(from.to_string());
        for f in &self.defs.strukt(from)?.fields {
            if let Type::Struct(inner) = &f.ty {
                if inner == target {
                    return Some(vec![f.name.clone()]);
                }
                if let Some(mut path) = self.holds(inner, target, seen) {
                    path.insert(0, f.name.clone());
                    return Some(path);
                }
            }
        }
        None
    }

    /// Give trait `name` the members of the traits it includes (theirs first).
    fn flatten_trait(&mut self, name: &str, done: &mut HashSet<String>, path: &mut Vec<String>) {
        if done.contains(name) {
            return;
        }
        let Some(t) = self.defs.trait_def(name).cloned() else { return };
        if path.iter().any(|p| p == name) {
            self.errors.push(Diagnostic::error(format!("`{name}` includes itself")).label(t.span, format!("through {}", path.join(" -> "))));
            done.insert(name.to_string());
            return;
        }
        path.push(name.to_string());
        let (mut fields, mut methods) = (Vec::new(), Vec::new());
        for (parent, at) in &t.parents {
            match self.defs.trait_def(parent) {
                Some(_) => {
                    self.flatten_trait(parent, done, path);
                    let p = self.defs.trait_def(parent).cloned().unwrap();
                    for f in p.fields {
                        if !fields.iter().any(|g: &Field| g.name == f.name) {
                            fields.push(f);
                        }
                    }
                    for m in p.methods {
                        if !methods.iter().any(|n: &MethodSig| n.name == m.name) {
                            methods.push(m);
                        }
                    }
                }
                None => self.errors.push(Diagnostic::error(format!("cannot find trait `{parent}`")).label(*at, "not a trait")),
            }
        }
        path.pop();
        let t = self.defs.traits.iter_mut().find(|t| t.name == name).unwrap();
        for f in std::mem::take(&mut t.fields) {
            fields.retain(|g| g.name != f.name);
            fields.push(f);
        }
        for m in std::mem::take(&mut t.methods) {
            methods.retain(|n| n.name != m.name);
            methods.push(m);
        }
        t.fields = fields;
        t.methods = methods;
        done.insert(name.to_string());
    }
}

/// A field of a struct literal: its name and where it's written (none if by position), its value,
/// and where that's written.
struct LitField {
    name: Option<(String, Span)>,
    value: Expr,
    span: Span,
}

impl Parser {
    /// After struct `strukt`'s name (the current token, or `Self`): `Point { ... }` (Rust),
    /// `Point(...)` (Python), or a function of the struct, `Point::new(...)` or `Point.new(...)`.
    pub(super) fn struct_expr(&mut self, strukt: String) -> PResult<Expr> {
        let start = self.cur_span.start;
        let written = self.cur_token.symbol();
        self.advance(); // the name
        match self.cur_token {
            Token::LBrace => self.rust_literal(strukt, start),
            Token::LParen => self.call_literal(strukt, start),
            _ => {
                let path = self.cur_token.symbol();
                self.advance(); // `::` or `.`
                let (method, span) = self.identifier(&format!("a function name after `{written}{path}`"))?;
                if self.cur_token != Token::LParen {
                    return Err(self.unexpected("`(`").help(format!("call a function of `{strukt}`: `{strukt}::{method}(...)`")));
                }
                let name = structs::method_function(&strukt, &method);
                let args = self.arguments(&name)?;
                self.calls.push(CallSite { name: name.clone(), args: args.len(), span: Span::new(span.start, self.prev_end), used: true });
                Ok(Expr::Call { name, args })
            }
        }
    }

    /// `new Point(...)` (TypeScript, C++): like `Point(...)`. The current token is `new`.
    pub(super) fn new_expr(&mut self) -> PResult<Expr> {
        let start = self.cur_span.start;
        self.advance(); // `new`
        let Token::Identifier(name) = self.cur_token.clone() else { unreachable!("checked by the caller") };
        let strukt = self.struct_here(&name).unwrap_or(name);
        self.advance();
        self.call_literal(strukt, start)
    }

    /// Whether `new Point(` starts here.
    pub(super) fn at_new(&mut self) -> bool {
        self.at_keyword("new")
            && matches!(self.peek().clone(), Token::Identifier(name) if self.struct_here(&name).is_some())
            && *self.peek_nth(1) == Token::LParen
    }

    /// Whether C's `(Point){...}` starts here.
    pub(super) fn at_compound_literal(&mut self) -> bool {
        matches!(self.peek().clone(), Token::Identifier(name) if self.struct_here(&name).is_some())
            && *self.peek_nth(1) == Token::RParen
            && *self.peek_nth(2) == Token::LBrace
    }

    /// `(Point){1, 2}` (C); the current token is `(`.
    pub(super) fn compound_literal(&mut self) -> PResult<Expr> {
        let start = self.cur_span.start;
        self.advance(); // `(`
        let Token::Identifier(name) = self.cur_token.clone() else { unreachable!("at_compound_literal checked") };
        let strukt = self.struct_here(&name).unwrap_or(name);
        self.advance(); // the name
        self.advance(); // `)`
        self.brace_literal(Some(strukt), start)
    }

    /// `Point { x: 1, y }` (Rust; `y` alone is `y: y`), also with C's `.x = 1` and C++'s values by
    /// position (`Point {1, 2}`); the current token is `{`.
    fn rust_literal(&mut self, strukt: String, start: usize) -> PResult<Expr> {
        self.braces(Some(strukt), start, true)
    }

    /// `Point(1, 2)`, `Point(x=1, y=2)` (Python); the current token is `(`.
    fn call_literal(&mut self, strukt: String, start: usize) -> PResult<Expr> {
        let open = self.cur_span;
        self.advance(); // `(`
        let mut fields = Vec::new();
        if self.cur_token != Token::RParen {
            loop {
                let named = matches!(&self.cur_token, Token::Identifier(w) if !KEYWORDS.contains(&w.as_str())) && *self.peek() == Token::Assign;
                let name = if named {
                    let name = self.identifier("a field name")?;
                    self.advance(); // `=`
                    Some(name)
                } else {
                    None
                };
                let at = self.cur_span.start;
                let value = self.nested(Self::parse_logic)?;
                fields.push(LitField { name, value, span: Span::new(at, self.prev_end) });
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        Ok(self.struct_literal(Some(strukt), fields, true, Span::new(start, self.prev_end)))
    }

    /// `{1, 2}`, `{ .x = 1 }` (C), `{ x: 1 }` (TypeScript): a struct whose type comes from where
    /// it goes (or `strukt`, in C's `(Point){...}`); the current token is `{`.
    pub(super) fn brace_literal(&mut self, strukt: Option<String>, start: usize) -> PResult<Expr> {
        self.braces(strukt, start, false)
    }

    /// A struct literal's `{ ... }`: fields `x: 1` (Rust, TypeScript), `.x = 1` (C) and values by
    /// position, and with `shorthand`, Rust's `x` for `x: x`. After an error, skips to its `}`.
    fn braces(&mut self, strukt: Option<String>, start: usize, shorthand: bool) -> PResult<Expr> {
        let open = self.cur_span;
        self.advance(); // `{`
        let mut fields = Vec::new();
        while self.cur_token != Token::RBrace {
            match self.brace_field(shorthand) {
                Ok(field) => fields.push(field),
                Err(error) => {
                    self.skip_to_closing_brace();
                    return Err(error);
                }
            }
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        if let Err(error) = self.closing_brace(open) {
            self.skip_to_closing_brace();
            return Err(error);
        }
        Ok(self.struct_literal(strukt, fields, false, Span::new(start, self.prev_end)))
    }

    /// One field of a struct literal's braces (see `braces`).
    fn brace_field(&mut self, shorthand: bool) -> PResult<LitField> {
        if self.cur_token == Token::DotDot {
            return Err(Diagnostic::error("`..` (the rest from another struct) isn't supported yet")
                .label(self.cur_span, "Rust's struct update")
                .help("write each field; the ones left out are 0"));
        }
        let word = matches!(&self.cur_token, Token::Identifier(w) if !KEYWORDS.contains(&w.as_str()));
        let name = if self.cur_token == Token::Dot && matches!(self.peek(), Token::Identifier(_)) && *self.peek_nth(1) == Token::Assign {
            self.advance(); // `.`
            let name = self.identifier("a field name")?;
            self.advance(); // `=`
            Some(name)
        } else if word && *self.peek() == Token::Colon {
            let name = self.identifier("a field name")?;
            self.advance(); // `:`
            Some(name)
        } else if shorthand && word && matches!(self.peek(), Token::Comma | Token::RBrace) {
            // `Point { x, y }`: the variables of those names
            let (field, span) = self.identifier("a field name")?;
            let value = Expr::Variable(self.variable(&field, span));
            return Ok(LitField { name: Some((field, span)), value, span });
        } else {
            None
        };
        let at = self.cur_span.start;
        let value = self.nested(Self::parse_logic)?;
        Ok(LitField { name, value, span: Span::new(at, self.prev_end) })
    }

    /// After an error in a struct literal: skip past the `}` that ends it.
    fn skip_to_closing_brace(&mut self) {
        let mut depth = 0usize;
        loop {
            match self.cur_token {
                Token::EOF => return,
                Token::LBrace => depth += 1,
                Token::RBrace if depth == 0 => {
                    self.advance();
                    return;
                }
                Token::RBrace => depth -= 1,
                Token::SemiColon if depth == 0 => return,
                _ => {}
            }
            self.advance();
        }
    }

    /// The `}` matching the `{` at `open`.
    fn closing_brace(&mut self, open: Span) -> PResult<()> {
        if self.cur_token == Token::RBrace {
            self.advance();
            return Ok(());
        }
        let error = self.unexpected("`,` or `}`");
        let lines_apart = self.lexer.input.get(open.start..self.cur_span.start).is_some_and(|between| between.contains(&'\n'));
        Err(if lines_apart { error.secondary(open, "this `{` isn't closed") } else { error })
    }

    /// A struct literal, with its check.
    fn struct_literal(&mut self, name: Option<String>, fields: Vec<LitField>, call: bool, span: Span) -> Expr {
        self.checks.push(Check::StructLit {
            name: name.clone(),
            fields: fields.iter().map(|f| (f.name.clone(), f.value.clone(), f.span)).collect(),
            call,
            span,
        });
        Expr::StructLit { name, fields: fields.into_iter().map(|f| (f.name.map(|(n, _)| n), f.value)).collect(), call, at: span.start }
    }

    /// `base.name`, `base->name` (a field) or `base.name(args)` (a method); the current token is
    /// `.` or `->`, and `base` is written at `base_span`.
    pub(super) fn member_access(&mut self, base: Expr, base_span: Span) -> PResult<Expr> {
        self.advance(); // `.` or `->`
        let (name, span) = self.identifier("a field or method name")?;
        if self.cur_token != Token::LParen {
            self.checks.push(Check::Field { base: base.clone(), field: name.clone(), span, base_span });
            return Ok(Expr::Field { base: Box::new(base), field: name });
        }
        let open = self.cur_span;
        self.advance(); // `(`
        let mut args = Vec::new();
        if self.cur_token != Token::RParen {
            loop {
                let at = self.cur_span.start;
                let arg = self.nested(Self::parse_logic)?;
                args.push((arg, Span::new(at, self.prev_end)));
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        let call = Span::new(span.start, self.prev_end);
        self.checks.push(Check::Method { receiver: base.clone(), method: name.clone(), args: args.clone(), span, call, receiver_span: base_span });
        Ok(Expr::Method { receiver: Box::new(base), method: name, args: args.into_iter().map(|(a, _)| a).collect() })
    }
}

impl Parser {
    /// Whether Go's `[3]int{...}` starts here: `[`, a size, `]`, a type.
    fn at_go_array(&mut self) -> bool {
        let size = matches!(self.peek(), Token::NumberLiteral(_)) || matches!(self.peek().clone(), Token::Identifier(w) if self.lookup(&w).is_some());
        if !size || *self.peek_nth(1) != Token::RBracket {
            return false;
        }
        match self.peek_nth(2).clone() {
            Token::LBracket | Token::Star => true,
            Token::Identifier(w) => self.type_named(&w).is_some(),
            _ => false,
        }
    }

    /// An array literal; the current token is `[`: `[1, 2, 3]` (Python, Rust, JS), `[0; 10]`
    /// (Rust), or `[3]int{1, 2, 3}` (Go, where values left out are 0).
    pub(super) fn array_literal(&mut self) -> PResult<Expr> {
        let start = self.cur_span.start;
        if self.at_go_array() {
            let (ty, ty_span) = self.array_type()?;
            let Type::Array(elem, len) = ty else { unreachable!("array_type makes arrays") };
            if self.cur_token != Token::LBrace {
                return Err(self.unexpected("`{` and the values").help(format!("for example `[{len}]{}{{1, 2, 3}}`", elem.name())));
            }
            let lit = self.brace_literal(None, start)?;
            let Expr::StructLit { fields, .. } = lit else { unreachable!("brace_literal makes struct literals") };
            // the braces are the array's values, not a struct: their check is the array's
            if matches!(self.checks.last(), Some(Check::StructLit { name: None, .. })) {
                self.checks.pop();
            }
            if fields.iter().any(|(name, _)| name.is_some()) {
                return Err(Diagnostic::error("an array's values have no names").label(ty_span, "an array").help("write the values in order: `{1, 2, 3}`"));
            }
            let elems: Vec<Expr> = fields.into_iter().map(|(_, value)| value).collect();
            let span = Span::new(start, self.prev_end);
            if elems.len() > len {
                return Err(Diagnostic::error(format!("`[{len}]{}` holds {len} values, but {} are given", elem.name(), elems.len())).label(span, "too many values"));
            }
            self.checks.push(Check::ArrayLit { elems: elems.iter().map(|e| (e.clone(), span)).collect(), elem: Some((*elem).clone()), span });
            return Ok(Expr::ArrayLit { elems, len, repeat: false, elem: Some(*elem), at: start });
        }
        let open = self.cur_span;
        self.advance(); // `[`
        if self.cur_token == Token::RBracket {
            return Err(Diagnostic::error("an array holds at least one value")
                .label(Span::new(start, self.cur_span.end), "an empty array")
                .help("arrays have a fixed size: write its values, or `[0; 10]` for ten zeros"));
        }
        let mut elems = Vec::new();
        let at = self.cur_span.start;
        let first = self.nested(Self::parse_logic)?;
        elems.push((first, Span::new(at, self.prev_end)));
        if self.cur_token == Token::SemiColon {
            // Rust's `[value; count]`
            self.advance();
            let len = self.array_size()?;
            self.expect_closing(Token::RBracket, open, "`]`")?;
            let span = Span::new(start, self.prev_end);
            self.checks.push(Check::ArrayLit { elems: elems.clone(), elem: None, span });
            let value = elems.pop().unwrap().0;
            return Ok(Expr::ArrayLit { elems: vec![value], len, repeat: true, elem: None, at: start });
        }
        while self.cur_token == Token::Comma {
            self.advance();
            if self.cur_token == Token::RBracket {
                break; // a trailing `,`
            }
            let at = self.cur_span.start;
            let value = self.nested(Self::parse_logic)?;
            elems.push((value, Span::new(at, self.prev_end)));
        }
        self.expect_closing(Token::RBracket, open, "`,` or `]`")?;
        let span = Span::new(start, self.prev_end);
        self.checks.push(Check::ArrayLit { elems: elems.clone(), elem: None, span });
        let len = elems.len();
        Ok(Expr::ArrayLit { elems: elems.into_iter().map(|(e, _)| e).collect(), len, repeat: false, elem: None, at: start })
    }
}
