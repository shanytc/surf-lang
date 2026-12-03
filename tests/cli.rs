//! End-to-end tests of the `sulfur-lang` command line: every backend x linker combination whose
//! tools are installed, `--emit`, `-o`, `--run`, error reporting and `--setup`.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use sulfur_lang::backend::Backend;
use sulfur_lang::toolchain::{self, Linker};

/// Uses recursion, the heap, pointers and printf: enough to exercise imports and relocations.
const PROGRAM: &str = r#"
fn fib(n) -> int {
    if (n < 2) {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

fn main() {
    let a = malloc(3 * sizeof(int));
    a[0] = fib(10);
    a[1] = 7;
    a[2] = a[0] + a[1];
    print("{} {} {}\n", a[0], a[1], a[2]);
    print("done\n");
    free(a);
}
"#;
const EXPECTED: &str = "55 7 62\ndone\n";

struct Outcome {
    code: i32,
    stdout: String,
    stderr: String,
}

fn sulfur(args: &[&str], cwd: &Path) -> Outcome {
    let out = Command::new(env!("CARGO_BIN_EXE_sulfur-lang"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run sulfur-lang");
    Outcome {
        code: out.status.code().unwrap_or(-1),
        stdout: common::normalise(&out.stdout),
        stderr: common::normalise(&out.stderr),
    }
}

/// A scratch folder holding `prog.sf`.
fn workspace(name: &str, source: &str) -> PathBuf {
    let dir = common::scratch_dir(&format!("cli/{name}"));
    std::fs::write(dir.join("prog.sf"), source).unwrap();
    dir
}

fn installed(linker: Linker) -> bool {
    linker == Linker::Direct || toolchain::find_linker(linker).is_ok()
}

#[cfg(windows)]
#[test]
fn every_backend_and_linker_combination_builds_and_runs() {
    let mut failures = Vec::new();
    let mut built = Vec::new();
    let mut skipped = Vec::new();

    for backend in common::BACKENDS {
        for linker in Linker::ALL.into_iter().filter(|l| l.supports(backend)) {
            let combo = format!("{}+{}", backend.name(), linker.name());
            if !installed(linker) {
                skipped.push(combo);
                continue;
            }
            let dir = workspace(&combo, PROGRAM);
            let r = sulfur(&["prog.sf", "-b", backend.name(), "-l", linker.name(), "-o", "out/prog.exe", "--run"], &dir);
            if r.code == 0 && r.stdout == EXPECTED {
                built.push(combo);
            } else {
                failures.push(format!("{combo}: exit {}, stdout {:?}\n{}", r.code, r.stdout, r.stderr));
            }
        }
    }

    println!("built and ran: {}", built.join(", "));
    if !skipped.is_empty() {
        // optional linkers that aren't installed on this machine
        eprintln!("skipped (linker not installed): {}", skipped.join(", "));
    }
    assert!(failures.is_empty(), "{} combination(s) failed:\n\n{}", failures.len(), failures.join("\n\n"));
    // the default toolchains are required
    for backend in common::BACKENDS {
        let combo = common::label(backend);
        assert!(built.contains(&combo), "the default toolchain {combo} wasn't built");
    }
}

#[cfg(windows)]
#[test]
fn visual_studio_masm_works_with_every_linker() {
    let Some(dir) = toolchain::msvc_bin_dir() else {
        eprintln!("skipped: Visual Studio's C++ x86 tools are not installed");
        return;
    };
    let ml = dir.join("ml.exe");
    for linker in [Linker::Msvc, Linker::Lld, Linker::Masm].into_iter().filter(|l| installed(*l)) {
        let ws = workspace(&format!("vs-ml-{}", linker.name()), PROGRAM);
        let r = sulfur(&["prog.sf", "-b", "masm", "--assembler", &ml.display().to_string(), "-l", linker.name(), "--run"], &ws);
        assert_eq!((r.code, r.stdout.as_str()), (0, EXPECTED), "VS ml.exe + {}: {}", linker.name(), r.stderr);
    }
}

#[cfg(windows)]
#[test]
fn defaults_build_an_exe_named_after_the_input() {
    for (backend, intermediates) in [("masm", &["asm", "obj"][..]), ("nasm", &["asm", "obj"]), ("fasm", &["asm"])] {
        let dir = workspace(&format!("default-names-{backend}"), PROGRAM);
        let r = sulfur(&["prog.sf", "-b", backend], &dir);
        assert_eq!(r.code, 0, "{backend}: {}", r.stderr);
        assert!(r.stderr.contains("built prog.exe"), "{backend}: {}", r.stderr);
        assert!(dir.join("prog.exe").exists(), "{backend}: no prog.exe");
        for ext in intermediates {
            assert!(dir.join(format!("prog.{ext}")).exists(), "{backend}: no prog.{ext}");
        }
        // FASM's default (direct) needs no object file
        if backend == "fasm" {
            assert!(!dir.join("prog.obj").exists(), "fasm direct made an object file");
        }
        // and the program runs
        let out = Command::new(dir.join("prog.exe")).output().unwrap();
        assert_eq!(common::normalise(&out.stdout), EXPECTED, "{backend}");
    }
}

#[cfg(windows)]
#[test]
fn emit_asm_and_obj() {
    let markers = [
        (Backend::MASM32, None, ".model flat, c"),
        (Backend::NASM, None, "bits 32"),
        (Backend::FASM, None, "format PE console"),              // default linker: direct
        (Backend::FASM, Some("masm"), "format MS COFF"),           // linked: an object
    ];
    for (backend, linker, marker) in markers {
        let dir = workspace(&format!("emit-asm-{}-{}", backend.name(), linker.unwrap_or("default")), PROGRAM);
        let mut args = vec!["prog.sf", "-b", backend.name(), "--emit", "asm", "-o", "gen/out.s"];
        if let Some(l) = linker {
            args.extend(["-l", l]);
        }
        let r = sulfur(&args, &dir);
        assert_eq!(r.code, 0, "{}: {}", backend.name(), r.stderr);
        let asm = std::fs::read_to_string(dir.join("gen/out.s")).unwrap();
        assert!(asm.contains(marker), "{} asm lacks `{marker}`", backend.name());
        assert!(!dir.join("gen/out.obj").exists() && !dir.join("gen/out.exe").exists());
    }

    for backend in common::BACKENDS {
        let dir = workspace(&format!("emit-obj-{}", backend.name()), PROGRAM);
        let r = sulfur(&["prog.sf", "-b", backend.name(), "--emit", "obj"], &dir);
        assert_eq!(r.code, 0, "{}: {}", backend.name(), r.stderr);
        let obj = std::fs::read(dir.join("prog.obj")).unwrap();
        assert_eq!(&obj[..2], &[0x4c, 0x01], "{}: not an x86 COFF object", backend.name());
        assert!(!dir.join("prog.exe").exists());
    }
}

#[cfg(windows)]
#[test]
fn run_returns_the_programs_exit_code() {
    let dir = workspace("exit-code", "fn main() -> int {\n    print(\"bye\\n\");\n    return 7;\n}\n");
    for backend in ["masm", "nasm", "fasm"] {
        let r = sulfur(&["prog.sf", "-b", backend, "--run"], &dir);
        assert_eq!((r.code, r.stdout.as_str()), (7, "bye\n"), "{backend}: {}", r.stderr);
    }
}

#[cfg(windows)]
#[test]
fn verbose_shows_ir_assembly_and_tools() {
    let dir = workspace("verbose", PROGRAM);
    let r = sulfur(&["prog.sf", "-b", "nasm", "-v"], &dir);
    assert_eq!(r.code, 0, "{}", r.stderr);
    for expected in ["---- IR ----", "Function", "---- NASM ----", "assembler: ", "linker: "] {
        assert!(r.stderr.contains(expected), "missing {expected:?} in:\n{}", r.stderr);
    }
}

#[cfg(windows)]
#[test]
fn errors_are_reported_cleanly() {
    let dir = workspace("errors", "fn main() {\n    y = 1;\n}\n");

    let r = sulfur(&["prog.sf"], &dir);
    assert_eq!(r.code, 1);
    assert!(r.stderr.contains("error: Variable 'main_y_var' hasn't been declared!"), "{}", r.stderr);
    assert!(!r.stderr.contains("panicked"), "raw panic output leaked:\n{}", r.stderr);

    let r = sulfur(&["missing.sf"], &dir);
    assert_eq!(r.code, 1);
    assert!(r.stderr.contains("error: cannot read missing.sf"), "{}", r.stderr);

    for (args, message) in [
        (&["--backend", "gas"][..], "unknown backend"),
        (&["-b", "nasm", "-l", "direct"], "doesn't work with the nasm backend"),
        (&["--emit", "asm", "--run"], "--run needs an executable"),
        (&["prog.sf", "-o", "prog.asm"], "would be overwritten"),
    ] {
        let r = sulfur(args, &dir);
        assert_eq!(r.code, 2, "{args:?}: {}", r.stderr);
        assert!(r.stderr.contains(message) && r.stderr.contains("usage:"), "{args:?}: {}", r.stderr);
    }
}

#[cfg(windows)]
#[test]
fn setup_skips_installed_tools() {
    let dir = common::scratch_dir("cli/setup-installed");
    let r = sulfur(&["--setup", "fasm"], &dir);
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert!(r.stdout.contains("fasm: already installed at"), "{}", r.stdout);
}

/// Downloads the real packages (network) into a scratch tools folder and checks they unpack;
/// nothing downloaded is run. `cargo test --test cli -- --ignored`
#[cfg(windows)]
#[test]
#[ignore]
fn setup_downloads_and_verifies_packages() {
    let tools = common::scratch_dir("cli/setup-download/tools");
    for (target, file) in [("fasm", r"fasm\FASM.EXE"), ("golink", r"golink\GoLink.exe"), ("nasm", r"nasm\nasm.exe")] {
        let out = Command::new(env!("CARGO_BIN_EXE_sulfur-lang"))
            .args(["--setup", target, "--force"])
            .env("SULFUR_TOOLS_DIR", &tools)
            .output()
            .unwrap();
        let stdout = common::normalise(&out.stdout);
        assert!(out.status.success(), "{target}: {stdout}{}", common::normalise(&out.stderr));
        assert!(stdout.contains("checksum ok"), "{target}: {stdout}");
        assert!(tools.join(file).exists(), "{target}: {file} missing after setup");
    }
}
