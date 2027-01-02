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

use crate::frontend::names::Name;
use super::*;
use crate::frontend::structs::{Access, Field, Method, MethodSig, StructDef, TraitDef, CONSTRUCTOR, DESTRUCTOR};
use crate::frontend::Heap;
use crate::frontend::typecheck::Into;

/// A method being read: what `function_def` needs to know.
#[derive(Debug, Clone)]
pub(super) struct MethodCtx {
    /// the struct (or trait) it belongs to
    pub owner: Name,
    /// its name as written
    pub method: Name,
    /// a trait's method: a signature, or a default body, which gets the trait view as `self`
    pub in_trait: bool,
    /// TypeScript's and C++'s style: `this` without a parameter for it (unless `static`)
    pub implicit: bool,
    pub is_static: bool,
    /// the owner is an enum without data: `self` is its value (a number), not a struct
    pub of_enum: bool,
}

impl MethodCtx {
    /// The type of `self`: the struct (or the enum's value), or a view of the trait.
    pub fn self_type(&self) -> Type {
        if self.in_trait {
            Type::Trait(self.owner.clone())
        } else if self.of_enum {
            Type::Enum(self.owner.clone())
        } else {
            Type::Struct(self.owner.clone())
        }
    }
}

/// What `function_def` read: the function (none for a trait's method without a body), the
/// parameters after the struct, the result, and whether it takes the struct.
pub(super) struct FnDef {
    pub node: Option<IRNode>,
    pub params: Vec<(Name, Type)>,
    pub returns: Type,
    pub receiver: bool,
}

/// What a struct's methods can use by name alone, without `self.` (see `Parser::class_members`).
#[derive(Debug, Clone, Default)]
pub(super) struct ClassMembers {
    pub fields: HashSet<Name>,
    /// its methods, and whether each takes `self` (one that doesn't is a `static` one)
    pub methods: HashMap<Name, bool>,
    /// how many values its constructor takes, if it has one (`Point p;` runs one taking none)
    pub constructor: Option<usize>,
    /// the class it's made from
    pub base: Option<Name>,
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

/// The program's tokens, without where they are: what's looked for before reading it goes by them alone.
#[derive(Clone, Copy)]
pub(super) struct Tokens<'t>(&'t [(Token, Span)]);

impl<'t> Tokens<'t> {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn get(&self, i: usize) -> Option<&'t Token> {
        self.0.get(i).map(|(token, _)| token)
    }
}

impl std::ops::Index<usize> for Tokens<'_> {
    type Output = Token;
    fn index(&self, i: usize) -> &Token {
        &self.0[i].0
    }
}

