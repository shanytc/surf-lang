//! C's tokens, as the preprocessor sees them: a whole file at once. Each word, number and text is kept once and known
//! by its number, so that comparing two is comparing numbers.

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
    /// each one's `hash`
    hashes: Vec<u32>,
    /// where each is found, by the first bits of its hash: several threads can look for words of their own share at once
    shares: [Share; SHARES],
    /// those there were before, which these are numbered on from
    under: Option<std::sync::Arc<Words>>,
    first: u32,
}

const SHARES: usize = 16;

/// Which share a word with hash `h` is in.
fn share(h: u32) -> usize {
    (h >> 28) as usize
}

/// Some of the words: a word is at the place its hash says, or the next free one after it: its hash and its number + 1 (0: free).
#[derive(Default)]
struct Share {
    places: Vec<(u32, u32)>,
    count: usize,
}

impl Share {
    /// The number of the word with hash `h` that `is` the one.
    fn found(&self, h: u32, is: impl Fn(u32) -> bool) -> Option<u32> {
        let last = self.places.len().wrapping_sub(1);
        let mut at = h as usize & last;
        while let Some(&(other, n)) = self.places.get(at)
            && n != 0
        {
            if other == h && is(n - 1) {
                return Some(n - 1);
            }
            at = (at + 1) & last;
        }
        None
    }

    fn put(&mut self, h: u32, id: u32) {
        if 2 * self.count >= self.places.len() {
            self.grow((4 * self.count).max(16));
        }
        self.count += 1;
        put(&mut self.places, h, id + 1);
    }

    /// Have at least `places`.
    fn grow(&mut self, places: usize) {
        let before = std::mem::replace(&mut self.places, vec![(0, 0); places.next_power_of_two()]);
        before.into_iter().filter(|(_, n)| *n != 0).for_each(|(h, n)| put(&mut self.places, h, n));
    }
}

fn put(places: &mut [(u32, u32)], h: u32, n: u32) {
    let last = places.len() - 1;
    let mut at = h as usize & last;
    while places[at].1 != 0 {
        at = (at + 1) & last;
    }
    places[at] = (h, n);
}

