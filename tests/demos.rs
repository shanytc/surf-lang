//! The programs in `examples/` that are written twice, in C and in Surf as the C is written
//! (`examples/<name>/<name>.c` and `<name>.sf`), to compare what gcc and Surf make of the same
//! program (see `scripts/compare.py`).
//!
//! Each has a demo (`-D DEMO`) that runs by itself and prints the same every time: the Surf
//! version's must print exactly what the C version's does, on every configuration that runs here
//! (target × backend × linker × level). The rest of each program (a game played live, a tool
//! reading its input) must build there too, and both must assemble for the targets this machine
//! can't run. Snake, the first such program, has its own tests (`tests/examples.rs`).
//!
//! Sorts (`examples/sorts`) is one of them with a difference: its Surf version is a file for each
//! of its twelve sorts, each written in a style of its own, where `sorts.c` is one file of C.

mod common;

use std::fs;
use std::path::PathBuf;
use surf_lang::backend::{Backend, Format, Target};
use surf_lang::toolchain;

/// The programs: falling blocks, mines, text tools, number work, twelve ways to sort, matrices,
/// work shared by threads, big integers, decimals, fractions, maps, sets, keys of any type,
/// arrays' functions, numpy's way with matrices, C's math functions, and queues.
const DEMOS: [&str; 17] = ["blocks", "mines", "words", "crunch", "sorts", "matrix", "threads", "bignum", "decimals", "fractions", "maps", "sets", "keys", "arrays", "numpy", "math", "queues"];

fn source(name: &str, extension: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples").join(name).join(format!("{name}.{extension}"))
}

fn demo() -> Vec<(String, String)> {
    vec![("DEMO".to_string(), "1".to_string())]
}

#[test]
fn demos_print_what_their_c_versions_print() {
    let expected: Vec<String> = DEMOS
        .iter()
        .map(|name| {
            let c = fs::read_to_string(source(name, "c")).unwrap();
            let printed = common::run_c(&format!("demos/{name}-c"), &format!("#define DEMO 1\n{c}")).unwrap_or_else(|e| panic!("{name}.c's demo: {e}"));
            assert!(printed.contains("Checksum"), "{name}.c's demo printed:\n{printed}");
            // (the C version builds without DEMO too)
            common::compile_c(&format!("demos/{name}-c-live"), &c).unwrap_or_else(|e| panic!("{name}.c: {e}"));
            printed
        })
        .collect();
    let runs: Vec<(usize, common::Config)> = (0..DEMOS.len()).flat_map(|i| common::every_level().iter().map(move |c| (i, *c))).collect();
    let failures: Vec<String> = common::parallel_map(&runs, |(i, config)| {
        let (name, path) = (DEMOS[*i], source(DEMOS[*i], "sf"));
        let label = format!("{name}/{}", config.label());
        match common::run_surf_file(&format!("demos/{label}"), &path, &demo(), config) {
            Ok(actual) if actual == expected[*i] => {}
            Ok(actual) => return Some(format!("{label}: the demo differs from {name}.c's\n{}", common::diff_report(&expected[*i], &actual))),
            Err(e) => return Some(format!("{label}: the demo: {e}")),
        }
        // the program itself builds (it isn't run: it waits for keys or reads its input)
        let built = common::compile_surf_file(&path, &[], config.backend, config.target, config.linker.input_format(), config.opt)
            .and_then(|(asm, libs)| common::build_asm_with(&format!("demos/{label}-live"), &asm, &libs, config.target, config.backend, config.linker));
        built.err().map(|e| format!("{label}: the program: {e}"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(failures.is_empty(), "{} of {} configurations failed:\n\n{}\n", failures.len(), runs.len(), failures.join("\n\n"));
}

/// Each program and its demo assemble for the targets this machine can't run (with each installed
/// assembler), so code only CI builds (Linux's and macOS's keyboard code) is checked here too.
#[test]
fn demos_assemble_for_the_targets_this_machine_cannot_run() {
    let mut builds = Vec::new();
    for target in Target::ALL.into_iter().filter(|t| !t.runs_on_host()) {
        for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
            if let Ok(tool) = toolchain::find_assembler(backend, target) {
                for name in DEMOS {
                    for defines in [Vec::new(), demo()] {
                        for opt in common::levels(target) {
                            builds.push((target, backend, tool.clone(), defines.clone(), opt, name));
                        }
                    }
                }
            }
        }
    }
    let failures: Vec<String> = common::parallel_map(&builds, |(target, backend, tool, defines, opt, name)| {
        let what = format!("{name} {target}/{} {}{}", backend.name(), opt.name(), if defines.is_empty() { "" } else { " (demo)" });
        let format = toolchain::default_linker(*backend, *target).input_format();
        let (asm, _) = common::compile_surf_file(&source(name, "sf"), defines, *backend, *target, format, *opt).map_err(|e| format!("{what}: {e}"))?;
        let out = common::scratch_dir(&format!("demos/cross/{name}-{target}-{}-{}{}", backend.name(), defines.len(), &opt.name()[1..]));
        let asm_path = out.join("prog.asm");
        let product = out.join(if format == Format::Executable { "prog.exe" } else { "prog.obj" });
        toolchain::assemble_text(*backend, *target, Some(tool), &asm, &asm_path, &product).map(|_| ()).map_err(|e| format!("{what}: {e}"))
    })
    .into_iter()
    .filter_map(Result::err)
    .collect();
    assert!(failures.is_empty(), "{} builds failed:\n\n{}\n", failures.len(), failures.join("\n\n"));
}
