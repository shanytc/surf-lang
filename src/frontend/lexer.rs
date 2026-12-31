use crate::frontend::names::Name;
use super::token::Token;
use crate::diagnostics::{Diagnostic, Span};

/// The preprocessor's directives (`#define`, ...); a `#` starting a line followed by another word
/// starts a comment (Python).
pub const DIRECTIVES: &[&str] = &["include", "define", "undef", "if", "ifdef", "ifndef", "elif", "else", "endif", "pragma", "error"];

/// Splits source text into tokens, each with its place in the source. Problems (an unknown
/// character, an unterminated string) are recorded in `errors` and lexing goes on, so one run
/// can report every mistake.
#[derive(Debug, Clone)]
pub struct Lexer<'a> {
    pub(crate) input: std::borrow::Cow<'a, [char]>,
    pub(crate) pos: usize,
    /// where the last token ended: "end of file" is reported there, after the last code
    last_end: usize,
    pub(crate) errors: Vec<Diagnostic>,
    /// a string ran to the end of the file, so the parser shouldn't also report unclosed braces
    pub(crate) hit_unterminated_string: bool,
    /// tokens read ahead: what follows the `Token::Format` of a string with values in it
    pending: std::collections::VecDeque<(Token, Span)>,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &str) -> Self {
        Lexer { input: input.chars().collect::<Vec<char>>().into(), pos: 0, last_end: 0, errors: Vec::new(), hit_unterminated_string: false, pending: Default::default() }
    }

    /// A lexer reading `input` from offset `start` (one file of a program's text, see `preprocess`).
    pub(crate) fn over(input: &'a [char], start: usize) -> Self {
        Lexer { input: input.into(), pos: start, last_end: start, errors: Vec::new(), hit_unterminated_string: false, pending: Default::default() }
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
            // `\` at the end of a line goes on with the next (C's long `#define`s)
            if self.peek() == '\\' && (self.peek_next() == '\n' || (self.peek_next() == '\r' && self.input.get(self.pos + 2) == Some(&'\n'))) {
                self.next_char();
                continue;
            }
            // `// ...` (C, Rust), `# ...` (Python), but not `#define`, `#include`, ... (`directive_here`)
            if (self.peek() == '/' && self.peek_next() == '/') || (self.peek() == '#' && self.directive_here().is_none()) {
                while !self.at_end() && self.peek() != '\n' {
                    self.next_char();
                }
                continue;
            }
            // `/* ... */` (C): up to the first `*/` (as in C, one doesn't hold another)
            if self.peek() == '/' && self.peek_next() == '*' {
                self.comment_block(&['*', '/'], "*/");
                continue;
            }
            // `""" ... """` (Python): text between triple quotes, on its own or as a docstring
            if self.peek() == '"' && self.peek_next() == '"' && self.input.get(self.pos + 2) == Some(&'"') {
                self.comment_block(&['"', '"', '"'], "\"\"\"");
                continue;
            }
            break;
        }
    }

    /// Skip a comment block that starts here (`/*` or `"""`) and ends with `close`; one that
    /// never ends is an error, and the rest of the file is left out.
    fn comment_block(&mut self, close: &[char], written: &str) {
        let start = self.pos;
        let opener = if close.len() == 2 { 2 } else { 3 };
        self.pos += opener;
        match self.input[self.pos..].windows(close.len()).position(|w| w == close) {
            Some(at) => self.pos += at + close.len(),
            None => {
                self.pos = self.input.len();
                // (the braces after it are in the comment: no "never closed" errors for them)
                self.hit_unterminated_string = true;
                self.errors.push(
                    Diagnostic::error("unterminated comment")
                        .label(Span::new(start, start + opener), "this comment is never closed")
                        .help(format!("end it with `{written}`")),
                );
            }
        }
    }

    /// At `#` starting a line (after spaces) and a preprocessor directive's name (`#define`,
    /// `# include`, ...): the name. Any other `#` starts a comment, as in Python.
    fn directive_here(&self) -> Option<Name> {
        let line_start = self.input[..self.pos].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
        if self.input[line_start..self.pos].iter().any(|c| !matches!(c, ' ' | '\t')) {
            return None;
        }
        let mut at = self.pos + 1;
        while matches!(self.input.get(at), Some(' ' | '\t')) {
            at += 1;
        }
        let word: String = self.input[at..].iter().take_while(|c| c.is_alphanumeric() || **c == '_').collect();
        DIRECTIVES.contains(&word.as_str()).then_some(word.into())
    }

    /// The next token and where it is. At the end, `Token::EOF` (repeatedly).
    pub fn next_token(&mut self) -> (Token, Span) {
        if let Some(read) = self.pending.pop_front() {
            return read;
        }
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
            '#' => {
                // a directive (see `directive_here`): `#` and its name, spaces between allowed
                self.pos = start;
                let word = self.directive_here().unwrap_or_default();
                self.pos = start + 1;
                while matches!(self.peek(), ' ' | '\t') {
                    self.next_char();
                }
                for _ in 0..word.chars().count() {
                    self.next_char();
                }
                Token::Directive(word)
            }
            '$' => Token::Dollar,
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
            ':' => match self.peek() {
                ':' => { self.next_char(); Token::ColonColon }
                '=' => { self.next_char(); Token::ColonAssign }
                _ => Token::Colon,
            },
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
                '>' => { self.next_char(); Token::PipeForward }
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
            // `~/` (Dart): integer division
            '~' if self.peek() == '/' => {
                self.next_char();
                self.either('=', Token::IntDivAssign, Token::IntDiv)
            }
            '~' => Token::Tilde,
            '?' => Token::Question,
            '@' => Token::AtSign,
            // (and JavaScript's `===` and `!==`: values of one type are compared, always)
            '=' | '!' if self.peek() == '=' => {
                self.next_char();
                if self.peek() == '=' {
                    self.next_char();
                }
                if c == '=' { Token::EqualEqual } else { Token::BangEqual }
            }
            '=' => Token::Assign,
            '!' => Token::Bang,
            '.' if self.peek() == '.' => {
                self.next_char();
                self.either('=', Token::DotDotEq, Token::DotDot)
            }
            '.' => Token::Dot,
            '\'' => self.quote(start),
            '"' => self.string(start),
            // JavaScript's `text ${value}`, and Python's f"text {value}"
            '`' => self.pieces(start, '`'),
            'f' | 'F' if self.peek() == '"' => {
                self.next_char(); // `"`
                self.pieces(start, '"')
            }
            c if c.is_ascii_digit() => self.number(start),
            // b'a' (Rust): a byte
            'b' if self.peek() == '\'' => {
                self.next_char(); // `'`
                match self.char_literal(start, true) {
                    // escapes can give any byte: b'\xFF'
                    Ok(c) if (c as u32) < 0x80 || (self.input[start + 2] == '\\' && (c as u32) <= 0xFF) => Token::ByteLiteral(c as u32 as u8),
                    Ok(c) => self.invalid(
                        Diagnostic::error("a byte literal holds an ASCII character")
                            .label(Span::new(start, self.pos), "not ASCII")
                            .help(format!("for its number, write `'{c}' as int` ({}); for a byte, `b'\\xNN'`", c as u32)),
                    ),
                    Err(error) => self.invalid(error),
                }
            }
            c if c.is_alphabetic() || c == '_' => {
                while self.peek().is_alphanumeric() || self.peek() == '_' {
                    self.next_char();
                }
                let word: String = self.input[start..self.pos].iter().collect();
                match word.as_str() {
                    "sizeof" => Token::Sizeof,
                    // Python's `def` and JavaScript's `function` are `fn`
                    "def" | "function" => Token::Identifier(("fn").into()),
                    _ => Token::Identifier(word.into()),
                }
            }
            other => {
                let shown = if other.is_control() { format!("U+{:04X}", other as u32) } else { format!("`{other}`") };
                self.invalid(
                    Diagnostic::error(format!("unknown character {shown}"))
                        .label(Span::new(start, self.pos), "Surf doesn't use this character"),
                )
            }
        }
    }

    /// After a `'`: a character (`'a'`, `'\n'`) or a loop label (`'outer`). As in Rust, a `'`
    /// right after the first character makes it a character.
    fn quote(&mut self, start: usize) -> Token {
        if self.peek() == '\\' || (self.peek_next() == '\'' && !matches!(self.peek(), '\'' | '\n') && !self.at_end()) {
            return match self.char_literal(start, false) {
                Ok(c) => Token::CharLiteral(c),
                Err(error) => self.invalid(error),
            };
        }
        while self.peek().is_alphanumeric() || self.peek() == '_' {
            self.next_char();
        }
        let name: String = self.input[start + 1..self.pos].iter().collect();
        if self.peek() == '\'' && !name.is_empty() {
            // 'ab'
            self.next_char();
            let text: String = self.input[start..self.pos].iter().collect();
            return self.invalid(
                Diagnostic::error("a character literal holds one character")
                    .label(Span::new(start, self.pos), format!("{} characters", name.chars().count()))
                    .help(format!("for text, use a string: \"{}\"", &text[1..text.len() - 1])),
            );
        }
        if name.is_empty() {
            let error = if self.peek() == '\'' {
                self.next_char();
                Diagnostic::error("empty character literal")
                    .label(Span::new(start, self.pos), "no character between the quotes")
                    .help("for a space, write `' '`; for the character numbered 0, `'\\0'`")
            } else {
                Diagnostic::error("a `'` starts a character (`'a'`) or a loop label (`'outer:`)")
                    .label(Span::new(start, self.pos), "neither follows it")
            };
            return self.invalid(error);
        }
        Token::Label(name.into())
    }

    /// A character literal whose opening `'` (at `start`, or after the `b` of a byte literal) was
    /// just read: one character or an escape, then `'`.
    fn char_literal(&mut self, start: usize, byte: bool) -> Result<char, Diagnostic> {
        let c = match self.next_char() {
            '\\' => match self.escape(byte) {
                Ok(c) => c,
                Err(error) => {
                    // skip the rest, so its `'` isn't read as another one
                    while !self.at_end() && !matches!(self.peek(), '\'' | '\n') {
                        self.next_char();
                    }
                    if self.peek() == '\'' {
                        self.next_char();
                    }
                    return Err(error);
                }
            },
            '\'' => {
                return Err(Diagnostic::error("empty character literal")
                    .label(Span::new(start, self.pos), "no character between the quotes")
                    .help("for a space, write `' '`; for the character numbered 0, `'\\0'`"));
            }
            c => c,
        };
        if self.peek() != '\'' {
            let end = self.pos;
            while !self.at_end() && !matches!(self.peek(), '\'' | '\n' | ';' | ')' | ',') {
                self.next_char();
            }
            if self.peek() == '\'' {
                self.next_char();
                return Err(Diagnostic::error("a character literal holds one character")
                    .label(Span::new(start, self.pos), "more than one character")
                    .help("for text, use a string (\"...\")"));
            }
            return Err(Diagnostic::error("unterminated character literal")
                .label(Span::new(start, end), "this character is never closed")
                .help("end it with a `'`"));
        }
        self.next_char(); // the closing `'`
        Ok(c)
    }

    /// The character an escape stands for; the `\` was just read. `\n`, `\r`, `\t`, `\0`, `\\`,
    /// `\'`, `\"`, `\x41` (a number in hex: up to 7F, or FF in a byte literal) and `\u{1F600}`.
    fn escape(&mut self, byte: bool) -> Result<char, Diagnostic> {
        let start = self.pos - 1;
        let c = match self.next_char() {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '0' => '\0',
            '\\' => '\\',
            '\'' => '\'',
            '"' => '"',
            'x' => {
                let digits: String = (0..2).map_while(|_| self.peek().is_ascii_hexdigit().then(|| self.next_char())).collect();
                let value = u32::from_str_radix(&digits, 16).ok().filter(|_| digits.len() == 2);
                let limit = if byte { 0xFF } else { 0x7F };
                match value {
                    Some(v) if v <= limit => char::from(v as u8),
                    Some(v) => {
                        return Err(Diagnostic::error(format!("`\\x{digits}` is out of range"))
                            .label(Span::new(start, self.pos), "above `\\x7F`")
                            .help(format!("for the character numbered {v}, write `\\u{{{digits}}}`")));
                    }
                    None => {
                        return Err(Diagnostic::error("`\\x` needs two hex digits")
                            .label(Span::new(start, self.pos), "for example `\\x41`"));
                    }
                }
            }
            'u' if self.peek() == '{' => {
                self.next_char();
                let digits: String = std::iter::from_fn(|| self.peek().is_ascii_hexdigit().then(|| self.next_char())).collect();
                let closed = self.peek() == '}';
                if closed {
                    self.next_char();
                }
                let value = u32::from_str_radix(&digits, 16).ok().filter(|_| closed && (1..=6).contains(&digits.len()));
                match value.and_then(char::from_u32) {
                    Some(c) => c,
                    None if value.is_some() => {
                        return Err(Diagnostic::error(format!("`\\u{{{digits}}}` isn't a Unicode character"))
                            .label(Span::new(start, self.pos), "not a character")
                            .note("characters go up to `\\u{10FFFF}`, leaving out `\\u{D800}` to `\\u{DFFF}`"));
                    }
                    None => {
                        return Err(Diagnostic::error("`\\u` needs a number in braces")
                            .label(Span::new(start, self.pos), "for example `\\u{1F600}`"));
                    }
                }
            }
            other => {
                return Err(Diagnostic::error(format!("unknown escape `\\{other}`"))
                    .label(Span::new(start, self.pos), "not an escape")
                    .help(r"the escapes are `\n`, `\r`, `\t`, `\0`, `\\`, `\'`, `\x41` and `\u{1F600}`"));
            }
        };
        Ok(c)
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
                '"' => return Token::StringLiteral(s.into()),
                '\\' if !self.at_end() => {
                    s.push('\\');
                    s.push(self.next_char());
                }
                c => s.push(c),
            }
        }
    }

    /// A string with values in it, after its opening quote: Python's `f"{name} is {age:5}"` (closed
    /// by `"`) or JavaScript's `` `${name} is ${age}` `` (closed by a backtick). It's read as
    /// `Token::Format` followed by `(`, the text with a `{}` placeholder for each value (its
    /// format kept: `{:5}`), each value's own tokens after a `,`, and `)`: what `format!("{} is
    /// {:5}", name, age)` is.
    fn pieces(&mut self, start: usize, close: char) -> Token {
        let dollar = close == '`';
        let mut template = String::new();
        let mut read: Vec<(Token, Span)> = Vec::new();
        loop {
            if self.at_end() || (!dollar && self.peek() == '\n') {
                self.hit_unterminated_string = self.at_end();
                return self.invalid(
                    Diagnostic::error("unterminated string")
                        .label(Span::new(start, start + 1), "this string is never closed")
                        .help(format!("end it with a `{close}`")),
                );
            }
            let c = self.next_char();
            if c == close {
                break;
            }
            let hole = if dollar { c == '$' && self.peek() == '{' } else { c == '{' && self.peek() != '{' };
            if hole {
                if dollar {
                    self.next_char(); // `{`
                }
                match self.placeholder(start, dollar) {
                    Ok((format, tokens)) => {
                        template.push_str(&format);
                        read.push((Token::Comma, Span::at(self.pos)));
                        read.extend(tokens);
                    }
                    Err(error) => {
                        // (the rest of the string is skipped, so what follows it is read as code)
                        while !self.at_end() && self.peek() != close && (dollar || self.peek() != '\n') {
                            if self.next_char() == '\\' && !self.at_end() {
                                self.next_char();
                            }
                        }
                        if !self.at_end() && self.peek() == close {
                            self.next_char();
                        }
                        return self.invalid(error);
                    }
                }
                continue;
            }
            match c {
                // (`\`` and `\$` are the characters themselves)
                '\\' if !self.at_end() && dollar && matches!(self.peek(), '`' | '$') => template.push(self.next_char()),
                '\\' if !self.at_end() => {
                    template.push('\\');
                    template.push(self.next_char());
                }
                // a brace that's text: written twice in a `{}` format (as Python has them already)
                '{' | '}' => {
                    if !dollar && self.peek() == c {
                        self.next_char();
                    }
                    template.push(c);
                    template.push(c);
                }
                // (a backtick string goes over lines, and takes a `"` as text)
                '\r' => {}
                '\n' => template.push_str("\\n"),
                '"' => template.push_str("\\\""),
                c => template.push(c),
            }
        }
        let end = Span::at(self.pos);
        self.pending.push_back((Token::LParen, Span::new(start, start + 1)));
        self.pending.push_back((Token::StringLiteral(template.into()), Span::new(start, self.pos)));
        self.pending.extend(read);
        self.pending.push_back((Token::RParen, end));
        Token::Format
    }

    /// A value in a string (see `pieces`), after its `{`: the placeholder that stands for it
    /// (`{}`, or `{:5}` with the format written after a `:`) and the value's tokens. It ends at
    /// the `}` that isn't inside brackets or a string of its own.
    fn placeholder(&mut self, string_start: usize, dollar: bool) -> Result<(Name, Vec<(Token, Span)>), Diagnostic> {
        let from = self.pos;
        let (mut depth, mut questions, mut colon) = (0, 0, None);
        let mut i = from;
        let end = loop {
            let unclosed = || {
                Diagnostic::error("a value in a string needs its closing `}`")
                    .label(Span::new(from - 1, from), "this `{` is never closed")
                    .help("for a brace itself, write it twice: `{{`")
            };
            let Some(&c) = self.input.get(i) else { return Err(unclosed()) };
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' => depth -= 1,
                '}' if depth == 0 => break i,
                '}' => depth -= 1,
                '\n' if !dollar => return Err(unclosed()),
                // a string or a character in the value
                '"' => {
                    i += 1;
                    while self.input.get(i).is_some_and(|c| *c != '"' && *c != '\n') {
                        i += if self.input[i] == '\\' { 2 } else { 1 };
                    }
                    if self.input.get(i) != Some(&'"') {
                        return Err(unclosed());
                    }
                }
                '\'' if self.input.get(i + 1) == Some(&'\\') => i += 3,
                '\'' if self.input.get(i + 2) == Some(&'\'') => i += 2,
                // `a ? b : c` has a `:` of its own; a `::` is a path's
                '?' if depth == 0 => questions += 1,
                ':' if depth == 0 && self.input.get(i + 1) == Some(&':') => i += 1,
                ':' if depth == 0 && questions > 0 => questions -= 1,
                ':' if depth == 0 && !dollar && colon.is_none() => colon = Some(i),
                _ => {}
            }
            i += 1;
        };
        let value_end = colon.unwrap_or(end);
        let format: String = match colon {
            Some(at) => format!("{{:{}}}", self.input[at + 1..end].iter().collect::<String>()),
            None => "{}".to_string(),
        };
        let whole = Span::new(from - 1, end + 1);
        if super::format::holes(&format) != 1 {
            return Err(Diagnostic::error(format!("unknown format `{}`", &format[2..format.len() - 1]))
                .label(Span::new(value_end + 1, end), "not a format")
                .help("a width, decimals, or both: `{x:8}`, `{x:.2}`, `{x:8.2}`"));
        }
        // the value's tokens, read where they're written
        let mut tokens = Vec::new();
        loop {
            self.skip_whitespace_and_comments();
            if self.pos >= value_end {
                break;
            }
            let at = self.pos;
            let token = self.token(at);
            tokens.push((token, Span::new(at, self.pos)));
            tokens.extend(self.pending.drain(..));
        }
        self.pos = end + 1;
        if tokens.is_empty() {
            return Err(Diagnostic::error("a value in a string needs a value")
                .label(whole, "nothing between the braces")
                .secondary(Span::new(string_start, string_start + 1), "a string with values in it")
                .help("write what to show, such as `{name}`; for a brace itself, write it twice: `{{`"));
        }
        Ok((format.into(), tokens))
    }

    /// Digits in base `radix`, and what parts them.
    fn digits(&mut self, radix: u32) {
        loop {
            while self.peek().is_digit(radix) {
                self.next_char();
            }
            let parted = self.input[self.pos..].iter().take_while(|c| **c == '_').count().max(usize::from(self.peek() == '\''));
            if parted == 0 || !self.input.get(self.pos + parted).is_some_and(|c| c.is_digit(radix)) {
                return;
            }
            self.pos += parted;
        }
    }

    /// A number: digits with at most one `.` and maybe an exponent (`42`, `3.14`, `1e9`,
    /// `2.5e-3`), or a whole number in hexadecimal, binary or octal (`0x1F`, `0b1010`, `0o17`, as
    /// C, Rust, Python and JavaScript write them), its digits parted by `_` or C++'s `'` wherever that
    /// reads better (`1_000_000`, `0xffff_0000`, `1'000'000`). Letters right after it (`12px`) or a
    /// second `.` are an error.
    fn number(&mut self, start: usize) -> Token {
        self.digits(10);
        if self.pos == start + 1
            && self.input[start] == '0'
            && let Some(radix) = radix(self.peek())
            && (self.peek_next().is_digit(radix) || self.peek_next() == '_' && self.input.get(self.pos + 2).is_some_and(|c| c.is_digit(radix)))
        {
            self.next_char();
            self.digits(radix);
        }
        // a `.` and a letter is a method call (`2.0.sqrt()`), not part of the number
        let method = |c: char| c.is_alphabetic() || c == '_';
        if self.peek() == '.' && self.peek_next() != '.' && !method(self.peek_next()) {
            self.next_char();
            self.digits(10);
        }
        // an exponent: e or E, maybe a sign, then digits
        if matches!(self.peek(), 'e' | 'E') {
            let digit_at = if matches!(self.peek_next(), '+' | '-') { self.pos + 2 } else { self.pos + 1 };
            if self.input.get(digit_at).is_some_and(|c| c.is_ascii_digit()) {
                while self.pos < digit_at {
                    self.next_char();
                }
                while self.peek().is_ascii_digit() {
                    self.next_char();
                }
            }
        }
        let number_end = self.pos;
        while self.peek().is_alphanumeric() || self.peek() == '_' || (self.peek() == '.' && self.peek_next() != '.' && !method(self.peek_next())) {
            self.next_char();
        }
        let text: String = self.input[start..number_end].iter().filter(|c| !matches!(c, '_' | '\'')).collect();
        if self.pos == number_end {
            return Token::NumberLiteral(text.into());
        }
        // (`0xff_u8`, Rust: parted from its type too)
        let after: String = self.input[number_end..self.pos].iter().collect();
        let all = format!("{text}{}", after.strip_prefix('_').filter(|a| NUMBER_SUFFIXES.contains(a)).unwrap_or(&after));
        // `10u`, `10L` (C), `10u64` (Rust): a whole number and its type
        let fraction = !other_base(&text) && text.contains(['.', 'e', 'E']);
        // `4j`, `2.5j` (Python): an imaginary number (see `complex.sf`)
        if !other_base(&text) && matches!(&all[text.len()..], "j" | "J") {
            return Token::NumberLiteral(all.into());
        }
        // `1.5m` (C#): a decimal (see `decimal.sf`)
        if !other_base(&text) && matches!(&all[text.len()..], "m" | "M") {
            return Token::NumberLiteral(all.into());
        }
        // `123n` (JavaScript): a big integer (see `bignum.sf`)
        if !other_base(&text) && !text.contains(['.', 'e', 'E']) && &all[text.len()..] == "n" {
            return Token::NumberLiteral(all.into());
        }
        if !fraction && NUMBER_SUFFIXES.contains(&all[text.len()..].to_ascii_lowercase().as_str()) {
            return Token::NumberLiteral(all.into());
        }
        let written: String = self.input[start..self.pos].iter().collect();
        let error = Diagnostic::error(format!("invalid number `{written}`")).label(Span::new(start, self.pos), "not a number");
        let error = if text.len() > 2 && radix(text.chars().nth(1).unwrap_or_default()).is_some() {
            error.help(format!("`{}` holds only the digits of base {}", &text[..2], radix(text.chars().nth(1).unwrap_or_default()).unwrap_or(10)))
        } else if all[text.len()..].starts_with('.') {
            error.help("a number can have only one `.`")
        } else {
            error.help(format!("put a space or an operator between `{text}` and `{}`", &all[text.len()..]))
        };
        self.invalid(error)
    }
}

