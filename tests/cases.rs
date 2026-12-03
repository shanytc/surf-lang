//! Differential tests against C.
//!
//! Every `tests/cases/<name>.sf` has a C twin `tests/cases/<name>.c` that does the same thing.
//! The C program is compiled and run once, the Sulfur program once per backend (MASM, NASM,
//! FASM), and every backend must print exactly what the C program prints. The expected output
//! always comes from a real compiler, never from hand-written expectations.
//!
//! Known divergences are marked with a `// xfail: <reason>` line in the `.sf` file. Such a
//! case must still differ from C; once it matches, the suite fails so the marker gets removed.
//!
//! Adding a case: write `<name>.sf` and `<name>.c` (end every C `printf` with `\n`, since
//! Sulfur's `print` appends one when it is missing) and run `cargo test --test cases`.

mod common;

use std::fs;
use std::path::Path;

#[cfg(windows)]
#[test]
fn sulfur_matches_c_reference() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("cases");
    let mut names = Vec::new();
    let mut orphans = Vec::new();
    for entry in fs::read_dir(&dir).expect("tests/cases exists") {
        let path = entry.unwrap().path();
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        match path.extension().and_then(|e| e.to_str()) {
            Some("sf") => names.push(stem),
            Some("c") if !path.with_extension("sf").exists() => orphans.push(format!("{stem}.c")),
            _ => {}
        }
    }
    names.sort();
    assert!(orphans.is_empty(), "C files without a Sulfur twin: {orphans:?}");
    assert!(!names.is_empty(), "no cases found in {}", dir.display());

    let outcomes = common::parallel_map(&names, |name| check_case(&dir, name));

    let mut failures = Vec::new();
    let mut passed = 0;
    for (name, outcome) in names.iter().zip(outcomes) {
        match outcome {
            Outcome::Pass => passed += 1,
            // shown with `cargo test --test cases -- --nocapture`
            Outcome::KnownBug(how) => println!("xfail {name}: {}", how.lines().next().unwrap_or("")),
            Outcome::Fail(msg) => failures.push(msg),
        }
    }
    println!("{passed} cases match C, {} failed, {} known bugs", failures.len(), names.len() - passed - failures.len());

    if !failures.is_empty() {
        panic!(
            "{} of {} cases failed:\n\n{}\n",
            failures.len(),
            names.len(),
            failures.join("\n\n")
        );
    }
}

enum Outcome {
    Pass,
    /// marked xfail and still diverges from C (carries how it diverges)
    KnownBug(String),
    Fail(String),
}

fn check_case(dir: &Path, name: &str) -> Outcome {
    let sulfur = fs::read_to_string(dir.join(format!("{name}.sf"))).unwrap();
    let Ok(c) = fs::read_to_string(dir.join(format!("{name}.c"))) else {
        return Outcome::Fail(format!("[{name}] missing C twin {name}.c"));
    };

    let expected = match common::run_c(&format!("cases/{name}"), &c) {
        Ok(out) => out,
        Err(e) => return Outcome::Fail(format!("[{name}] the C reference itself failed:\n{e}")),
    };
    // every backend must match C on its own
    let mut diverging = Vec::new();
    let mut matching = Vec::new();
    for backend in common::BACKENDS {
        let label = common::backend_name(backend);
        match common::run_sulfur(&format!("cases/{name}"), &sulfur, backend) {
            Ok(actual) if actual == expected => matching.push(label),
            Ok(actual) => diverging.push(format!("{label}: output differs from C\n{}", common::diff_report(&expected, &actual))),
            Err(e) => diverging.push(format!("{label}: {e}")),
        }
    }

    match xfail_reason(&sulfur) {
        None if diverging.is_empty() => Outcome::Pass,
        None => Outcome::Fail(format!("[{name}] {}", diverging.join("\n"))),
        Some(_) if matching.is_empty() => Outcome::KnownBug(diverging[0].replace('\n', " ")),
        Some(reason) => Outcome::Fail(format!(
            "[{name}] is marked `xfail: {reason}` but now matches C on {}: remove the xfail line{}",
            matching.join(", "),
            if diverging.is_empty() { String::new() } else { format!(" once these match too:\n{}", diverging.join("\n")) }
        )),
    }
}

fn xfail_reason(src: &str) -> Option<String> {
    src.lines()
        .filter_map(|l| l.trim().strip_prefix("//"))
        .find_map(|l| l.trim().strip_prefix("xfail:"))
        .map(|r| r.trim().to_string())
}