/// A number that's another for most other texts.
fn hash(text: &[u8]) -> u32 {
    let eight = |at: usize| u64::from_le_bytes(text[at..at + 8].try_into().expect("8 bytes"));
    let four = |at: usize| u64::from(u32::from_le_bytes(text[at..at + 4].try_into().expect("4 bytes")));
    let mix = |h: u64, part: u64| {
        let all = u128::from(h ^ part).wrapping_mul(0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835);
        all as u64 ^ (all >> 64) as u64
    };
    let n = text.len();
    let mut h = n as u64;
    let mut at = 0;
    while at + 8 < n {
        h = mix(h, eight(at));
        at += 8;
    }
    // (the last bytes, some of them looked at twice)
    let last = match n {
        8.. => eight(n - 8),
        4.. => four(0) | four(n - 4) << 32,
        1.. => u64::from(text[0]) | u64::from(text[n / 2]) << 8 | u64::from(text[n - 1]) << 16,
        0 => 0,
    };
    mix(h, last) as u32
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
        words.shares.iter_mut().for_each(|share| share.grow((1 << 15) / SHARES));
        for text in WORDS {
            words.id(text.as_bytes());
        }
        words
    }

    /// None yet, but for those of `under`.
    pub fn over(under: std::sync::Arc<Words>) -> Words {
        Words { first: under.len() as u32, under: Some(under), ..Words::default() }
    }

    /// Each one that isn't among those it's over, and its `hash`.
    pub fn own(self) -> Vec<(&'static [u8], u32)> {
        self.texts.into_iter().zip(self.hashes).collect()
    }

    /// The number of the word `text`, which stays where it is as long as the compiler runs.
    pub fn id(&mut self, text: &'static [u8]) -> u32 {
        self.hashed(text, hash(text))
    }

    /// The word's number, its `hash` being `h`.
    pub fn hashed(&mut self, text: &'static [u8], h: u32) -> u32 {
        if let Some(id) = self.found(text, h) {
            return id;
        }
        let id = self.texts.len() as u32;
        self.shares[share(h)].put(h, id);
        self.texts.push(text);
        self.hashes.push(h);
        self.first + id
    }

    fn found(&self, text: &[u8], h: u32) -> Option<u32> {
        if let Some(id) = self.under.as_ref().and_then(|under| under.found(text, h)) {
            return Some(id);
        }
        self.shares[share(h)].found(h, |id| self.texts[id as usize] == text).map(|id| self.first + id)
    }

    /// The numbers of each of the `pieces`' words among all of them: as if they had been found one after another, the first
    /// piece's first.
    fn numbers(&mut self, pieces: &[&Words]) -> Vec<Vec<u32>> {
        if crate::fast::threads(pieces.iter().map(|own| own.texts.len()).sum(), 2000) < 2 {
            return pieces.iter().map(|own| own.texts.iter().zip(&own.hashes).map(|(text, h)| self.hashed(text, *h)).collect()).collect();
        }
        /// What a share's thread found: the words that are new, by where each comes first (its piece, and its number there);
        /// and of each piece, its words that aren't the first: which one it is (a new one's place among those, after all there were)
        struct Found {
            new: Vec<(u32, u32)>,
            others: Vec<Vec<(u32, u32)>>,
        }
        let (texts, before) = (&self.texts, self.texts.len() as u32);
        let shares: Vec<std::sync::Mutex<&mut Share>> = self.shares.iter_mut().map(std::sync::Mutex::new).collect();
        let found = crate::fast::abreast(SHARES, |which| {
            let mut share = shares[which].lock().unwrap();
            let mut new: Vec<(u32, u32)> = Vec::new();
            let mut others = Vec::with_capacity(pieces.len());
            for (k, own) in pieces.iter().enumerate() {
                let mut its = Vec::new();
                for &(h, n) in own.shares[which].places.iter().filter(|(_, n)| *n != 0) {
                    let text = own.texts[n as usize - 1];
                    let same = |id: u32| match id.checked_sub(before) {
                        Some(new_one) => {
                            let (k, i) = new[new_one as usize];
                            pieces[k as usize].texts[i as usize] == text
                        }
                        None => texts[id as usize] == text,
                    };
                    match share.found(h, same) {
                        Some(id) => its.push((n - 1, id)),
                        None => {
                            share.put(h, before + new.len() as u32);
                            new.push((k as u32, n - 1));
                        }
                    }
                }
                others.push(its);
            }
            Found { new, others }
        });
        drop(shares);
        // (the new ones' numbers)
        const LATER: u32 = u32::MAX;
        let mut numbers: Vec<Vec<u32>> = pieces.iter().map(|own| vec![LATER; own.texts.len()]).collect();
        found.iter().flat_map(|f| &f.new).for_each(|(k, i)| numbers[*k as usize][*i as usize] = 0);
        for (own, numbers) in pieces.iter().zip(&mut numbers) {
            for (i, number) in numbers.iter_mut().enumerate().filter(|(_, number)| **number == 0) {
                *number = self.texts.len() as u32;
                self.texts.push(own.texts[i]);
                self.hashes.push(own.hashes[i]);
            }
        }
        let new: Vec<Vec<u32>> = found.iter().map(|f| f.new.iter().map(|(k, i)| numbers[*k as usize][*i as usize]).collect()).collect();
        for ((share, new), f) in self.shares.iter_mut().zip(&new).zip(&found) {
            let number = |id: u32| id.checked_sub(before).map_or(id, |at| new[at as usize]);
            if !new.is_empty() {
                share.places.iter_mut().filter(|(_, n)| *n > before).for_each(|(_, n)| *n = number(*n - 1) + 1);
            }
            for (its, numbers) in f.others.iter().zip(&mut numbers) {
                its.iter().for_each(|(i, id)| numbers[*i as usize] = number(*id));
            }
        }
        numbers
    }

    /// `id`, for a text made along the way.
    pub fn made(&mut self, text: Vec<u8>) -> u32 {
        match self.found(&text, hash(&text)) {
            Some(id) => id,
            None => self.id(Box::leak(text.into_boxed_slice())),
        }
    }

    pub fn bytes(&self, id: u32) -> &'static [u8] {
        match &self.under {
            Some(under) if id < self.first => under.bytes(id),
            _ => self.texts[(id - self.first) as usize],
        }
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
        self.first as usize + self.texts.len()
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

/// A file this long is looked through in pieces, by several threads.
const LONG: usize = 1 << 17;

/// The tokens of `s`, a file that starts at `base`. The last is an `End`.
pub fn lex(s: &'static [u8], base: u32, words: &mut Words) -> Vec<Tok> {
    let start = (if s.starts_with(b"\xEF\xBB\xBF") { 3 } else { 0 }, LINE);
    let pieces = crate::fast::threads(s.len(), LONG);
    let mut out;
    if pieces < 2 {
        out = Vec::with_capacity(s.len() / 5 + 16);
        part(s, start, s.len(), base, words, &mut out);
    } else {
        out = in_pieces(s, start, base, words, pieces);
    }
    out.push(Tok { at: base + s.len() as u32, v: 0, k: K::End, flags: LINE });
    out
}

