//! C's tokens, as the preprocessor sees them: a whole file at once. Each word, number and text is kept once and known
//! by its number, so that comparing two is comparing numbers.

use crate::fast::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum K {
    End,
    Ident,
    Number,
    Text,
    Char,
    Punct,
    /// something that's no token of C (told only if the program uses it)
    Bad,
    /// a macro's parameter, in its body: `v` is which
    Param,
    /// `#pragma pack(n)` for the parser: `v` is n (0: as it was at first)
    Pack,
}

/// A token: where it is, which kind, and which one of these. 12 bytes: a big program has millions.
#[derive(Clone, Copy, Debug)]
pub struct Tok {
    /// where it's written: how far into all the program's files, one after another
    pub at: u32,
    /// a word's, number's or text's number (see `Words`); a sign's (`P`)
    pub v: u32,
    pub k: K,
    pub flags: u8,
}

/// There's a space before it.
pub const SPACE: u8 = 1;
/// It's the first on its line.
pub const LINE: u8 = 2;
/// A macro's name that stays as it is (it's in what that macro stands for).
pub const DONE: u8 = 4;

impl Tok {
    pub fn is(&self, p: P) -> bool {
        self.k == K::Punct && self.v == p as u32
    }

    pub fn is_word(&self, word: u32) -> bool {
        self.k == K::Ident && self.v == word
    }
}

macro_rules! signs {
    ($($name:ident $text:literal)*) => {
        /// C's signs.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u32)]
        pub enum P { $($name),* }
        const SIGNS: &[(P, &str)] = &[$((P::$name, $text)),*];
    };
}

signs! {
    LParen "(" RParen ")" LBrace "{" RBrace "}" LBracket "[" RBracket "]" Semi ";" Comma "," Dots "..." Dot "." Arrow "->"
    Inc "++" Dec "--" Add "+" Sub "-" Mul "*" Div "/" Rem "%" Not "!" Tilde "~" And "&" Or "|" Xor "^" Shl "<<" Shr ">>"
    Lt "<" Gt ">" Le "<=" Ge ">=" Eq "==" Ne "!=" AndAnd "&&" OrOr "||" Question "?" Colon ":"
    Set "=" AddSet "+=" SubSet "-=" MulSet "*=" DivSet "/=" RemSet "%=" AndSet "&=" OrSet "|=" XorSet "^=" ShlSet "<<=" ShrSet ">>="
    Hash "#" Paste "##"
}

pub fn sign_text(v: u32) -> &'static str {
    SIGNS[v as usize].1
}

/// Every word, number and text of the program, once each.
#[derive(Default)]
pub struct Words {
    texts: Vec<&'static [u8]>,
    by_text: HashMap<&'static [u8], u32>,
}

macro_rules! words {
    ($($name:ident $text:literal)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u32)]
        enum Which { $($name),* }
        /// The words the parser knows, by their numbers.
        pub mod w {
            $(pub const $name: u32 = super::Which::$name as u32;)*
        }
        const WORDS: &[&str] = &[$($text),*];
    };
}

