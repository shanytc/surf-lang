//! The runtime: functions written in Surf that compiled programs use, added to every program
//! (`Parser::parse_program`) and emitted only when something calls them.
//!
//! Their names start with `__sf_`, which programs can't use.

use crate::frontend::names::Name;
use super::libraries::Table;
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
    DIVISION_BY_ZERO, NULL_USED, OUT_OF_RANGE, OUT_OF_RANGE_AT, TRAP_REPORT, CPU_MISSING, FLOAT_TEXT, FLOAT_SPEC, PRINTF, super::lower::COPY, super::lower::ZERO,
    super::lower::INDEX, super::lower::NONNULL, super::list_loops::INDEX_OF, "__sf_list_in", super::byte_loops::WIDE_CMP, super::byte_loops::ALIKE,
];

/// Those of `ASKED` that what's done to a program once it's lowered puts in it, for their code to go in place of the call.
pub const PUT_IN: &[&str] = &[super::lower::COPY, super::lower::ZERO, super::list_loops::INDEX_OF, "__sf_list_in", super::byte_loops::WIDE_CMP, super::byte_loops::ALIKE];

/// Those only a program for Linux calls (see `__sf_linux` in `strings.sf`): another has none of their code.
pub const OF_LINUX: &[&str] = &["__sf_pages_slow", "__sf_pages_joined_slow"];

/// Those of `ASKED` that only a float printed comes to (see `optimize::prints_floats`).
pub const OF_FLOATS: &[&str] = &[FLOAT_TEXT, FLOAT_SPEC, PRINTF];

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
pub fn math_function(name: &str, target: Target, from: MathFrom) -> Option<Name> {
    let own = own_math(name)?;
    // (Windows' `_hypot` can't be imported by GoLink on 32-bit: it drops the underscore)
    let lacking = || target.os == Os::Windows && matches!(name, "exp2" | "expm1" | "log2" | "log1p" | "asinh" | "acosh" | "atanh" | "cbrt" | "hypot" | "rint");
    match from {
        MathFrom::CLibrary if !lacking() => None,
        MathFrom::Shared(cpu) if SHARED.iter().any(|(f, _)| *f == name) => Some(shared_symbol(name, target, cpu).into()),
        _ => Some(own.into()),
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
    if target.is_64_bit() { cpu.clamp(Cpu::Sse2, Cpu::Avx2) } else { Cpu::Sse2 }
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
    let call = |name: &str, args: Vec<Expr>| Expr::Call { name: name.into(), args };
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

/// Whether function `name` is one of those of `runtime.facts`.
pub fn is_known(name: &str) -> bool {
    fact(name).is_some()
}

/// Whether `name` belongs to the runtime.
pub fn is_runtime(name: &str) -> bool {
    name.starts_with(PREFIX)
}

/// Whether `name` is one of the runtime's functions that seldom run: the engine of Surf's math
/// (`math.sf`'s `__sf_e_...` and its fixed-point numbers' `__sf_fx_...`), which a result needs
/// once in hundreds of thousands, and the second stages that one result in a hundred or fewer comes to;
/// what says why a program stops, and what takes its command line apart, once; a list that's full, made twice as big, and
/// what has big blocks and runs of small ones.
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
                | "__sf_run_more_slow" | "__sf_big" | "__sf_big_kept" | "__sf_big_more_slow" | "__sf_bigs_free_slow" | "__sf_grown" | "__sf_more_holes" | "__sf_trapped" | "__sf_tell" | "__sf_tell_in"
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

/// Whether `name` is one of the functions written in the runtime's source (not one made for the
/// program, as a vector's lanes divided: see `vectors`).
pub fn written(name: &str) -> bool {
    fact(name).is_some()
}

/// Whether `name` is one of the functions of Surf's math (`math.sf`): made as `-O3` makes them at
/// `-O1` and `-O2` too, as C's library is compiled once, at its best (see `x64::generate`).
pub fn math(name: &str) -> bool {
    fact(made_from(name)).is_some_and(|f| f.math)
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

/// What's known of a function of the runtime without looking at its body (`runtime.facts`, a line for each, which the
/// test `what_the_runtime_calls_is_known` writes with `SURF_BLESS=1`, and compares with what's so).
#[derive(Clone, Copy)]
pub struct Fact {
    pub math: bool,
    /// see `lending::still`
    pub still: bool,
    /// see `loop_loans::loans`
    pub quiet: bool,
    /// what it takes (`name:type`, `,` between them) and gives (nothing: no type)
    takes: &'static str,
    gives: &'static str,
    calls: &'static [&'static str],
    calls_32: &'static [&'static str],
    /// which of the runtime's call it (see `name_at`), each as often as it does
    called_by: &'static [u16],
    called_by_32: &'static [u16],
}

/// What starts a line of `runtime.facts` that isn't a function's: a variable of the runtime's, as it's written there (but
/// for the math's, whose tables are long: see `variables`).
#[cfg(test)]
const VARIABLE: &str = "=";

// (`FACTS`, the functions, and `VARIABLES`: made of `runtime.facts` as the compiler itself is built, see `src/build.rs`)
include!(concat!(env!("OUT_DIR"), "/facts.rs"));

impl Fact {
    /// The function's name, what it takes and what it gives, and nothing for its body (see `is_stub`).
    pub fn head(&self, name: &str) -> super::IRNode {
        let params = self.takes.split(',').filter_map(|p| p.split_once(':')).map(|(p, ty)| (p.into(), type_of(ty))).collect();
        let body = vec![super::IRNode::Call { name: super::generics::UNWRITTEN.into(), args: Vec::new() }];
        super::IRNode::Function { name: name.into(), params, return_type: if self.gives.is_empty() { super::Type::Void } else { type_of(self.gives) }, body }
    }

    /// Whether what it gives is a float, or where one is.
    pub fn gives_float(&self) -> bool {
        self.gives.ends_with("float") || self.gives.ends_with("f32")
    }

    /// The functions it calls once it's lowered for pointers of `pointer` bytes, each as often as it does: the runtime's, and
    /// those one of the runtime's may stand in for (see `stand_in`, `typed_builtin`).
    pub fn calls(self, pointer: i64) -> impl Iterator<Item = &'static str> {
        if pointer == 8 { self.calls } else { self.calls_32 }.iter().copied()
    }

    /// Those of the runtime's functions (see `name_at`) that have it among their `calls`, each as often as it does.
    pub fn called_by(self, pointer: i64) -> impl Iterator<Item = usize> {
        if pointer == 8 { self.called_by } else { self.called_by_32 }.iter().map(|n| usize::from(*n))
    }
}

