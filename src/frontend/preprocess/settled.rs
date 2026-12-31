//! The passes that write the other languages' spellings Surf's way have nothing to do in Surf's own libraries, which are
//! written its way: they'd only find that a list is made in one of their functions, or that there may be a tuple in it. That's
//! found once, as Surf itself is built (`signs_in`), and kept with the libraries' tokens (see `libraries::lexed`). So the
//! passes run on the program's own tokens, `Pre::out`, with those of the libraries apart from them, in `Pre::theirs`: a
//! program of two hundred tokens may have ten thousand of theirs.

use super::*;
use crate::frontend::{algorithms, generics, orders, tuples};

/// What the passes would find in a library's function: each a bit.
pub const COMPLEX_NUMBERS: u32 = 1;
pub const SET: u32 = 1 << 1;
pub const TUPLE: u32 = 1 << 2;
pub const LIST: u32 = 1 << 3;
pub const ARRAY: u32 = 1 << 4;
/// (a method of an array's that makes a list)
pub const ARRAY_TO_LIST: u32 = 1 << 5;
pub const LIST_OF_TEXTS: u32 = 1 << 6;

/// Which of the passes each library is there for already (see `preprocess`): it's added after those of its number.
const AFTER: [(&str, u32); 24] = [
    ("bits.sf", 0), ("random.sf", 0), ("orders.sf", 1), ("ordering.sf", 1), ("result.sf", 2), ("search.sf", 3), ("ranges.sf", 3), ("vectors.sf", 4),
    ("heap.sf", 5), ("deque.sf", 6), ("args.sf", 7), ("clongs.sf", 8), ("matrix.sf", 9), ("threads.sf", 10), ("complex.sf", 11), ("bignum.sf", 12),
    ("decimal.sf", 12), ("fraction.sf", 12), ("maps.sf", 14), ("sets.sf", 15), ("tuples.sf", 16), ("lists.sf", 17), ("texts.sf", 17), ("arrays.sf", 17),
];

/// What the passes find in the functions of library `file`, whose tokens are `tokens`, and in what's between them: from which
/// character of its text on, and what (see `COMPLEX_NUMBERS` and the others). A library that one of them would change, or
/// find something else in, isn't one the program's own can do without: Surf isn't built with it so.
pub(super) fn signs_in(file: &str, tokens: &[Tok]) -> Vec<(usize, u32)> {
    let after = AFTER.iter().find(|(f, _)| *f == file).expect("a library's place among the passes").1;
    // (its functions, and what's before each and after the last)
    let mut starts = vec![0];
    crate::frontend::libraries::functions_in(file).for_each(|(from, to, _)| starts.extend([from, to]));
    starts.sort_unstable();
    starts.dedup();
    let mut signs = Vec::new();
    for (n, from) in starts.iter().enumerate() {
        let to = starts.get(n + 1).copied().unwrap_or(usize::MAX);
        let part: Vec<Tok> = tokens.iter().filter(|(_, at)| (*from..to).contains(&at.start)).cloned().collect();
        if !part.is_empty() {
            signs.push((*from, signs_of(file, after, part)));
        }
    }
    signs
}