/// What can follow a whole number to say its type, in lower case: C's (`10u`, `10l`, `10ull`;
/// capitals too) and Rust's (`10i64`, `10u8`).
pub const NUMBER_SUFFIXES: &[&str] =
    &["u", "l", "ul", "lu", "ll", "ull", "llu", "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128", "isize", "usize"];

/// The value of a whole number too big for 64 bits, up to 128.
pub fn big_number(text: &str) -> Option<u128> {
    let mut chars = text.chars();
    if let (Some('0'), Some(letter)) = (chars.next(), chars.next())
        && let Some(radix) = radix(letter)
    {
        return u128::from_str_radix(&text[2..], radix).ok();
    }
    text.parse().ok()
}

/// A whole number's digits and its suffix, if it has one (`10u64` is `10` and `u64`).
/// The digits of a big integer written in the code, if `text` is one: JavaScript's `123n`, or
/// decimal digits too many for 128 bits (see `bignum.sf`).
pub fn big_digits(text: &str) -> Option<&str> {
    if let Some(digits) = text.strip_suffix('n')
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit() || c == '_')
    {
        return Some(digits);
    }
    (text.len() > 39 && text.chars().all(|c| c.is_ascii_digit()) && big_number(text).is_none()).then_some(text)
}

/// The digits of a decimal written in the code (`1.5m`, C#'s; see `decimal.sf`), and whether
/// it's below 0 (only a decimal made from a string's digits is written with its `-`).
pub fn decimal_digits(text: &str) -> Option<(&str, bool)> {
    let digits = text.strip_suffix(['m', 'M'])?;
    let (digits, negative) = match digits.strip_prefix('-') {
        Some(rest) => (rest, true),
        None => (digits, false),
    };
    (!other_base(digits) && digits.starts_with(|c: char| c.is_ascii_digit() || c == '.')).then_some((digits, negative))
}