/// The type written `text`, one of those the runtime's functions take and give.
fn type_of(text: &str) -> super::Type {
    use super::Type;
    match text {
        "int" => Type::Int,
        "float" => Type::Float,
        "f32" => Type::F32,
        "bool" => Type::Bool,
        "u8" => Type::U8,
        "u16" => Type::U16,
        "u32" => Type::U32,
        "i64" => Type::I64,
        "u64" => Type::U64,
        _ => Type::Pointer(Box::new(type_of(text.strip_prefix('*').expect("a type `runtime::type_of` knows")))),
    }
}

/// The runtime's functions, the math's too if `math`, in order.
pub fn functions(math: bool) -> impl Iterator<Item = (&'static str, Fact)> {
    FACTS.all().iter().copied().filter(move |(_, fact)| math || !fact.math)
}

/// The runtime's functions without their bodies (see `is_stub`), the math's too if `math`, in order.
pub fn heads(math: bool) -> Vec<super::IRNode> {
    functions(math).map(|(name, fact)| fact.head(name)).collect()
}

/// The name of what stands in a program for all of the runtime's functions (see `place`).
const PLACE: &str = "__sf_runtime";

/// What stands in a program for all of the runtime's functions, the math's too if `math`: a small one uses few of them, so
/// only those come where this is, once it's known which (see `lower::write_runtime`). What each takes and gives is known
/// all the while (see `Defs::runtime`).
pub fn place(math: bool) -> super::IRNode {
    let super::IRNode::Function { params, body, .. } = Fact { math, still: false, quiet: false, takes: "", gives: "", calls: &[], calls_32: &[], called_by: &[], called_by_32: &[] }.head(PLACE) else { unreachable!("a function") };
    super::IRNode::Function { name: PLACE.into(), params, return_type: if math { super::Type::Float } else { super::Type::Void }, body }
}

