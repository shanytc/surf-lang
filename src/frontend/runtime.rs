//! The runtime: functions written in Surf that compiled programs use, added to every program
//! (`Parser::parse_program`) and emitted only when something calls them.
//!
//! Their names start with `__sf_`, which programs can't use.

use super::{Expr, Literal, Part, Token};
use crate::backend::{Cpu, Os, Target};

/// The prefix of the runtime's names.
pub const PREFIX: &str = "__sf_";

/// Prints `error: division by zero at <where>` and ends the program with exit code 1.
pub const DIVISION_BY_ZERO: &str = "__sf_division_by_zero";
/// `__sf_null_used(at)`: stops the program with `error: null pointer used at <at>`.
pub const NULL_USED: &str = "__sf_null_used";
/// The runtime function that reports an index out of range and stops the program.
pub const OUT_OF_RANGE: &str = "__sf_out_of_range";
/// The same for a check made in place: `(index, site)`, where `site` holds the array's length (4
/// bytes) and then where the index is written.
pub const OUT_OF_RANGE_AT: &str = "__sf_out_of_range_at";
/// `__sf_trap_report(site, index)`: the same for a check that's a trap, `site` its entry in the table of them (see
/// `backend::x64`'s `traps_table`).
pub const TRAP_REPORT: &str = "__sf_trap_report";

/// `__sf_cpu_missing(level)`: stops the program with `error: this program needs a CPU with AVX2 ...`
/// (see `common::CPU_CHECK`).
pub const CPU_MISSING: &str = "__sf_cpu_missing";

/// `__sf_cpu_has_fma()`: 1 if the CPU has AVX2 and FMA, else 0 (see `by_cpu`).
pub const CPU_FUSED: &str = "__sf_cpu_has_fma";
/// What the names of the functions `by_cpu` makes end with: those for CPUs with AVX2 and FMA, and
/// those for any.
pub const FUSED: &str = "__fma";
pub const ANY: &str = "__any";

/// The name in `math.sf` of the function `name` was made from (see `by_cpu`).
pub fn made_from(name: &str) -> &str {
    name.strip_suffix(FUSED).or_else(|| name.strip_suffix(ANY)).unwrap_or(name)
}

/// Whether `name` is a function made for CPUs with AVX2 and FMA in a program for any (see `by_cpu`).
pub fn fused(name: &str) -> bool {
    name.ends_with(FUSED) && is_runtime(name)
}

/// Writes a float as text (Python's shortest, or a C format) into a buffer and returns it.
pub const FLOAT_TEXT: &str = "__sf_float_text";
/// `FLOAT_TEXT` told what to do in one int (see `float_spec`): fewer arguments at each call.
pub const FLOAT_SPEC: &str = "__sf_float_spec";
/// `__sf_printf(format, values)`: printf with each float's text made by the runtime (`%<spec>r`
/// in the format, see `float_spec`), the values 8 bytes each in a block (64-bit targets).
pub const PRINTF: &str = "__sf_printf";
/// The runtime's functions that what comes after `lower` calls itself, where the program as lowered may not name
/// them (`optimize::drop_unreached` keeps them): the checks' errors, floats printed, what a check that's put
/// back becomes, bytes cleared and copied, and a list's index looked at where a loop's are found in range.
/// A code generator that comes to call another has to add it here: it stops where a function isn't there.
pub const ASKED: &[&str] = &[
    DIVISION_BY_ZERO, NULL_USED, OUT_OF_RANGE, OUT_OF_RANGE_AT, TRAP_REPORT, CPU_MISSING, CPU_FUSED, FLOAT_TEXT, FLOAT_SPEC, PRINTF, super::lower::COPY, super::lower::ZERO,
    super::lower::INDEX, super::lower::NONNULL, super::list_loops::INDEX_OF, "__sf_list_in", super::byte_loops::WIDE_CMP, super::byte_loops::ALIKE,
];

