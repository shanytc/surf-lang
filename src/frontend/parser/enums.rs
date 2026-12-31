//! Enums (see `structs::EnumDef`): a type whose values are one of a few named ones.
//!
//! - C and C++: `enum Color { Red, Green = 5, Blue };`, `typedef enum { ... } Color;`,
//!   `enum class Color { ... }`; `enum { A, B };` without a name is C's way of naming ints
//! - Rust: `enum Color { Red, Green }`, and values that carry data: `Circle(float)`,
//!   `Rect { w: int, h: int }`; methods in `impl Color { ... }`
//! - TypeScript: `enum Color { Red, Green }`, and enums of strings (`Up = "UP"`)
//! - Java: `enum Color { RED, GREEN; ... methods ... }`
//! - Python: `class Color(Enum):` with `RED = 1` lines (and methods) indented under it
//! - Go: `type Color int` and `const ( Red Color = iota; Green; Blue )`
//! - TypeScript's `type Dir = "up" | "down"`: a value is one of those strings, written as the
//!   string
//!
//! A value is named `Color::Red`, `Color.Red`, or just `Red` when one enum has a `Red` (and no
//! variable is called that). The enum may be declared further down the file: `prescan_enums`
//! finds every enum's name and its values' names before anything is read.

use crate::frontend::names::Name;
use super::*;
use crate::frontend::structs::{self, EnumDef, Field, Variant};

/// What's known of an enum before it's read: its values' names, and which carry data.
#[derive(Debug, Clone, Default)]
pub(super) struct EnumInfo {
    pub variants: Vec<(Name, bool)>,
}

/// The classes Python's enums are made from.
const PYTHON_ENUMS: &[&str] = &["Enum", "IntEnum", "StrEnum", "Flag", "IntFlag"];

impl EnumInfo {
    pub fn has_data(&self) -> bool {
        self.variants.iter().any(|(_, data)| *data)
    }
}