/// Whether `node` is what `place` gives, and stands for the math's functions too.
pub fn is_place(node: &super::IRNode) -> Option<bool> {
    match node {
        super::IRNode::Function { name, return_type, .. } if name == PLACE => Some(*return_type == super::Type::Float),
        _ => None,
    }
}

/// The text of the runtime's variables, the math's too if `math`.
pub fn variables(math: bool) -> String {
    let mut variables = VARIABLES.to_string();
    if math {
        for part in items(&SOURCE[SOURCE_WITHOUT_MATH.len()..]).filter(|part| is_variable(part)) {
            match without_numbers(part) {
                Some(table) => variables.extend([table, ";\n"]),
                None => variables.push_str(part),
            }
        }
    }
    variables
}

/// The parts of `source`, the runtime's text or some of it, one after another: each function, each variable, and each line
/// between them.
fn items(source: &str) -> impl Iterator<Item = &str> {
    let mut rest = source;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let line_end = rest.find('\n').map_or(rest.len(), |n| n + 1);
        let line = &rest[..line_end];
        // (a function's last line is a `}` where lines start, a table's a `];`, if it isn't all on one)
        let end = |last: &str| rest.find(last).map_or(rest.len(), |n| n + 1 + rest[n + 1..].find('\n').map_or(rest.len() - n - 1, |m| m + 1));
        let end = match line.trim_end() {
            whole if whole.starts_with("fn ") && !whole.ends_with('}') => end("\n}"),
            whole if is_variable(whole) && whole.ends_with('[') => end("\n]"),
            _ => line_end,
        };
        let (item, after) = rest.split_at(end);
        rest = after;
        Some(item)
    })
}

/// `item`, one of `items`, up to its numbers, if it's a table whose numbers are kept as they are (see `table`).
fn without_numbers(item: &str) -> Option<&str> {
    let (head, _) = item.split_once(" = [")?;
    table(head.strip_prefix("let ")?.split(':').next()?).map(|_| head)
}

/// The bytes of the runtime's table `name`, if it's one of the math's: worked out as the compiler itself was built (see
/// `src/build.rs`), so that a program that may use math needn't read thousands of numbers.
pub fn table(name: &str) -> Option<&'static [u8]> {
    static NUMBERS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tables.bin"));
    super::libraries::TABLES.get(name).map(|(from, to)| &NUMBERS[*from..*to])
}

/// Whether `item`, one of `items`, is a variable's.
fn is_variable(item: &str) -> bool {
    item.starts_with("let ") || item.starts_with("const ")
}

/// What the runtime's functions call that isn't one of them, and which do (see `Fact::called_by`).
pub fn called_outside(pointer: i64) -> impl Iterator<Item = (&'static str, impl Iterator<Item = usize>)> {
    CALLED_OUTSIDE.iter().map(move |(name, by, by_32)| (*name, if pointer == 8 { by } else { by_32 }.iter().map(|n| usize::from(*n))))
}

/// What's known of function `name` if it's written in the runtime.
pub fn fact(name: &str) -> Option<Fact> {
    FACTS.get(name).copied()
}

/// Whether the code generator knows `name` by name, and hands it 64-bit numbers by where they are always (see `by_value`).
pub fn by_value(name: &str) -> bool {
    matches!(name, "__sf_low_zeros" | "__sf_hash_wide") || name.starts_with("__sf_bits_")
}

/// Whether `name` has C print, which C's library has to know how to for the program (see `small_c`).
pub fn printed_by_c(name: &str) -> bool {
    matches!(name, "printf" | "snprintf" | "putchar" | "puts")
}

/// The runtime's functions that are made ahead (see `crate::ready`): all but the math, and what starts threads or has to do
/// with them.
pub fn without_threads(pointer: i64) -> crate::fast::HashSet<&'static str> {
    let mut left: crate::fast::HashSet<&'static str> = functions(false).map(|(name, _)| name).collect();
    let threads = |name: &str| matches!(name, super::threads::START | "__sf_blocks_shared");
    left.retain(|name| !threads(name));
    loop {
        let before = left.len();
        let gone: Vec<&'static str> = left.iter().copied().filter(|name| fact(name).is_some_and(|of| of.calls(pointer).any(|f| threads(f) || fact(f).is_some_and(|f| !f.math) && !left.contains(f)))).collect();
        gone.iter().for_each(|name| { left.remove(name); });
        if left.len() == before {
            return left;
        }
    }
}