/// What `FLOAT_SPEC` is told, if it fits: the conversion in the lowest byte, then whether it's an
/// f32's value and the flags (4 bits), the precision plus 1 in the third byte, the width in the
/// fourth (below 128).
pub fn float_spec(single: bool, conversion: i32, precision: i32, flags: i32, width: i32) -> Option<i64> {
    let fits = (0..256).contains(&conversion) && (0..256).contains(&(precision + 1)) && (0..16).contains(&flags) && (0..128).contains(&width);
    fits.then(|| i64::from(conversion) | i64::from(single) << 8 | i64::from(flags) << 9 | i64::from(precision + 1) << 16 | i64::from(width) << 24)
}

/// The runtime function that stands in for function `name` on `target` when the program has
/// none by that name: `fabs` is also an x87 instruction's name, which MASM and FASM won't take as
/// a symbol; Windows' C runtime has no `trunc`, and its `_write` can't be imported by GoLink on
/// 32-bit (it drops the underscore); `round` is Python's (halves to even, giving an int).
pub fn stand_in(name: &str, target: Target) -> Option<&'static str> {
    match name {
        "fabs" => Some("__sf_fabs"),
        "trunc" => Some("__sf_trunc"),
        "round" => Some("__sf_round_even"),
        "write" if target.os == Os::Windows => Some("__sf_write_windows"),
        _ => None,
    }
}

/// Surf's own of C's math function `name` (see `math.sf`): each gives the double nearest the true
/// value, the same on every system, where C libraries differ in the last digit.
pub fn own_math(name: &str) -> Option<&'static str> {
    Some(match name {
        "exp" => "__sf_exp",
        "exp2" => "__sf_exp2",
        "expm1" => "__sf_expm1",
        "log" => "__sf_log",
        "log2" => "__sf_log2",
        "log10" => "__sf_log10",
        "log1p" => "__sf_log1p",
        "pow" => "__sf_pow",
        "sin" => "__sf_sin",
        "cos" => "__sf_cos",
        "tan" => "__sf_tan",
        "asin" => "__sf_asin",
        "acos" => "__sf_acos",
        "atan" => "__sf_atan",
        "atan2" => "__sf_atan2",
        "sinh" => "__sf_sinh",
        "cosh" => "__sf_cosh",
        "tanh" => "__sf_tanh",
        "asinh" => "__sf_asinh",
        "acosh" => "__sf_acosh",
        "atanh" => "__sf_atanh",
        "cbrt" => "__sf_cbrt",
        "hypot" => "__sf_hypot",
        "rint" => "__sf_rint",
        _ => return None,
    })
}

/// Surf's own function that is the shared library's `name`: `own_math`'s, and `__sf_sincos`, which
/// no program names (it isn't C's `sincos`): both of an angle's at once, where a program asks for
/// both (see `x64::lir`'s `sines_and_cosines`).
pub fn own_shared(name: &str) -> Option<&'static str> {
    if name == "sincos" { Some("__sf_sincos") } else { own_math(name) }
}

/// Where a program's calls of C's math functions go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MathFrom {
    /// Surf's own, in the program (see `own_math`)
    #[default]
    Own,
    /// the system's C library (`--clib`) where it has the function (Windows' has C89's functions,
    /// not C99's), else Surf's own
    CLibrary,
    /// Surf's own, in a library beside the program (`--shared-runtime`), made for CPUs with these
    /// instructions (see `shared_runtime`)
    Shared(Cpu),
}

/// The function that C's math function `name` is in a program for `target` (none: the C library's).
pub fn math_function(name: &str, target: Target, from: MathFrom) -> Option<String> {
    let own = own_math(name)?;
    // (Windows' `_hypot` can't be imported by GoLink on 32-bit: it drops the underscore)
    let lacking = || target.os == Os::Windows && matches!(name, "exp2" | "expm1" | "log2" | "log1p" | "asinh" | "acosh" | "atanh" | "cbrt" | "hypot" | "rint");
    match from {
        MathFrom::CLibrary if !lacking() => None,
        MathFrom::Shared(cpu) if SHARED.iter().any(|(f, _)| *f == name) => Some(shared_symbol(name, target, cpu)),
        _ => Some(own.to_string()),
    }
}

