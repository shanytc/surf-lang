//! The tokens of Surf's libraries, made once as the compiler itself is built (`make`) and in it as numbers: a program that
//! uses one takes the tokens of the functions it can come to from there, instead of reading their text each time.
//!
//! Tests, and whatever else has the compiler without them, have the libraries' texts read as any other file's.

use crate::diagnostics::Span;
use crate::frontend::names::Name;
use crate::frontend::token::Token;
use std::sync::OnceLock;

/// The tokens that are nothing more than what they are, by their number.
const PLAIN: [Token; 58] = [
    Token::Plus, Token::PlusAssign, Token::Minus, Token::MinusAssign, Token::Star, Token::Ampersand, Token::AmpersandAssign, Token::Pipe,
    Token::PipeAssign, Token::PipeForward, Token::AtSign, Token::Format, Token::Caret, Token::CaretAssign, Token::Shl, Token::ShlAssign,
    Token::Shr, Token::ShrAssign, Token::Bang, Token::Tilde, Token::Question, Token::StarAssign, Token::Slash, Token::SlashAssign,
    Token::Percent, Token::PercentAssign, Token::IntDiv, Token::IntDivAssign, Token::LParen, Token::RParen, Token::LBrace, Token::RBrace,
    Token::LBracket, Token::RBracket, Token::Comma, Token::Assign, Token::SemiColon, Token::Less, Token::LessEqual, Token::Greater,
    Token::GreaterEqual, Token::EqualEqual, Token::BangEqual, Token::AndAnd, Token::OrOr, Token::Arrow, Token::Sizeof, Token::DotDot,
    Token::DotDotEq, Token::Dot, Token::PlusPlus, Token::MinusMinus, Token::Colon, Token::ColonColon, Token::ColonAssign, Token::ChanArrow,
    Token::Dollar, Token::Invalid,
];

/// The others, whose name, text or character is a number too.
const WORDS: [fn(Name) -> Token; 5] = [Token::Identifier, Token::StringLiteral, Token::NumberLiteral, Token::Label, Token::Directive];
const WORD: u8 = 64;
const CHARACTER: u8 = WORD + WORDS.len() as u8;
const BYTE: u8 = CHARACTER + 1;
/// Said of a token besides: that it's a math function's name, or ends a power.
const MATH: u8 = 0x80;

/// A token is 8 bytes: where it starts (3 bytes), what it is, how long it is in the text and its name's number (2 each).
const SIZE: usize = 8;

/// What's said of a file: its text's mark, where its tokens are among all, whether they're a program's as they are (no
/// directive among them), and where its signs are among all (see `preprocess::settled`): each is from which character of the
/// text on it holds, and what it is, 4 bytes each.
const FILE: usize = 28;
const SIGN: usize = 8;
/// Before all: how many files, names and signs there are.
const START: usize = 12;

static GIVEN: OnceLock<&'static [u8]> = OnceLock::new();

/// The tokens to use from now on, as `make` gave them.
pub fn start(made: &'static [u8]) {
    let _ = GIVEN.set(made);
}

fn number(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

/// What tells `text` from another.
fn mark(text: &str) -> u64 {
    let mut hash = crate::fast::Fast::default();
    std::hash::Hasher::write(&mut hash, text.as_bytes());
    std::hash::Hasher::finish(&hash)
}

/// The tokens of one library's text.
#[derive(Clone, Copy)]
pub struct Lexed {
    tokens: &'static [u8],
    /// where each name ends among the letters of all of them, and those
    ends: &'static [u8],
    letters: &'static str,
    /// whether they're a program's as they are: no directive is among them
    pub plain: bool,
    signs: &'static [u8],
}

/// A library's text as it's read: its tokens, whether a program is to have them as they are, and its signs.
pub struct Read<'t> {
    pub text: &'t str,
    pub tokens: Vec<(Token, Span)>,
    pub plain: bool,
    pub signs: Vec<(usize, u32)>,
}

/// The names of the tokens taken so far, by their numbers.
#[derive(Default)]
pub struct Names(Vec<Option<Name>>);

