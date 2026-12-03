use super::token::Token;
use crate::diagnostics::{Diagnostic, Span};

/// Splits source text into tokens, each with its place in the source. Problems (an unknown
/// character, an unterminated string) are recorded in `errors` and lexing goes on, so one run
/// can report every mistake.
#[derive(Debug, Clone)]
pub struct Lexer {
    pub(crate) input: Vec<char>,
    pub(crate) pos: usize,
    /// where the last token ended: "end of file" is reported there, after the last code
    last_end: usize,
    pub(crate) errors: Vec<Diagnostic>,
    /// a string ran to the end of the file, so the parser shouldn't also report unclosed braces
    pub(crate) hit_unterminated_string: bool,
}

impl Lexer {
    pub fn new(input: &str) -> Self {
        Lexer { input: input.chars().collect(), pos: 0, last_end: 0, errors: Vec::new(), hit_unterminated_string: false }
    }

    fn peek(&self) -> char {
        self.input.get(self.pos).cloned().unwrap_or('\0')
    }

    fn peek_next(&self) -> char {
        self.input.get(self.pos + 1).cloned().unwrap_or('\0')
    }

    fn at_end(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn next_char(&mut self) -> char {
        let ch = self.peek();
        self.pos += 1;
        ch
    }

    /// Consume `second` if it comes next: picks `long` (e.g. `+=`) over `short` (`+`).
    fn either(&mut self, second: char, long: Token, short: Token) -> Token {
        if self.peek() == second {
            self.next_char();
            long
        } else {
            short
        }
    }

    pub fn skip_whitespace_and_comments(&mut self) {
        loop {
            while !self.at_end() && self.peek().is_whitespace() {
                self.next_char();
            }
            if self.peek() == '/' && self.peek_next() == '/' {
                while !self.at_end() && self.peek() != '\n' {
                    self.next_char();
                }
                continue;
            }
            break;
        }
    }

    /// The next token and where it is. At the end, `Token::EOF` (repeatedly).
    pub fn next_token(&mut self) -> (Token, Span) {
        self.skip_whitespace_and_comments();
        let start = self.pos;
        if self.at_end() {
            return (Token::EOF, Span::at(self.last_end));
        }
        let token = self.token(start);
        self.last_end = self.pos;
        (token, Span::new(start, self.pos))
    }

    fn token(&mut self, start: usize) -> Token {
        let c = self.next_char();
        match c {
            '(' => Token::LParen,
            ')' => Token::RParen,
            '[' => Token::LBracket,
            ']' => Token::RBracket,
            '{' => Token::LBrace,
            '}' => Token::RBrace,
            ';' => Token::SemiColon,
            ',' => Token::Comma,
            '+' => match self.peek() {
                '=' => { self.next_char(); Token::PlusAssign }
                '+' => { self.next_char(); Token::PlusPlus }
                _ => Token::Plus,
            },
            '-' => match self.peek() {
                '=' => { self.next_char(); Token::MinusAssign }
                '>' => { self.next_char(); Token::Arrow }
                '-' => { self.next_char(); Token::MinusMinus }
                _ => Token::Minus,
            },
            ':' => Token::Colon,
            '*' => self.either('=', Token::StarAssign, Token::Star),
            '/' => self.either('=', Token::SlashAssign, Token::Slash),
            '%' => self.either('=', Token::PercentAssign, Token::Percent),
            '&' => match self.peek() {
                '&' => { self.next_char(); Token::AndAnd }
                '=' => { self.next_char(); Token::AmpersandAssign }
                _ => Token::Ampersand,
            },
            '|' => match self.peek() {
                '|' => { self.next_char(); Token::OrOr }
                '=' => { self.next_char(); Token::PipeAssign }
                _ => Token::Pipe,
            },
            '^' => self.either('=', Token::CaretAssign, Token::Caret),
            '<' => match self.peek() {
                '<' => { self.next_char(); self.either('=', Token::ShlAssign, Token::Shl) }
                '=' => { self.next_char(); Token::LessEqual }
                _ => Token::Less,
            },
            '>' => match self.peek() {
                '>' => { self.next_char(); self.either('=', Token::ShrAssign, Token::Shr) }
                '=' => { self.next_char(); Token::GreaterEqual }
                _ => Token::Greater,
            },
            '~' => Token::Tilde,
            '?' => Token::Question,
            '=' => self.either('=', Token::EqualEqual, Token::Assign),
            '!' => self.either('=', Token::BangEqual, Token::Bang),
            '.' if self.peek() == '.' => {
                self.next_char();
                self.either('=', Token::DotDotEq, Token::DotDot)
            }
            '.' => Token::Dot,
            '\'' => self.label(start),
            '"' => self.string(start),
            c if c.is_ascii_digit() => self.number(start),
            c if c.is_alphabetic() || c == '_' => {
                while self.peek().is_alphanumeric() || self.peek() == '_' {
                    self.next_char();
                }
                let word: String = self.input[start..self.pos].iter().collect();
                if word == "sizeof" { Token::Sizeof } else { Token::Identifier(word) }
            }
            other => {
                let shown = if other.is_control() { format!("U+{:04X}", other as u32) } else { format!("`{other}`") };
                self.invalid(
                    Diagnostic::error(format!("unknown character {shown}"))
                        .label(Span::new(start, self.pos), "Sulfur doesn't use this character"),
                )
            }
        }
    }

    /// `'outer` (a loop label). `'a'` would be a character, which Sulfur doesn't have yet.
    fn label(&mut self, start: usize) -> Token {
        while self.peek().is_alphanumeric() || self.peek() == '_' {
            self.next_char();
        }
        let name: String = self.input[start + 1..self.pos].iter().collect();
        if self.peek() == '\'' || name.is_empty() {
            while !self.at_end() && self.peek() != '\'' && self.peek() != '\n' {
                self.next_char();
            }
            if self.peek() == '\'' {
                self.next_char();
            }
            return self.invalid(
                Diagnostic::error("character literals aren't supported yet")
                    .label(Span::new(start, self.pos), "a character")
                    .help("use a string (\"a\") or the character's number (97 for 'a')"),
            );
        }
        Token::Label(name)
    }

    fn invalid(&mut self, error: Diagnostic) -> Token {
        self.errors.push(error);
        Token::Invalid
    }

    /// A string literal; escapes are kept as written (`\n` is two characters here).
    fn string(&mut self, start: usize) -> Token {
        let mut s = String::new();
        loop {
            if self.at_end() {
                self.hit_unterminated_string = true;
                return self.invalid(
                    Diagnostic::error("unterminated string")
                        .label(Span::new(start, start + 1), "this string is never closed")
                        .help("end it with a `\"`"),
                );
            }
            match self.next_char() {
                '"' => return Token::StringLiteral(s),
                '\\' if !self.at_end() => {
                    s.push('\\');
                    s.push(self.next_char());
                }
                c => s.push(c),
            }
        }
    }

    /// A number: digits with at most one `.` (`42`, `3.14`). Letters right after it (`12px`,
    /// `0x1F`) or a second `.` are an error.
    fn number(&mut self, start: usize) -> Token {
        while self.peek().is_ascii_digit() {
            self.next_char();
        }
        if self.peek() == '.' && self.peek_next() != '.' {
            self.next_char();
            while self.peek().is_ascii_digit() {
                self.next_char();
            }
        }
        let number_end = self.pos;
        while self.peek().is_alphanumeric() || self.peek() == '_' || (self.peek() == '.' && self.peek_next() != '.') {
            self.next_char();
        }
        let text: String = self.input[start..number_end].iter().collect();
        if self.pos == number_end {
            return Token::NumberLiteral(text);
        }
        let all: String = self.input[start..self.pos].iter().collect();
        let error = Diagnostic::error(format!("invalid number `{all}`")).label(Span::new(start, self.pos), "not a number");
        let error = if all.starts_with("0x") || all.starts_with("0X") || all.starts_with("0b") {
            error.help("hexadecimal and binary numbers aren't supported yet; write it in decimal")
        } else if all[text.len()..].starts_with('.') {
            error.help("a number can have only one `.`")
        } else {
            error.help(format!("put a space or an operator between `{text}` and `{}`", &all[text.len()..]))
        };
        self.invalid(error)
    }
}
