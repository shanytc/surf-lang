//! Differential tests against C.
//!
//! Every `tests/cases/<name>.sf` has a C twin `tests/cases/<name>.c` that does the same thing.
//! The C program is compiled and run once, the Surf program once per backend (MASM, NASM,
//! FASM), and every backend must print exactly what the C program prints. The expected output
//! always comes from a real compiler, never from hand-written expectations.
//!
//! Known divergences are marked with a `// xfail: <reason>` line in the `.sf` file. Such a
//! case must still differ from C; once it matches, the suite fails so the marker gets removed.
//!
//! Adding a case: write `<name>.sf` and `<name>.c` (end every C `printf` with `\n`, since
//! Surf's `print` appends one when it is missing) and run `cargo test --test cases`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use surf_lang::backend::{Backend, Cpu, Format, Opt, Target};
use surf_lang::toolchain;

fn cases_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("cases")
}

/// Case `name`'s Surf program: `<name>.sf`, or `<name>/main.sf` for a program of several files.
fn surf_file(dir: &Path, name: &str) -> PathBuf {
    let single = dir.join(format!("{name}.sf"));
    if single.exists() { single } else { dir.join(name).join("main.sf") }
}

/// Case `name`'s C twin: `<name>.c`, or `<name>/main.c`.
fn c_file(dir: &Path, name: &str) -> PathBuf {
    let single = dir.join(format!("{name}.c"));
    if single.exists() { single } else { dir.join(name).join("main.c") }
}

/// The names of the cases (`<name>.sf`, or a folder `<name>` with `main.sf` and the files it
/// uses), sorted; every C file must have a Surf twin.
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
    assert!(orphans.is_empty(), "C files without a Surf twin: {orphans:?}");
    assert!(!names.is_empty(), "no cases found in {}", dir.display());
    names
}