/// The runtime's own text of `name`, if it's one of its functions'.
pub fn name_of(name: &str) -> Option<&'static str> {
    place_of(name).map(name_at)
}

/// The name of the function at `place` among all of the runtime's.
pub fn name_at(place: usize) -> &'static str {
    FACTS.all()[place].0
}

/// What's known of the function at `place`.
pub fn fact_at(place: usize) -> Fact {
    FACTS.all()[place].1
}

/// Where the runtime's function `name` is among all of them (see `functions`).
pub fn place_of(name: &str) -> Option<usize> {
    FACTS.find(name)
}

/// What's known of function `name` with this `body`, if it's one of the runtime's left without its own (see `heads`).
pub fn stub(name: &str, body: &[super::IRNode]) -> Option<Fact> {
    if is_stub(body) { fact(name) } else { None }
}

/// Whether `body` is what stands for the body of a function of the runtime's left out.
pub fn is_stub(body: &[super::IRNode]) -> bool {
    matches!(body, [super::IRNode::Call { name, .. } | super::IRNode::Eval(Expr::Call { name, .. })] if name == super::generics::UNWRITTEN)
}

/// The runtime's text with only the functions `wanted` and its variables, the math's looked at too if `math`: a program uses
/// few of them, so only those are read (see `lower::write_runtime`), and the math's tables without their numbers (see
/// `table`). Each is on the line it's on in the whole text, which an error in it names.
pub fn text_of(math: bool, wanted: impl Fn(&str) -> bool) -> String {
    let source = if math { SOURCE } else { SOURCE_WITHOUT_MATH };
    let mut text = String::with_capacity(32 << 10);
    for part in items(source) {
        let kept = match part.strip_prefix("fn ") {
            Some(rest) => wanted(&rest[..rest.find('(').expect("a function's parameters")]),
            None => is_variable(part),
        };
        if kept && without_numbers(part).is_none() {
            text.push_str(part);
        } else {
            if let Some(table) = without_numbers(part) {
                text.extend([table, ";"]);
            }
            text.extend(part.bytes().filter(|b| *b == b'\n').map(char::from));
        }
    }
    text
}

