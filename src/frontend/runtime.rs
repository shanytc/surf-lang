//! The runtime: functions written in Sulfur that compiled programs use, added to every program
//! (`Parser::parse_program`) and emitted only when something calls them.
//!
//! Their names start with `__sf_`, which programs can't use.

use crate::backend::{Os, Target};

/// The prefix of the runtime's names.
pub const PREFIX: &str = "__sf_";

/// Prints `error: division by zero at <where>` and ends the program with exit code 1.
pub const DIVISION_BY_ZERO: &str = "__sf_division_by_zero";

/// Writes a float as text (Python's shortest, or a C format) into a buffer and returns it.
pub const FLOAT_TEXT: &str = "__sf_float_text";

/// The runtime function that stands in for function `name` on `target` when the program has
/// none by that name: `fabs` is also an x87 instruction's name, which MASM and FASM won't take as
/// a symbol; Windows' C runtime has no `trunc`, and its `_write` and `_hypot` can't be imported by
/// GoLink on 32-bit (it drops the underscore); `round` is Python's (halves to even, giving an int).
pub fn stand_in(name: &str, target: Target) -> Option<&'static str> {
    match name {
        "fabs" => Some("__sf_fabs"),
        "trunc" => Some("__sf_trunc"),
        "round" => Some("__sf_round_even"),
        "hypot" => Some("__sf_hypot"),
        "write" if target.os == Os::Windows => Some("__sf_write_windows"),
        _ => None,
    }
}

/// Python's built-ins whose result has their arguments' type: `abs`, `min` and `max` work on
/// ints and on floats. `abs(-2)` is the runtime's `__sf_abs_int`, `abs(-2.5)` its `__sf_fabs`.
pub fn typed_builtin(name: &str) -> bool {
    matches!(name, "abs" | "min" | "max")
}

/// The runtime function for typed built-in `name` (see `typed_builtin`) on ints or floats.
pub fn typed_builtin_for(name: &str, float: bool) -> &'static str {
    match (name, float) {
        ("abs", false) => "__sf_abs_int",
        ("abs", true) => "__sf_fabs",
        ("min", false) => "__sf_min_int",
        ("min", true) => "__sf_min_float",
        ("max", false) => "__sf_max_int",
        _ => "__sf_max_float",
    }
}

/// How many values the built-ins and C's math functions take: `(at least, at most)`.
pub fn builtin_arity(name: &str) -> Option<(usize, usize)> {
    Some(match name {
        "abs" | "round" | "trunc" => (1, 1),
        "min" | "max" => (2, usize::MAX),
        _ => {
            let signature = super::types::c_double_function(name)?;
            (signature.len(), signature.len())
        }
    })
}

/// Whether `name` belongs to the runtime.
pub fn is_runtime(name: &str) -> bool {
    name.starts_with(PREFIX)
}

/// The runtime's source.
pub const SOURCE: &str = include_str!("runtime.sf");