fn signs_of(file: &str, after: u32, mut tokens: Vec<Tok>) -> u32 {
    let mut signs = 0;
    let imports = Default::default();
    let mut pass = |n: u32, kinds: u32, sign: Option<u32>, what: &str, pass: &mut dyn FnMut(&mut Vec<Tok>) -> bool| {
        if n <= after || kinds != 0 && kinds_in(&tokens) & kinds == 0 {
            return;
        }
        let before = tokens.clone();
        let found = pass(&mut tokens);
        assert!(before == tokens, "{file}: the pass for {what} changes `{}`: written as it would, it needn't be run", said(&before, &tokens));
        match sign {
            Some(sign) if found => signs |= sign,
            _ => assert!(!found, "{file}: {what} in a library, which its signs don't have (see `settled`)"),
        }
    };
    pass(1, ORDERED, None, "orders", &mut |t| {
        let needs = orders::orders(t, &imports);
        needs.compares || needs.ordering || needs.ranges
    });
    pass(2, SEARCHES, None, "searches", &mut |t| algorithms::searches(t, &imports) != (false, false));
    pass(2, RESULTS, None, "a `Result`", &mut |t| algorithms::uses_result(t));
    pass(3, STD, None, "C++'s `std::`", &mut |t| {
        algorithms::std_written(t);
        algorithms::ranges(t)
    });
    pass(4, STD, None, "C++'s vectors", &mut |t| algorithms::vectors(t));
    pass(5, HEAPS, None, "heaps", &mut |t| algorithms::heaps(t, &imports));
    pass(6, QUEUES, None, "queues", &mut |t| algorithms::queues(t, &imports));
    pass(6, 0, None, "a queue with a most", &mut |t| t.iter().any(|(t, _)| bounds(t)));
    pass(7, 0, None, "numpy", &mut |t| {
        let mut errors = Vec::new();
        numpy_spellings(t, &[], &[], &mut errors);
        !errors.is_empty()
    });
    pass(7, 0, None, "arguments", &mut argument_spellings);
    pass(8, 0, None, "C's long numbers", &mut |t| t.iter().any(|(t, _)| c_long(t)));
    pass(9, MATRICES, None, "matrices", &mut |t| t.iter().any(|(t, _)| is_word(t, "Matrix") || is_word(t, "Vector")));
    pass(10, CHANNELS, None, "channels", &mut channel_spellings);
    pass(10, PARALLEL, None, "loops on threads", &mut parallel_spellings);
    pass(10, THREADING, None, "threads", &mut thread_spellings);
    pass(11, COMPLEXES, Some(COMPLEX_NUMBERS), "complex numbers", &mut complex_spellings);
    pass(12, DECIMALS, None, "decimals", &mut decimal_spellings);
    pass(12, FRACTIONS, None, "fractions", &mut fraction_spellings);
    pass(12, BIGNUMS, None, "big numbers", &mut |t| bignum_spellings(t, false));
    pass(12, 0, None, "Go's big numbers", &mut |t| bignum_spellings(t, true));
    pass(13, 0, None, "strings, methods' names, packages, Python's words", &mut |t| {
        cpp_strings(t);
        java_method_references(t);
        go_packages(t);
        !python_keywords(t).is_empty()
    });
    pass(14, MAPPING, None, "a `Map` of its own", &mut |t| declares(t, |w| w == "Map"));
    pass(14, MAPPING | BRACES, None, "maps", &mut |t| map_spellings(t, true));
    pass(15, SETTING | STD | BRACES, Some(SET), "sets", &mut set_spellings);
    pass(16, TUPLE_NAMES, None, "a tuple's type of its own", &mut |t| declares(t, tuple_name));
    pass(16, TUPLED | STD, None, "tuples", &mut |t| {
        tuple_spellings(t);
        false
    });
    pass(16, 0, Some(TUPLE), "tuples", &mut |t| tuples::may_tuple(t) || t.iter().any(|(t, _)| matches!(t, Token::Identifier(w) if tuple_name(w))));
    pass(17, 0, None, "a list or range of its own", &mut |t| declares(t, |w| w == "List") || generics::own_range(t));
    pass(17, 0, None, "new lists", &mut |t| {
        *t = generics::list_spellings(std::mem::take(t), true).0;
        false
    });
    pass(17, 0, Some(LIST), "lists", &mut |t| generics::list_spellings(t.clone(), false).1);
    // (one that calls an array's function by its name too, `array_sort` in C++'s `sort`)
    let of_arrays = |t: &Token| matches!(t, Token::Identifier(w) if w.starts_with("array_") && crate::frontend::libraries::functions_in("arrays.sf").any(|(.., name)| name == w.as_str()));
    pass(17, 0, Some(ARRAY), "arrays", &mut |t| may_use_arrays(t).0 || t.iter().any(|(t, _)| of_arrays(t)));
    pass(17, 0, Some(ARRAY_TO_LIST), "arrays made lists", &mut |t| may_use_arrays(t).1);
    pass(17, 0, Some(LIST_OF_TEXTS), "lists of texts", &mut |t| lists_texts(t));
    signs
}

/// The first few tokens that differ between `one` and `other`, for a message.
fn said(one: &[Tok], other: &[Tok]) -> String {
    let at = one.iter().zip(other).position(|(a, b)| a != b).unwrap_or(one.len().min(other.len()));
    let few = |all: &[Tok]| all.iter().skip(at.saturating_sub(3)).take(10).map(|(t, _)| format!("{t:?}")).collect::<Vec<_>>().join(" ");
    format!("{} -> {}", few(one), few(other))
}