#[test]
fn surf_matches_c_reference() {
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
/// assembler that supports it; and for this machine's targets too with each `--cpu` its CPU
/// hasn't (AVX-512 code, say). Missing assemblers are skipped with a note.
#[test]
fn every_case_assembles_for_the_targets_this_machine_cannot_run() {
    let dir = cases_dir();
    let names = case_names(&dir);
    let mut tools = Vec::new();
    for target in Target::ALL.into_iter().filter(|t| !t.runs_on_host() || t.is_64_bit()) {
        for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
            match toolchain::find_assembler(backend, target) {
                Ok(tool) => tools.push((target, backend, tool)),
                Err(_) => eprintln!("note: not assembling for {target} with {}: it isn't installed", backend.name()),
            }
        }
    }
    // (and at -O3 with each wider --cpu, whatever this machine's CPU has)
    let variants = |target: Target| {
        let mut all: Vec<(Opt, Cpu)> = Vec::new();
        if !target.runs_on_host() {
            all.extend(common::levels(target).into_iter().map(|opt| (opt, Cpu::default())));
        }
        if target.is_64_bit() {
            let run = if target.runs_on_host() { common::cpus() } else { Vec::new() };
            all.extend(common::WIDER.into_iter().filter(|cpu| !run.contains(cpu)).map(|cpu| (Opt::O3, cpu)));
        }
        all
    };
    let builds: Vec<(&String, &(Target, Backend, PathBuf), (Opt, Cpu))> =
        names.iter().flat_map(|n| tools.iter().flat_map(move |t| variants(t.0).into_iter().map(move |v| (n, t, v)))).collect();
    let failures: Vec<String> = common::parallel_map(&builds, |(name, (target, backend, tool), (opt, cpu))| {
        let format = toolchain::default_linker(*backend, *target).input_format();
        let (asm, _) = common::compile_surf_file_for(&surf_file(&dir, name), &[], *backend, *target, format, *opt, *cpu)
            .map_err(|e| format!("[{name}] {target}/{} {} {}: {e}", backend.name(), opt.name(), cpu.name()))?;
        let out = common::scratch_dir(&format!("cross/{name}/{target}-{}-{}-{}", backend.name(), &opt.name()[1..], cpu.name()));
        let asm_path = out.join("prog.asm");
        let product = out.join(if format == Format::Executable { "prog.exe" } else { "prog.obj" });
        toolchain::assemble_text(*backend, *target, tool, &asm, &asm_path, &product).map(|_| ()).map_err(|e| format!("[{name}] {target}/{} {} {}: {e}", backend.name(), opt.name(), cpu.name()))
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
/// function either sets up a frame (`push rbp`) or doesn't move rsp before its `ret`. (Surf's
/// math is made at `-O2` as `-O3` makes it, without a frame pointer: the next check's.)
#[test]
fn frame_free_functions_leave_the_stack_pointer_alone() {
    let dir = cases_dir();
    let mut failures = Vec::new();
    let mut frame_free = 0;
    for target in Target::ALL.into_iter().filter(|t| t.is_64_bit()) {
        let format = toolchain::default_linker(Backend::NASM, target).input_format();
        for name in case_names(&dir) {
            let Ok((asm, _)) = common::compile_surf_file(&surf_file(&dir, &name), &[], Backend::NASM, target, format, Opt::default()) else {
                continue; // (a case that doesn't compile fails `surf_matches_c_reference`)
            };
            // each function: from its name to its `ret`
            let mut function: Option<(&str, Vec<&str>)> = None;
            for line in asm.lines() {
                if let Some(label) = line.strip_suffix(':').filter(|l| !l.starts_with(' ') && !l.starts_with("label_") && !l.starts_with("lit") && !l.starts_with("__sf_trap_")) {
                    let made_as_at_o3 = label.trim_start_matches('_').strip_prefix("sf_").is_some_and(surf_lang::frontend::runtime::math);
                    function = (!made_as_at_o3).then(|| (label, Vec::new()));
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

/// The same kind of check for `-O3` and `-Os`, whose functions have no frame pointer: each one pushes the
/// registers it must give back, makes its frame once (`sub rsp`), and undoes exactly that before
/// every `ret`; and where it calls something, rsp is a multiple of 16 there (it's 8 short of one
/// on entry), with the 32 bytes a Windows callee may use. A mistake here crashes the program, and
/// macOS's code is never run before it's pushed.
#[test]
fn functions_without_a_frame_pointer_keep_the_stack_balanced() {
    let dir = cases_dir();
    let mut failures = Vec::new();
    let mut checked = 0;
    for target in Target::ALL.into_iter().filter(|t| t.is_64_bit()) {
        let format = toolchain::default_linker(Backend::NASM, target).input_format();
        for (name, opt) in case_names(&dir).into_iter().flat_map(|n| [(n.clone(), Opt::O3), (n, Opt::Os)]) {
            let Ok((asm, _)) = common::compile_surf_file(&surf_file(&dir, &name), &[], Backend::NASM, target, format, opt) else {
                continue; // (a case that doesn't compile fails `surf_matches_c_reference`)
            };
            // each function: the instructions from its name to the next function's
            let mut functions: Vec<(&str, Vec<&str>)> = Vec::new();
            for line in asm.lines() {
                if let Some(label) = line.strip_suffix(':').filter(|l| !l.starts_with(' ') && !l.starts_with("label_") && !l.starts_with("lit") && !l.starts_with("__sf_trap_")) {
                    functions.push((label, Vec::new()));
                } else if let Some((_, code)) = functions.last_mut()
                    && line.starts_with("    ")
                {
                    code.push(line.trim());
                }
            }
            for (label, code) in functions {
                if code.starts_with(&["push rbp", "mov rbp, rsp"]) {
                    continue; // (made the first way, with a frame pointer)
                }
                checked += 1;
                // what it pushes, then the frame it makes (`push rax` makes one of 8 bytes; a
                // number pushed is popped into a register at once: `push 5` / `pop rbx` is
                // `mov ebx, 5`)
                let register = |r: &str| r.starts_with(|c: char| c.is_ascii_alphabetic());
                let saved: Vec<&str> = code.iter().map_while(|i| i.strip_prefix("push ").filter(|r| *r != "rax" && register(r))).collect();
                // (on Windows a frame bigger than a page is touched a page at a time first, each
                // touch a `test dword [rsp-4096], eax`)
                let probes = code[saved.len()..].iter().take_while(|i| i.starts_with("test dword [rsp-")).count();
                // (or, for more than four pages, a loop that takes and touches one at a time:
                // `mov r11d, pages` / `sub rsp, 4096` / `test dword [rsp], eax` / `dec r11d` /
                // `jnz` / the rest)
                let looped: Option<u64> = match &code[saved.len()..] {
                    [count, "sub rsp, 4096", "test dword [rsp], eax", "dec r11d", jump, ..] if jump.starts_with("jnz ") => count.strip_prefix("mov r11d, ").and_then(|n| n.parse().ok()),
                    _ => None,
                };
                let (probes, frame): (usize, u64) = match looped {
                    Some(pages) => {
                        let rest = code.get(saved.len() + 5).and_then(|i| i.strip_prefix("sub rsp, ")).and_then(|n| n.parse().ok()).unwrap_or(0);
                        (pages as usize, pages * 4096 + rest)
                    }
                    None => (
                        probes,
                        match code.get(saved.len() + probes) {
                            Some(&"push rax") => 8,
                            Some(i) => i.strip_prefix("sub rsp, ").and_then(|n| n.parse().ok()).unwrap_or(0),
                            None => 0,
                        },
                    ),
                };
                let pages = if target.os == surf_lang::backend::Os::Windows { frame / 4096 } else { 0 };
                if probes as u64 != pages || (looped.is_some() && pages <= 4) {
                    failures.push(format!("[{name}] {target}: `{label}` makes a frame of {frame} bytes after touching {probes} of its pages, not {pages}"));
                }
                let mut undo: Vec<String> = saved.iter().map(|r| format!("pop {r}")).collect();
                undo.extend(match frame {
                    0 => None,
                    8 => Some("pop rcx".to_string()),
                    n => Some(format!("add rsp, {n}")),
                });
                undo.reverse();
                for (at, _) in code.iter().enumerate().filter(|(_, i)| **i == "ret") {
                    let mut before: Vec<&str> = Vec::new();
                    for k in (0..at).rev() {
                        let number = k > 0 && code[k - 1].strip_prefix("push ").is_some_and(|r| !register(r));
                        if !(code[k].starts_with("pop ") || code[k].starts_with("add rsp, ")) || (code[k].starts_with("pop ") && number) {
                            break;
                        }
                        before.push(code[k]);
                    }
                    before.reverse();
                    if before != undo {
                        failures.push(format!("[{name}] {target}: `{label}` sets up {saved:?} and {frame} bytes but ends with {before:?}"));
                        break;
                    }
                }
                // (the calls of its error paths, which never come back, align rsp themselves)
                let calls = code.iter().enumerate().any(|(at, i)| i.starts_with("call ") && !code[at.saturating_sub(2)..at].contains(&"and rsp, -16"));
                let below = 8 + 8 * saved.len() as u64 + frame;
                if calls && (below % 16 != 0 || (target.os == surf_lang::backend::Os::Windows && frame < 32)) {
                    failures.push(format!("[{name}] {target}: `{label}` calls with rsp {below} bytes below where it started ({frame} of them its frame)"));
                }
            }
        }
    }
    assert!(checked > 100, "only {checked} functions without a frame pointer: the check checks nothing");
    assert!(failures.is_empty(), "{} functions would crash:

{}
", failures.len(), failures.join("
"));
}

enum Outcome {
    Pass,
    /// marked xfail and still diverges from C (carries how it diverges)
    KnownBug(String),
    Fail(String),
}

fn check_case(dir: &Path, name: &str) -> Outcome {
    let path = surf_file(dir, name);
    let surf = fs::read_to_string(&path).unwrap();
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
        match common::run_surf_file(&format!("cases/{name}"), &path, &[], config) {
            Ok(actual) if actual == expected => matching.push(label),
            Ok(actual) => diverging.push(format!("{label}: output differs from C\n{}", common::diff_report(&expected, &actual))),
            Err(e) => diverging.push(format!("{label}: {e}")),
        }
    }

    match xfail_reason(&surf) {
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