impl Parser {
    /// Find the names of the program's structs, traits and methods before reading it, so that a
    /// struct can be used above its declaration (`Point p;` in `main`, `struct Point` below).
    pub(super) fn prescan(&mut self) {
        let stream = self.lexer.clone();
        let tokens = stream.tokens();
        // (the last says the program ends)
        let tokens = Tokens(&tokens[..tokens.iter().rposition(|(t, _)| *t != Token::EOF).map_or(0, |last| last + 1)]);
        let word = |i: usize| match tokens.get(i) {
            Some(Token::Identifier(w)) => Some(w.as_str()),
            _ => None,
        };
        // aliases, with the tokens of their types
        let mut raw_aliases: Vec<(Name, Vec<Token>)> = Vec::new();
        let until_semicolon = |from: usize| -> Vec<Token> {
            (from..tokens.len()).map(|i| &tokens[i]).take_while(|t| !matches!(t, Token::SemiColon | Token::LBrace | Token::RBrace)).cloned().collect()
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
                Token::RBrace => {
                    depth = depth.saturating_sub(1);
                    // (the item is over: what follows, a function's body say, isn't its body)
                    if depth == 0 {
                        last_word = None;
                    }
                }
                Token::Identifier(w) => {
                    let w = w.as_str();
                    if w == "fn" && let Some(name) = word(i + 1) {
                        self.method_names.insert(name.into());
                        // (a function at the top isn't the body of the item before it, which may
                        // have had no braces: Python's `class Color(Enum):`)
                        if depth == 0 {
                            last_word = None;
                        }
                    }
                    if depth == 1
                        && matches!(item, Some("struct" | "class" | "trait" | "interface" | "impl" | "type"))
                        && tokens.get(i + 1) == Some(&Token::LParen)
                    {
                        self.method_names.insert(w.into()); // `area(): float { ... }`
                    }
                    if depth == 0 {
                        // (an enum's body holds its values: `Circle(float)` is no method)
                        if matches!(w, "struct" | "class" | "trait" | "interface" | "impl" | "type" | "typedef" | "enum") {
                            last_word = Some(w);
                        }
                        let declares = matches!(tokens.get(i + 2), Some(Token::LBrace | Token::Colon | Token::LParen))
                            || matches!(word(i + 2), Some("implements" | "extends"));
                        match w {
                            // (`enum class Color` and Python's `class Color(Enum)` are enums: see `enums::prescan_enums`)
                            "struct" | "class"
                                if declares
                                    && !(i > 0 && word(i - 1) == Some("enum"))
                                    && !(tokens.get(i + 2) == Some(&Token::LParen) && matches!(word(i + 3), Some("Enum" | "IntEnum" | "StrEnum" | "Flag" | "IntFlag")) && tokens.get(i + 4) == Some(&Token::RParen)) =>
                            {
                                if let Some(name) = word(i + 1) {
                                    self.own_structs |= !self.in_library(stream.tokens()[i].1);
self.struct_names.insert(name.into());
                                }
                            }
                            "trait" | "interface" if declares => {
                                if let Some(name) = word(i + 1) {
                                    self.trait_names.insert(name.into());
                                }
                            }
                            "type" if tokens.get(i + 2) == Some(&Token::Assign) && tokens.get(i + 3) == Some(&Token::LBrace) => {
                                if let Some(name) = word(i + 1) {
                                    self.own_structs |= !self.in_library(stream.tokens()[i].1);
self.struct_names.insert(name.into());
                                }
                            }
                            // `type Meters = float;` (Rust, TypeScript), `using Meters = float;` (C++)
                            "type" | "using" if tokens.get(i + 2) == Some(&Token::Assign) => {
                                if let Some(name) = word(i + 1) {
                                    raw_aliases.push((name.into(), until_semicolon(i + 3)));
                                }
                            }
                            // `type Meters float` (Go): a new type
                            "type" if word(i + 2).is_some() || tokens.get(i + 2).is_some_and(|t| matches!(t, Token::Star)) => {
                                if let Some(name) = word(i + 1) {
                                    self.own_structs |= !self.in_library(stream.tokens()[i].1);
self.struct_names.insert(name.into());
                                    self.newtype_names.insert(name.into());
                                }
                            }
                            // `typedef float Meters;` (C): the name is last
                            "typedef" if !(word(i + 1) == Some("struct") && (tokens.get(i + 2) == Some(&Token::LBrace) || tokens.get(i + 3) == Some(&Token::LBrace))) => {
                                let mut written = until_semicolon(i + 1);
                                // C's vector: `typedef int v4si __attribute__((vector_size(16)));`
                                if let Some((name, vector)) = super::c_vector(&written) {
                                    raw_aliases.push((name, vector));
                                } else if let Some(Token::Identifier(name)) = written.pop() {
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
                                        self.own_structs |= !self.in_library(stream.tokens()[i].1);
self.struct_names.insert(name.into());
                                        if let Some(tag) = tag.filter(|t| t != name) {
                                            self.struct_aliases.insert(tag.into(), name.into());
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
        self.prescan_globals(tokens);
        self.prescan_enums(tokens);
        // aliases' types, which can name structs, traits and other aliases
        // (a name declared twice is reported where it's declared again; the first one counts)
        let mut raw: HashMap<Name, Vec<Token>> = HashMap::default();
        for (name, written) in raw_aliases {
            raw.entry(name).or_insert(written);
        }
        let names: Vec<Name> = raw.keys().cloned().collect();
        for name in names {
            let mut visiting = Vec::new();
            if let Some(ty) = self.resolve_alias(&name, &raw, &mut visiting) {
                self.aliases.insert(name, ty);
            }
        }
    }

    /// The names of global variables declared anywhere: after `let`, `const`, `static`, ... at the
    /// top level, or after a type there (`int count = 0;`).
    fn prescan_globals(&mut self, tokens: Tokens) {
        let (mut braces, mut parens) = (0usize, 0usize);
        // the first word of the current top-level item
        let mut first: Option<Name> = None;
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
                    // `fn add(`, and C's `int add(`: a function's name
                    let named = |at: usize| match (tokens.get(at), tokens.get(at + 1)) {
                        (Some(Token::Identifier(name)), Some(Token::LParen | Token::Less)) => Some(name.clone()),
                        _ => None,
                    };
                    if w == "fn" {
                        if let Some(name) = named(i + 1) {
                            self.function_names.extend(super::super::clib::own(&name));
                            self.function_names.insert(name);
                        }
                    } else if type_named(w).is_some() || self.struct_names.contains(w) || self.aliases.contains_key(w) {
                        let mut j = i + 1;
                        while tokens.get(j) == Some(&Token::Star) {
                            j += 1;
                        }
                        if let Some(name) = named(j) {
                            self.function_names.extend(super::super::clib::own(&name));
                            self.function_names.insert(name);
                        }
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
        // C11's `_Atomic int n = 0;` (and C++'s `std::atomic<int>`, see `preprocess`)
        let atomic = self.at_keyword("_Atomic").then_some(self.cur_span);
        if atomic.is_some() {
            self.advance();
        }
        let parsed = self.parse_declaration();
        self.at_top_level = false;
        if let (Some(at), Ok(nodes)) = (atomic, &parsed) {
            self.mark_atomic(nodes, at)?;
        }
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
    fn resolve_alias(&mut self, name: &str, raw: &HashMap<Name, Vec<Token>>, visiting: &mut Vec<Name>) -> Option<Type> {
        if let Some(ty) = self.aliases.get(name) {
            return Some(ty.clone());
        }
        if visiting.iter().any(|v| v == name) {
            self.alias_cycles.extend(visiting.iter().cloned());
            return None;
        }
        visiting.push(name.into());
        let ty = self.tokens_type(&raw[name], raw, visiting);
        visiting.pop();
        if let Some(ty) = &ty {
            self.aliases.insert(name.into(), ty.clone());
        }
        ty
    }

    /// A type written as `tokens`: `*`s or `&`/`&mut` before it, maybe `struct`/`dyn`/`impl`, a
    /// name, `*`s after it.
    fn tokens_type(&mut self, tokens: &[Token], raw: &HashMap<Name, Vec<Token>>, visiting: &mut Vec<Name>) -> Option<Type> {
        // `Simd<i32, 4>`: a vector (and C's `vector_size` typedefs, written that way)
        if let [Token::Identifier(simd), Token::Less, Token::Identifier(lane), Token::Comma, Token::NumberLiteral(n), Token::Greater] = tokens
            && simd == "Simd"
        {
            let lane = self.type_named(lane)?;
            return super::super::vectors::named(&format!("{}x{n}", super::super::vectors::lane_name(&lane)));
        }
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
            self.pointed(&once);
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
        let ty = (0..stars).fold(ty, |t, _| Type::Pointer(Box::new(t)));
        self.pointed(&ty);
        Some(ty)
    }

    /// The current token's text, if it's a name (keywords included).
    fn word(&self) -> String {
        match &self.cur_token {
            Token::Identifier(w) => w.to_string(),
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
        // (`:` ending the line opens an indented body, Python's way)
        if (self.cur_token == Token::Colon && !self.colon_ends_line()) || self.at_keyword("implements") || self.at_keyword("extends") {
            self.advance();
            traits = self.trait_list()?;
            // `class Cpu extends Base implements Shape` (TypeScript, Java)
            if self.at_keyword("implements") {
                self.advance();
                traits.extend(self.trait_list()?);
            }
        } else if self.cur_token == Token::LParen {
            let open = self.cur_span;
            self.advance();
            traits = self.trait_list()?;
            self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        }
        let nodes = self.struct_body(&name, span)?;
        for (interface, at) in traits {
            self.defs.impls.push((name.clone(), interface.to_string(), at));
        }
        self.optional_semicolon();
        Ok(nodes)
    }

    /// Trait (or class) names separated by `,` or `+`; C++'s `public Base` says the same as `Base`.
    fn trait_list(&mut self) -> PResult<Vec<(Name, Span)>> {
        let mut traits = Vec::new();
        loop {
            while matches!(&self.cur_token, Token::Identifier(w) if matches!(w.as_str(), "public" | "private" | "protected" | "virtual"))
                && matches!(self.peek(), Token::Identifier(_))
            {
                self.advance();
            }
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
        let open = self.body_start(name)?;
        self.self_type = Some(Type::Struct(name.into()));
        let members = self.members(name, Body::Struct, None, open);
        self.self_type = None;
        let members = members?;
        if self.defs.strukt(name).is_none() {
            self.defs.structs.push(StructDef { name: name.into(), fields: members.fields, span, newtype: None });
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
            // (a vector's size, `__attribute__((vector_size(16)))`, was read with the aliases)
            if self.at_keyword("__attribute__") {
                if !matches!(self.aliases.get(&name), Some(Type::Vector(..))) {
                    return Err(Diagnostic::error("the only `__attribute__` Surf knows is a vector's size")
                        .label(self.cur_span, "not understood")
                        .help("a vector of 4 ints is `typedef int v4si __attribute__((vector_size(16)));`, or `i32x4`"));
                }
                while !matches!(self.cur_token, Token::SemiColon | Token::EOF) {
                    self.advance();
                }
            }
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
        // Go's `type Color int` whose values a `const ( Red Color = iota ... )` lists: an enum
        if self.enum_type(&name).is_some() {
            self.optional_semicolon();
            return Ok(Vec::new());
        }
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
            let field = Field { name: structs::NEWTYPE_FIELD.into(), ty: ty.clone(), span: ty_span, access: Access::Public };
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
                .help("Surf's types are written as they are: `int`, `*int`, `float`, ..."));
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
        if (self.cur_token == Token::Colon && !self.colon_ends_line()) || self.at_keyword("extends") {
            self.advance();
            parents = self.trait_list()?;
        }
        let open = self.body_start(&name)?;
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
        // `impl Other for Point` names a trait; a class made from another says so where it's declared
        if let Some((interface, at)) = &interface
            && self.struct_names.contains(interface)
            && !self.trait_names.contains(interface)
        {
            return Err(Diagnostic::error(format!("`{interface}` is a struct, not a trait"))
                .label(*at, "a struct")
                .note("`impl ... for` implements a trait")
                .help(format!("to make `{strukt}` from `{interface}`, say so where it's declared: `class {strukt} extends {interface} {{ ... }}`")));
        }
        if !self.struct_names.contains(&strukt) && self.enum_type(&strukt).is_none() {
            let error = if self.trait_names.contains(&strukt) {
                Diagnostic::error(format!("`{strukt}` is a trait, not a struct"))
                    .label(span, "a trait")
                    .help("methods are written for structs: `impl Circle { ... }`, or `impl Shape for Circle { ... }` to implement a trait")
            } else {
                Diagnostic::error(format!("cannot find struct `{strukt}`")).label(span, "not a struct").help("declare it: `struct Name { ... }`")
            };
            return Err(error);
        }
        // Rust's `impl Drop for Point { fn drop(&mut self) { ... } }`: the destructor
        if let Some((interface, at)) = interface.as_ref().filter(|(i, _)| i != "Drop") {
            self.defs.impls.push((strukt.clone(), interface.to_string(), *at));
        }
        let open = self.body_start(&strukt)?;
        // (an enum without data is a number, not a struct)
        self.self_type = Some(self.enum_type(&strukt).unwrap_or(Type::Struct(strukt.clone())));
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

    /// The `{` starting the body of `name` (a struct, trait or `impl`), or (Python) the `:` after
    /// which its lines are indented; returns where it is.
    fn body_start(&mut self, name: &str) -> PResult<Span> {
        let open = self.cur_span;
        match self.cur_token {
            Token::LBrace => {
                self.advance();
                Ok(open)
            }
            Token::Colon => Ok(self.indented_start()),
            _ => Err(self.unexpected_labelled(&format!("`{{` after `{name}`"), "expected `{`")),
        }
    }

    /// The members of a struct, trait or `impl` body whose `{` (at `open`) was just read, up to
    /// and including its `}` (or, opened by `:`, its indented lines). A member with an error is
    /// reported and skipped.
    fn members(&mut self, owner: &str, body: Body, implementing: Option<&str>, open: Span) -> PResult<Members> {
        let indent = self.pending_indent.take();
        self.layout.push(indent.is_some());
        let members = self.members_in(owner, body, implementing, open, indent);
        self.layout.pop();
        members
    }

    fn members_in(&mut self, owner: &str, body: Body, implementing: Option<&str>, open: Span, indent: Option<usize>) -> PResult<Members> {
        let mut members = Members::default();
        // C++'s `public:`, `private:` and `protected:` set it for the members after them
        let mut access = Access::Public;
        loop {
            if let Some(indent) = indent
                && self.indented_block_ends(indent)
            {
                return Ok(members);
            }
            if let Some(label) = self.access_word()
                && *self.peek() == Token::Colon
            {
                access = label;
                self.advance();
                self.advance();
                continue;
            }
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
            let member = self.member(owner, body, implementing, access, &mut members);
            self.finish_function();
            if let Err(error) = member {
                self.report(error);
                self.skip_member();
            }
        }
    }

    /// The methods written inside an enum's body (Java), up to and including its `}`.
    pub(super) fn enum_members(&mut self, owner: &str, open: Span) -> PResult<Vec<IRNode>> {
        Ok(self.members(owner, Body::Impl, None, open)?.nodes)
    }

    /// After an error in a member: skip to the next one (past a `;` or a `{ ... }` block), or to
    /// the `}` ending the body.
    fn skip_member(&mut self) {
        if self.layout.last() == Some(&true) {
            // an indented body (Python): on with the next line
            while !matches!(self.cur_token, Token::EOF | Token::RBrace) {
                self.advance();
                if self.on_new_line() {
                    return;
                }
            }
            return;
        }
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

    /// `public` (also Rust's `pub`), `private` or `protected` here, if one is.
    fn access_word(&self) -> Option<Access> {
        match &self.cur_token {
            Token::Identifier(w) if w == "pub" || w == "public" => Some(Access::Public),
            Token::Identifier(w) if w == "private" => Some(Access::Private),
            Token::Identifier(w) if w == "protected" => Some(Access::Protected),
            _ => None,
        }
    }

    /// Rust's `pub`, `pub(crate)`, ... and TypeScript's `export` before an item: skipped (everything
    /// is visible everywhere until there are modules).
    pub(super) fn skip_visibility(&mut self) {
        if self.at_keyword("export") && matches!(self.peek(), Token::Identifier(_)) {
            self.advance();
        }
        if !self.at_keyword("pub") {
            return;
        }
        self.advance();
        if self.cur_token == Token::LParen
            && matches!(self.peek(), Token::Identifier(w) if matches!(w.as_str(), "crate" | "super" | "self" | "in"))
        {
            while !matches!(self.cur_token, Token::RParen | Token::EOF) {
                self.advance();
            }
            self.advance();
        }
    }

    /// One field or method, `access` unless it says otherwise (`private x: int`).
    fn member(&mut self, owner: &str, body: Body, implementing: Option<&str>, access: Access, members: &mut Members) -> PResult<()> {
        // Rust's `type Output = Complex;` in `impl Add for Complex`: what the operator gives, which
        // its method says
        if body == Body::Impl && self.at_keyword("type") && matches!(self.peek(), Token::Identifier(_)) && *self.peek_nth(1) == Token::Assign {
            while !matches!(self.cur_token, Token::SemiColon | Token::EOF | Token::RBrace) {
                self.advance();
            }
            if self.cur_token == Token::SemiColon {
                self.advance();
            }
            return Ok(());
        }
        let mut is_static = false;
        let mut access = access;
        loop {
            if let Some(word) = self.access_word() {
                access = word;
                if self.at_keyword("pub") {
                    self.skip_visibility(); // also `pub(crate)`
                } else {
                    self.advance();
                }
            } else if self.at_keyword("static") {
                is_static = true;
                self.advance();
            } else if matches!(&self.cur_token, Token::Identifier(w) if matches!(w.as_str(), "virtual" | "override" | "final" | "inline" | "explicit" | "abstract"))
                && matches!(self.peek(), Token::Identifier(_) | Token::Tilde)
            {
                self.advance(); // C++'s, Java's and C#'s method words: every method can be overridden
            } else {
                break;
            }
        }
        // C++'s destructor: `~Point() { ... }`
        if self.cur_token == Token::Tilde
            && matches!(self.peek(), Token::Identifier(w) if w == owner)
            && *self.peek_nth(1) == Token::LParen
        {
            let start = self.cur_span.start;
            self.advance(); // `~`
            self.advance(); // the name
            let span = Span::new(start, self.prev_end);
            return self.method(owner, body, implementing, format!("~{owner}").into(), span, true, false, None, access, members);
        }
        // `fn len(self) -> float { ... }` (Rust)
        if self.at_keyword("fn") {
            self.advance();
            let (method, span) = self.identifier("a method name after `fn`")?;
            return self.method(owner, body, implementing, method, span, false, is_static, None, access, members);
        }
        // `len(): float { ... }` (TypeScript), `constructor(...)`, `Point(...)` (C++)
        if let Token::Identifier(id) = self.cur_token.clone()
            && !KEYWORDS.contains(&id.as_str())
            && *self.peek() == Token::LParen
        {
            let span = self.cur_span;
            self.advance();
            return self.method(owner, body, implementing, id, span, true, is_static, None, access, members);
        }
        // C: `int x, y;`, `Point *next;`, or C++'s `float area() { ... }`
        if self.at_type_name() && matches!(self.peek(), Token::Identifier(_) | Token::Star) {
            let start = self.cur_span.start;
            let (base, base_span) = self.c_base_type()?;
            let mut first = true;
            loop {
                let mut ty = base.clone();
                while self.cur_token == Token::Star {
                    ty = Type::Pointer(Box::new(ty));
                    self.advance();
                }
                self.pointed(&ty);
                let ty_span = if ty == base { base_span } else { Span::new(start, self.prev_end) };
                let (name, span) = self.identifier("a field name")?;
                // C++'s `Complex operator+(const Complex& o) const`: the method `__add__`
                let name = if first && name == "operator" && self.cur_token != Token::LParen {
                    self.operator_name(span)?
                } else {
                    name.to_string()
                };
                if first && self.cur_token == Token::LParen {
                    return self.method(owner, body, implementing, name.into(), span, true, is_static, Some((ty, ty_span)), access, members);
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
                self.field(owner, body, name, span, ty, ty_span, access, members)?;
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
                _ if self.line_ends_statement() => Ok(()),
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
        self.field(owner, body, name.to_string(), span, ty, ty_span, access, members)?;
        match self.cur_token {
            Token::SemiColon | Token::Comma | Token::RBrace => Ok(()),
            _ if self.on_new_line() => Ok(()),
            _ => Err(self.missing_separator("`,`")),
        }
    }

    /// The method C++'s `operator` (at `span`) and the operator after it name, as Python names it
    /// (`operator+` is `__add__`, `operator-()` with nothing in its parentheses `__neg__`).
    fn operator_name(&mut self, span: Span) -> PResult<String> {
        let unary = *self.peek() == Token::LParen && *self.peek_nth(1) == Token::RParen;
        let Some(name) = super::super::operators::cpp_method(&self.cur_token, unary) else {
            return Err(Diagnostic::error(format!("`operator{}` isn't one Surf has", self.cur_token.symbol()))
                .label(Span::new(span.start, self.cur_span.end), "not supported")
                .help("the operators a struct can have: + - * / % & | ^ << >> == != < <= > >= and unary -"));
        };
        self.advance();
        Ok(name.to_string())
    }

    /// Field `name` (at `span`) of type `ty` (written at `ty_span`).
    #[allow(clippy::too_many_arguments)]
    fn field(&mut self, owner: &str, body: Body, name: String, span: Span, ty: Type, ty_span: Span, access: Access, members: &mut Members) -> PResult<()> {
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
        members.fields.push(Field { name: name.into(), ty, span, access });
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
        method: Name,
        span: Span,
        implicit: bool,
        is_static: bool,
        c_returns: Option<(Type, Span)>,
        access: Access,
        members: &mut Members,
    ) -> PResult<()> {
        let constructor = method == "constructor" || method == "__init__" || (method == owner && body != Body::Trait);
        let destructor = method.starts_with('~') || method == "__del__" || (implementing == Some("Drop") && method == "drop");
        let name = if constructor {
            CONSTRUCTOR.to_string()
        } else if destructor {
            DESTRUCTOR.to_string()
        } else {
            method.to_string()
        };
        if (constructor || destructor) && body == Body::Trait {
            let what = if constructor { "constructor" } else { "destructor" };
            return Err(Diagnostic::error(format!("a trait can't have a {what}")).label(span, format!("a {what}")));
        }
        let in_trait = body == Body::Trait;
        let function = if in_trait { structs::default_function(owner, &name) } else { structs::method_function(owner, &name) };
        let of_enum = matches!(self.enum_type(owner), Some(Type::Enum(_)));
        let ctx = MethodCtx { owner: owner.into(), method: name.as_str().into(), in_trait, implicit: implicit || method == owner, is_static, of_enum };
        let def = self.function_def(function.clone(), span, c_returns, Some(&ctx))?;
        if constructor && def.returns != Type::Void {
            return Err(Diagnostic::error("a constructor doesn't return a value").label(span, "a constructor").help("it sets the fields of `this` (or `self`)"));
        }
        if constructor && !def.receiver {
            return Err(Diagnostic::error("a constructor takes `self`").label(span, "a constructor").help("write `fn __init__(self, ...)`"));
        }
        if destructor && (!def.receiver || !def.params.is_empty() || def.returns != Type::Void) {
            return Err(Diagnostic::error("a destructor takes only `self`, and returns nothing")
                .label(span, "a destructor")
                .help(format!("`delete p` runs it, then frees `p`: write `~{owner}() {{ ... }}` or `fn __del__(self) {{ ... }}`")));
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
            members.sigs.push(MethodSig { name: name.into(), params: def.params, returns: def.returns, span, default: default.map(Name::from) });
        } else {
            if let Some(interface) = implementing.filter(|i| *i != "Drop") {
                self.impl_methods.push((owner.into(), interface.to_string(), name.clone(), span));
            }
            self.defs.methods.entry((owner.into(), name.into())).or_insert(Method { function: function.into(), receiver: def.receiver, span, access });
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
            scope.vars.insert(("this").into(), Var { ir: var.as_str().into(), span });
        }
        self.vars.insert(var.as_str().into(), VarInfo { source: ("self").into(), declared: Declared::Type(m.self_type(), span), readonly: None, span });
        var
    }

    /// Read the whole program once, to learn what each struct's methods can use by name alone:
    /// its fields (also those made in a constructor) and methods.
    /// (Of the program's own structs: the libraries' methods say `self.` where they mean it.)
    pub(super) fn find_class_members(&mut self) {
        if !self.own_structs {
            return;
        }
        let read = |whole: bool| {
            let mut first = self.clone();
            (first.first_pass, first.first_whole) = (true, whole);
            first.parse_items();
            first.resolve_defs();
            first
        };
        let mut first = read(false);
        // (one made from a struct of a library's has what that has)
        if first.defs.bases.values().any(|(base, _)| first.defs.strukt(base).is_none()) {
            first = read(true);
        }
        for s in &first.defs.structs {
            let members = self.class_members.entry(s.name.clone()).or_default();
            members.fields.extend(s.fields.iter().map(|f| f.name.clone()));
        }
        for s in &first.defs.structs {
            // its methods, and those of the classes it's made from
            for class in first.defs.lineage(&s.name) {
                for ((owner, name), m) in first.defs.methods.iter().filter(|((owner, _), _)| owner == class) {
                    let members = self.class_members.entry(s.name.clone()).or_default();
                    if name == CONSTRUCTOR {
                        if owner == &s.name || members.constructor.is_none() {
                            members.constructor = first.functions.get(&m.function).map(|(params, _)| params.len().saturating_sub(1));
                        }
                    } else if name != DESTRUCTOR {
                        members.methods.entry(name.clone()).or_insert(m.receiver);
                    }
                }
            }
            self.class_members.entry(s.name.clone()).or_default().base = first.defs.bases.get(&s.name).map(|(b, _)| b.clone());
        }
    }

    /// In the reading that finds what structs have, go past an item that says nothing of it: a function, and all that's a
    /// library's. Whether it was one.
    pub(super) fn past_unneeded(&mut self) -> bool {
        if !self.first_pass || self.first_whole {
            return false;
        }
        let library = self.in_library(self.cur_span);
        if !library && !self.at_keyword("fn") {
            return false;
        }
        let given = 1 + self.peeked.iter().filter(|(t, _)| *t != Token::EOF).count();
        if !self.lexer.past_item(given, library) {
            return false;
        }
        self.peeked.clear();
        self.advance();
        true
    }

    /// A field of the struct whose method is being read, used by name alone (`count` for
    /// `self.count`, as in C++ and Java), unless a variable of that name is in scope.
    pub(super) fn bare_field(&mut self, name: &str, span: Span) -> Option<Expr> {
        let base = self.bare_receiver(name)?;
        if !self.class_members.get(&self.method.as_ref()?.owner)?.fields.contains(name) {
            return None;
        }
        self.checks.push(Check::Field { base: Part::new(base.clone()), field: name.to_string(), span, base_span: span });
        Some(Expr::Field { base: Part::new(base), field: name.into() })
    }

    /// `self`, if a member named `name` can be used alone here: in a method (not a trait's), with
    /// no variable of that name in scope.
    fn bare_receiver(&self, name: &str) -> Option<Expr> {
        let m = self.method.as_ref()?;
        if m.in_trait || self.scopes.iter().any(|s| s.vars.contains_key(name)) {
            return None;
        }
        Some(Expr::Variable(self.self_var.clone()?))
    }

    /// A call of a method of the struct whose method is being read, by name alone (`area()` for
    /// `self.area()`; a `static` one for `Point::area()`), if `name` is one. The current token is
    /// the name, followed by `(`.
    pub(super) fn bare_method_call(&mut self, name: &str, span: Span) -> PResult<Option<Expr>> {
        let Some(m) = self.method.clone() else { return Ok(None) };
        if m.in_trait || self.scopes.iter().any(|s| s.vars.contains_key(name)) {
            return Ok(None);
        }
        let Some(&takes_self) = self.class_members.get(&m.owner).and_then(|c| c.methods.get(name)) else { return Ok(None) };
        if !takes_self {
            let function = structs::method_function(&m.owner, name);
            self.advance(); // the name
            let args = self.arguments(&function)?;
            let from = self.current_func.clone().unwrap_or_default();
            self.calls.push(CallSite { name: function.as_str().into(), args: args.len(), span: Span::new(span.start, self.prev_end), used: true, from, checks: self.checks.len(), last: false });
            return Ok(Some(Expr::Call { name: function.into(), args }));
        }
        let Some(base) = self.bare_receiver(name) else { return Ok(None) };
        self.advance(); // the name
        self.method_call(base, name.to_string(), span, span).map(Some)
    }

    /// Whether the class whose method is being read is `class`, or is made from it.
    pub(super) fn here_from(&self, class: &str) -> bool {
        let Some(m) = &self.method else { return false };
        let mut at = Some(m.owner.clone());
        for _ in 0..=self.class_members.len() {
            match at {
                Some(c) if c == class => return true,
                Some(c) => at = self.class_members.get(&c).and_then(|m| m.base.clone()),
                None => return false,
            }
        }
        false
    }

    /// `self` seen as a `class` (one the current method's class is made from): calling a method on
    /// it runs that class's version (`super.area()`, `Base::area()`).
    pub(super) fn self_as(&self, class: &str) -> Option<Expr> {
        let me = self.self_var.clone()?;
        Some(Expr::Cast { expr: Part::new(Expr::Variable(me)), ty: Type::Struct(class.into()) })
    }

    /// `super` in a method (the current token): the class it's made from, as `super.area()`,
    /// `super.x` (TypeScript, Java), `super().area()` (Python), or its constructor, `super(args)`.
    pub(super) fn super_expr(&mut self) -> PResult<Expr> {
        let span = self.cur_span;
        let owner = self.method.as_ref().map(|m| m.owner.clone()).unwrap_or_default();
        let Some(base) = self.class_members.get(&owner).and_then(|c| c.base.clone()) else {
            return Err(Diagnostic::error(format!("`{owner}` isn't made from another class"))
                .label(span, "`super` is the class it's made from")
                .help(format!("to make `{owner}` from another class: `class {owner} extends Base {{ ... }}`")));
        };
        let Some(receiver) = self.self_as(&base) else {
            return Err(Diagnostic::error("`super` needs `self`").label(span, "in a `static` method").help("a static method has no object to use"));
        };
        self.advance(); // `super`
        if self.cur_token == Token::LParen && *self.peek() == Token::RParen && *self.peek_nth(1) == Token::Dot {
            // `super().area()` (Python)
            self.advance();
            self.advance();
            return Ok(receiver);
        }
        if self.cur_token == Token::LParen {
            // `super(args)`: the constructor
            return self.method_call(receiver, CONSTRUCTOR.to_string(), span, span);
        }
        Ok(receiver)
    }

    /// Once every struct and trait is read: traits take in the members of those they include,
    /// and what `impl` and `implements` name is checked.
    pub(super) fn resolve_defs(&mut self) {
        // traits including others: parents first, then the trait's own members
        let mut done: HashSet<Name> = HashSet::default();
        let names: Vec<Name> = self.defs.traits.iter().map(|t| t.name.clone()).collect();
        for name in &names {
            self.flatten_trait(name, &mut done, &mut Vec::new());
        }
        for (strukt, interface, at) in self.defs.impls.clone() {
            // (Rust's operators: `impl Add for Complex`, see `operators`)
            if self.defs.trait_def(&interface).is_some() || super::super::operators::rust_trait(&interface) {
                continue;
            }
            // `class Cpu extends Base`: a class made from another
            if self.defs.strukt(&interface).is_some_and(|b| b.newtype.is_none()) && self.defs.newtype(&strukt).is_none() {
                match self.defs.bases.get(&strukt) {
                    Some((first, first_at)) if *first != interface => self.errors.push(
                        Diagnostic::error(format!("`{strukt}` is made from two classes"))
                            .label(at, "a second class")
                            .secondary(*first_at, format!("`{strukt}` is made from `{first}` here"))
                            .note("a class is made from one other class; to share more, use traits (interfaces)"),
                    ),
                    Some(_) => {}
                    None => {
                        self.defs.bases.insert(strukt.clone(), (interface.as_str().into(), at));
                    }
                }
                continue;
            }
            let error = if self.defs.strukt(&interface).is_some() {
                Diagnostic::error(format!("`{interface}` is a struct, not a trait"))
                    .label(at, "a struct")
                    .note("a struct can't take in another struct's fields and methods")
                    .help(format!("to have one in `{strukt}`, give it a field: `inner: {interface}`"))
            } else {
                let traits: Vec<Name> = self.defs.traits.iter().map(|t| t.name.clone()).collect();
                let error = Diagnostic::error(format!("cannot find trait `{interface}`")).label(at, "not a trait");
                match closest(&interface, &traits) {
                    Some(similar) => error.help(format!("a trait with a similar name exists: `{similar}`")),
                    None => error.help(format!("declare it: `trait {interface} {{ ... }}` or `interface {interface} {{ ... }}`")),
                }
            };
            self.errors.push(error);
        }
        let traits: HashSet<Name> = self.defs.traits.iter().map(|t| t.name.clone()).collect();
        self.defs.impls.retain(|(_, t, _)| traits.contains(t.as_str()) || super::super::operators::rust_trait(t));
        self.inherit_fields();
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

    /// Each class made from another gets that one's fields, first (so a pointer to it can be used
    /// as a pointer to the other). A class made from itself, through others, is an error.
    fn inherit_fields(&mut self) {
        // fields made by assigning to them in a constructor (Python's `self.x = x`), unless the
        // class (or one it's made from) declares them
        // (classes others are made from first: a field made in `Base.__init__` is `Cpu`'s too)
        let mut assigned = std::mem::take(&mut self.assigned_fields);
        assigned.sort_by_key(|(strukt, _, _)| self.defs.lineage(strukt).len());
        for (strukt, field, span) in assigned {
            let declared = self.defs.lineage(&strukt).iter().any(|c| self.defs.strukt(c).is_some_and(|s| s.fields.iter().any(|f| f.name == field)));
            if !declared && let Some(s) = self.defs.structs.iter_mut().find(|s| s.name == strukt && s.newtype.is_none()) {
                s.fields.push(Field { name: field.into(), ty: Type::Infer, span, access: Access::Public });
            }
        }
        let mut done: HashSet<Name> = HashSet::default();
        let names: Vec<Name> = self.defs.structs.iter().map(|s| s.name.clone()).collect();
        for name in names {
            let mut path = Vec::new();
            self.inherit(&name, &mut done, &mut path);
        }
    }

    fn inherit(&mut self, name: &str, done: &mut HashSet<Name>, path: &mut Vec<Name>) {
        if done.contains(name) {
            return;
        }
        let Some((base, at)) = self.defs.bases.get(name).cloned() else {
            done.insert(name.into());
            return;
        };
        if path.iter().any(|p| p == name) {
            self.errors.push(Diagnostic::error(format!("`{name}` is made from itself")).label(at, format!("through {}", path.join(" -> "))));
            self.defs.bases.remove(name);
            done.insert(name.into());
            return;
        }
        path.push(name.into());
        self.inherit(&base, done, path);
        path.pop();
        let inherited = self.defs.strukt(&base).map(|b| b.fields.clone()).unwrap_or_default();
        let Some(s) = self.defs.structs.iter_mut().find(|s| s.name == name) else { return };
        let own = std::mem::take(&mut s.fields);
        let mut fields = inherited;
        for f in own {
            if let Some(first) = fields.iter().find(|g| g.name == f.name) {
                self.errors.push(
                    Diagnostic::error(format!("`{name}` already has a field `{}`, from `{base}`", f.name))
                        .label(f.span, "declared again here")
                        .secondary(first.span, format!("declared in `{base}` here")),
                );
                continue;
            }
            fields.push(f);
        }
        let s = self.defs.structs.iter_mut().find(|s| s.name == name).unwrap();
        s.fields = fields;
        done.insert(name.into());
    }

    /// The fields leading from struct `from` to a `target` it holds (not through a pointer).
    fn holds(&self, from: &str, target: &str, seen: &mut Vec<Name>) -> Option<Vec<Name>> {
        if seen.iter().any(|s| s == from) {
            return None;
        }
        seen.push(from.into());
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
    fn flatten_trait(&mut self, name: &str, done: &mut HashSet<Name>, path: &mut Vec<Name>) {
        if done.contains(name) {
            return;
        }
        let Some(t) = self.defs.trait_def(name).cloned() else { return };
        if path.iter().any(|p| p == name) {
            self.errors.push(Diagnostic::error(format!("`{name}` includes itself")).label(t.span, format!("through {}", path.join(" -> "))));
            done.insert(name.into());
            return;
        }
        path.push(name.into());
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
        done.insert(name.into());
    }
}

/// A field of a struct literal: its name and where it's written (none if by position), its value,
/// and where that's written.
struct LitField {
    name: Option<(Name, Span)>,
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
                // `Base::area()` in a method of a class made from `Base` (C++): `Base`'s version, on `self`
                if self.here_from(&strukt)
                    && self.class_members.get(strukt.as_str()).and_then(|c| c.methods.get(&method)) == Some(&true)
                    && let Some(receiver) = self.self_as(&strukt)
                {
                    return self.method_call(receiver, method.to_string(), span, span);
                }
                let name = structs::method_function(&strukt, &method);
                let args = self.arguments(&name)?;
                let from = self.current_func.clone().unwrap_or_default();
                self.calls.push(CallSite { name: name.as_str().into(), args: args.len(), span: Span::new(span.start, self.prev_end), used: true, from, checks: self.checks.len(), last: false });
                Ok(Expr::Call { name: name.into(), args })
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
        let mut lit = if self.cur_token == Token::LBrace { self.rust_literal(strukt.to_string(), start)? } else { self.call_literal(strukt.to_string(), start)? };
        if let Expr::StructLit { heap, .. } = &mut lit {
            *heap = Heap::IfPointer;
        }
        Ok(lit)
    }

    /// Whether `new Point(` (or Rust's `new Point {`) starts here.
    pub(super) fn at_new(&mut self) -> bool {
        self.at_keyword("new")
            && matches!(self.peek().clone(), Token::Identifier(name) if self.struct_here(&name).is_some())
            && matches!(self.peek_nth(1), Token::LParen | Token::LBrace)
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
        self.braces(Some(strukt.into()), start, true)
    }

    /// `Point(1, 2)`, `Point(x=1, y=2)` (Python); the current token is `(`.
    pub(super) fn call_literal(&mut self, strukt: String, start: usize) -> PResult<Expr> {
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
        Ok(self.struct_literal(Some(strukt.into()), fields, true, Span::new(start, self.prev_end)))
    }

    /// `{1, 2}`, `{ .x = 1 }` (C), `{ x: 1 }` (TypeScript): a struct whose type comes from where
    /// it goes (or `strukt`, in C's `(Point){...}`); the current token is `{`.
    pub(super) fn brace_literal(&mut self, strukt: Option<Name>, start: usize) -> PResult<Expr> {
        self.braces(strukt, start, false)
    }

    /// A struct literal's `{ ... }`: fields `x: 1` (Rust, TypeScript), `.x = 1` (C) and values by
    /// position, and with `shorthand`, Rust's `x` for `x: x`. After an error, skips to its `}`.
    fn braces(&mut self, strukt: Option<Name>, start: usize, shorthand: bool) -> PResult<Expr> {
        let open = self.cur_span;
        self.advance(); // `{`
        // (a variable declared a map: `{k: v}`, `{}` are a map's, whatever the keys are)
        if std::mem::take(&mut self.map_wanted) && strukt.is_none() {
            if self.cur_token == Token::RBrace {
                self.advance();
                return Ok(Expr::Call { name: super::super::maps::LITERAL.into(), args: Vec::new() });
            }
            let first = self.nested(Self::parse_logic);
            return match first.and_then(|first| self.map_literal(first, open)) {
                Ok(map) => Ok(map),
                Err(error) => {
                    self.skip_to_closing_brace();
                    Err(error)
                }
            };
        }
        // (values in braces where a set may be wanted: a set's, `{1, 2}` (`#set(1, 2)`, see
        // `maps::SET_LITERAL`), and `{}` where the type says it's a set; a map's keys and values,
        // `{"a": 1}`, are a map's, and a struct's fields, `{x: 1}`, `{.x = 1}`, a struct's)
        if let Some(declared) = self.set_wanted.take()
            && strukt.is_none()
            && (if self.cur_token == Token::RBrace { declared } else { self.cur_token != Token::Dot && !(matches!(self.cur_token, Token::Identifier(_)) && *self.peek() == Token::Colon) })
        {
            let mut values = Vec::new();
            while self.cur_token != Token::RBrace {
                let value = match self.nested(Self::parse_logic) {
                    Ok(value) => value,
                    Err(error) => {
                        self.skip_to_closing_brace();
                        return Err(error);
                    }
                };
                if values.is_empty() && self.cur_token == Token::Colon {
                    return match self.map_literal(value, open) {
                        Ok(map) => Ok(map),
                        Err(error) => {
                            self.skip_to_closing_brace();
                            Err(error)
                        }
                    };
                }
                values.push(value);
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
            if let Err(error) = self.closing_brace(open) {
                self.skip_to_closing_brace();
                return Err(error);
            }
            return Ok(Expr::Call { name: super::super::maps::SET_LITERAL.into(), args: values });
        }
        let mut fields = Vec::new();
        while self.cur_token != Token::RBrace {
            match self.brace_field(shorthand) {
                Ok(field) => fields.push(field),
                Err(error) => {
                    self.skip_to_closing_brace();
                    return Err(error);
                }
            }
            // `{"a": 1, "b": 2}` (Python): a map's keys and values, the first key not a bare
            // name (`{x: 1}` is a struct's field)
            if fields.len() == 1 && fields[0].name.is_none() && strukt.is_none() && self.cur_token == Token::Colon {
                let first = fields.remove(0).value;
                return match self.map_literal(first, open) {
                    Ok(map) => Ok(map),
                    Err(error) => {
                        self.skip_to_closing_brace();
                        Err(error)
                    }
                };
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

    /// The rest of a map's literal (see `braces`), after its first key: `: value`, and more keys
    /// and values after commas. It's `#map(k1, v1, k2, v2, ...)` (see `maps::brackets`).
    fn map_literal(&mut self, first: Expr, open: Span) -> PResult<Expr> {
        let mut args = vec![first];
        loop {
            if self.cur_token != Token::Colon {
                return Err(self.unexpected("`:` and the key's value"));
            }
            self.advance(); // `:`
            args.push(self.nested(Self::parse_logic)?);
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
            if self.cur_token == Token::RBrace {
                break;
            }
            args.push(self.nested(Self::parse_logic)?);
        }
        self.closing_brace(open)?;
        Ok(Expr::Call { name: super::super::maps::LITERAL.into(), args })
    }

    /// Python's `dict()`, an empty map (of the type where it goes, or of what's put in it first:
    /// see `Types::new_map`), and its `collections`' `defaultdict(int)` (`list`, `str`, ...: a key
    /// read that isn't there is added, with a value of zeros or an empty list) and `OrderedDict()`,
    /// which print as Python's: `#map()`, the last two with `maps::MADE` and their `made` (see
    /// `maps.sf`) as their first key and value.
    pub(crate) fn python_dict(&mut self) -> PResult<Expr> {
        let Token::Identifier(id) = self.cur_token.clone() else { unreachable!("checked by the caller") };
        self.advance(); // the name
        let open = self.expect(Token::LParen, "`(`")?;
        // (what makes a value, `int`, `list`, `lambda: 0`: the value's type says it, and it's
        // passed over)
        let mut depth = 0;
        while !(depth == 0 && self.cur_token == Token::RParen) && self.cur_token != Token::EOF {
            match self.cur_token {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => depth -= 1,
                _ => {}
            }
            self.advance();
        }
        self.expect_closing(Token::RParen, open, "`)`")?;
        let args = match id.as_str() {
            "defaultdict" => vec![Expr::Variable(super::super::maps::MADE.into()), Expr::Literal(Literal::Int(5))],
            "OrderedDict" => vec![Expr::Variable(super::super::maps::MADE.into()), Expr::Literal(Literal::Int(6))],
            _ => Vec::new(),
        };
        Ok(Expr::Call { name: super::super::maps::LITERAL.into(), args })
    }

    /// Python's `set()`, an empty set (of the type where it goes, or of what's added to it first:
    /// see `Types::new_set`), and `set(xs)`, one of the values of list, array, set or map (its
    /// keys) `xs`, each once: `#set()` and `#set_from(xs)` (see `maps::SET_LITERAL`).
    pub(crate) fn python_set(&mut self) -> PResult<Expr> {
        self.advance(); // `set`
        let open = self.expect(Token::LParen, "`(`")?;
        if self.cur_token == Token::RParen {
            self.advance();
            return Ok(Expr::Call { name: super::super::maps::SET_LITERAL.into(), args: Vec::new() });
        }
        let values = self.nested(Self::parse_logic)?;
        self.expect_closing(Token::RParen, open, "`)`")?;
        Ok(Expr::Call { name: super::super::maps::SET_FROM.into(), args: vec![values] })
    }

    /// A set made Rust's way (`HashSet` or `BTreeSet`, whose values stay in the order they were
    /// first added, as every set's do): `HashSet::default()`, `::default()`, `::with_capacity(n)` an
    /// empty one, `HashSet::from_iter([a, b])` one of those values: `#set1(...)` (see
    /// `maps::set_literal`), of the type where it goes or of what's put in it first.
    pub(crate) fn rust_set(&mut self) -> PResult<Expr> {
        self.advance(); // `HashSet`
        self.advance(); // `::`
        let (how, _) = self.identifier("`new` or `from`")?;
        let open = self.expect(Token::LParen, "`(`")?;
        let mut args = Vec::new();
        if how == "from" {
            let list = self.expect(Token::LBracket, "`[` and the values, `[a, b, ...]`")?;
            while self.cur_token != Token::RBracket {
                args.push(self.nested(Self::parse_logic)?);
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing(Token::RBracket, list, "`]` after the values")?;
        } else if self.cur_token != Token::RParen {
            // (`with_capacity(n)`: room is made as it's needed)
            self.nested(Self::parse_logic)?;
        }
        self.expect_closing(Token::RParen, open, "`)`")?;
        Ok(Expr::Call { name: super::super::maps::set_name(false, 1).into(), args })
    }

    /// A set made JavaScript's way, `new Set()` (an empty one) and `new Set([a, b])` (one of those
    /// values) or `new Set(xs)` (of list `xs`'s), and Java's, `new HashSet<>()` (`Set<>` by now,
    /// see `preprocess::other_sets`) and `new HashSet<>(xs)`: of the type where it goes, or of
    /// what's put in it first (see `maps::set_literal`).
    pub(crate) fn new_set(&mut self) -> PResult<Expr> {
        self.advance(); // `new`
        self.advance(); // `Set`
        let java = self.cur_token == Token::Less;
        if java {
            self.advance(); // `<`
            self.expect(Token::Greater, "`>`: `new HashSet<>()`")?;
        }
        let how = if java { 2 } else { 3 };
        let open = self.expect(Token::LParen, "`(`")?;
        if self.cur_token == Token::RParen {
            self.advance();
            return Ok(Expr::Call { name: super::super::maps::set_name(false, how).into(), args: Vec::new() });
        }
        // (JavaScript's values written out: `new Set([1, 2])`)
        if !java && self.cur_token == Token::LBracket {
            let list = self.cur_span;
            self.advance();
            let mut args = Vec::new();
            while self.cur_token != Token::RBracket {
                args.push(self.nested(Self::parse_logic)?);
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing(Token::RBracket, list, "`]` after the values")?;
            self.expect_closing(Token::RParen, open, "`)`")?;
            return Ok(Expr::Call { name: super::super::maps::set_name(false, how).into(), args });
        }
        let values = self.nested(Self::parse_logic)?;
        self.expect_closing(Token::RParen, open, "`)`")?;
        Ok(Expr::Call { name: super::super::maps::set_name(true, how).into(), args: vec![values] })
    }

    /// Java's `Set.of(a, b)`: a set of those values (see `maps::set_literal`).
    pub(crate) fn java_set_of(&mut self) -> PResult<Expr> {
        self.advance(); // `Set`
        self.advance(); // `.`
        self.advance(); // `of`
        let open = self.expect(Token::LParen, "`(`")?;
        let mut args = Vec::new();
        while self.cur_token != Token::RParen {
            args.push(self.nested(Self::parse_logic)?);
            if self.cur_token != Token::Comma {
                break;
            }
            self.advance();
        }
        self.expect_closing(Token::RParen, open, "`)`")?;
        Ok(Expr::Call { name: super::super::maps::set_name(false, 2).into(), args })
    }

    /// A map made Rust's way (`HashMap` or `BTreeMap`, which keep their keys in the order they
    /// were first added, as every map does: see `maps.sf`): `HashMap::default()`, `::default()` and
    /// `::with_capacity(n)` an empty one, `HashMap::from_iter([(k1, v1), (k2, v2)])` one with those
    /// keys and values; a map written out (see `map_literal`), of the type of where it goes or
    /// of what's put in it first (see `Types::new_map`).
    pub(crate) fn rust_map(&mut self) -> PResult<Expr> {
        self.advance(); // `HashMap`
        self.advance(); // `::`
        let (how, _) = self.identifier("`new` or `from`")?;
        let open = self.expect(Token::LParen, "`(`")?;
        let mut args = Vec::new();
        if how == "from" {
            let list = self.expect(Token::LBracket, "`[` and the keys and values, `[(k, v), ...]`")?;
            while self.cur_token != Token::RBracket {
                let pair = self.expect(Token::LParen, "`(k, v)`: a key and its value")?;
                args.push(self.nested(Self::parse_logic)?);
                self.expect(Token::Comma, "`,` and the key's value")?;
                args.push(self.nested(Self::parse_logic)?);
                self.expect_closing(Token::RParen, pair, "`)` after the key's value")?;
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing(Token::RBracket, list, "`]` after the keys and values")?;
        } else if self.cur_token != Token::RParen {
            // (`with_capacity(n)`: room is made as it's needed)
            self.nested(Self::parse_logic)?;
        }
        self.expect_closing(Token::RParen, open, "`)`")?;
        Ok(Expr::Call { name: super::super::maps::LITERAL.into(), args })
    }

    /// A map made JavaScript's way: `new Map()` an empty one, `new Map([[k1, v1], [k2, v2]])` one
    /// with those keys and values; of the type of where it goes, or of what's put in it first
    /// (`m.set(k, v)`: see `Types::new_map`), as Rust's `HashMap::default()` is (see `rust_map`).
    pub(crate) fn js_map(&mut self) -> PResult<Expr> {
        self.advance(); // `new`
        self.advance(); // `Map`
        let open = self.expect(Token::LParen, "`(`")?;
        let mut args = Vec::new();
        if self.cur_token == Token::LBracket {
            let list = self.cur_span;
            self.advance();
            while self.cur_token != Token::RBracket {
                let pair = self.expect(Token::LBracket, "`[k, v]`: a key and its value")?;
                args.push(self.nested(Self::parse_logic)?);
                self.expect(Token::Comma, "`,` and the key's value")?;
                args.push(self.nested(Self::parse_logic)?);
                self.expect_closing(Token::RBracket, pair, "`]` after the key's value")?;
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing(Token::RBracket, list, "`]` after the keys and values")?;
        }
        self.expect_closing(Token::RParen, open, "`)`")?;
        Ok(Expr::Call { name: super::super::maps::LITERAL.into(), args })
    }

    /// C#'s `out var v` and `out int v` given to a call: where a new variable `v` is (declared
    /// before the statement, as C# scopes it), for the call to put a value there; `out v`, where
    /// `v` (already declared) is.
    pub(crate) fn csharp_out(&mut self) -> PResult<Expr> {
        self.advance(); // `out`
        if matches!(self.peek(), Token::Comma | Token::RParen) {
            let value = self.parse_factor()?;
            return Ok(Expr::Unary { op: Token::Ampersand, expr: Part::new(value) });
        }
        let (written, _) = self.identifier("a type, or `var`")?;
        let ty = if written == "var" { Type::Infer } else { self.type_named(&written).unwrap_or(Type::Infer) };
        let (name, span) = self.identifier("a variable name")?;
        let var = self.declare(&name, span);
        self.vars.insert(var.as_str().into(), VarInfo { source: name, declared: Declared::No, readonly: None, span });
        self.hoisted.push(IRNode::VarDecl(vec![Local { name: var.as_str().into(), ty, init: None, data: None }]));
        Ok(Expr::Unary { op: Token::Ampersand, expr: Part::new(Expr::Variable(var.into())) })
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
            let value = match self.bare_field(&field, span) {
                Some(value) => value,
                None => Expr::Variable(self.variable(&field, span).into()),
            };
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
    /// `Point()`: struct `strukt` made by its constructor taking nothing (C++'s `Point p;`), written
    /// at `span`.
    pub(super) fn made_by_default(&mut self, strukt: String, span: Span) -> Expr {
        self.struct_literal(Some(strukt.into()), Vec::new(), true, span)
    }

    fn struct_literal(&mut self, name: Option<Name>, fields: Vec<LitField>, call: bool, span: Span) -> Expr {
        for f in &fields {
            self.moving(&f.value, f.span, Into::Other);
        }
        self.checks.push(Check::StructLit {
            name: name.clone(),
            fields: fields.iter().map(|f| (f.name.clone(), f.value.clone(), f.span)).collect(),
            call,
            span,
            from: self.current_func.clone().unwrap_or_default().to_string(),
        });
        Expr::StructLit { name, fields: fields.into_iter().map(|f| (f.name.map(|(n, _)| n), f.value)).collect(), call, at: span.start as u32, heap: Heap::No }
    }

    /// `base.name`, `base->name` (a field) or `base.name(args)` (a method); the current token is
    /// `.` or `->`, and `base` is written at `base_span`.
    pub(super) fn member_access(&mut self, base: Expr, base_span: Span) -> PResult<Expr> {
        self.advance(); // `.` or `->`
        let (name, span) = self.identifier("a field or method name")?;
        let from = self.current_func.clone().unwrap_or_default();
        // Python's `super().__init__(...)`
        let name = if name == "__init__" && self.cur_token == Token::LParen { CONSTRUCTOR.to_string() } else { name.to_string() };
        let base = Part::new(base);
        self.checks.push(Check::Member { base: base.clone(), name: name.clone(), span, from: from.to_string() });
        // numpy's `m.T`: a matrix turned around (`m.transpose()`), in a program with matrices
        if self.cur_token != Token::LParen && name == "T" && self.struct_names.iter().any(|s| s.starts_with("Matrix<")) {
            self.checks.push(Check::Method { receiver: base.clone(), method: "transpose".to_string(), args: Vec::new(), span, call: span, receiver_span: base_span });
            self.method_sites.push((self.current_func.clone().unwrap_or_default(), self.checks.len() - 1));
            return Ok(Expr::Method { receiver: base, method: ("transpose").into(), args: Vec::new().into() });
        }
        if self.cur_token != Token::LParen {
            self.checks.push(Check::Field { base: base.clone(), field: name.clone(), span, base_span });
            return Ok(Expr::Field { base, field: name.into() });
        }
        self.method_call(base.take(), name, span, base_span)
    }

    /// `base.name(args)` after the name (at `span`); the current token is `(`.
    pub(super) fn method_call(&mut self, base: Expr, name: String, span: Span, base_span: Span) -> PResult<Expr> {
        let open = self.cur_span;
        self.advance(); // `(`
        let mut args = Vec::new();
        // `x |> list.push()`: the piped value comes first
        if let Some((value, span, _)) = self.pipe_first.take_if(|(_, _, at)| *at == open.start) {
            self.moving(&value, span, Into::MethodArg { receiver: base.clone(), method: name.clone(), index: 0 });
            args.push((value, span));
        }
        if self.cur_token != Token::RParen {
            loop {
                let at = self.cur_span.start;
                // (values in braces given to a method that isn't the program's: a set's, as a
                // function's are, `a.product({1, 2})`)
                if self.cur_token == Token::LBrace && !self.method_names.contains(name.as_str()) {
                    self.set_wanted = Some(false);
                }
                let arg = self.nested(Self::parse_logic);
                self.set_wanted = None;
                let arg = arg?;
                let span = Span::new(at, self.prev_end);
                self.moving(&arg, span, Into::MethodArg { receiver: base.clone(), method: name.clone(), index: args.len() });
                args.push((arg, span));
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
        }
        self.expect_closing(Token::RParen, open, "`,` or `)`")?;
        let call = Span::new(span.start, self.prev_end);
        // (a function called as a method takes the value, as its first argument)
        // an optional's methods (unless the program has a method by that name): Rust's
        // `opt.unwrap()`, `opt.expect("why")`, `opt.unwrap_or(d)`, `opt.is_some()`, `opt.is_none()`,
        // Java's `opt.isPresent()`, `opt.orElse(d)`, `opt.orElseThrow()`, C++'s `opt.has_value()`,
        // `opt.value_or(d)`
        if !self.method_names.contains(name.as_str()) {
            let test = |variant: &str, base: Expr| Expr::Field { base: Part::new(base), field: structs::variant_test(variant).into() };
            match (name.as_str(), args.len()) {
                ("unwrap" | "orElseThrow", 0) => return Ok(self.forced(base, span.start, None)),
                ("expect", 1) => {
                    let why = args.remove(0).0;
                    return Ok(self.forced(base, span.start, Some(why)));
                }
                ("unwrap_or" | "orElse" | "value_or", 1) => {
                    let otherwise = args.remove(0).0;
                    return Ok(self.kept(base, |a| Expr::Ternary {
                        cond: Part::new(test(structs::SOME, a.clone())),
                        then: Part::new(Expr::Field { base: Part::new(a), field: structs::VALUE.into() }),
                        otherwise: Part::new(otherwise),
                    }));
                }
                // (and Rust's `Result`'s, for what's an optional here: `rx.recv().is_ok()`)
                ("is_some" | "isPresent" | "has_value" | "is_ok", 0) => return Ok(test(structs::SOME, base)),
                ("is_none" | "is_err", 0) => return Ok(test(structs::NONE, base)),
                ("ok", 0) => return Ok(base),
                _ => {}
            }
        }
        // Python's `"{} is {}".format(name, age)`: a string put together from pieces
        if let (Expr::Literal(Literal::String(template)), "format") = (&base, name.as_str()) {
            return self.format_of(template.to_string(), base_span, args, call);
        }
        self.moving(&base, base_span, Into::Receiver { receiver: base.clone(), method: name.clone() });
        let base = Part::new(base);
        self.checks.push(Check::Method { receiver: base.clone(), method: name.clone(), args: args.clone(), span, call, receiver_span: base_span });
        self.method_sites.push((self.current_func.clone().unwrap_or_default(), self.checks.len() - 1));
        let method = Expr::Method { receiver: base, method: name.as_str().into(), args: args.into_iter().map(|(a, _)| a).collect() };
        // a string's method that stops the program if it fails (`s.parse()`) keeps where it's
        // written, and so do a vector's that read or write an array (`a.simd(i)`, `v.store(a, i)`)
        let vector = matches!(name.as_str(), "simd" | "store");
        Ok(if (vector || super::super::strings::string_method(&name).is_some_and(|m| m.at)) && !self.method_names.contains(name.as_str()) {
            Expr::At { expr: Part::new(method), at: self.location(span.start).into() }
        } else {
            method
        })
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
            if matches!(self.checks.latest().last(), Some(Check::StructLit { name: None, .. })) {
                self.checks.latest().pop();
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
            return Ok(Expr::ArrayLit { elems: elems.into(), len, repeat: false, elem: Some(Box::new(*elem)), at: start as u32 });
        }
        let open = self.cur_span;
        self.advance(); // `[`
        if self.cur_token == Token::RBracket {
            // no values: an empty list, where a list is wanted (an array holds at least one:
            // see `typecheck`)
            self.advance();
            return Ok(Expr::ArrayLit { elems: Vec::new().into(), len: 0, repeat: false, elem: None, at: start as u32 });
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
            self.checks.push(Check::Repeat { value: elems[0].0.clone(), span: elems[0].1 });
            let value = elems.pop().unwrap().0;
            return Ok(Expr::ArrayLit { elems: vec![value].into(), len, repeat: true, elem: None, at: start as u32 });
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
        for (value, at) in &elems {
            self.moving(value, *at, Into::Other);
        }
        let len = elems.len();
        Ok(Expr::ArrayLit { elems: elems.into_iter().map(|(e, _)| e).collect(), len, repeat: false, elem: None, at: start as u32 })
    }
}