/// `lex` of a long file, all but the last token, in so many `pieces`: each thread numbers the words it finds by itself, and
/// then they're numbered as if they had been found one after another.
fn in_pieces(s: &'static [u8], start: (usize, u8), base: u32, words: &mut Words, pieces: usize) -> Vec<Tok> {
    // (each starts on a new line, after a function's or a struct's last if there's one near: hardly ever in the middle of a
    // comment)
    let mut cuts = vec![start.0];
    for k in 1..pieces {
        let from = (s.len() / pieces * k).max(cuts[k - 1]);
        let near = &s[from..s.len().min(from + LONG)];
        let line = |at: usize| near[at..].iter().position(|b| *b == b'\n').map(|more| at + more + 1);
        let found = near.windows(3).position(|w| matches!(w, b"\n}\n" | b"\n}\r" | b"\n};")).and_then(|at| line(at + 1)).or_else(|| line(0));
        cuts.push(found.map_or(s.len(), |at| from + at));
    }
    cuts.push(s.len());
    let read = |k: usize, from: (usize, u8)| {
        let (mut words, mut out) = (Words::default(), Vec::with_capacity((cuts[k + 1] - cuts[k]) / 5 + 16));
        let end = part(s, from, cuts[k + 1], base, &mut words, &mut out);
        (words, out, end)
    };
    let mut made = crate::fast::abreast(pieces, |k| read(k, if k == 0 { start } else { (cuts[k], LINE) }));
    for k in 1..pieces {
        // (one that started in the middle of something after all)
        let before = made[k - 1].2;
        if before != (cuts[k], LINE) {
            made[k] = read(k, before);
            crate::fast::done(&format!("C: . again {k}"));
        }
    }
    // (each piece's numbers of words, in all of them)
    let numbers = words.numbers(&made.iter().map(|(own, ..)| own).collect::<Vec<_>>());
    let count = made.iter().map(|(_, out, _)| out.len()).sum();
    let mut all: Vec<Tok> = Vec::with_capacity(count + 1);
    let mut room = &mut all.spare_capacity_mut()[..count];
    let mut places = Vec::with_capacity(pieces);
    for (_, out, _) in &made {
        let (own, rest) = room.split_at_mut(out.len());
        places.push(std::sync::Mutex::new(own));
        room = rest;
    }
    crate::fast::abreast(pieces, |k| {
        let mut own = places[k].lock().unwrap();
        for (place, t) in own.iter_mut().zip(&made[k].1) {
            let v = if matches!(t.k, K::Punct | K::End) { t.v } else { numbers[k][t.v as usize] };
            place.write(Tok { v, ..*t });
        }
    });
    drop(places);
    // SAFETY: each of the `count` places was written just now: the pieces' are all of them, one after another.
    unsafe { all.set_len(count) };
    crate::fast::given_back(made);
    all
}

/// The tokens of `s` from `i` on (`flags`: what's known of the next), each that starts before `stop`, into `out`. Gives where
/// the next starts, or what's between them, and its `flags`.
fn part(s: &'static [u8], (mut i, mut flags): (usize, u8), stop: usize, base: u32, words: &mut Words, out: &mut Vec<Tok>) -> (usize, u8) {
    let at = |j: usize| s.get(j).copied().unwrap_or(0);
    while i < stop {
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
    (i, flags)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A file looked through in pieces has the tokens it has in one, each word by the same number: where a piece starts in the
    /// middle of a comment or a text too, and whatever ends its lines.
    #[test]
    fn in_pieces_as_in_one() {
        let functions = (0..60).map(|n| {
            let odd = match n % 4 {
                0 => "/* a\n}\nb \"\n}\n */",
                1 => "\"text \\\n}\\\n\" '\\'' \"/*\"",
                2 => "// a\\\n}\\\nb\n",
                _ => "x##y 0x1F.8p3 ... -> >>= ?:",
            };
            format!("#define A{n} B{}\nint f{n}(int x)\n{{\n    return {odd} + w{};\n}}\n", n / 2, n % 9)
        });
        let text: String = functions.collect();
        for text in [text.replace('\n', "\r\n"), text] {
            let s: &'static [u8] = Box::leak(text.into_boxed_str()).as_bytes();
            let (mut words, mut one) = (Words::new(), Vec::new());
            part(s, (0, LINE), s.len(), 7, &mut words, &mut one);
            for pieces in 2..24 {
                let mut words_then = Words::new();
                let many = in_pieces(s, (0, LINE), 7, &mut words_then, pieces);
                let of = |t: &Tok| (t.at, t.v, t.k, t.flags);
                assert!(one.iter().map(of).eq(many.iter().map(of)), "{pieces} pieces");
                assert!(words.texts == words_then.texts, "{pieces} pieces: the words");
            }
        }
    }
}
