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

/// The libraries' functions for the types programs use most are there as well: a program with these isn't slowed down by reading
/// and making them. And one whose queues hold only so many, or whose functions are called as the libraries' are, does what it says.
#[test]
fn the_libraries_functions_programs_use_most() {
    let programs = [
        ("list", 8, "fn main() { let xs: list[int] = []; for i in 0..9 { xs.push(i * 5 % 9); } xs.sort(); printf(\"%d %d\\n\", xs[0], xs[8]); }", "0 8\n"),
        ("map", 12, "fn main() { let m: dict[string, int] = {}; for w in \"a b a\".split(\" \") { m[w] = m.get(w, 0) + 1; } printf(\"%d %d\\n\", m[\"a\"], len(m)); }", "2 2\n"),
        ("queue", 8, "from collections import deque\nfn main() { let q: deque[int] = deque([1, 2, 3]); q.append(4); q.appendleft(0); printf(\"%d %d %d\\n\", q.popleft(), q.pop(), len(q)); }", "0 4 3\n"),
        ("limited", 8, "from collections import deque\nfn main() { let q: deque[int] = deque([1, 2, 3], maxlen=3); q.append(4); q.appendleft(9); q.append(5); printf(\"%d %d %d\\n\", len(q), q.pop(), q.pop()); }", "3 5 3\n"),
        ("missing", 12, "from collections import defaultdict\nfn main() { let d = defaultdict(int); d[\"a\"] += 1; let x = d[\"z\"]; let g = defaultdict(int); g[5] += 2; let y = g[7] + g[5]; printf(\"%d %d %d %d\\n\", x, len(d), y, len(g)); }", "0 2 2 2\n"),
        ("own", 8, "struct Ring { count: int }\nimpl Ring { fn push(&mut self, x: int) { self.count += x; } fn sort(&mut self) { self.count = -self.count; } }\nfn main() { let r = Ring { count: 1 }; r.push(4); r.sort(); let xs: list[int] = []; xs.push(2); xs.push(1); xs.sort(); printf(\"%d %d\\n\", r.count, xs[0]); }", "-5 1\n"),
    ];
    let dir = common::scratch_dir("ready_most");
    for (name, least, program, prints) in programs {
        let source = dir.join(format!("{name}.sf"));
        std::fs::write(&source, program).unwrap();
        for level in ["-O1", "-O2", "-O3"] {
            let exe = dir.join(format!("{name}{level}.exe"));
            let said = build(&source, &exe, &[level]).unwrap_or_else(|e| panic!("{name} {level}: {e}"));
            assert!(!["not foreseen: ", "not read: ", "made without"].iter().any(|what| said.contains(what)), "{name} {level}: {said}");
            let ahead = said.lines().find_map(|l| l.split("code: ").nth(1)?.split(" functions made ahead").next()?.parse::<usize>().ok()).unwrap_or(0);
            assert!(ahead >= least, "{name} {level}: only {ahead} made ahead\n{said}");
            assert_eq!(run(&exe), (Some(0), prints.to_string(), String::new()), "{name} {level}");
        }
    }
}

/// A map's functions made ahead are for maps made in every way: a key that isn't there stops a program with Python's
/// `OrderedDict`, read or added to, at every level.
#[test]
fn a_key_that_isnt_there_stops_an_ordered_dict() {
    let dir = common::scratch_dir("ready_ordered");
    for (name, does) in [("read", "printf(\"%d\\n\", d[2]);"), ("added_to", "d[2] += 5; printf(\"%d\\n\", d[2]);")] {
        let source = dir.join(format!("{name}.sf"));
        std::fs::write(&source, format!("from collections import OrderedDict\nfn main() {{ let d = OrderedDict(); d[1] = 3; {does} }}")).unwrap();
        for level in ["-O0", "-O1", "-O2", "-O3", "-Os"] {
            let exe = dir.join(format!("{name}{level}.exe"));
            build(&source, &exe, &[level]).unwrap_or_else(|e| panic!("{name} {level}: {e}"));
            let (code, out, err) = run(&exe);
            assert!(code != Some(0) && out.is_empty() && err.contains("a key that isn't in the map"), "{name} {level}: {code:?} {out} {err}");
        }
    }
}