impl Lexed {
    /// Those of `text`, if they were made.
    pub fn of(text: &str) -> Option<Lexed> {
        Lexed::among(GIVEN.get()?, text)
    }

    fn among(made: &'static [u8], text: &str) -> Option<Lexed> {
        let mark = mark(text);
        let (files, names, signs) = (number(made, 0), number(made, 4), number(made, 8));
        let known = made[START..].chunks_exact(FILE).take(files).find(|f| f[..8] == mark.to_le_bytes())?;
        let (all_signs, rest) = made[START + files * FILE..].split_at(signs * SIGN);
        let (ends, rest) = rest.split_at(names * 4);
        let (letters, tokens) = rest.split_at(number(ends, ends.len() - 4));
        let letters = std::str::from_utf8(letters).ok()?;
        Some(Lexed { tokens: &tokens[number(known, 8) * SIZE..number(known, 12) * SIZE], ends, letters, plain: known[16] == 1, signs: &all_signs[number(known, 20) * SIGN..number(known, 24) * SIGN] })
    }

    /// The signs of what's from character `from` to `to` of the text.
    pub fn signs(&self, from: usize, to: usize) -> u32 {
        self.signs.chunks_exact(SIGN).filter(|sign| (from..to).contains(&number(sign, 0))).fold(0, |all, sign| all | number(sign, 4) as u32)
    }

    /// Put those from character `from` to `to` of the text, which starts at offset `at`, in `out`. Says whether what they
    /// say may use math.
    pub fn put(&self, from: usize, to: usize, at: usize, names: &mut Names, out: &mut Vec<(Token, Span)>) -> bool {
        let start = |token: &[u8]| number(token, 0) & 0xff_ffff;
        // (where the first of them is)
        let (mut low, mut high) = (0, self.tokens.len() / SIZE);
        while low < high {
            let middle = (low + high) / 2;
            if start(&self.tokens[middle * SIZE..]) < from { low = middle + 1 } else { high = middle }
        }
        if names.0.is_empty() {
            names.0.resize(self.ends.len() / 4, None);
        }
        let mut math = false;
        for token in self.tokens[low * SIZE..].chunks_exact(SIZE) {
            let start = start(token);
            if start >= to {
                break;
            }
            let (kind, long, name) = (token[3], u16::from_le_bytes([token[4], token[5]]), u16::from_le_bytes([token[6], token[7]]));
            math |= kind & MATH != 0;
            let made = match kind & !MATH {
                kind if kind < WORD => PLAIN[usize::from(kind)],
                CHARACTER => Token::CharLiteral(char::from_u32(name.into()).unwrap_or_default()),
                BYTE => Token::ByteLiteral(name as u8),
                kind => {
                    let name = usize::from(name);
                    let known = &mut names.0[name];
                    WORDS[usize::from(kind - WORD)](*known.get_or_insert_with(|| {
                        let from = if name == 0 { 0 } else { number(self.ends, name * 4 - 4) };
                        self.letters[from..number(self.ends, name * 4)].into()
                    }))
                }
            };
            out.push((made, Span::new(at + start, at + start + usize::from(long))));
        }
        math
    }
}

