//! What's asked of a number's bits, by the names other languages have for it, made calls of `bits.sf`'s functions: C's
//! `__builtin_popcount(x)`, C++'s `std::countl_zero(x)`, Java's `Integer.bitCount(x)`, C#'s
//! `BitOperations.Log2(x)`, Go's `bits.Len32(x)`, JavaScript's `Math.clz32(x)`. Rust's `x.leading_zeros()` and Python's
//! `x.bit_length()` are found by what `x` is (`__sf_number_...`, see `Parser::generic_calls`).

use crate::frontend::names::Name;
use super::algorithms::{Tok, call, declares, is, values, word};
use super::token::Token;

/// The methods of numbers there are functions for.
const METHODS: [&str; 15] = [
    "leading_zeros", "trailing_zeros", "count_ones", "count_zeros", "leading_ones", "trailing_ones", "bit_length", "bit_count", "ilog2", "is_power_of_two",
    "next_power_of_two", "rotate_left", "rotate_right", "swap_bytes", "reverse_bits",
];

/// The function for `name` of `of` (`Integer`, `bits`, ...; none: a C name), and the type its number is made first.
fn function(of: Option<&str>, name: &str) -> Option<(&'static str, Option<&'static str>)> {
    let Some(of) = of else {
        let (name, ty) = if let Some(name) = name.strip_suffix("ll") { (name, "u64") } else { (name, "u32") };
        return Some((
            match name {
                "__builtin_clz" => "__sf_number_leading_zeros",
                "__builtin_ctz" => "__sf_number_trailing_zeros",
                "__builtin_popcount" => "__sf_number_count_ones",
                "__lzcnt" => "__sf_number_leading_zeros",
                "__popcnt" => "__sf_number_count_ones",
                "__lzcnt64" => return Some(("__sf_number_leading_zeros", Some("u64"))),
                "__popcnt64" => return Some(("__sf_number_count_ones", Some("u64"))),
                "__builtin_bswap16" | "_byteswap_ushort" => return Some(("__sf_number_swap_bytes", Some("u16"))),
                "__builtin_bswap32" | "_byteswap_ulong" => "__sf_number_swap_bytes",
                "__builtin_bswap64" | "_byteswap_uint64" => return Some(("__sf_number_swap_bytes", Some("u64"))),
                "_rotl" | "__builtin_rotateleft32" => "__sf_number_rotate_left",
                "_rotr" | "__builtin_rotateright32" => "__sf_number_rotate_right",
                "_rotl64" | "__builtin_rotateleft64" => return Some(("__sf_number_rotate_left", Some("u64"))),
                "_rotr64" | "__builtin_rotateright64" => return Some(("__sf_number_rotate_right", Some("u64"))),
                _ => return None,
            },
            Some(ty),
        ));
    };
    Some(match (of, name) {
        ("std", "popcount") => ("__sf_number_count_ones", None),
        ("std", "countl_zero") => ("__sf_number_leading_zeros", None),
        ("std", "countr_zero") => ("__sf_number_trailing_zeros", None),
        ("std", "countl_one") => ("__sf_number_leading_ones", None),
        ("std", "countr_one") => ("__sf_number_trailing_ones", None),
        ("std", "bit_width") => ("__sf_number_width", None),
        ("std", "bit_ceil") => ("__sf_number_next_power_of_two", None),
        ("std", "bit_floor") => ("__sf_number_floor", None),
        ("std", "has_single_bit") => ("__sf_number_is_power_of_two", None),
        ("std", "rotl") => ("__sf_number_rotate_left", None),
        ("std", "rotr") => ("__sf_number_rotate_right", None),
        ("std", "byteswap") => ("__sf_number_swap_bytes", None),
        ("Math", "clz32") => ("__sf_number_leading_zeros", Some("u32")),
        ("Integer" | "Long", _) => {
            let function = match name {
                "bitCount" => "__sf_number_count_ones",
                "numberOfLeadingZeros" => "__sf_number_leading_zeros",
                "numberOfTrailingZeros" => "__sf_number_trailing_zeros",
                "highestOneBit" => "__sf_number_floor",
                "lowestOneBit" => "__sf_number_lowest",
                "rotateLeft" => "__sf_number_rotate_left",
                "rotateRight" => "__sf_number_rotate_right",
                "reverse" => "__sf_number_reverse_bits",
                "reverseBytes" => "__sf_number_swap_bytes",
                _ => return None,
            };
            (function, Some(if of == "Long" { "i64" } else { "int" }))
        }
        ("BitOperations", _) => (
            match name {
                "PopCount" => "__sf_number_count_ones",
                "LeadingZeroCount" => "__sf_number_leading_zeros",
                "TrailingZeroCount" => "__sf_number_trailing_zeros",
                "Log2" => "__sf_number_ilog2",
                "IsPow2" => "__sf_number_is_power_of_two",
                "RoundUpToPowerOf2" => "__sf_number_next_power_of_two",
                "RotateLeft" => "__sf_number_rotate_left",
                "RotateRight" => "__sf_number_rotate_right",
                _ => return None,
            },
            None,
        ),
        ("bits", _) => {
            let digits = name.trim_end_matches(|c: char| c.is_ascii_digit());
            let ty = match &name[digits.len()..] {
                "" | "64" => "u64",
                "32" => "u32",
                "16" => "u16",
                "8" => "u8",
                _ => return None,
            };
            let function = match digits {
                "OnesCount" => "__sf_number_count_ones",
                "LeadingZeros" => "__sf_number_leading_zeros",
                "TrailingZeros" => "__sf_number_trailing_zeros",
                "Len" => "__sf_number_width",
                "RotateLeft" => "__sf_number_rotate_left",
                "Reverse" => "__sf_number_reverse_bits",
                "ReverseBytes" => "__sf_number_swap_bytes",
                _ => return None,
            };
            (function, Some(ty))
        }
        _ => return None,
    })
}