words! {
    AUTO "auto" BREAK "break" CASE "case" CHAR "char" CONST "const" CONTINUE "continue" DEFAULT "default" DO "do" DOUBLE "double" ELSE "else"
    ENUM "enum" EXTERN "extern" FLOAT "float" FOR "for" GOTO "goto" IF "if" INLINE "inline" INT "int" LONG "long" REGISTER "register"
    RESTRICT "restrict" RETURN "return" SHORT "short" SIGNED "signed" SIZEOF "sizeof" STATIC "static" STRUCT "struct" SWITCH "switch"
    TYPEDEF "typedef" UNION "union" UNSIGNED "unsigned" VOID "void" VOLATILE "volatile" WHILE "while"
    BOOL "_Bool" ALIGNAS "_Alignas" ALIGNOF "_Alignof" STATIC_ASSERT "_Static_assert" NORETURN "_Noreturn" GENERIC "_Generic" THREAD_LOCAL "_Thread_local" ATOMIC "_Atomic"
    INLINE_ "__inline" INLINE__ "__inline__" RESTRICT_ "__restrict" RESTRICT__ "__restrict__" CONST_ "__const" CONST__ "__const__" VOLATILE_ "__volatile" VOLATILE__ "__volatile__"
    SIGNED_ "__signed__" EXTENSION "__extension__" ATTRIBUTE "__attribute__" DECLSPEC "__declspec" CDECL "__cdecl" STDCALL "__stdcall" FORCEINLINE "__forceinline"
    INT64 "__int64" INT_128 "__int128" TYPEOF "__typeof__" TYPEOF_ "typeof" ASM "__asm__" ASM_ "asm" LAST_KEYWORD "\0"
    DEFINED "defined" VA_ARGS "__VA_ARGS__" INCLUDE "include" DEFINE "define" UNDEF "undef" IFDEF "ifdef" IFNDEF "ifndef" ELIF "elif" ENDIF "endif"
    ERROR "error" WARNING "warning" PRAGMA "pragma" LINE "line" ONCE "once" PACK "pack" PUSH "push" POP "pop" INCLUDE_NEXT "include_next"
    HAS_INCLUDE "__has_include" LINE_ "__LINE__" FILE_ "__FILE__" DATE_ "__DATE__" TIME_ "__TIME__" COUNTER_ "__COUNTER__"
    FUNC "__func__" FUNCTION "__FUNCTION__" MAIN "main" PACKED "packed" PACKED_ "__packed__" ALIGNED "aligned" ALIGNED_ "__aligned__" ALIGN "align"
    VA_ARG "__builtin_va_arg" VA_START "__builtin_va_start" VA_COPY "__builtin_va_copy" VA_END "__builtin_va_end" OFFSETOF "__builtin_offsetof" EXPECT "__builtin_expect" UNREACHABLE "__builtin_unreachable"
    INF "__builtin_inf" NAN "__builtin_nan" ONE "1" ZERO "0" TRUE "true" ELIFDEF "elifdef" ELIFNDEF "elifndef"
}

impl Words {
    pub fn new() -> Words {
        let mut words = Words::default();
        words.by_text.reserve(1 << 14);
        for text in WORDS {
            words.id(text.as_bytes());
        }
        words
    }

    /// The number of the word `text`, which stays where it is as long as the compiler runs.
    pub fn id(&mut self, text: &'static [u8]) -> u32 {
        let next = self.texts.len() as u32;
        let id = *self.by_text.entry(text).or_insert(next);
        if id == next {
            self.texts.push(text);
        }
        id
    }

    /// `id`, for a text made along the way.
    pub fn made(&mut self, text: Vec<u8>) -> u32 {
        match self.by_text.get(&text[..]) {
            Some(id) => *id,
            None => self.id(Box::leak(text.into_boxed_slice())),
        }
    }

    pub fn bytes(&self, id: u32) -> &'static [u8] {
        self.texts[id as usize]
    }

    /// A word as text (words are letters, digits and `_`; what isn't UTF-8 in one is shown as `?`).
    pub fn text(&self, id: u32) -> &'static str {
        std::str::from_utf8(self.bytes(id)).unwrap_or("?")
    }

    /// Whether a file has the name of one of gcc's functions the compiler itself has, besides those that are words of C's here.
    pub fn names_built_in(&self) -> bool {
        self.texts[WORDS.len()..].iter().any(|t| t.starts_with(b"__builtin_") || matches!(&t[..], b"__umulh" | b"__mulh" | b"_umul128"))
    }

    pub fn len(&self) -> usize {
        self.texts.len()
    }

    /// How a token is written.
    pub fn spelling(&self, t: &Tok) -> &'static [u8] {
        match t.k {
            K::Punct => sign_text(t.v).as_bytes(),
            K::End | K::Param | K::Pack => b"",
            _ => self.bytes(t.v),
        }
    }
}

const WORD: u8 = 1;
const DIGIT: u8 = 2;
/// What each byte can be: part of a word, a digit.
const KINDS: [u8; 256] = {
    let mut kinds = [0; 256];
    let mut b = 0;
    while b < 256 {
        let c = b as u8;
        if c.is_ascii_alphabetic() || c == b'_' || c == b'$' || c >= 0x80 {
            kinds[b] = WORD;
        } else if c.is_ascii_digit() {
            kinds[b] = DIGIT;
        }
        b += 1;
    }
    kinds
};

