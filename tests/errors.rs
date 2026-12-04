//! Error messages are part of the language: every `tests/errors/<name>.sf` must fail to compile
//! with exactly the output in `tests/errors/<name>.stderr`, as `sulfur-lang <name>.sf` prints it.
//!
//! After changing a message on purpose, regenerate the expected files and review the diff:
//!
//! ```text
//! SULFUR_BLESS=1 cargo test --test errors
//! ```
//!
//! Adding a case: write `<name>.sf` (one kind of mistake, or a few that show recovery), bless,
//! and read the `.stderr` it produced: it should point at the right place and say how to fix it.

use std::fs;
use std::path::Path;

use sulfur_lang::backend::{Backend, Format, Target};

#[test]
fn error_messages_match_expected_output() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("errors");
    let bless = std::env::var_os("SULFUR_BLESS").is_some();

    let mut names: Vec<String> = fs::read_dir(&dir)
        .expect("tests/errors exists")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "sf"))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no cases in {}", dir.display());

    let mut failures = Vec::new();
    for name in &names {
        let file = format!("{name}.sf");
        let source = fs::read_to_string(dir.join(&file)).unwrap().replace("\r\n", "\n");
        // errors don't depend on the target (but for `#ifdef _WIN32`, ...): they are found before
        // code generation; the files a case uses are next to it (in `tests/errors/files`)
        let path = dir.join(&file);
        let actual = match sulfur_lang::try_compile_source(&file, &source, Some(&path), &[], Backend::NASM, Target::LINUX_X64, Format::Object, Default::default()) {
            Ok(_) => {
                failures.push(format!("{file}: compiled without errors"));
                continue;
            }
            Err(errors) => errors.render(&file),
        };

        let expected_path = dir.join(format!("{name}.stderr"));
        if bless {
            fs::write(&expected_path, &actual).unwrap();
            continue;
        }
        let expected = fs::read_to_string(&expected_path).map(|s| s.replace("\r\n", "\n")).unwrap_or_default();
        if expected != actual {
            failures.push(format!("{file}: the errors differ from {name}.stderr\n--- expected\n{expected}--- actual\n{actual}"));
        }
    }

    let orphans: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "stderr") && !p.with_extension("sf").exists())
        .collect();
    assert!(orphans.is_empty(), ".stderr files without a .sf: {orphans:?}");

    assert!(
        failures.is_empty(),
        "{} of {} error cases failed:\n\n{}\n\nIf the new output is right: SULFUR_BLESS=1 cargo test --test errors",
        failures.len(),
        names.len(),
        failures.join("\n\n")
    );
}
