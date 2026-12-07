//! Strings: what the language knows about them besides their operators.
//!
//! A string is counted, never changes, and is indexed by character (see `strings.sf`, the part of
//! the runtime that does the work, and `lower.rs`, which turns each operation into a call of it).
//! This is the table of their methods, by every name the languages Surf mixes give them
//! (`s.upper()`, `s.to_uppercase()`, `s.toUpperCase()`), and of a character's.

use super::types::Ty;

/// What a method takes after the string itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    /// text: a string, or a character (which becomes a string of it)
    Text,
    Number,
    /// a character, or a string (its first character): what to fill with
    Fill,
}

/// What a method gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gives {
    Str,
    Int,
    Bool,
    Char,
    Float,
    /// the string's bytes, for C: a `*u8`
    Bytes,
}

impl Gives {
    pub fn ty(self) -> Ty {
        match self {
            Gives::Str => Ty::Str,
            Gives::Int => Ty::Int,
            Gives::Bool => Ty::Bool,
            Gives::Char => Ty::Char,
            Gives::Float => Ty::Float,
            Gives::Bytes => Ty::ptr_to(Ty::U8),
        }
    }
}

/// A method of strings (or of characters): the runtime function it calls with the value, the
/// arguments written (the last `optional` of them may be left out, and are then `defaults`),
/// and then `extra`; with `at`, also where the call is written (for the error if it fails).
#[derive(Debug, Clone, Copy)]
pub struct TextMethod {
    pub function: &'static str,
    pub takes: &'static [Takes],
    pub optional: usize,
    pub defaults: &'static [i64],
    pub extra: &'static [i64],
    pub gives: Gives,
    pub at: bool,
}

const fn method(function: &'static str, takes: &'static [Takes], extra: &'static [i64], gives: Gives) -> TextMethod {
    TextMethod { function, takes, optional: 0, defaults: &[], extra, gives, at: false }
}

/// The end of a part that goes to the string's end (`s[2:]`, `s.slice(2)`).
pub const TO_THE_END: i64 = i32::MAX as i64;
/// A blank: what `ljust` and the like fill with unless told.
const BLANK: i64 = 32;

/// The function that gives a string itself, held once more (`s.to_string()`, `s.chars()`).
pub const RETAIN: &str = "__sf_str_retain";

/// The method `name` of a string, if it has one.
pub fn string_method(name: &str) -> Option<TextMethod> {
    use Gives::*;
    use Takes::*;
    Some(match name {
        "len" | "length" | "size" => method("__sf_str_len", &[], &[], Int),
        "is_empty" | "isEmpty" => method("__sf_str_empty", &[], &[], Bool),
        "byte_len" | "byte_length" => method("__sf_str_size", &[], &[], Int),
        "upper" | "to_uppercase" | "toUpperCase" | "to_upper" | "to_ascii_uppercase" => method("__sf_str_case", &[], &[1], Str),
        "lower" | "to_lowercase" | "toLowerCase" | "to_lower" | "to_ascii_lowercase" => method("__sf_str_case", &[], &[2], Str),
        "capitalize" => method("__sf_str_case", &[], &[3], Str),
        "title" => method("__sf_str_case", &[], &[4], Str),
        "swapcase" => method("__sf_str_case", &[], &[5], Str),
        "trim" | "strip" => method("__sf_str_trim", &[], &[3], Str),
        "trim_start" | "trim_left" | "lstrip" | "trimStart" | "trimLeft" => method("__sf_str_trim", &[], &[1], Str),
        "trim_end" | "trim_right" | "rstrip" | "trimEnd" | "trimRight" => method("__sf_str_trim", &[], &[2], Str),
        "find" | "index" | "index_of" | "indexOf" => method("__sf_str_find", &[Text], &[], Int),
        "rfind" | "rindex" | "last_index_of" | "lastIndexOf" => method("__sf_str_rfind", &[Text], &[], Int),
        "contains" | "includes" => method("__sf_str_contains", &[Text], &[], Bool),
        "starts_with" | "startswith" | "startsWith" => method("__sf_str_starts", &[Text], &[], Bool),
        "ends_with" | "endswith" | "endsWith" => method("__sf_str_ends", &[Text], &[], Bool),
        "count" | "matches" => method("__sf_str_count", &[Text], &[], Int),
        "replace" | "replace_all" | "replaceAll" => method("__sf_str_replace", &[Text, Text], &[], Str),
        "concat" => method("__sf_str_add", &[Text], &[], Str),
        "repeat" => method("__sf_str_repeat", &[Number], &[], Str),
        "reverse" | "reversed" => method("__sf_str_reverse", &[], &[], Str),
        "slice" => TextMethod { optional: 1, defaults: &[TO_THE_END], ..method("__sf_str_slice", &[Number, Number], &[], Str) },
        "substring" => TextMethod { optional: 1, defaults: &[TO_THE_END], ..method("__sf_str_substring", &[Number, Number], &[], Str) },
        "at" | "char_at" | "charAt" => TextMethod { at: true, ..method("__sf_str_at", &[Number], &[], Char) },
        "rjust" | "padStart" | "pad_start" => TextMethod { optional: 1, defaults: &[BLANK], ..method("__sf_str_pad", &[Number, Fill], &[1], Str) },
        "ljust" | "padEnd" | "pad_end" => TextMethod { optional: 1, defaults: &[BLANK], ..method("__sf_str_pad", &[Number, Fill], &[2], Str) },
        "center" => TextMethod { optional: 1, defaults: &[BLANK], ..method("__sf_str_pad", &[Number, Fill], &[3], Str) },
        "zfill" => method("__sf_str_zfill", &[Number], &[], Str),
        "isdigit" | "isdecimal" | "isnumeric" => method("__sf_str_is", &[], &[1], Bool),
        "isalpha" => method("__sf_str_is", &[], &[2], Bool),
        "isspace" => method("__sf_str_is", &[], &[3], Bool),
        "isalnum" => method("__sf_str_is", &[], &[4], Bool),
        "isupper" => method("__sf_str_is", &[], &[5], Bool),
        "islower" => method("__sf_str_is", &[], &[6], Bool),
        "equals" | "eq" => method("__sf_str_eq", &[Text], &[], Bool),
        "cmp" | "compareTo" | "compare_to" | "localeCompare" => method("__sf_str_cmp", &[Text], &[], Int),
        "to_string" | "toString" | "to_owned" | "clone" | "chars" => method(RETAIN, &[], &[], Str),
        "parse" | "parse_int" | "to_int" | "toInt" => TextMethod { at: true, ..method("__sf_str_to_int", &[], &[], Int) },
        "parse_float" | "to_float" | "toFloat" => TextMethod { at: true, ..method("__sf_str_to_float", &[], &[], Float) },
        "bytes" | "as_bytes" | "as_ptr" | "c_str" => method("__sf_str_text", &[], &[], Bytes),
        _ => return None,
    })
}