/// How many bytes the end of a line after a `\` at `i` takes with it (0 if there's none there): the line goes on.
fn spliced(s: &[u8], i: usize) -> usize {
    match (s.get(i), s.get(i + 1), s.get(i + 2)) {
        (Some(b'\\'), Some(b'\n'), _) => 2,
        (Some(b'\\'), Some(b'\r'), Some(b'\n')) => 3,
        _ => 0,
    }
}

/// The tokens of `s`, a file that starts at `base`. The last is an `End`.
pub fn lex(s: &'static [u8], base: u32, words: &mut Words) -> Vec<Tok> {
    let mut out = Vec::with_capacity(s.len() / 5 + 16);
    let (mut i, mut flags) = (0, LINE);
    let at = |j: usize| s.get(j).copied().unwrap_or(0);
    if s.starts_with(b"\xEF\xBB\xBF") {
        i = 3;
    }
    loop {
        let c = at(i);
        let start = i;
        let (k, v) = match c {
            b' ' | b'\t' | b'\r' | 0x0B | 0x0C => {
                flags |= SPACE;
                i += 1;
                continue;
            }
            b'\n' => {
                flags = LINE;
                i += 1;
                continue;
            }
            b'\\' if spliced(s, i) > 0 => {
                flags |= SPACE;
                i += spliced(s, i);
                continue;
            }
            b'/' if at(i + 1) == b'*' => {
                // (as many bytes at a time as there are to the next `*`)
                i += 2;
                loop {
                    match s[i.min(s.len())..].iter().position(|b| *b == b'*') {
                        Some(n) => i += n + 1,
                        None => {
                            i = s.len();
                            break;
                        }
                    }
                    if at(i) == b'/' {
                        i += 1;
                        break;
                    }
                }
                flags |= SPACE;
                continue;
            }
            b'/' if at(i + 1) == b'/' => {
                loop {
                    i += s[i..].iter().position(|b| *b == b'\n').unwrap_or(s.len() - i);
                    // (a `\` at the end of its line: the next is part of it)
                    let end = if i > 0 && at(i - 1) == b'\r' { i - 1 } else { i };
                    if i < s.len() && end > 0 && at(end - 1) == b'\\' {
                        i += 1;
                    } else {
                        break;
                    }
                }
                continue;
            }
            0 if i >= s.len() => break,
            _ if KINDS[c as usize] == WORD => {
                i += 1;
                while KINDS[at(i) as usize] != 0 {
                    i += 1;
                }
                if matches!(at(i), b'"' | b'\'') && matches!(&s[start..i], b"L" | b"u8" | b"u" | b"U") {
                    quoted(s, &mut i, start, words)
                } else {
                    (K::Ident, words.id(&s[start..i]))
                }
            }
            _ if KINDS[c as usize] == DIGIT || c == b'.' && at(i + 1).is_ascii_digit() => {
                i += 1;
                loop {
                    let b = at(i);
                    if matches!(b, b'+' | b'-') && matches!(at(i - 1), b'e' | b'E' | b'p' | b'P') && !(matches!(at(i - 1), b'e' | b'E') && s[start..i].starts_with(b"0x")) || b == b'.' || KINDS[b as usize] != 0 {
                        i += 1;
                    } else {
                        break;
                    }
                }
                (K::Number, words.id(&s[start..i]))
            }
            b'"' | b'\'' => quoted(s, &mut i, start, words),
            _ => {
                let (d, e) = (at(i + 1), at(i + 2));
                use P::*;
                let (sign, len) = match (c, d, e) {
                    (b'(', ..) => (LParen, 1),
                    (b')', ..) => (RParen, 1),
                    (b'{', ..) => (LBrace, 1),
                    (b'}', ..) => (RBrace, 1),
                    (b'[', ..) => (LBracket, 1),
                    (b']', ..) => (RBracket, 1),
                    (b';', ..) => (Semi, 1),
                    (b',', ..) => (Comma, 1),
                    (b'.', b'.', b'.') => (Dots, 3),
                    (b'.', ..) => (Dot, 1),
                    (b'-', b'>', _) => (Arrow, 2),
                    (b'+', b'+', _) => (Inc, 2),
                    (b'-', b'-', _) => (Dec, 2),
                    (b'+', b'=', _) => (AddSet, 2),
                    (b'-', b'=', _) => (SubSet, 2),
                    (b'*', b'=', _) => (MulSet, 2),
                    (b'/', b'=', _) => (DivSet, 2),
                    (b'%', b'=', _) => (RemSet, 2),
                    (b'&', b'&', _) => (AndAnd, 2),
                    (b'|', b'|', _) => (OrOr, 2),
                    (b'&', b'=', _) => (AndSet, 2),
                    (b'|', b'=', _) => (OrSet, 2),
                    (b'^', b'=', _) => (XorSet, 2),
                    (b'<', b'<', b'=') => (ShlSet, 3),
                    (b'>', b'>', b'=') => (ShrSet, 3),
                    (b'<', b'<', _) => (Shl, 2),
                    (b'>', b'>', _) => (Shr, 2),
                    (b'<', b'=', _) => (Le, 2),
                    (b'>', b'=', _) => (Ge, 2),
                    (b'=', b'=', _) => (Eq, 2),
                    (b'!', b'=', _) => (Ne, 2),
                    (b'<', b':', _) => (LBracket, 2),
                    (b':', b'>', _) => (RBracket, 2),
                    (b'<', b'%', _) => (LBrace, 2),
                    (b'%', b'>', _) => (RBrace, 2),
                    (b'#', b'#', _) => (Paste, 2),
                    (b'#', ..) => (Hash, 1),
                    (b'+', ..) => (Add, 1),
                    (b'-', ..) => (Sub, 1),
                    (b'*', ..) => (Mul, 1),
                    (b'/', ..) => (Div, 1),
                    (b'%', ..) => (Rem, 1),
                    (b'!', ..) => (Not, 1),
                    (b'~', ..) => (Tilde, 1),
                    (b'&', ..) => (And, 1),
                    (b'|', ..) => (Or, 1),
                    (b'^', ..) => (Xor, 1),
                    (b'<', ..) => (Lt, 1),
                    (b'>', ..) => (Gt, 1),
                    (b'?', ..) => (Question, 1),
                    (b':', ..) => (Colon, 1),
                    (b'=', ..) => (Set, 1),
                    _ => (Hash, 0),
                };
                i += len.max(1);
                if len == 0 { (K::Bad, words.id(&s[start..i])) } else { (K::Punct, sign as u32) }
            }
        };
        out.push(Tok { at: base + start as u32, v, k, flags });
        flags = 0;
    }
    out.push(Tok { at: base + s.len() as u32, v: 0, k: K::End, flags: LINE });
    out
}

/// A text or a character (`"..."`, `'...'`, `L"..."`) that starts at `start`, its quote at `i`; `i` is left after it.
fn quoted(s: &'static [u8], i: &mut usize, start: usize, words: &mut Words) -> (K, u32) {
    let quote = s[*i];
    *i += 1;
    let mut splices = false;
    loop {
        match s.get(*i) {
            None | Some(b'\n') => return (K::Bad, words.id(&s[start..*i])),
            Some(b'\\') => {
                let n = spliced(s, *i);
                splices |= n > 0;
                *i += n.max(2);
            }
            Some(c) => {
                *i += 1;
                if *c == quote {
                    break;
                }
            }
        }
    }
    let end = (*i).min(s.len());
    let text = &s[start..end];
    let id = if splices {
        let mut clean = Vec::with_capacity(text.len());
        let mut j = 0;
        while j < text.len() {
            let n = spliced(text, j);
            if n == 0 {
                clean.push(text[j]);
            }
            j += n.max(1);
        }
        words.made(clean)
    } else {
        words.id(text)
    };
    (if quote == b'"' { K::Text } else { K::Char }, id)
}