/// The functions of the shared library and how many values each takes (`rint` isn't one: it's
/// shorter than a call).
pub const SHARED: &[(&str, usize)] = &[
    ("exp", 1), ("exp2", 1), ("expm1", 1), ("log", 1), ("log2", 1), ("log10", 1), ("log1p", 1), ("pow", 2), ("sin", 1), ("cos", 1), ("sincos", 1), ("tan", 1), ("asin", 1),
    ("acos", 1), ("atan", 1), ("atan2", 2), ("sinh", 1), ("cosh", 1), ("tanh", 1), ("asinh", 1), ("acosh", 1), ("atanh", 1), ("cbrt", 1), ("hypot", 2),
];

/// The shared library's functions that make floats' texts, for 64-bit programs that have it for their
/// math, as C's `printf` is in C's library: the runtime's function each one is.
pub const SHARED_TEXT: [(&str, &str); 2] = [("float_spec", FLOAT_SPEC), ("printf", PRINTF)];

/// The names of all the shared library's functions for programs for `target`.
pub fn shared_names(target: Target) -> impl Iterator<Item = &'static str> {
    let texts = if target.is_64_bit() { &SHARED_TEXT[..] } else { &[] };
    SHARED.iter().map(|(name, _)| *name).chain(texts.iter().map(|(name, _)| *name))
}

/// The shared libraries, by the start of their functions' names: each its own, so that programs
/// of every kind can be in one folder.
pub const SHARED_LIBRARIES: [(&str, &str); 3] = [("surf_avx2_", "surf-avx2"), ("surf32_", "surf32"), ("surf_", "surf")];

/// The instructions the shared library for programs for `cpu` uses (AVX-512 gives math nothing).
pub fn shared_cpu(target: Target, cpu: Cpu) -> Cpu {
    if target.is_64_bit() { cpu.min(Cpu::Avx2) } else { Cpu::Sse2 }
}

fn shared_library(target: Target, cpu: Cpu) -> (&'static str, &'static str) {
    SHARED_LIBRARIES[match (target.is_64_bit(), shared_cpu(target, cpu)) {
        (false, _) => 1,
        (true, Cpu::Sse2) => 2,
        (true, _) => 0,
    }]
}

/// The name of the shared library's file, without what a system adds to it.
pub fn shared_stem(target: Target, cpu: Cpu) -> &'static str {
    shared_library(target, cpu).1
}

/// What the shared library's math function `name` is called (`exp`: `surf_exp`).
pub fn shared_symbol(name: &str, target: Target, cpu: Cpu) -> String {
    format!("{}{name}", shared_library(target, cpu).0)
}

/// The shared library's function called `symbol`, if it's one: C's name for it, and its import
/// library.
pub fn shared_function(symbol: &str) -> Option<(&'static str, &'static str)> {
    let (rest, library) = match SHARED_LIBRARIES.iter().position(|(start, _)| symbol.starts_with(start))? {
        0 => (&symbol["surf_avx2_".len()..], "surf-avx2.lib"),
        1 => (&symbol["surf32_".len()..], "surf32.lib"),
        _ => (&symbol["surf_".len()..], "surf.lib"),
    };
    let text = SHARED_TEXT.iter().filter(|_| library != "surf32.lib").map(|(f, _)| *f);
    SHARED.iter().map(|(f, _)| *f).chain(text).find(|f| *f == rest).map(|f| (f, library))
}

/// Whether `symbol`, as a call names it, is one of the functions of Surf's math a program calls,
/// in the program or in the shared library: what it gives depends on its arguments alone, and
/// nothing can see it called (C's own may set `errno`).
pub fn math_symbol(symbol: &str) -> bool {
    // (`qword ptr [__imp_surf_exp]` on Windows, `_surf_exp` on macOS)
    let symbol = symbol.split_once('[').map_or(symbol, |(_, rest)| rest.trim_end_matches(']'));
    let symbol = symbol.strip_prefix("__imp_").unwrap_or(symbol);
    let symbol = symbol.strip_prefix('_').unwrap_or(symbol);
    match symbol.strip_prefix("sf_") {
        Some(name) => shared_math(made_from(name)).is_some() || stage(made_from(name)),
        None => shared_function(symbol).is_some_and(|(name, _)| SHARED.iter().any(|(f, _)| *f == name)),
    }
}