impl Parser {
    /// Find every enum declared at the top of the file: its name and its values' names.
    pub(super) fn prescan_enums(&mut self, tokens: super::items::Tokens) {
        let word = |i: usize| match tokens.get(i) {
            Some(Token::Identifier(w)) => Some(w.as_str()),
            _ => None,
        };
        let mut depth = 0usize;
        let mut i = 0;
        while i < tokens.len() {
            match &tokens[i] {
                Token::LBrace => depth += 1,
                Token::RBrace => depth = depth.saturating_sub(1),
                // Python: `class Color(Enum):`, its values the `NAME = value` lines under it
                Token::Identifier(w)
                    if w == "class" && depth == 0 && tokens.get(i + 2) == Some(&Token::LParen) && word(i + 3).is_some_and(|base| PYTHON_ENUMS.contains(&base)) && tokens.get(i + 4) == Some(&Token::RParen) =>
                {
                    if let Some(name) = word(i + 1).map(str::to_string) {
                        let mut info = EnumInfo::default();
                        let mut j = i + 6;
                        while let (Some(variant), Some(Token::Assign)) = (word(j), tokens.get(j + 1)) {
                            info.variants.push((variant.into(), false));
                            j += 2;
                            // its value: a number, a string, `auto()`
                            if tokens.get(j) == Some(&Token::Minus) {
                                j += 1;
                            }
                            j += if word(j) == Some("auto") && tokens.get(j + 1) == Some(&Token::LParen) { 3 } else { 1 };
                        }
                        self.declare_enum(name, info);
                    }
                }
                // Go: `const ( Red Color = iota; Green; Blue )` after `type Color int`
                Token::Identifier(w) if w == "const" && depth == 0 && tokens.get(i + 1) == Some(&Token::LParen) => {
                    if let (Some(first), Some(owner), Some(Token::Assign), Some("iota")) = (word(i + 2), word(i + 3), tokens.get(i + 4), word(i + 5)) {
                        let mut info = EnumInfo { variants: vec![(first.into(), false)] };
                        let mut j = i + 6;
                        while j < tokens.len() && tokens[j] != Token::RParen {
                            if let Some(variant) = word(j) {
                                info.variants.push((variant.into(), false));
                            }
                            j += 1;
                        }
                        self.struct_names.remove(owner);
                        self.newtype_names.remove(owner);
                        self.declare_enum(owner.to_string(), info);
                    }
                }
                // TypeScript: `type Dir = "up" | "down";`
                Token::Identifier(w) if w == "type" && depth == 0 && tokens.get(i + 2) == Some(&Token::Assign) && matches!(tokens.get(i + 3), Some(Token::StringLiteral(_))) => {
                    if let Some(name) = word(i + 1).map(str::to_string) {
                        let mut info = EnumInfo::default();
                        let mut j = i + 3;
                        while let Some(Token::StringLiteral(text)) = tokens.get(j) {
                            info.variants.push((text.clone(), false));
                            j += if tokens.get(j + 1) == Some(&Token::Pipe) { 2 } else { 1 };
                        }
                        self.enum_infos.entry(name.into()).or_insert(info);
                    }
                }
                Token::Identifier(w) if w == "enum" && depth == 0 => {
                    // `enum [class] Name [: type] {`, or `typedef enum [Tag] { ... } Name;`
                    let typedef = i > 0 && word(i - 1) == Some("typedef");
                    let mut j = i + 1;
                    if matches!(word(j), Some("class" | "struct")) && word(j + 1).is_some() {
                        j += 1;
                    }
                    let mut name = word(j).map(str::to_string);
                    if name.is_some() {
                        j += 1;
                    }
                    if tokens.get(j) == Some(&Token::Colon) {
                        // (the type its numbers are kept as: read, and not used)
                        while j < tokens.len() && tokens[j] != Token::LBrace && tokens[j] != Token::SemiColon {
                            j += 1;
                        }
                    }
                    if tokens.get(j) == Some(&Token::LBrace) {
                        let (info, end) = Self::prescan_variants(tokens, j);
                        if typedef {
                            let tag = name.take();
                            name = word(end + 1).map(str::to_string);
                            if let (Some(tag), Some(name)) = (tag, &name) {
                                self.struct_aliases.insert(tag.into(), name.as_str().into());
                            }
                        }
                        if let Some(name) = name {
                            self.declare_enum(name, info);
                        }
                        i = end;
                        continue;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    /// Enum `name` is declared somewhere in the file, with these values.
    fn declare_enum(&mut self, name: String, info: EnumInfo) {
        for (variant, _) in &info.variants {
            self.variant_owners.entry(variant.clone()).or_default().push(name.as_str().into());
        }
        self.enum_infos.entry(name.into()).or_insert(info);
    }

    /// The values of the enum whose `{` is `tokens[open]`, and where its `}` is.
    fn prescan_variants(tokens: super::items::Tokens, open: usize) -> (EnumInfo, usize) {
        let mut info = EnumInfo::default();
        let mut i = open + 1;
        // skip to the token that closes what `tokens[from]` opens
        let closing = |from: usize| {
            let mut depth = 0usize;
            let mut k = from;
            while k < tokens.len() {
                match tokens[k] {
                    Token::LBrace | Token::LParen | Token::LBracket => depth += 1,
                    Token::RBrace | Token::RParen | Token::RBracket => {
                        depth -= 1;
                        if depth == 0 {
                            return k;
                        }
                    }
                    _ => {}
                }
                k += 1;
            }
            tokens.len()
        };
        let end = closing(open);
        let mut listing = true;
        while i < end {
            match &tokens[i] {
                Token::Identifier(name) if listing => {
                    let data = matches!(tokens.get(i + 1), Some(Token::LParen | Token::LBrace));
                    info.variants.push((name.clone(), data));
                    i += 1;
                    // its data, or its value: up to the `,` (or the `;` after which Java's methods come)
                    while i < end && !matches!(tokens[i], Token::Comma | Token::SemiColon) {
                        i = if matches!(tokens[i], Token::LParen | Token::LBrace | Token::LBracket) { closing(i) + 1 } else { i + 1 };
                    }
                    listing = tokens.get(i) != Some(&Token::SemiColon);
                }
                _ => {}
            }
            i += 1;
        }
        (info, end)
    }

    /// Whether an enum is declared here: `enum Name {`, `enum class Name`, `enum {`, `enum Name :`,
    /// or `typedef enum`. (`enum x = 5;` is D's way of writing a constant.)
    pub(super) fn at_enum_item(&mut self) -> bool {
        let at = |p: &mut Self, n: usize| if n == 0 { p.cur_token.clone() } else { p.peek_nth(n - 1).clone() };
        // Python's `class Color(Enum):`, Go's `const ( Red Color = iota ... )`, `type Dir = "up" | "down"`
        if self.at_keyword("class") {
            return *self.peek_nth(1) == Token::LParen && matches!(at(self, 3), Token::Identifier(base) if PYTHON_ENUMS.contains(&base.as_str())) && *self.peek_nth(3) == Token::RParen;
        }
        if self.at_keyword("const") {
            return *self.peek() == Token::LParen;
        }
        if self.at_keyword("type") {
            return *self.peek_nth(1) == Token::Assign && matches!(self.peek_nth(2), Token::StringLiteral(_));
        }
        let first = if self.at_keyword("typedef") { 1 } else { 0 };
        if !matches!(at(self, first), Token::Identifier(w) if w == "enum") {
            return false;
        }
        match at(self, first + 1) {
            Token::LBrace => true,
            Token::Identifier(w) if matches!(w.as_str(), "class" | "struct") => true,
            Token::Identifier(_) => matches!(at(self, first + 2), Token::LBrace | Token::Colon),
            _ => false,
        }
    }

    /// The type enum `name` is, if it's an enum here: a struct if its values carry data.
    pub(super) fn enum_type(&self, name: &str) -> Option<Type> {
        let name = self.struct_aliases.get(name).map_or(name, |n| n.as_str());
        let info = self.enum_infos.get(name)?;
        Some(if info.has_data() { Type::Struct(name.into()) } else { Type::Enum(name.into()) })
    }

    /// An enum's declaration; the current token is `enum` (or the `typedef` before it), or the
    /// `class`, `const` or `type` of the other ways to write one.
    pub(super) fn parse_enum(&mut self) -> PResult<Vec<IRNode>> {
        if self.at_keyword("class") {
            return self.parse_python_enum();
        }
        if self.at_keyword("const") {
            return self.parse_go_constants();
        }
        if self.at_keyword("type") {
            return self.parse_string_union();
        }
        let typedef = self.at_keyword("typedef");
        if typedef {
            self.advance();
        }
        self.advance(); // `enum`
        if (self.at_keyword("class") || self.at_keyword("struct")) && matches!(self.peek(), Token::Identifier(_)) {
            self.advance();
        }
        let mut named = match &self.cur_token {
            Token::Identifier(_) => Some(self.identifier("an enum's name")?),
            _ => None,
        };
        if self.cur_token == Token::Colon {
            self.advance();
            self.parse_type()?;
        }
        let open = self.expect(Token::LBrace, "`{` after `enum`")?;
        // (a `typedef`'s name comes after the body: its values are read as the name's, found by the prescan)
        let owner = match (&named, typedef) {
            (Some((name, _)), false) => Some(name.clone()),
            (tag, true) => self.typedef_enum_name().or(tag.as_ref().map(|(n, _)| n.clone())),
            (None, false) => None,
        };
        let mut variants: Vec<Variant> = Vec::new();
        let mut next = 0i64;
        let mut methods = Vec::new();
        loop {
            match self.cur_token {
                Token::RBrace => {
                    self.advance();
                    break;
                }
                Token::Comma => {
                    self.advance();
                    continue;
                }
                // Java: its methods come after a `;`
                Token::SemiColon => {
                    self.advance();
                    let Some(owner) = owner.clone() else {
                        return Err(self.unexpected("`}`").help("an enum without a name has no methods"));
                    };
                    self.self_type = self.enum_type(&owner);
                    let members = self.enum_methods(&owner, open);
                    self.self_type = None;
                    methods = members?;
                    break;
                }
                Token::EOF => return Err(Diagnostic::error("unclosed `{` in an enum").label(open, "this `{` is never closed")),
                _ => {}
            }
            let (name, span) = self.identifier("a value's name")?;
            let mut fields = Vec::new();
            let mut by_name = false;
            match self.cur_token {
                // `Circle(float)`, `Line(Point, Point)`
                Token::LParen => {
                    let open = self.cur_span;
                    self.advance();
                    while self.cur_token != Token::RParen {
                        let (ty, ty_span) = self.parse_type()?;
                        fields.push(Field { name: fields.len().to_string().into(), ty, span: ty_span, access: structs::Access::Public });
                        if self.cur_token != Token::Comma {
                            break;
                        }
                        self.advance();
                    }
                    self.expect_closing(Token::RParen, open, "`,` or `)`")?;
                }
                // `Rect { w: int, h: int }`
                Token::LBrace => {
                    let open = self.cur_span;
                    self.advance();
                    by_name = true;
                    while self.cur_token != Token::RBrace {
                        let (field, field_span) = self.identifier("a field's name")?;
                        self.expect(Token::Colon, "`:` and the field's type")?;
                        let (ty, _) = self.parse_type()?;
                        fields.push(Field { name: field, ty, span: field_span, access: structs::Access::Public });
                        if self.cur_token != Token::Comma {
                            break;
                        }
                        self.advance();
                    }
                    self.expect_closing(Token::RBrace, open, "`,` or `}`")?;
                }
                _ => {}
            }
            let mut text = None;
            if self.cur_token == Token::Assign {
                self.advance();
                let at = self.cur_span.start;
                let written = self.nested(Self::parse_logic)?;
                let value_span = Span::new(at, self.prev_end);
                match &written {
                    Expr::Literal(Literal::String(s)) => text = Some(s.clone()),
                    _ => match enum_constant(&written, owner.as_deref(), &variants) {
                        Some(n) => next = n,
                        None => {
                            return Err(Diagnostic::error("an enum's value is a number written in the code")
                                .label(value_span, "not a constant")
                                .help("write a number, or work one out from the values before it: `Blue = Red + 2`"));
                        }
                    },
                }
            }
            if let Some(first) = variants.iter().find(|v| v.name == name) {
                self.report(Diagnostic::error(format!("`{name}` is in this enum twice")).label(span, "again here").secondary(first.span, "first here"));
            }
            // (C's `enum { A, B };`: each name is an int from here on, also for the values after it)
            if owner.is_none() {
                self.enum_constants.insert(name.clone(), next);
            }
            variants.push(Variant { name, value: next, text, fields, named: by_name, span });
            next = next.wrapping_add(1);
        }
        if typedef {
            named = Some(self.identifier("the enum's name after `}`")?);
        }
        self.optional_semicolon();
        match named {
            Some((name, span)) => {
                self.check_enum_name(&name, span);
                if self.defs.enum_def(&name).is_none() {
                    self.defs.enums.push(EnumDef { name, variants, span });
                }
            }
            // C's `enum { A, B };`: names for ints
            None => {
                for v in variants {
                    self.enum_constants.insert(v.name, v.value);
                }
            }
        }
        Ok(methods)
    }

    /// Python's `class Color(Enum):` and the `NAME = value` lines under it (a number, a string or
    /// `auto()`), then its methods.
    fn parse_python_enum(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `class`
        let (name, span) = self.identifier("the enum's name")?;
        self.advance(); // `(`
        self.advance(); // `Enum`
        self.advance(); // `)`
        let open = self.cur_span;
        let braces = self.cur_token == Token::LBrace;
        if braces {
            self.advance();
        } else if self.cur_token == Token::Colon {
            self.indented_start();
        } else {
            return Err(self.unexpected("`:` after the enum's name"));
        }
        let indent = self.pending_indent.take();
        let mut variants: Vec<Variant> = Vec::new();
        let mut next = 1i64; // (`auto()` counts from 1)
        let mut methods = Vec::new();
        loop {
            let ended = match indent {
                Some(indent) => self.indented_block_ends(indent),
                None => matches!(self.cur_token, Token::RBrace | Token::EOF),
            };
            if ended {
                if braces && self.cur_token == Token::RBrace {
                    self.advance();
                }
                break;
            }
            if !(matches!(self.cur_token, Token::Identifier(_)) && *self.peek() == Token::Assign) {
                // its methods: the rest of the body
                self.pending_indent = indent;
                self.self_type = self.enum_type(&name);
                let members = self.enum_members(&name, open);
                self.self_type = None;
                methods = members?;
                break;
            }
            let (variant, variant_span) = self.identifier("a value's name")?;
            self.advance(); // `=`
            let mut text = None;
            if self.at_keyword("auto") && *self.peek() == Token::LParen {
                self.advance();
                self.advance();
                self.expect(Token::RParen, "`)`")?;
            } else {
                let at = self.cur_span.start;
                let written = self.nested(Self::parse_logic)?;
                match &written {
                    Expr::Literal(Literal::String(s)) => text = Some(s.clone()),
                    _ => match enum_constant(&written, Some(&name), &variants) {
                        Some(n) => next = n,
                        None => {
                            return Err(Diagnostic::error("an enum's value is a number or a string written in the code")
                                .label(Span::new(at, self.prev_end), "not a constant")
                                .help("write a number, a string or `auto()`"));
                        }
                    },
                }
            }
            self.optional_semicolon();
            variants.push(Variant { name: variant, value: next, text, fields: Vec::new(), named: false, span: variant_span });
            next = next.wrapping_add(1);
        }
        self.check_enum_name(&name, span);
        if self.defs.enum_def(&name).is_none() {
            self.defs.enums.push(EnumDef { name, variants, span });
        }
        Ok(methods)
    }

    /// Go's `const ( Red Color = iota; Green; Blue )`: the values of `Color` (declared by `type
    /// Color int`), counting from 0 (or from `iota + n`). Without a type, names for ints.
    fn parse_go_constants(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `const`
        let open = self.cur_span;
        self.advance(); // `(`
        let mut owner: Option<(Name, Span)> = None;
        let mut variants: Vec<Variant> = Vec::new();
        let mut next = 0i64;
        // (`1 << iota`: the lines after it are the same with their own place)
        let mut bit: Option<i64> = None;
        while self.cur_token != Token::RParen {
            let (name, span) = self.identifier("a constant's name")?;
            if matches!(self.cur_token, Token::Identifier(_)) && *self.peek() == Token::Assign {
                owner = Some(self.identifier("the constants' type")?);
            }
            if self.cur_token == Token::Assign {
                self.advance();
                let at = self.cur_span.start;
                // (`iota` is the constant's place in the list: `iota`, `iota + 1`, `1 << iota`)
                let iota = variants.len() as i64;
                let shifted = matches!(&self.cur_token, Token::NumberLiteral(_)) && *self.peek() == Token::Shl && matches!(self.peek_nth(1), Token::Identifier(w) if w == "iota");
                let value = if self.at_keyword("iota") {
                    self.advance();
                    match self.cur_token {
                        Token::Plus | Token::Minus => {
                            let minus = self.cur_token == Token::Minus;
                            self.advance();
                            let by = self.parse_factor()?;
                            enum_constant(&by, None, &[]).map(|by| if minus { iota - by } else { iota + by })
                        }
                        _ => Some(iota),
                    }
                } else if shifted {
                    let one = self.parse_factor()?;
                    self.advance(); // `<<`
                    self.advance(); // `iota`
                    bit = enum_constant(&one, None, &[]);
                    bit.map(|bit| bit.wrapping_shl(iota as u32))
                } else {
                    let written = self.nested(Self::parse_logic)?;
                    enum_constant(&written, None, &variants)
                };
                match value {
                    Some(n) => next = n,
                    None => {
                        return Err(Diagnostic::error("a constant in a `const ( ... )` list is a number written in the code")
                            .label(Span::new(at, self.prev_end), "not a constant")
                            .help("write a number, or `iota` (its place in the list): `Red = iota`"));
                    }
                }
            } else if let Some(bit) = bit {
                next = bit.wrapping_shl(variants.len() as u32);
            }
            variants.push(Variant { name, value: next, text: None, fields: Vec::new(), named: false, span });
            next = next.wrapping_add(1);
            if matches!(self.cur_token, Token::SemiColon | Token::Comma) {
                self.advance();
            }
            if self.cur_token == Token::EOF {
                return Err(Diagnostic::error("unclosed `(`").label(open, "this `(` is never closed"));
            }
        }
        self.advance(); // `)`
        self.optional_semicolon();
        match owner {
            Some((name, span)) => {
                if self.defs.enum_def(&name).is_none() {
                    self.defs.enums.push(EnumDef { name, variants, span });
                }
            }
            None => {
                for v in variants {
                    self.enum_constants.insert(v.name, v.value);
                }
            }
        }
        Ok(Vec::new())
    }

    /// TypeScript's `type Dir = "up" | "down";`: an enum whose values are written as those strings.
    fn parse_string_union(&mut self) -> PResult<Vec<IRNode>> {
        self.advance(); // `type`
        let (name, span) = self.identifier("the type's name")?;
        self.advance(); // `=`
        let mut variants: Vec<Variant> = Vec::new();
        loop {
            let Token::StringLiteral(text) = self.cur_token.clone() else {
                return Err(self.unexpected("a string").help("a type that's one of several strings: `type Dir = \"up\" | \"down\";`"));
            };
            if let Some(first) = variants.iter().find(|v| v.name == text) {
                self.report(Diagnostic::error(format!("\"{text}\" is in this type twice")).label(self.cur_span, "again here").secondary(first.span, "first here"));
            }
            variants.push(Variant { name: text.clone(), value: variants.len() as i64, text: Some(text), fields: Vec::new(), named: false, span: self.cur_span });
            self.advance();
            if self.cur_token != Token::Pipe {
                break;
            }
            self.advance();
        }
        self.optional_semicolon();
        self.check_enum_name(&name, span);
        if self.defs.enum_def(&name).is_none() {
            self.defs.enums.push(EnumDef { name, variants, span });
        }
        Ok(Vec::new())
    }

    /// The name after the body of the `typedef enum` being read (found by the prescan: the enum
    /// that has the value named next).
    fn typedef_enum_name(&mut self) -> Option<Name> {
        let Token::Identifier(first) = self.cur_token.clone() else { return None };
        self.variant_owners.get(&first).and_then(|owners| owners.first().cloned())
    }

    /// The methods written inside a Java enum, after its values' `;`, up to its `}`.
    fn enum_methods(&mut self, owner: &str, open: Span) -> PResult<Vec<IRNode>> {
        self.enum_members(owner, open)
    }

    /// An enum's name mustn't be a type already.
    fn check_enum_name(&mut self, name: &str, span: Span) {
        let error = if type_named(name).is_some() {
            Some(Diagnostic::error(format!("`{name}` is a type already")).label(span, "a built-in type").help("give it another name"))
        } else if self.struct_names.contains(name) || self.trait_names.contains(name) || self.aliases.contains_key(name) {
            Some(Diagnostic::error(format!("`{name}` names two types")).label(span, "declared here").help("an enum, struct, trait or alias each need a name of their own"))
        } else if let Some(first) = self.defs.enum_def(name).map(|e| e.span) {
            Some(Diagnostic::error(format!("`{name}` is declared twice")).label(span, "declared again here").secondary(first, "first declared here"))
        } else {
            None
        };
        if let Some(error) = error {
            self.report(error);
        }
        self.check_reserved(name, span);
    }

    /// The enum whose value `name` names by itself here, if exactly one enum has it (and nothing
    /// else is called that); `Err` with every enum that has it, if several do.
    pub(super) fn bare_variant(&self, name: &str) -> Option<Result<String, Vec<Name>>> {
        if self.lookup(name).is_some() || self.method_names.contains(name) {
            return None;
        }
        let owners = self.variant_owners.get(name)?;
        let mut owners: Vec<Name> = owners.clone();
        owners.dedup();
        Some(if owners.len() == 1 { Ok(owners.remove(0).to_string()) } else { Err(owners) })
    }

    /// Whether variant `variant` of enum `name` carries data.
    fn variant_has_data(&self, name: &str, variant: &str) -> Option<bool> {
        self.enum_infos.get(name)?.variants.iter().find(|(v, _)| v == variant).map(|(_, data)| *data)
    }

    /// `Color::Red`, `Color.Red`, `Shape::Circle(2.5)`, `Color::parse(...)`: the current token is
    /// the enum's name, followed by `::` or `.`.
    pub(super) fn enum_path(&mut self, name: String) -> PResult<Expr> {
        let start = self.cur_span.start;
        let name = self.struct_aliases.get(name.as_str()).cloned().unwrap_or(name.into());
        self.advance(); // the name
        let path = self.cur_token.symbol();
        self.advance(); // `::` or `.`
        let (member, span) = self.identifier(&format!("one of `{name}`'s values after `{name}{path}`"))?;
        if self.variant_has_data(&name, &member).is_some() {
            return self.variant_value(name.to_string(), member.to_string(), start);
        }
        // a function of the enum: `Color::parse(text)`
        if self.cur_token == Token::LParen {
            let function = structs::method_function(&name, &member);
            let args = self.arguments(&function)?;
            let from = self.current_func.clone().unwrap_or_default();
            self.calls.push(CallSite { name: function.as_str().into(), args: args.len(), span: Span::new(span.start, self.prev_end), used: true, from, checks: self.checks.len(), last: false });
            return Ok(Expr::Call { name: function.into(), args });
        }
        let names: Vec<Name> = self.enum_infos.get(&name).map(|i| i.variants.iter().map(|(v, _)| v.clone()).collect()).unwrap_or_default();
        let error = Diagnostic::error(format!("`{name}` has no value `{member}`")).label(span, "not one of its values");
        Err(match closest(&member, &names) {
            Some(similar) => error.help(format!("a value with a similar name exists: `{name}{path}{similar}`")),
            None => error.note(format!("its values are {}", list_names(&names))),
        })
    }

    /// The value `variant` of enum `name`, whose name was just read (the expression starts at
    /// `start`): with its data, if it carries any (`(2.5)`, `{ w: 3, h: 4 }`).
    pub(super) fn variant_value(&mut self, name: String, variant: String, start: usize) -> PResult<Expr> {
        let mut args: Vec<(Option<(Name, Span)>, Expr, Span)> = Vec::new();
        let data = self.variant_has_data(&name, &variant).unwrap_or(false);
        if data && self.cur_token == Token::LParen {
            let open = self.cur_span;
            self.advance();
            while self.cur_token != Token::RParen {
                let at = self.cur_span.start;
                let value = self.nested(Self::parse_logic)?;
                args.push((None, value, Span::new(at, self.prev_end)));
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
                let (field, field_span) = self.identifier("a field's name")?;
                // `Rect { w, h }` is `Rect { w: w, h: h }`
                let (value, value_span) = if self.cur_token == Token::Colon {
                    self.advance();
                    let at = self.cur_span.start;
                    let value = self.nested(Self::parse_logic)?;
                    (value, Span::new(at, self.prev_end))
                } else {
                    (Expr::Variable(self.variable(&field, field_span).into()), field_span)
                };
                args.push((Some((field, field_span)), value, value_span));
                if self.cur_token != Token::Comma {
                    break;
                }
                self.advance();
            }
            self.expect_closing(Token::RBrace, open, "`,` or `}`")?;
        }
        let span = Span::new(start, self.prev_end);
        self.checks.push(Check::Variant { enum_name: name.clone(), variant: variant.clone(), args: args.clone(), span });
        Ok(Expr::Variant { enum_name: name.into(), variant: variant.into(), args: args.into_iter().map(|(field, value, _)| (field.map(|(f, _)| f), value)).collect() })
    }
}

/// The number `e` is, if it's worked out from numbers written in the code and the values the
/// enum (`owner`) has so far (`Blue = Red + 2`, `Both = Read | Write`).
fn enum_constant(e: &Expr, owner: Option<&str>, so_far: &[Variant]) -> Option<i64> {
    let both = |l: &Expr, r: &Expr| Some((enum_constant(l, owner, so_far)?, enum_constant(r, owner, so_far)?));
    Some(match e {
        Expr::Literal(Literal::Int(n)) => *n,
        Expr::Literal(Literal::Char(c)) => i64::from(*c),
        Expr::At { expr, .. } | Expr::Cast { expr, ty: Type::Infer | Type::Int } => enum_constant(expr, owner, so_far)?,
        Expr::Variant { enum_name, variant, args } if args.is_empty() && Some(enum_name.as_str()) == owner => so_far.iter().find(|v| v.name == *variant)?.value,
        Expr::Unary { op: Token::Minus, expr } => enum_constant(expr, owner, so_far)?.wrapping_neg(),
        Expr::Unary { op: Token::Tilde, expr } => !enum_constant(expr, owner, so_far)?,
        Expr::Binary { left, op, right } => {
            let (l, r) = both(left, right)?;
            match op {
                Token::Plus => l.wrapping_add(r),
                Token::Minus => l.wrapping_sub(r),
                Token::Star => l.wrapping_mul(r),
                Token::Shl => l.wrapping_shl(r as u32),
                Token::Shr => l.wrapping_shr(r as u32),
                Token::Pipe => l | r,
                Token::Ampersand => l & r,
                Token::Caret => l ^ r,
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// Names as a list: "`x`", "`x` and `y`", "`x`, `y` and `z`".
pub(super) fn list_names(names: &[Name]) -> String {
    let quoted: Vec<Name> = names.iter().map(|n| format!("`{n}`")).map(Name::from).collect();
    match quoted.split_last() {
        None => "none".to_string(),
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}