/// Whether `text` is a big integer written in the code (see `big_digits`).
pub fn big_written(text: &str) -> bool {
    big_digits(text).is_some()
}

pub fn split_suffix(text: &str) -> (&str, Option<&str>) {
    let digits_end = if other_base(text) {
        let radix = radix(text.chars().nth(1).unwrap_or_default()).unwrap_or(10);
        2 + text[2..].chars().take_while(|c| c.is_digit(radix)).count()
    } else {
        text.chars().take_while(char::is_ascii_digit).count()
    };
    let (digits, suffix) = text.split_at(digits_end);
    if NUMBER_SUFFIXES.contains(&suffix.to_ascii_lowercase().as_str()) { (digits, Some(suffix)) } else { (text, None) }
}

/// The base a number written `0<letter>...` is in: `x` hexadecimal, `b` binary, `o` octal.
fn radix(letter: char) -> Option<u32> {
    match letter {
        'x' | 'X' => Some(16),
        'b' | 'B' => Some(2),
        'o' | 'O' => Some(8),
        _ => None,
    }
}

/// The value of a whole number as the lexer reads it: decimal digits, or `0x`, `0b` or `0o` and
/// the digits of that base. `None` if it isn't one, or is too big for 64 bits.
pub fn whole_number(text: &str) -> Option<u64> {
    let mut chars = text.chars();
    if let (Some('0'), Some(letter)) = (chars.next(), chars.next())
        && let Some(radix) = radix(letter)
    {
        return u64::from_str_radix(&text[2..], radix).ok();
    }
    text.parse().ok()
}

/// Whether a number's text is written in another base than 10 (`0x1F`).
pub fn other_base(text: &str) -> bool {
    text.len() > 2 && text.starts_with('0') && radix(text.chars().nth(1).unwrap_or_default()).is_some()
}
