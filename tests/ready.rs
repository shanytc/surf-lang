//! A program with the runtime's functions the compiler was built with (see `surf_lang::ready`) must do what it does with those
//! made for it: every test program, at each level and for each processor they're there for, against what it prints at `-O0`,
//! which has none.
#![cfg(windows)]

mod common;

use std::path::Path;
use std::process::{Command, Stdio};

/// Build `source` as `exe` with `options`: what the compiler said of the steps it took.
fn build(source: &Path, exe: &Path, options: &[&str]) -> Result<String, String> {
    let built = Command::new(env!("CARGO_BIN_EXE_surf")).env("SURF_TIMES", "1").env_remove("SURF_RECORD").arg("--clean").args(options).arg("-o").arg(exe).arg(source).output().unwrap();
    let said = String::from_utf8_lossy(&built.stderr).into_owned();
    if built.status.success() { Ok(said) } else { Err(said) }
}

/// What `exe` prints, and how it ends.
fn run(exe: &Path) -> (Option<i32>, String, String) {
    let ran = Command::new(exe).stdin(Stdio::null()).output().unwrap();
    (ran.status.code(), common::normalise(&ran.stdout), common::normalise(&ran.stderr))
}

#[test]
fn the_same_as_made_for_the_program() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("cases");
    let mut programs: Vec<_> = std::fs::read_dir(cases).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "sf")).collect();
    programs.sort();
    assert!(programs.len() > 200, "only {} programs", programs.len());
    let mut settings: Vec<[&str; 3]> = ["-O1", "-O2", "-O3"].map(|level| [level, "--cpu", "any"]).to_vec();
    if common::cpus().contains(&surf_lang::backend::Cpu::Avx2) {
        settings.extend(["-O1", "-O2", "-O3"].map(|level| [level, "--cpu", "avx2"]));
    }
    let dir = common::scratch_dir("ready");
    let results = common::parallel_map(&programs, |source| -> Result<usize, String> {
        let name = source.file_stem().unwrap().to_string_lossy();
        let exe = |n: usize| dir.join(format!("{name}{n}.exe"));
        build(source, &exe(0), &["-O0"]).map_err(|e| format!("{name} -O0: {e}"))?;
        let without = run(&exe(0));
        let mut used = 0;
        for (n, options) in settings.iter().enumerate() {
            let said = build(source, &exe(n + 1), options).map_err(|e| format!("{name} {options:?}: {e}"))?;
            // (one that can't be made with them is made again without, which nobody would see)
            if let Some(why) = said.lines().find(|l| l.contains("not made: ") || l.contains("not linked: ")) {
                return Err(format!("{name} {options:?}: {why}"));
            }
            used += usize::from(said.contains("functions made ahead"));
            let with = run(&exe(n + 1));
            if with != without {
                return Err(format!("{name} {options:?}: {with:?}\nand without them {without:?}"));
            }
        }
        Ok(used)
    });
    let wrong: Vec<&String> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(wrong.is_empty(), "{} programs differ:\n{}", wrong.len(), wrong.iter().map(|w| &w[..w.len().min(1000)]).collect::<Vec<_>>().join("\n"));
    let used: usize = results.iter().flatten().sum();
    assert!(used * 10 > programs.len() * settings.len() * 7, "only {used} programs have any of them");
}

/// A program is read without what of the libraries it's not seen to need, and again, whole, if that turns out to be wrong:
/// right, but twice the time. None of the benchmarks' is.
#[test]
fn the_benchmarks_are_read_once() {
    let bench = Path::new(env!("CARGO_MANIFEST_DIR")).join("bench");
    let mut programs: Vec<_> = std::fs::read_dir(bench).unwrap().map(|f| f.unwrap().path()).map(|f| f.join(f.file_name().unwrap()).with_extension("sf")).filter(|f| f.is_file()).collect();
    programs.sort();
    assert!(programs.len() >= 18, "only {} programs", programs.len());
    let dir = common::scratch_dir("ready_once");
    let results = common::parallel_map(&programs, |source| -> Vec<String> {
        let name = source.file_stem().unwrap().to_string_lossy();
        let again = |level: &str| match build(source, &dir.join(format!("{name}{level}.exe")), &[level]) {
            Ok(said) => said.lines().find(|l| ["not foreseen: ", "not read: ", "read again"].iter().any(|what| l.contains(what))).map(str::to_string),
            Err(e) => Some(e),
        };
        ["-O0", "-O1", "-O2", "-O3", "-Os"].iter().filter_map(|level| again(level).map(|why| format!("{name} {level}: {}", why.trim()))).collect()
    });
    let wrong: Vec<String> = results.into_iter().flatten().collect();
    assert!(wrong.is_empty(), "read again, whole:\n{}", wrong.join("\n"));
}