/// The words that say a program may ask something of a number's bits.
pub fn asks(word: &str) -> bool {
    METHODS.contains(&word)
        || word.starts_with("__builtin_")
        || matches!(
            word,
            "popcount" | "countl_zero" | "countr_zero" | "countl_one" | "countr_one" | "bit_width" | "bit_ceil" | "bit_floor" | "has_single_bit" | "rotl" | "rotr"
                | "byteswap" | "clz32" | "bitCount" | "numberOfLeadingZeros" | "numberOfTrailingZeros" | "highestOneBit" | "lowestOneBit" | "rotateLeft"
                | "rotateRight" | "reverse" | "reverseBytes" | "BitOperations" | "bits" | "__lzcnt" | "__lzcnt64" | "__popcnt" | "__popcnt64" | "_rotl" | "_rotr"
                | "_rotl64" | "_rotr64" | "_byteswap_ushort" | "_byteswap_ulong" | "_byteswap_uint64"
        )
}

/// Those calls in `tokens` made Surf's. Whether there are any, or of the methods that are Surf's already.
pub fn bits(tokens: &mut Vec<Tok>) -> bool {
    let own: Vec<Name> = tokens.windows(2).filter(|w| declares(&w[0].0)).filter_map(|w| word(w, 1).map(str::to_string)).map(Name::from).collect();
    let mut any = false;
    let mut i = 0;
    while i < tokens.len() {
        let after = i > 0 && matches!(tokens[i - 1].0, Token::Dot | Token::ColonColon);
        let Some(name) = word(tokens, i) else {
            i += 1;
            continue;
        };
        if after {
            any |= is(tokens, i + 1, &Token::LParen) && METHODS.contains(&name) && !own.iter().any(|o| o == name);
            i += 1;
            continue;
        }
        // (`std::popcount(x)`, `Integer.bitCount(x)`, `__builtin_clz(x)`)
        let found = match tokens.get(i + 1).map(|(t, _)| t) {
            Some(Token::Dot | Token::ColonColon) if is(tokens, i + 3, &Token::LParen) => word(tokens, i + 2).and_then(|f| function(Some(name), f)).map(|f| (f, i + 3)),
            Some(Token::LParen) if name.starts_with('_') && !own.iter().any(|o| o == name) => function(None, name).map(|f| (f, i + 1)),
            _ => None,
        };
        if let Some(((function, ty), open)) = found
            && let Some((mut given, close)) = values(tokens, open)
            && !given.is_empty()
        {
            let at = tokens[i].1;
            // (the number made one of the type the name says)
            if let Some(ty) = ty {
                let mut first = vec![(Token::LParen, at), (Token::LParen, at)];
                first.append(&mut given[0]);
                first.extend([(Token::RParen, at), (Token::Identifier(("as").into()), at), (Token::Identifier(ty.into()), at), (Token::RParen, at)]);
                given[0] = first;
            }
            let made = call(function, &given, at, tokens[close].1);
            tokens.splice(i..=close, made);
            any = true;
        }
        i += 1;
    }
    any
}
