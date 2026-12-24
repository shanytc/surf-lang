//! Surf's own math functions (`src/frontend/math.sf`) give the double nearest the true value, the
//! same on every target, backend and optimization level.
//!
//! `tests/math/values.sf` prints C's math functions' results (`exp`, `sin`, `pow`, ...) for
//! chosen inputs, as their bits: each function's extremes and special values, halfway and exact
//! cases, angles next to multiples of pi/2, and values drawn at random. Every configuration must
//! print `tests/math/expected.txt`, which `scripts/math_values.py` works out with mpmath: the C
//! libraries' own functions aren't correctly rounded, so here no C program can be the reference.
//!
//! `tests/math/loops.sf` calls them in loops, two rounds of which x64 code works out at once: sums
//! that must be the same, to the last bit, as one round at a time gives (`loops_expected.txt`, what
//! `-O1`, which makes no pairs, prints). `tests/math/calls.sf` calls them one at a time, where x64 code
//! ends the exponentials another way, sooner done (`calls_expected.txt`, what `-Os` prints too, without
//! any of the first stages).
//!
//! A program for any 64-bit processor has each function twice, and the machine that runs these tests picks
//! one: with the question answered "no", each program must print the same.

mod common;

use std::path::Path;
use surf_lang::backend::{Cpu, Opt, Target};

#[test]
fn math_gives_the_nearest_double_everywhere() {
    prints_everywhere("values.sf", "expected.txt");
}

#[test]
fn math_in_loops_is_the_same_everywhere() {
    prints_everywhere("loops.sf", "loops_expected.txt");
}

#[test]
fn math_one_call_at_a_time_is_the_same_everywhere() {
    prints_everywhere("calls.sf", "calls_expected.txt");
}

#[test]
fn math_is_the_same_on_a_processor_without_fused_multiply_adds() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("math");
    let programs = [("values", "expected.txt"), ("loops", "loops_expected.txt"), ("calls", "calls_expected.txt")];
    let x64 = |target: Target| matches!(target, Target::WINDOWS_X64 | Target::LINUX_X64);
    let configs: Vec<_> = common::every_level().iter().filter(|c| x64(c.target) && c.opt == Opt::O3 && c.cpu == Cpu::Sse2).copied().collect();
    let failures: Vec<String> = common::parallel_map(&configs, |c| {
        let mut wrong = Vec::new();
        for (stem, expected) in programs {
            let expected = common::normalise(&std::fs::read(dir.join(expected)).expect(expected));
            let (asm, libs) = common::compile_surf_file_for(&dir.join(format!("{stem}.sf")), &[], c.backend, c.target, c.linker.input_format(), c.opt, c.cpu).expect(stem);
            let asks = |line: &&str| line.trim_start().starts_with("call") && line.contains("__sf_cpu_has_fma");
            assert_eq!(asm.lines().filter(asks).count(), 1, "{stem}, {}: the processor is asked once", c.label());
            let asm: String = asm.lines().map(|line| if asks(&line) { "    xor eax, eax\n".to_string() } else { format!("{line}\n") }).collect();
            let name = format!("math-{stem}-no-fma-{}", c.label().replace(['/', '+'], "-"));
            match common::run_asm_with(&name, &asm, &libs, c.target, c.backend, c.linker) {
                Ok(out) if common::normalise(out.as_bytes()) == expected => {}
                Ok(out) => wrong.push(format!("{stem}, {}:\n{}", c.label(), common::diff_report(&expected, &common::normalise(out.as_bytes())))),
                Err(e) => wrong.push(format!("{stem}, {}: {e}", c.label())),
            }
        }
        wrong
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// `tests/math/<program>` prints `tests/math/<expected>` in every configuration.
fn prints_everywhere(program: &str, expected: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("math");
    let name_of_expected = expected;
    let expected = common::normalise(&std::fs::read(dir.join(expected)).expect(expected));
    let stem = program.trim_end_matches(".sf");
    let program = dir.join(program);
    let failures: Vec<String> = common::parallel_map(common::every_level(), |config| {
        let name = format!("math-{stem}-{}", config.label().replace(['/', '+'], "-"));
        match common::run_surf_file(&name, &program, &[], config) {
            Ok(out) if common::normalise(out.as_bytes()) == expected => None,
            Ok(out) => Some(format!("{}:\n{}", config.label(), common::diff_report(&expected, &common::normalise(out.as_bytes())))),
            Err(e) => Some(format!("{}: {e}", config.label())),
        }
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(failures.is_empty(), "{} configurations differ from tests/math/{name_of_expected}:\n\n{}", failures.len(), failures.join("\n\n"));
}