/// Whether `name` is a math function's.
pub fn names_math(name: &str) -> bool {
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

    /// Each part of the runtime's text is a function, a variable or a comment, and together they're all of it.
    #[test]
    fn the_runtime_is_taken_apart_whole() {
        assert_eq!(items(SOURCE).collect::<String>(), SOURCE);
        for part in items(SOURCE) {
            assert!(part.starts_with("fn ") || is_variable(part) || part.starts_with("//") || part.trim().is_empty(), "{part}");
            assert_eq!(part.matches("\nfn ").count() + part.matches("\nlet ").count(), 0, "{part}");
        }
        assert_eq!(text_of(true, |_| true).lines().count(), SOURCE.lines().count());
    }

    /// The math's tables have the same numbers whether they're read or taken as they were when the compiler was built.
    #[test]
    fn tables_are_the_same_read_or_kept() {
        use super::super::{lower, parser::Parser, structs::Defs, IRNode};
        let data = |source: &str| {
            let (nodes, functions, _) = Parser::runtime(source, true);
            let (lowered, _) = lower::lower(nodes, &functions, &Defs::default(), 8, false, false, crate::frontend::known::Copies::None);
            let all = lowered.into_iter().filter_map(|n| if let IRNode::VarDecl(all) = n { Some(all) } else { None }).flatten();
            all.map(|local| (local.name.to_string(), format!("{:?} {:?}", local.ty, local.data))).collect::<std::collections::BTreeMap<_, _>>()
        };
        let (read, kept) = (data(SOURCE), data(&variables(true)));
        assert!(kept.values().filter(|data| data.contains("Bytes")).count() > 20);
        for (name, data) in &kept {
            assert_eq!(read.get(name), Some(data), "{name}");
        }
        assert_eq!(read.len(), kept.len());
        assert_eq!(items(SOURCE).filter(|part| is_variable(part) && part.lines().count() > 3 && without_numbers(part).is_none()).collect::<String>(), "");
    }

    /// What `runtime.facts` says of each function of the runtime is so (`SURF_BLESS=1` writes it).
    #[test]
    fn what_the_runtime_calls_is_known() {
        use super::super::{lending, loop_loans, lower, optimize, parser::Parser, structs::Defs, types::Types, IRNode, Type};
        let named: Vec<(Name, bool)> = [(SOURCE_WITHOUT_MATH, false), (&SOURCE[SOURCE_WITHOUT_MATH.len()..], true)]
            .into_iter()
            .flat_map(|(text, math)| text.lines().filter_map(move |l| l.strip_prefix("fn ").map(|rest| (rest[..rest.find('(').unwrap()].into(), math))))
            .collect();
        let known: std::collections::HashSet<&str> = named.iter().map(|(name, _)| name.as_str()).collect();
        // (what's said of 64-bit programs is so at every level)
        let [calls, small, calls_32] = [(8, false), (8, true), (4, false)].map(|(pointer, small)| {
            let (nodes, functions, _) = Parser::runtime(SOURCE, true);
            let (lowered, _) = lower::lower(nodes, &functions, &Defs::default(), pointer, small, false, if small { crate::frontend::known::Copies::Few } else { crate::frontend::known::Copies::Many });
            let mut all: std::collections::HashMap<Name, Vec<Name>> = Default::default();
            for n in &lowered {
                let IRNode::Function { name, body, .. } = n else { continue };
                let calls = std::cell::RefCell::new(Vec::new());
                let add = |called: &Name| {
                    if known.contains(called.as_str()) || typed_builtin(called) || [Target::WINDOWS_X64, Target::LINUX_X64].iter().any(|t| stand_in(called, *t).is_some()) {
                        calls.borrow_mut().push(called.clone());
                    }
                };
                optimize::visit(body, &mut |n| if let IRNode::Call { name, .. } = n { add(name) }, &mut |e| if let Expr::Call { name, .. } = e { add(name) });
                let mut calls = calls.into_inner();
                calls.sort();
                all.insert(name.clone(), calls);
            }
            all
        });
        assert_eq!(calls, small);
        let (nodes, ..) = Parser::runtime(SOURCE, true);
        let defs = Defs::default();
        let types = Types::infer_with(&nodes, Default::default(), &defs);
        let still = lending::still(&nodes, &types, &defs);
        let quiet = loop_loans::quiet(named.iter().map(|(name, _)| name.clone()).collect(), &nodes, &types, &defs);
        let mut text = String::new();
        for part in items(SOURCE_WITHOUT_MATH).filter(|part| is_variable(part)) {
            text += &format!("{VARIABLE}{}\n", part.split("  //").next().unwrap().trim_end());
        }
        let head = |name: &str| nodes.iter().find_map(|n| if let IRNode::Function { name: n, params, return_type, .. } = n && n == name { Some((params, return_type)) } else { None }).unwrap();
        for (name, math) in &named {
            let (params, gives) = head(name);
            let takes: Vec<String> = params.iter().map(|(p, ty)| format!("{p}:{}", ty.name())).collect();
            let gives = if *gives == Type::Void { String::new() } else { gives.name() };
            let flags: String = [('m', *math), ('s', still.contains(name)), ('q', quiet.contains(name))].iter().filter(|(_, on)| *on).map(|(flag, _)| *flag).collect();
            text += &format!("{name};{flags};{};{gives};{}", takes.join(","), calls[name].join(" "));
            if calls_32[name] != calls[name] {
                text += &format!(";{}", calls_32[name].join(" "));
            }
            text += "\n";
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("frontend/runtime.facts");
        if std::env::var_os("SURF_BLESS").is_some() {
            std::fs::write(&path, &text).unwrap();
        }
        assert!(std::fs::read_to_string(&path).unwrap().replace('\r', "") == text, "the runtime's functions have changed: run this test with SURF_BLESS=1, and build again");
    }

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
