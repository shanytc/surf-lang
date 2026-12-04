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
use std::path::{Path, PathBuf};
use sulfur_lang::backend::{Backend, Format, Opt, Target};
use sulfur_lang::toolchain;

fn cases_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("cases")
}

/// Case `name`'s Sulfur program: `<name>.sf`, or `<name>/main.sf` for a program of several files.
fn sulfur_file(dir: &Path, name: &str) -> PathBuf {
    let single = dir.join(format!("{name}.sf"));
    if single.exists() { single } else { dir.join(name).join("main.sf") }
}

/// Case `name`'s C twin: `<name>.c`, or `<name>/main.c`.
fn c_file(dir: &Path, name: &str) -> PathBuf {
    let single = dir.join(format!("{name}.c"));
    if single.exists() { single } else { dir.join(name).join("main.c") }
}

/// The names of the cases (`<name>.sf`, or a folder `<name>` with `main.sf` and the files it
/// uses), sorted; every C file must have a Sulfur twin.
fn case_names(dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    let mut orphans = Vec::new();
    for entry in fs::read_dir(dir).expect("tests/cases exists") {
        let path = entry.unwrap().path();
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.is_dir() && path.join("main.sf").exists() {
            names.push(stem);
            continue;
        }
        match path.extension().and_then(|e| e.to_str()) {
            Some("sf") => names.push(stem),
            Some("c") if !path.with_extension("sf").exists() => orphans.push(format!("{stem}.c")),
            _ => {}
        }
    }
    names.sort();
    assert!(orphans.is_empty(), "C files without a Sulfur twin: {orphans:?}");
    assert!(!names.is_empty(), "no cases found in {}", dir.display());
    names
}

#[test]
fn sulfur_matches_c_reference() {
    let dir = cases_dir();
    let names = case_names(&dir);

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

/// The test above builds only the targets this machine can run, so code for a target that only
/// CI runs (32-bit Linux on a Windows machine, say) could fail to assemble unnoticed until it is
/// pushed. Every case is also assembled for each of the other targets, with every installed
/// assembler that supports it. Missing assemblers are skipped with a note.
#[test]
fn every_case_assembles_for_the_targets_this_machine_cannot_run() {
    let dir = cases_dir();
    let names = case_names(&dir);
    let mut tools = Vec::new();
    for target in Target::ALL.into_iter().filter(|t| !t.runs_on_host()) {
        for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
            match toolchain::find_assembler(backend, target) {
                Ok(tool) => tools.push((target, backend, tool)),
                Err(_) => eprintln!("note: not assembling for {target} with {}: it isn't installed", backend.name()),
            }
        }
    }
    let builds: Vec<(&String, &(Target, Backend, PathBuf), Opt)> =
        names.iter().flat_map(|n| tools.iter().flat_map(move |t| [Opt::O0, Opt::default()].map(|opt| (n, t, opt)))).collect();
    let failures: Vec<String> = common::parallel_map(&builds, |(name, (target, backend, tool), opt)| {
        let format = toolchain::default_linker(*backend, *target).input_format();
        let (asm, _) = common::compile_sulfur_file(&sulfur_file(&dir, name), &[], *backend, *target, format, *opt)
            .map_err(|e| format!("[{name}] {target}/{} {}: {e}", backend.name(), opt.name()))?;
        let out = common::scratch_dir(&format!("cross/{name}/{target}-{}-{}", backend.name(), &opt.name()[1..]));
        let asm_path = out.join("prog.asm");
        fs::write(&asm_path, asm).unwrap();
        let product = out.join(if format == Format::Executable { "prog.exe" } else { "prog.obj" });
        toolchain::assemble(*backend, *target, tool, &asm_path, &product).map_err(|e| format!("[{name}] {target}/{} {}: {e}", backend.name(), opt.name()))
    })
    .into_iter()
    .filter_map(Result::err)
    .collect();
    println!("{} cases assembled with {} other target/assembler pairs", names.len(), tools.len());
    assert!(failures.is_empty(), "{} builds failed:\n\n{}\n", failures.len(), failures.join("\n\n"));
}

/// What only other systems run is checked here for a mistake that would crash it: a function
/// without a frame (at `-O2`, one that calls nothing) must leave rsp where it found it, whatever
/// the target's calling convention gives its parameters. So in every 64-bit target's code, a
/// function either sets up a frame (`push rbp`) or doesn't move rsp before its `ret`.
#[test]
fn frame_free_functions_leave_the_stack_pointer_alone() {
    let dir = cases_dir();
    let mut failures = Vec::new();
    let mut frame_free = 0;
    for target in Target::ALL.into_iter().filter(|t| t.is_64_bit()) {
        let format = toolchain::default_linker(Backend::NASM, target).input_format();
        for name in case_names(&dir) {
            let Ok((asm, _)) = common::compile_sulfur_file(&sulfur_file(&dir, &name), &[], Backend::NASM, target, format, Opt::default()) else {
                continue; // (a case that doesn't compile fails `sulfur_matches_c_reference`)
            };
            // each function: from its name to its `ret`
            let mut function: Option<(&str, Vec<&str>)> = None;
            for line in asm.lines() {
                if let Some(label) = line.strip_suffix(':').filter(|l| !l.starts_with(' ') && !l.starts_with("label_") && !l.starts_with("lit")) {
                    function = Some((label, Vec::new()));
                } else if let Some((label, code)) = &mut function {
                    let instruction = line.trim();
                    if instruction == "ret" {
                        if !code.contains(&"push rbp") {
                            frame_free += 1;
                            if let Some(moved) = code.iter().find(|i| i.starts_with("sub rsp") || i.starts_with("add rsp") || i.starts_with("lea rsp")) {
                                failures.push(format!("[{name}] {target}: `{label}` has no frame but does `{moved}`"));
                            }
                        }
                        function = None;
                    } else {
                        code.push(instruction);
                    }
                }
            }
        }
    }
    assert!(frame_free > 0, "no frame-free function found: the check checks nothing");
    assert!(failures.is_empty(), "{} functions would crash:\n\n{}\n", failures.len(), failures.join("\n"));
}

enum Outcome {
    Pass,
    /// marked xfail and still diverges from C (carries how it diverges)
    KnownBug(String),
    Fail(String),
}

fn check_case(dir: &Path, name: &str) -> Outcome {
    let path = sulfur_file(dir, name);
    let sulfur = fs::read_to_string(&path).unwrap();
    let Ok(c) = fs::read_to_string(c_file(dir, name)) else {
        return Outcome::Fail(format!("[{name}] missing C twin {name}.c"));
    };

    let expected = match common::run_c(&format!("cases/{name}"), &c) {
        Ok(out) => out,
        Err(e) => return Outcome::Fail(format!("[{name}] the C reference itself failed:\n{e}")),
    };
    // every backend must match C on its own
    let mut diverging = Vec::new();
    let mut matching = Vec::new();
    for config in common::every_level() {
        let label = config.label();
        match common::run_sulfur_file(&format!("cases/{name}"), &path, &[], config) {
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
