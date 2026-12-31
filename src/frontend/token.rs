use super::names::Name;

#[derive(Debug, Clone, Copy, PartialEq, Hash)]
pub enum Token {
    Identifier(Name),
    StringLiteral(Name),
    NumberLiteral(Name),
    /// `'a'`, `'\n'`, `'\u{1F600}'`
    CharLiteral(char),
    /// `b'a'` (Rust): a byte
    ByteLiteral(u8),
    Plus,          // +
    PlusAssign,     // +=
    Minus,          // -
    MinusAssign,    // -=
    Star,           // *
    Power,          // ** (the parser makes it from two `*` in a row after a value: `**p` and `**int` are two `*`)
    Ampersand,      // & // for dereferencing and bitwise AND
    AmpersandAssign, // &=
    Pipe,           // | // for bitwise OR
    PipeAssign,     // |=
    PipeForward,    // |> (the value before it goes into the call after it)
    AtSign,         // @ (Rust's `n @ 1..=9` in a pattern)
    Format,         // a string with values in it (f"{x}", `${x}`): the lexer writes it as this, then `("template", values...)`
    Caret,         // ^ (bitwise XOR)
    CaretAssign,    // ^=
    Shl,            // <<
    ShlAssign,      // <<=
    Shr,            // >> (arithmetic: keeps the sign)
    ShrAssign,      // >>=
    Bang,           // ! (logical NOT)
    Tilde,          // ~ (bitwise NOT)
    Question,       // ? (in `cond ? a : b`)
    StarAssign,     // *=
    Slash,          // /
    SlashAssign,    // /=
    Percent,        // %
    PercentAssign,  // %=
    /// integer division, `div` (Pascal) or `~/` (Dart): `7 div 2` is 3 (`/` gives 3.5)
    IntDiv,
    /// `div=`, `~/=`
    IntDivAssign,
    LParen, RParen, LBrace, RBrace, // (, ), {, }
    LBracket, RBracket, // [, ]
    Comma,
    Assign,         // '='
    SemiColon,      // ';'
    Less,           // <
    LessEqual,      // <=
    Greater,        // >
    GreaterEqual,   // >=
    EqualEqual,     // ==
    BangEqual,      // !=
    AndAnd,         // &&
    OrOr,           // ||
    Arrow,          // ->
    Sizeof,         // sizeof
    DotDot,         // ..  (ranges: 0..10)
    DotDotEq,       // ..= (inclusive ranges: 0..=10)
    Dot,            // .   (methods on ranges: .rev())
    PlusPlus,       // ++
    MinusMinus,     // --
    Colon,          // :   (after a loop label)
    ColonColon,     // ::  (Rust's paths: Point::new)
    /// `:=` (Go's `x := 5`: a new variable)
    ColonAssign,
    /// `<-` (Go's channels: `ch <- v` sends, `<-ch` receives; made of `<` and `-` written
    /// together, in a program that uses Go's channels, see `preprocess`)
    ChanArrow,
    /// `'outer`: a Rust-style loop label
    Label(Name),
    /// `#define`, `#include`, ... at the start of a line: the word (see `preprocess`)
    Directive(Name),
    /// `$` (in Rust's `macro_rules!`)
    Dollar,
    /// something the lexer couldn't read (already reported as an error)
    Invalid,
    EOF,
}

impl Token {
    /// How the token is written in source, for punctuation and keywords.
    pub fn symbol(&self) -> &'static str {
        match self {
            Token::Plus => "+",
            Token::PlusAssign => "+=",
            Token::Minus => "-",
            Token::MinusAssign => "-=",
            Token::Star => "*",
            Token::Power => "**",
            Token::Ampersand => "&",
            Token::AmpersandAssign => "&=",
            Token::Pipe => "|",
            Token::PipeAssign => "|=",
            Token::PipeForward => "|>",
            Token::AtSign => "@",
            Token::Format => "f\"",
            Token::Caret => "^",
            Token::CaretAssign => "^=",
            Token::Shl => "<<",
            Token::ShlAssign => "<<=",
            Token::Shr => ">>",
            Token::ShrAssign => ">>=",
            Token::Bang => "!",
            Token::Tilde => "~",
            Token::Question => "?",
            Token::StarAssign => "*=",
            Token::Slash => "/",
            Token::SlashAssign => "/=",
            Token::Percent => "%",
            Token::PercentAssign => "%=",
            Token::IntDiv => "div",
            Token::IntDivAssign => "div=",
            Token::LParen => "(",
            Token::RParen => ")",
            Token::LBrace => "{",
            Token::RBrace => "}",
            Token::LBracket => "[",
            Token::RBracket => "]",
            Token::Comma => ",",
            Token::Assign => "=",
            Token::SemiColon => ";",
            Token::Less => "<",
            Token::LessEqual => "<=",
            Token::Greater => ">",
            Token::GreaterEqual => ">=",
            Token::EqualEqual => "==",
            Token::BangEqual => "!=",
            Token::AndAnd => "&&",
            Token::OrOr => "||",
            Token::Arrow => "->",
            Token::Sizeof => "sizeof",
            Token::DotDot => "..",
            Token::DotDotEq => "..=",
            Token::Dot => ".",
            Token::PlusPlus => "++",
            Token::MinusMinus => "--",
            Token::Colon => ":",
            Token::ColonColon => "::",
            Token::ColonAssign => ":=",
            Token::ChanArrow => "<-",
            Token::Dollar => "$",
            Token::Identifier(_)
            | Token::StringLiteral(_)
            | Token::NumberLiteral(_)
            | Token::CharLiteral(_)
            | Token::ByteLiteral(_)
            | Token::Label(_) | Token::Directive(_) | Token::Invalid | Token::EOF => "",
        }
    }

    /// The token as an error message names it: "`;`", "`count`", "a string", "the end of the file".
    pub fn describe(&self) -> String {
        match self {
            Token::Identifier(name) => format!("`{name}`"),
            Token::NumberLiteral(text) => format!("`{text}`"),
            Token::Label(name) => format!("`'{name}`"),
            Token::Directive(word) => format!("`#{word}`"),
            Token::StringLiteral(_) => "a string".to_string(),
            Token::CharLiteral(c) => format!("`{}`", char_literal(*c)),
            Token::ByteLiteral(b) => format!("`b{}`", char_literal(char::from(*b))),
            Token::Invalid => "an invalid character".to_string(),
            Token::EOF => "the end of the file".to_string(),
            other => format!("`{}`", other.symbol()),
        }
    }
}

/// A character as Surf writes it: `'a'`, or with an escape (`'\n'`, `'\u{7F}'`) if it can't be seen.
pub fn char_literal(c: char) -> String {
    match c {
        '\n' => r"'\n'".to_string(),
        '\r' => r"'\r'".to_string(),
        '\t' => r"'\t'".to_string(),
        '\0' => r"'\0'".to_string(),
        '\\' => r"'\\'".to_string(),
        '\'' => r"'\''".to_string(),
        c if c.is_control() => format!(r"'\u{{{:X}}}'", c as u32),
        c => format!("'{c}'"),
    }
}