/// The tokens of `texts`, each with those the lexer makes of it, and whether a program is to have them as they are.
/// `math` says which names are math functions'.
pub fn made(texts: &[Read], math: &dyn Fn(&str) -> bool) -> Vec<u8> {
    let mut numbers: std::collections::BTreeMap<&str, usize> = Default::default();
    let mut names: Vec<&str> = Vec::new();
    let (mut files, mut tokens): (Vec<u8>, Vec<u8>) = Default::default();
    let mut signs: Vec<u8> = Vec::new();
    for Read { text, tokens: read, plain, signs: of_it } in texts {
        assert!(text.is_ascii() && text.len() < 1 << 24, "a library's text is plain letters, and not that long");
        let from = tokens.len() / SIZE;
        for (i, (token, at)) in read.iter().enumerate() {
            let mut named = |name: &Name| {
                let next = names.len();
                *numbers.entry(name.as_str()).or_insert_with(|| {
                    names.push(name.as_str());
                    next
                })
            };
            let (mut kind, name) = match token {
                Token::Identifier(name) => (WORD, named(name)),
                Token::StringLiteral(name) => (WORD + 1, named(name)),
                Token::NumberLiteral(name) => (WORD + 2, named(name)),
                Token::Label(name) => (WORD + 3, named(name)),
                Token::Directive(name) => (WORD + 4, named(name)),
                Token::CharLiteral(c) => (CHARACTER, *c as usize),
                Token::ByteLiteral(b) => (BYTE, usize::from(*b)),
                other => (PLAIN.iter().position(|t| t == other).unwrap_or_else(|| panic!("{other:?} in a library")) as u8, 0),
            };
            // (`x ** 2`, but not the type of a pointer to a pointer: `as **u8`, `p: **T`)
            let before = |n: usize| i.checked_sub(n).map(|i| read[i].0);
            let power = *token == Token::Star && before(1) == Some(Token::Star) && read[i - 1].1.end == at.start && !matches!(before(2), Some(Token::Colon)) && !matches!(before(2), Some(Token::Identifier(w)) if w == "as");
            if power || matches!(token, Token::Identifier(name) if math(name)) {
                kind |= MATH;
            }
            tokens.extend((at.start as u32 | u32::from(kind) << 24).to_le_bytes());
            tokens.extend(u16::try_from(at.end - at.start).expect("a short token").to_le_bytes());
            tokens.extend(u16::try_from(name).expect("few names").to_le_bytes());
        }
        files.extend(mark(text).to_le_bytes());
        let signs_from = signs.len() / SIGN;
        signs.extend(of_it.iter().flat_map(|(from, sign)| [*from as u32, *sign]).flat_map(u32::to_le_bytes));
        files.extend([from, tokens.len() / SIZE, usize::from(*plain), signs_from, signs.len() / SIGN].iter().flat_map(|n| (*n as u32).to_le_bytes()));
    }
    let mut made: Vec<u8> = [texts.len() as u32, names.len() as u32, (signs.len() / SIGN) as u32].iter().flat_map(|n| n.to_le_bytes()).collect();
    made.extend(files);
    made.extend(signs);
    let mut end = 0;
    for name in &names {
        end += name.len();
        made.extend((end as u32).to_le_bytes());
    }
    names.iter().for_each(|name| made.extend(name.as_bytes()));
    made.extend(tokens);
    // (what a program gets is what the lexer gives)
    let kept: &'static [u8] = Box::leak(made.clone().into_boxed_slice());
    for Read { text, tokens: read, .. } in texts {
        let mut again = Vec::new();
        Lexed::among(kept, text).expect("a library's tokens").put(0, text.len(), 0, &mut Names::default(), &mut again);
        assert!(again == *read, "a library's tokens come out as others");
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every library's tokens are there, found by its text, as the lexer makes them (which `made` sees to itself), and any
    /// part of them has the places it has in the text.
    #[test]
    fn the_libraries_tokens_are_as_their_texts() {
        let made: &'static [u8] = crate::frontend::preprocess::library_tokens().leak();
        assert!(number(made, 0) > 20 && number(made, 4) > 500);
        let text = include_str!("../sets.sf");
        let sets = Lexed::among(made, text).expect("the sets' tokens");
        assert!(Lexed::among(made, &text[1..]).is_none());
        // (from the second function on)
        let from = text.match_indices("\nfn ").nth(1).expect("two functions").0 + 1;
        let (mut all, mut part, at) = (Vec::new(), Vec::new(), 1000);
        sets.put(0, text.len(), at, &mut Names::default(), &mut all);
        sets.put(from, text.len(), at, &mut Names::default(), &mut part);
        assert!(!part.is_empty() && all.ends_with(&part) && part[0].1.start == at + from);
        for (token, at_text) in &all {
            if let Token::Identifier(name) = token {
                assert_eq!(&text[at_text.start - at..at_text.end - at], name.as_str());
            }
        }
    }
}