/// C's name for Surf's own function `name` if it's one the shared library has (`__sf_exp`: `exp`).
pub fn shared_math(name: &str) -> Option<&'static str> {
    let rest = name.strip_prefix(PREFIX)?;
    SHARED.iter().find(|(f, _)| *f == rest).map(|(f, _)| *f)
}

/// The shared library's name for the runtime's function `name`, if it has it.
pub fn shared_name(name: &str) -> Option<&'static str> {
    shared_math(name).or_else(|| SHARED_TEXT.iter().find(|(_, own)| *own == name).map(|(f, _)| *f))
}

/// Whether `library` is the import library of one of the shared libraries.
pub fn is_shared_library(library: &str) -> bool {
    library.strip_suffix(".lib").is_some_and(|stem| SHARED_LIBRARIES.iter().any(|(_, s)| *s == stem))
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
        "abs" | "round" | "trunc" | "len" => (1, 1),
        "min" | "max" => (2, usize::MAX),
        _ => {
            let signature = super::types::c_double_function(name)?;
            (signature.len(), signature.len())
        }
    })
}

/// Rust's float methods: `x.sqrt()` is `sqrt(x)`. The function each one is (a few are written
/// out by `float_method`), and how many values it takes besides `x`. Each keeps Rust's meaning:
/// `x.round()` rounds halves away from zero, `x.ln()` is the natural log.
pub fn rust_method(name: &str) -> Option<(&'static str, usize)> {
    Some(match name {
        "sqrt" => ("sqrt", 0),
        "sin" => ("sin", 0),
        "cos" => ("cos", 0),
        "tan" => ("tan", 0),
        "asin" => ("asin", 0),
        "acos" => ("acos", 0),
        "atan" => ("atan", 0),
        "sinh" => ("sinh", 0),
        "cosh" => ("cosh", 0),
        "tanh" => ("tanh", 0),
        "asinh" => ("asinh", 0),
        "acosh" => ("acosh", 0),
        "atanh" => ("atanh", 0),
        "exp" => ("exp", 0),
        "exp2" => ("exp2", 0),
        "exp_m1" => ("expm1", 0),
        "ln" => ("log", 0),
        "ln_1p" => ("log1p", 0),
        "log2" => ("log2", 0),
        "log10" => ("log10", 0),
        "cbrt" => ("cbrt", 0),
        "log" => ("log_base", 1),
        "floor" => ("floor", 0),
        "ceil" => ("ceil", 0),
        "trunc" => ("trunc", 0),
        "round" => ("__sf_round_away", 0),
        "abs" => ("abs", 0),
        "powf" | "powi" => ("pow", 1),
        "atan2" => ("atan2", 1),
        "hypot" => ("hypot", 1),
        "min" => ("min", 1),
        "max" => ("max", 1),
        "is_nan" => ("__sf_is_nan_float", 0),
        "is_infinite" => ("__sf_is_inf", 0),
        "to_degrees" => ("to_degrees", 0),
        "to_radians" => ("to_radians", 0),
        _ => return None,
    })
}

/// `receiver.method(args)` for one of Rust's float methods (see `rust_method`), as Surf
/// computes it: `x.sqrt()` is `sqrt(x)`, `x.log(b)` is `log(x) / log(b)`.
pub fn float_method(receiver: Expr, method: &str, mut args: Vec<Expr>) -> Expr {
    let (function, _) = rust_method(method).expect("one of Rust's float methods");
    let call = |name: &str, args: Vec<Expr>| Expr::Call { name: name.to_string(), args };
    let times = |x: Expr, k: f64| Expr::Binary { left: Part::new(x), op: Token::Star, right: Part::new(Expr::Literal(Literal::Float(k))) };
    match function {
        "to_degrees" => times(receiver, 180.0 / std::f64::consts::PI),
        "to_radians" => times(receiver, std::f64::consts::PI / 180.0),
        // x.log(base)
        "log_base" => Expr::Binary { left: Part::new(call("log", vec![receiver])), op: Token::Slash, right: Part::new(call("log", args)) },
        _ => {
            args.insert(0, receiver);
            call(function, args)
        }
    }
}