/// The method `name` of a character, if it has one.
pub fn char_method(name: &str) -> Option<TextMethod> {
    use Gives::*;
    Some(match name {
        "isdigit" | "is_digit" | "is_ascii_digit" | "is_numeric" | "isnumeric" => method("__sf_char_is", &[], &[1], Bool),
        "isalpha" | "is_alphabetic" | "is_ascii_alphabetic" => method("__sf_char_is", &[], &[2], Bool),
        "isspace" | "is_whitespace" | "is_ascii_whitespace" => method("__sf_char_is", &[], &[3], Bool),
        "isalnum" | "is_alphanumeric" | "is_ascii_alphanumeric" => method("__sf_char_is", &[], &[4], Bool),
        "isupper" | "is_uppercase" | "is_ascii_uppercase" => method("__sf_char_is", &[], &[5], Bool),
        "islower" | "is_lowercase" | "is_ascii_lowercase" => method("__sf_char_is", &[], &[6], Bool),
        "upper" | "to_uppercase" | "to_ascii_uppercase" | "toUpperCase" => method("__sf_char_upper", &[], &[], Char),
        "lower" | "to_lowercase" | "to_ascii_lowercase" | "toLowerCase" => method("__sf_char_lower", &[], &[], Char),
        "to_string" | "toString" => method("__sf_str_of_char", &[], &[], Str),
        _ => return None,
    })
}

/// What `n.to_string()` is written as for a number or a bool: not a function of the runtime, but
/// the value shown as `str(n)` shows it.
pub const TO_STRING: &str = "__sf_to_string";

/// The method `name` of a value of type `ty`, if it's a string or a character with one; any
/// number and a bool have `to_string()`.
pub fn text_method(ty: &Ty, name: &str) -> Option<TextMethod> {
    match ty {
        Ty::Str => string_method(name),
        Ty::Char => char_method(name),
        t if (t.is_number() || *t == Ty::Bool) && matches!(name, "to_string" | "toString") => Some(method(TO_STRING, &[], &[], Gives::Str)),
        _ => None,
    }
}

/// Every name a string's method has (for "did you mean").
pub const STRING_METHODS: &[&str] = &[
    "len", "length", "is_empty", "upper", "lower", "to_uppercase", "to_lowercase", "toUpperCase", "toLowerCase", "capitalize", "title", "swapcase", "trim", "strip",
    "trim_start", "trim_end", "lstrip", "rstrip", "trimStart", "trimEnd", "find", "index_of", "indexOf", "rfind", "lastIndexOf", "contains", "includes", "starts_with",
    "startswith", "startsWith", "ends_with", "endswith", "endsWith", "count", "replace", "replaceAll", "concat", "repeat", "reverse", "slice", "substring", "at", "charAt",
    "rjust", "ljust", "center", "padStart", "padEnd", "zfill", "isdigit", "isalpha", "isspace", "isalnum", "isupper", "islower", "equals", "compareTo", "to_string",
    "toString", "chars", "parse", "to_int", "to_float", "parse_float", "bytes", "as_bytes", "c_str",
];

/// Methods that wait for lists (roadmap): named in the error, so it says more than "no method".
pub fn waits_for_lists(name: &str) -> bool {
    matches!(name, "split" | "lines" | "splitlines" | "split_whitespace" | "join" | "partition" | "rsplit")
}

/// The functions that read a line the user types: Python's `input`, JavaScript's `prompt`, and
/// `read_line` (each with or without text to show first).
pub fn reads_a_line(name: &str) -> bool {
    matches!(name, "input" | "prompt" | "read_line" | "readline")
}

/// The function a string put together from pieces is written as by the parser: `f"..."`,
/// `format!(...)`, `"...".format(...)` and JavaScript's backtick strings are all
/// `__sf_format("template", values...)`.
pub const FORMAT: &str = "__sf_format";
