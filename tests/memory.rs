//! Strings are counted: each is freed when the last place holding it lets go, and never before.
//! Getting that wrong shows in no program's output: a string freed too late is a leak, and one
//! freed too early is read after it's gone, which usually still prints the right text.
//!
//! So the cases that use strings are also run under valgrind, which sees both: every block the
//! program got must be given back by the time it ends, and nothing may be read or written outside
//! a block it holds. That's checked for each 64-bit configuration this machine runs, at every
//! optimization level.
//!
//! valgrind runs on Linux: elsewhere this test says so and passes. With SURF_REQUIRE_ALL (CI), a
//! Linux machine without it fails the test.
mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use surf_lang::backend::Cpu;

/// The cases run under valgrind (in tests/cases) that give back everything they get: strings in
/// variables, structs, classes, arrays and globals.
const CASES: &[&str] = &["strings", "enums", "matching", "optionals", "lambdas", "generics", "lists", "lists_again", "fixed_arrays", "pipes", "classes", "inheritance", "globals", "global_values", "order", "cleanup", "bigints", "decimals", "fractions", "maps", "maps_holes", "sets", "keys", "tuples", "numpy", "never_held", "loop_loans", "left_to_system"];
/// Cases that leave blocks of their own unfreed (a `malloc` or a `new` without its `free` or
/// `delete`, as their C twins have): checked for reads and writes of memory they don't hold.
const LEAVE_THEIR_OWN: &[&str] = &["structs", "class_lifetimes", "traits", "inner_functions"];

fn valgrind_works() -> bool {
    Command::new("valgrind").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

#[test]
fn programs_free_every_string_and_touch_nothing_freed() {
    if !cfg!(target_os = "linux") {
        eprintln!("note: skipping the memory check: valgrind runs on Linux (the CI's Linux machine runs it)");
        return;
    }
    if !valgrind_works() {
        assert!(std::env::var_os("SURF_REQUIRE_ALL").is_none(), "valgrind isn't installed (install it: `apt-get install valgrind`)");
        eprintln!("note: skipping the memory check: valgrind isn't installed");
        return;
    }
    // (`main` would leave what it still holds to the system, but for `-O0`)
    // SAFETY: no other thread is running yet but the other test's, which reads no variable of Surf's
    unsafe { std::env::set_var("SURF_FREE_ALL", "1") };
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("cases");
    let runs: Vec<(&str, common::Config)> = CASES
        .iter()
        .chain(LEAVE_THEIR_OWN)
        // (not AVX-512 code: valgrind's processor hasn't it, so such a program stops as it starts)
        .flat_map(|case| common::every_level().iter().filter(|c| c.target.is_64_bit() && c.cpu != Cpu::Avx512).map(move |c| (*case, *c)))
        .collect();
    assert!(!runs.is_empty(), "no 64-bit configuration to check");
    let outcomes = common::parallel_map(&runs, |(case, config)| {
        let label = format!("[{case}] {}", config.label());
        let src = fs::read_to_string(dir.join(format!("{case}.sf"))).map_err(|e| format!("{label}: {e}"))?;
        let name = format!("memory_{case}_{}", config.label().replace(['/', '+'], "_"));
        let exe = common::build_surf(&name, &src, config).map_err(|e| format!("{label}: {e}"))?;
        let leaks: &[&str] = if CASES.contains(case) { &["--leak-check=full", "--show-leak-kinds=all", "--errors-for-leak-kinds=all"] } else { &["--leak-check=no"] };
        let out = Command::new("valgrind")
            .args(["-q", "--error-exitcode=99"])
            .args(leaks)
            .arg(&exe)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| format!("{label}: can't run valgrind: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&out.stderr);
        let shown: Vec<&str> = said.lines().take(24).collect();
        Err(format!("{label}: valgrind found a problem ({}):\n{}", out.status, shown.join("\n")))
    });
    let failures: Vec<String> = outcomes.into_iter().filter_map(Result::err).collect();
    assert!(failures.is_empty(), "{} of {} runs have memory errors:\n\n{}\n", failures.len(), runs.len(), failures.join("\n\n"));
    println!("{} runs are clean under valgrind", runs.len());
}

/// The check above means something only if valgrind does see such mistakes here: a C program
/// that forgets a block, and one that writes past another, must both be reported.
#[test]
fn valgrind_sees_a_leak_and_a_bad_write() {
    if !cfg!(target_os = "linux") || !valgrind_works() {
        return;
    }
    for (name, body) in [("leak", "char *p = malloc(10); p[0] = 1;"), ("overrun", "char *p = malloc(10); p[10] = 1; free(p);")] {
        let src = format!("#include <stdlib.h>\nint main(void) {{ {body} return 0; }}\n");
        let exe = common::compile_c(&format!("memory_control_{name}"), &src).expect("the control program compiles");
        let status = Command::new("valgrind")
            .args(["-q", "--leak-check=full", "--show-leak-kinds=all", "--errors-for-leak-kinds=all", "--error-exitcode=99"])
            .arg(&exe)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("valgrind runs");
        assert_eq!(status.code(), Some(99), "valgrind didn't report the {name}");
    }
}