/// Whether `name` belongs to the runtime.
pub fn is_runtime(name: &str) -> bool {
    name.starts_with(PREFIX)
}

/// Whether `name` is one of the runtime's functions that seldom run: the engine of Surf's math
/// (`math.sf`'s `__sf_e_...` and its fixed-point numbers' `__sf_fx_...`), which a result needs
/// once in hundreds of thousands, and the second stages that one result in a hundred or fewer comes to;
/// what says why a program stops, and what takes its command line apart, once; a list that's full, made twice as big.
/// Each is made for the shortest code at every level, with nothing put in place of its calls but
/// what's no bigger than a call, and isn't put in place of calls of it: its speed doesn't show, its
/// size would.
pub fn cold(name: &str) -> bool {
    engine(name)
        || matches!(name, DIVISION_BY_ZERO | NULL_USED | OUT_OF_RANGE | OUT_OF_RANGE_AT | TRAP_REPORT | CPU_MISSING)
        || matches!(
            name,
            "__sf_pow_slower" | "__sf_pow_exact" | "__sf_hypot_slower" | "__sf_cbrt_slower" | "__sf_hyperbolic" | "__sf_exp_parts" | "__sf_expm1_parts"
                | "__sf_exp_slower" | "__sf_exp2_slower" | "__sf_expm1_slower" | "__sf_log_quick" | "__sf_log1p_quick" | "__sf_log_any" | "__sf_asinh_slower"
                | "__sf_command_line" | "__sf_list_grow" | "__sf_list_ring_grow" | "__sf_queue_none_slow" | "__sf_queue_out_slow" | "__sf_acosh_slower" | "__sf_atan2_slower" | "__sf_atan_tiny" | "__sf_trig" | "__sf_trig_quick" | "__sf_trig_near" | "__sf_sincos_part"
        )
}

/// Whether `name` gives the next random number: put in the loops that call it at `-Os` too, as a list's
/// methods are (it keeps the generator's address nowhere).
pub fn draws(name: &str) -> bool {
    matches!(name.split('<').next(), Some("__sf_random" | "__sf_random_bits" | "__sf_random_to" | "__sf_random_from" | "__sf_random_between"))
}

/// Whether `name` is made for speed at `-Os` too: a loop or two that nearly all of a program's time goes in, whose vector
/// registers take a few hundred bytes. (What makes 624 random numbers at a time: a third of the time of a program that
/// draws them, or four times that a number at a time.)
pub fn always_fast(name: &str) -> bool {
    name == "__sf_twister_more_slow"
}

/// Whether `name` is one of the engine's of Surf's math: see `cold`.
pub fn engine(name: &str) -> bool {
    name.starts_with("__sf_e_") || name.starts_with("__sf_fx_")
}

/// Whether `name` is one of the first stages of Surf's math (`math.sf`): the cheap way nearly every
/// call takes, put in place of a call in a loop though bigger than others are (see `x64::lir`);
/// what's behind them, `math`'s other functions, stay calls.
pub fn first_stage(name: &str) -> bool {
    // (the ones for any CPU are called where the program has both)
    if name.ends_with(ANY) {
        return false;
    }
    let name = made_from(name);
    stage(name) || name.strip_prefix(PREFIX).is_some_and(|f| own_math(f) == Some(name))
}

/// Whether `name` is the first stage of several of Surf's math functions, which do nothing but call it.
fn stage(name: &str) -> bool {
    matches!(name, "__sf_circle_trig" | "__sf_circle_tan" | "__sf_circle_fused" | "__sf_circle_tan_fused" | "__sf_arc") || small(name)
}

/// Whether `name` is the first stage for the arguments near 0 of one of those: called as the last step of
/// it, and as often.
pub fn small(name: &str) -> bool {
    matches!(made_from(name), "__sf_small_sin" | "__sf_small_cos" | "__sf_small_tan")
}

/// The names of the functions written in `source`.
fn function_names(source: &str) -> crate::fast::HashSet<String> {
    source
        .lines()
        .filter_map(|line| line.strip_prefix("fn ").or_else(|| line.strip_prefix("pub fn ")))
        .map(|rest| rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect())
        .collect()
}

/// Whether `name` is one of the functions written in the runtime's source (not one made for the
/// program, as a vector's lanes divided: see `vectors`).
pub fn written(name: &str) -> bool {
    static NAMES: std::sync::OnceLock<crate::fast::HashSet<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| function_names(SOURCE)).contains(name)
}

/// Whether `name` is one of the functions of Surf's math (`math.sf`): made as `-O3` makes them at
/// `-O1` and `-O2` too, as C's library is compiled once, at its best (see `x64::generate`).
pub fn math(name: &str) -> bool {
    static NAMES: std::sync::OnceLock<crate::fast::HashSet<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| function_names(include_str!("math.sf"))).contains(made_from(name))
}

/// The name the runtime's text is read under (its errors' file).
pub const FILE: &str = "runtime.sf";

/// The runtime's source: numbers, structs and arrays (`runtime.sf`), then strings (`strings.sf`),
/// big numbers' digit runs (`limbs.sf`) and math (`math.sf`).
pub const SOURCE: &str = concat!(include_str!("runtime.sf"), include_str!("strings.sf"), include_str!("limbs.sf"), include_str!("math.sf"));

/// `SOURCE` without the math, more than half of it, which nothing before it calls: for a program that
/// can't come to call it either (see `text_wants_math`).
pub const SOURCE_WITHOUT_MATH: &str = concat!(include_str!("runtime.sf"), include_str!("strings.sf"), include_str!("limbs.sf"));

/// Whether the runtime has vectors in it.
pub const VECTORS: bool = false;

/// Whether `name` is a math function's.
fn names_math(name: &str) -> bool {
    own_shared(name).is_some() || (name.starts_with(PREFIX) && math(name))
}

/// Whether a program of this text (its libraries' included) may call a math function: it names one, or a power.
/// If it doesn't, a spelling in it may still have become a call of one (`x.ln()`): see `nodes_want_math`.
pub fn text_wants_math(text: &[char]) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    // (not the type of a pointer to a pointer: `as **u8`, `p: **T`)
    let power = |at: usize| {
        let mut before = text[..at].iter().rev().skip_while(|c| **c == ' ');
        !matches!((before.next(), before.next(), before.next()), (Some(':'), ..) | (Some('s'), Some('a'), Some(' ')))
    };
    if text.windows(2).enumerate().any(|(at, w)| w == ['*', '*'] && power(at)) {
        return true;
    }
    // (each different word once)
    let mut seen: crate::fast::HashSet<&[char]> = Default::default();
    text.chunk_by(|a, b| part(*a) && part(*b)).any(|word| part(word[0]) && seen.insert(word) && names_math(&word.iter().collect::<String>()))
}

/// Whether a program calls a math function, or has a power.
pub fn nodes_want_math(nodes: &[super::IRNode]) -> bool {
    crate::fast::any(nodes, |n| {
        let mut called = false;
        super::operators::each_expr(std::slice::from_ref(n), &mut |e| {
            called |= matches!(e, super::Expr::Call { name, .. } | super::Expr::Method { method: name, .. } if names_math(name)) || matches!(e, super::Expr::Binary { op: super::Token::Power, .. });
        });
        called
    })
}

/// Stops the program: a number turned into an enum's value isn't one of its values' numbers.
pub const ENUM_NO_VALUE: &str = "__sf_enum_no_value";

#[cfg(test)]
mod tests {
    use super::*;

    /// A program isn't told of the runtime's errors, nor are they looked for as it's compiled: here they are. And
    /// what's read of it is the same either way.
    #[test]
    fn the_runtime_has_no_errors() {
        for source in [SOURCE, SOURCE_WITHOUT_MATH] {
            // (it stops at one, telling what it is)
            let (nodes, functions, vectors) = super::super::parser::Parser::runtime(source, false);
            let (again, same, too) = super::super::parser::Parser::runtime(source, true);
            assert_eq!(format!("{nodes:?}"), format!("{again:?}"));
            assert_eq!(functions.len(), same.len());
            assert!(functions.iter().all(|(name, signature)| same.get(name) == Some(signature)));
            assert_eq!(vectors, too);
        }
    }
}
